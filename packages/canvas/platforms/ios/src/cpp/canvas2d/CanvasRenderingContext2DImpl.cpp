//
// Created by Osei Fortune on 22/03/2022.
//

#include "CanvasRenderingContext2DImpl.h"
#include "Caches.h"
#include "OneByteStringResource.h"
#include "WebGLRenderingContextBase.h"
#include "CanvasSnapshot.h"
#include <vector>
#include <cstring>
#include <cctype>
#include <cstdlib>
#include <string>
#include <unordered_map>
#include <list>
#include <algorithm>
#include <cmath>
#include <string_view>

namespace {
    struct CacheEntry {
        bool is_rgba;
        uint32_t packed; // R<<24 | G<<16 | B<<8 | A
        CacheEntry(bool rgba = false, uint32_t p = 0) : is_rgba(rgba), packed(p) {}
    };

    /**
     * A colour set from JS is nearly always one of a handful of string literals
     * reused every frame, so what matters is not parse cost but what a cache
     * *hit* costs. The LRU this replaces paid, on every hit, a hash plus an
     * unordered_map lookup plus a vector scan plus a std::list splice to move
     * the entry to the front -- linked-list surgery on the hot path, purely to
     * maintain a recency order a direct-mapped table does not need.
     *
     * Direct-mapped, no reordering, no allocation: hash, index, memcmp, done.
     * Colours longer than kColorKeyMax are simply not cached and take the parse
     * path every time; 48 bytes covers every CSS colour form that occurs in
     * practice, including "rgba(255, 255, 255, 0.123456)".
     */
    constexpr size_t kColorSlots = 64;   // power of two
    constexpr size_t kColorKeyMax = 48;

    class ColorCache {
    public:
        bool get(std::string_view key, CacheEntry &out) {
            if (key.empty() || key.size() > kColorKeyMax) return false;
            const Slot &s = slots_[hash(key) & (kColorSlots - 1)];
            if ((size_t) s.len != key.size() ||
                std::memcmp(s.key, key.data(), key.size()) != 0) {
                return false;
            }
            out = CacheEntry(s.is_rgba, s.packed);
            return true;
        }

        void put_rgba(std::string_view key, uint8_t r, uint8_t g, uint8_t b, uint8_t a) {
            put(key, true,
                ((uint32_t) r << 24) | ((uint32_t) g << 16) | ((uint32_t) b << 8) | (uint32_t) a);
        }

        void put_fallback(std::string_view key) {
            put(key, false, 0);
        }

    private:
        struct Slot {
            uint8_t len;      // 0 means empty; a real key is never empty
            bool is_rgba;
            uint32_t packed;
            char key[kColorKeyMax];
        };

        static uint32_t hash(std::string_view k) {
            uint32_t h = 2166136261u;  // FNV-1a
            for (char c: k) {
                h ^= (uint8_t) c;
                h *= 16777619u;
            }
            return h;
        }

        void put(std::string_view key, bool is_rgba, uint32_t packed) {
            if (key.empty() || key.size() > kColorKeyMax) return;
            Slot &s = slots_[hash(key) & (kColorSlots - 1)];
            s.len = (uint8_t) key.size();
            s.is_rgba = is_rgba;
            s.packed = packed;
            std::memcpy(s.key, key.data(), key.size());
        }

        Slot slots_[kColorSlots] = {};
    };

    thread_local ColorCache g_color_cache;
    thread_local std::vector<char> g_tls_scratch;

    class TextMetricsLRUCache {
    public:
        using Key = std::string;
        using Item = std::pair<Key, TextMetricsData>;
        using List = std::list<Item>;
        using Iter = List::iterator;

        explicit TextMetricsLRUCache(size_t cap = 256) : capacity_(cap) {}

        bool get(std::string_view key, TextMetricsData &out) {
            size_t h = std::hash<std::string_view>{}(key);
            auto it = map_.find(h);
            if (it == map_.end()) return false;
            for (auto listIt: it->second) {
                if (listIt->first.size() == key.size() &&
                    std::memcmp(listIt->first.data(), key.data(), key.size()) == 0) {
                    items_.splice(items_.begin(), items_, listIt);
                    out = listIt->second;
                    return true;
                }
            }
            return false;
        }

        void put(std::string_view key_sv, const TextMetricsData &data) {
            std::string key(key_sv);
            size_t h = std::hash<std::string_view>{}(key);
            auto hit = map_.find(h);
            if (hit != map_.end()) {
                for (auto listIt: hit->second) {
                    if (listIt->first == key) {
                        listIt->second = data;
                        items_.splice(items_.begin(), items_, listIt);
                        return;
                    }
                }
            }
            items_.emplace_front(std::move(key), data);
            map_[h].push_back(items_.begin());
            if (items_.size() > capacity_) {
                auto last = std::prev(items_.end());
                size_t hl = std::hash<std::string_view>{}(last->first);
                auto &vec = map_[hl];
                for (auto vit = vec.begin(); vit != vec.end(); ++vit) {
                    if (*vit == last) {
                        vec.erase(vit);
                        break;
                    }
                }
                if (vec.empty()) map_.erase(hl);
                items_.pop_back();
            }
        }

    private:
        size_t capacity_;
        List items_;
        std::unordered_map<size_t, std::vector<Iter>> map_;
    };

    thread_local TextMetricsLRUCache g_text_metrics_cache(256);
}

namespace {
    enum class PaintTarget {
        Fill, Stroke
    };

    static inline bool ascii_space(char c) {
        return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f' || c == '\v';
    }

    /**
     * Colour strings are ASCII, so the UTF-8 round trip was wasted work: it
     * walked the string once to measure, again to encode, and strlen walked it a
     * third time. Length() is O(1) and WriteOneByteV2 is a straight copy, so the
     * one-byte path -- every real colour -- touches the characters once.
     *
     * IsOneByte() may report true for Latin-1 bytes above 0x7F, which we then
     * copy raw rather than as UTF-8. No such string is a valid CSS colour, so it
     * fails to parse and is ignored either way, exactly as before.
     *
     * Returns a null-terminated, whitespace-trimmed pointer into the scratch
     * buffer, valid until the next call on this thread.
     */
    static char *extract_color_string(v8::Isolate *isolate, v8::Local<v8::String> val,
                                      size_t &out_len) {
        char *buf;
        size_t slen;
        if (val->IsOneByte()) {
            uint32_t n = (uint32_t) val->Length();
            if (g_tls_scratch.size() < (size_t) n + 1) g_tls_scratch.resize((size_t) n + 1);
            buf = g_tls_scratch.data();
            val->WriteOneByteV2(isolate, 0, n, (uint8_t *) buf);
            buf[n] = 0;
            slen = n;
        } else {
            int len = static_cast<int>(val->Utf8LengthV2(isolate)) + 1;
            if (g_tls_scratch.size() < (size_t) len) g_tls_scratch.resize((size_t) len);
            buf = g_tls_scratch.data();
            val->WriteUtf8V2(isolate, buf, len, v8::String::WriteFlags::kNullTerminate);
            slen = std::strlen(buf);
        }

        while (slen > 0 && ascii_space(*buf)) {
            buf++;
            --slen;
        }
        while (slen > 0 && ascii_space(buf[slen - 1])) {
            buf[--slen] = 0;
        }

        out_len = slen;
        return buf;
    }

    static inline int hexValChar(char c) {
        if (c >= '0' && c <= '9') return c - '0';
        if (c >= 'a' && c <= 'f') return c - 'a' + 10;
        if (c >= 'A' && c <= 'F') return c - 'A' + 10;
        return -1;
    }

    static bool parse_and_apply_color(CanvasRenderingContext2DImpl *ptr, PaintTarget target,
                                      std::string_view sv, char *cs) {
        CacheEntry entry;
        if (g_color_cache.get(sv, entry)) {
            if (entry.is_rgba) {
                uint32_t p = entry.packed;
                uint8_t R = (uint8_t) ((p >> 24) & 0xFF);
                uint8_t G = (uint8_t) ((p >> 16) & 0xFF);
                uint8_t B = (uint8_t) ((p >> 8) & 0xFF);
                uint8_t A = (uint8_t) (p & 0xFF);
                if (target == PaintTarget::Fill) {
                    canvas_native_paint_style_set_fill_color_with_rgba(ptr->GetContext(), R, G, B,
                                                                       A);
                } else {
                    canvas_native_paint_style_set_stroke_color_with_rgba(ptr->GetContext(), R, G, B,
                                                                         A);
                }
            } else {
                if (target == PaintTarget::Fill) {
                    canvas_native_paint_style_set_fill_color_with_c_string(ptr->GetContext(), cs);
                } else {
                    canvas_native_paint_style_set_stroke_color_with_c_string(ptr->GetContext(), cs);
                }
            }
            return true;
        }

        char *p = cs;
        while (*p && std::isspace((unsigned char) *p)) p++;
        size_t l = std::strlen(p);
        if (l == 0) return false;

        if (p[0] == '#') {
            if (l == 4) {
                int r = hexValChar(p[1]);
                int g = hexValChar(p[2]);
                int b = hexValChar(p[3]);
                if (r >= 0 && g >= 0 && b >= 0) {
                    uint8_t R = (uint8_t) ((r << 4) | r);
                    uint8_t G = (uint8_t) ((g << 4) | g);
                    uint8_t B = (uint8_t) ((b << 4) | b);
                    uint8_t A = 255;
                    if (target == PaintTarget::Fill) {
                        canvas_native_paint_style_set_fill_color_with_rgba(ptr->GetContext(), R, G,
                                                                           B, A);
                    } else {
                        canvas_native_paint_style_set_stroke_color_with_rgba(ptr->GetContext(), R,
                                                                             G, B, A);
                    }
                    g_color_cache.put_rgba(sv, R, G, B, A);
                    return true;
                }
            } else if (l == 7 || l == 9) {
                int rh = hexValChar(p[1]);
                int rl = hexValChar(p[2]);
                int gh = hexValChar(p[3]);
                int gl = hexValChar(p[4]);
                int bh = hexValChar(p[5]);
                int bl = hexValChar(p[6]);
                if (rh < 0 || rl < 0 || gh < 0 || gl < 0 || bh < 0 || bl < 0) return false;
                uint8_t R = (uint8_t) ((rh << 4) | rl);
                uint8_t G = (uint8_t) ((gh << 4) | gl);
                uint8_t B = (uint8_t) ((bh << 4) | bl);
                uint8_t A = 255;
                if (l == 9) {
                    int ah = hexValChar(p[7]);
                    int al = hexValChar(p[8]);
                    if (ah < 0 || al < 0) return false;
                    A = (uint8_t) ((ah << 4) | al);
                }
                if (target == PaintTarget::Fill) {
                    canvas_native_paint_style_set_fill_color_with_rgba(ptr->GetContext(), R, G, B,
                                                                       A);
                } else {
                    canvas_native_paint_style_set_stroke_color_with_rgba(ptr->GetContext(), R, G, B,
                                                                         A);
                }
                g_color_cache.put_rgba(sv, R, G, B, A);
                return true;
            }
        }

        if ((p[0] == 'r' || p[0] == 'R') && (p[1] == 'g' || p[1] == 'G') &&
            (p[2] == 'b' || p[2] == 'B')) {
            const char *open = std::strchr(p, '(');
            const char *close = std::strrchr(p, ')');
            if (!open || !close || close <= open) return false;
            char *cursor = const_cast<char *>(open + 1);

            char *endptr = nullptr;
            long rv = std::strtol(cursor, &endptr, 10);
            if (endptr == cursor) return false;
            cursor = endptr;

            while (*cursor && (*cursor == ',' || std::isspace((unsigned char) *cursor))) cursor++;
            long gv = std::strtol(cursor, &endptr, 10);
            if (endptr == cursor) return false;
            cursor = endptr;

            while (*cursor && (*cursor == ',' || std::isspace((unsigned char) *cursor))) cursor++;
            long bv = std::strtol(cursor, &endptr, 10);
            if (endptr == cursor) return false;
            cursor = endptr;

            uint8_t A = 255;
            if ((p[3] == 'a' || p[3] == 'A')) {
                while (*cursor && (*cursor == ',' || std::isspace((unsigned char) *cursor)))
                    cursor++;
                if (!*cursor) return false;
                double af = std::strtod(cursor, &endptr);
                if (endptr == cursor) return false;
                if (af <= 1.0) {
                    A = (uint8_t) std::round(std::max(0.0, std::min(1.0, af)) * 255.0);
                } else {
                    long ai = (long) af;
                    if (ai < 0) ai = 0;
                    if (ai > 255) ai = 255;
                    A = (uint8_t) ai;
                }
            }

            if (rv < 0 || rv > 255 || gv < 0 || gv > 255 || bv < 0 || bv > 255) return false;
            if (target == PaintTarget::Fill) {
                canvas_native_paint_style_set_fill_color_with_rgba(ptr->GetContext(), (uint8_t) rv,
                                                                   (uint8_t) gv, (uint8_t) bv, A);
            } else {
                canvas_native_paint_style_set_stroke_color_with_rgba(ptr->GetContext(),
                                                                     (uint8_t) rv, (uint8_t) gv,
                                                                     (uint8_t) bv, A);
            }
            g_color_cache.put_rgba(sv, (uint8_t) rv, (uint8_t) gv, (uint8_t) bv, A);
            return true;
        }


        uint8_t nr = 0;
        uint8_t ng = 0;
        uint8_t nb = 0;
        uint8_t na = 0;
        if (canvas_native_parse_css_color_rgba(cs, &nr, &ng, &nb, &na)) {
            if (target == PaintTarget::Fill) {
                canvas_native_paint_style_set_fill_color_with_rgba(ptr->GetContext(), nr, ng, nb,
                                                                   na);
            } else {
                canvas_native_paint_style_set_stroke_color_with_rgba(ptr->GetContext(), nr, ng, nb,
                                                                     na);
            }
            g_color_cache.put_rgba(sv, nr, ng, nb, na);
            return true;
        }

        return false;
    }
}

v8::CFunction CanvasRenderingContext2DImpl::fast_start_raf_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::__FastStartRaf));

v8::CFunction CanvasRenderingContext2DImpl::fast_stop_raf_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::__FastStopRaf));

v8::CFunction CanvasRenderingContext2DImpl::fast_draw_point_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastDrawPoint));

//v8::CFunction CanvasRenderingContext2DImpl::fast_draw_atlas_(
//        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastDrawAtlas));


v8::CFunction CanvasRenderingContext2DImpl::fast_ellipse_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastEllipse));

v8::CFunction CanvasRenderingContext2DImpl::fast_bezier_curve_to_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastBezierCurveTo));


v8::CFunction CanvasRenderingContext2DImpl::fast_clip_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastClip));

v8::CFunction CanvasRenderingContext2DImpl::fast_clip_rule_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastClipRule));

v8::CFunction CanvasRenderingContext2DImpl::fast_clip_path_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastClipPath));


// V8 resolves fast-API overloads by argument count alone (see the overload
// section of v8-fast-api-calls.h), and primitive parameters are *coerced* per
// WebIDL rather than type-checked -- so two overloads of the same arity are
// both unresolvable and unsafe. V8 traps on the duplicate inside
// NewWithCFunctionOverloads. Type-based overloads therefore stay off the fast
// path entirely; the slow callback already dispatches them on argument type.
// clip(path) and clip(rule) are both arity 2.
const v8::CFunction fast_clip_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_clip_
};


v8::CFunction CanvasRenderingContext2DImpl::fast_close_path_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastClosePath));

v8::CFunction CanvasRenderingContext2DImpl::fast_begin_path_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastBeginPath));

v8::CFunction CanvasRenderingContext2DImpl::fast_arc_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastArc));

v8::CFunction CanvasRenderingContext2DImpl::fast_arc_to_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastArcTo));


v8::CFunction CanvasRenderingContext2DImpl::fast_draw_image_dx_dy_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastDrawImageDxDy));


v8::CFunction CanvasRenderingContext2DImpl::fast_draw_image_dx_dy_dw_dh_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastDrawImageDxDyDwDh));

v8::CFunction CanvasRenderingContext2DImpl::fast_draw_image_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastDrawImage));


const v8::CFunction fast_draw_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_draw_image_,
        CanvasRenderingContext2DImpl::fast_draw_image_dx_dy_dw_dh_,
        CanvasRenderingContext2DImpl::fast_draw_image_dx_dy_
};


v8::CFunction CanvasRenderingContext2DImpl::fast_save_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastSave));

v8::CFunction CanvasRenderingContext2DImpl::fast_restore_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastRestore));


v8::CFunction CanvasRenderingContext2DImpl::fast_translate_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastTranslate));

v8::CFunction CanvasRenderingContext2DImpl::fast_clear_rect_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastClearRect));

v8::CFunction CanvasRenderingContext2DImpl::fast_fill_rect_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastFillRect));

v8::CFunction CanvasRenderingContext2DImpl::fast_fill_oval_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastFillOval));

v8::CFunction CanvasRenderingContext2DImpl::fast_fill_text_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastFillText));


v8::CFunction CanvasRenderingContext2DImpl::fast_stroke_rect_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastStrokeRect));

v8::CFunction CanvasRenderingContext2DImpl::fast_stroke_oval_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastStrokeOval));

v8::CFunction CanvasRenderingContext2DImpl::fast_rotate_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastRotate));

v8::CFunction CanvasRenderingContext2DImpl::fast_fill_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastFill));

v8::CFunction CanvasRenderingContext2DImpl::fast_fill_path_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastFillPath));

v8::CFunction CanvasRenderingContext2DImpl::fast_fill_rule_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastFillRule));

v8::CFunction CanvasRenderingContext2DImpl::fast_fill_path_rule_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastFillPathRule));

// V8 resolves fast-API overloads by argument count alone (see the overload
// section of v8-fast-api-calls.h), and primitive parameters are *coerced* per
// WebIDL rather than type-checked -- so two overloads of the same arity are
// both unresolvable and unsafe. V8 traps on the duplicate inside
// NewWithCFunctionOverloads. Type-based overloads therefore stay off the fast
// path entirely; the slow callback already dispatches them on argument type.
// fill(path) and fill(rule) are both arity 2.
const v8::CFunction fast_fill_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_fill_path_rule_,
        CanvasRenderingContext2DImpl::fast_fill_
};


v8::CFunction CanvasRenderingContext2DImpl::fast_put_image_data_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastPutImageData));

v8::CFunction CanvasRenderingContext2DImpl::fast_put_image_data_dx_dy_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastPutImageDataDxDy));

const v8::CFunction fast_put_image_data_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_put_image_data_,
        CanvasRenderingContext2DImpl::fast_put_image_data_dx_dy_

};

v8::CFunction CanvasRenderingContext2DImpl::fast_stroke_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastStroke));

v8::CFunction CanvasRenderingContext2DImpl::fast_stroke_path_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastStrokePath));

const v8::CFunction fast_stroke_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_stroke_,
        CanvasRenderingContext2DImpl::fast_stroke_path_
};

v8::CFunction CanvasRenderingContext2DImpl::fast_is_point_in_path_xy_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastIsPointInPathXY));

v8::CFunction CanvasRenderingContext2DImpl::fast_is_point_in_path_xy_rule_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastIsPointInPathXYRule));

v8::CFunction CanvasRenderingContext2DImpl::fast_is_point_in_path_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastIsPointInPath));

const v8::CFunction fast_is_point_in_path_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_is_point_in_path_,
        CanvasRenderingContext2DImpl::fast_is_point_in_path_xy_rule_,
        CanvasRenderingContext2DImpl::fast_is_point_in_path_xy_
};


v8::CFunction CanvasRenderingContext2DImpl::fast_is_point_in_stroke_xy_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastIsPointInStrokeXY));

v8::CFunction CanvasRenderingContext2DImpl::fast_is_point_in_stroke_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastIsPointInStroke));

const v8::CFunction fast_is_point_in_stroke_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_is_point_in_stroke_,
        CanvasRenderingContext2DImpl::fast_is_point_in_stroke_xy_
};

v8::CFunction CanvasRenderingContext2DImpl::fast_line_to_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastLineTo));

v8::CFunction CanvasRenderingContext2DImpl::fast_move_to_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastMoveTo));


v8::CFunction CanvasRenderingContext2DImpl::fast_quadratic_curve_to_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastQuadraticCurveTo));


v8::CFunction CanvasRenderingContext2DImpl::fast_round_rect_array_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastRoundRectArray));

v8::CFunction CanvasRenderingContext2DImpl::fast_round_rect_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastRoundRect));



v8::CFunction CanvasRenderingContext2DImpl::fast_rect_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastRect));

v8::CFunction CanvasRenderingContext2DImpl::fast_scale_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastRect));

v8::CFunction CanvasRenderingContext2DImpl::fast_set_line_dash_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastSetLineDash));


v8::CFunction CanvasRenderingContext2DImpl::fast_set_transform_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastSetTransform));

v8::CFunction CanvasRenderingContext2DImpl::fast_set_transform_abcdef_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastSetTransformABCDEF));

const v8::CFunction fast_set_transform_overloads_[] = {
        CanvasRenderingContext2DImpl::fast_set_transform_abcdef_,
        CanvasRenderingContext2DImpl::fast_set_transform_
};

v8::CFunction CanvasRenderingContext2DImpl::fast_transform_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastTransform));


v8::CFunction CanvasRenderingContext2DImpl::fast_reset_transform_(
        v8::CFunction::Make(CanvasRenderingContext2DImpl::FastResetTransform));


CanvasRenderingContext2DImpl::CanvasRenderingContext2DImpl(
        CanvasRenderingContext2D *context, bool ownsContext) : context_(context),
                                                               ownsContext_(ownsContext) {

    auto ctx_ptr = reinterpret_cast<intptr_t>(reinterpret_cast<intptr_t *>(this));
    auto raf_callback = new OnRafCallback(ctx_ptr, 0);
    auto raf_callback_ptr = reinterpret_cast<intptr_t>(reinterpret_cast<intptr_t *>(raf_callback));
    auto raf = canvas_native_raf_create(raf_callback_ptr, OnRafCallbackOnFrame);

    this->SetRaf(std::make_shared<RafImpl>(raf_callback, raf_callback_ptr, raf));

    auto _raf = this->GetRaf();

    if (_raf != nullptr) {
        canvas_native_raf_start(_raf->GetRaf());
    }

}


void CanvasRenderingContext2DImpl::Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate) {
    v8::Locker locker(isolate);
    v8::Isolate::Scope isolate_scope(isolate);
    v8::HandleScope handle_scope(isolate);

    auto ctor = GetCtor(isolate);
    auto context = isolate->GetCurrentContext();
    auto func = ctor->GetFunction(context).ToLocalChecked();

    canvasModule->Set(context, ConvertToV8String(isolate, "CanvasRenderingContext2D"),
                      func).FromJust();
}

CanvasRenderingContext2DImpl *
CanvasRenderingContext2DImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<CanvasRenderingContext2DImpl *>(ptr);
}


void CanvasRenderingContext2DImpl::WithCpu(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto width = (float) args[0]->NumberValue(context).FromMaybe(300);
    auto height = (float) args[1]->NumberValue(context).FromMaybe(150);
    auto density = (float) args[2]->NumberValue(context).FromMaybe(1);
    auto alpha = args[3]->BooleanValue(isolate);
    auto fontColor = args[4]->Int32Value(context).FromMaybe(-16777216);
    auto ppi = (float) args[5]->NumberValue(context).FromMaybe(160);
    auto direction = args[6]->Uint32Value(context).FromMaybe(0);
    auto ctx = canvas_native_context_create(width, height, density, alpha, fontColor, ppi,
                                            direction, CanvasColorSpaceSrgb);
    auto ret = CanvasRenderingContext2DImpl::NewInstance(isolate, new CanvasRenderingContext2DImpl(
            ctx, true));
    args.GetReturnValue().Set(ret);
}

void CanvasRenderingContext2DImpl::StartRaf() {
    auto raf = this->GetRaf();
    if (raf != nullptr) {
        if (!canvas_native_raf_get_started(raf->GetRaf())) {
            canvas_native_raf_start(raf->GetRaf());
        }
    }
}


void CanvasRenderingContext2DImpl::StopRaf() {
    auto raf = this->GetRaf();
    if (raf != nullptr) {
        if (canvas_native_raf_get_started(raf->GetRaf())) {
            canvas_native_raf_stop(raf->GetRaf());
        }
    }
}


v8::Local<v8::FunctionTemplate> CanvasRenderingContext2DImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->CanvasRenderingContext2DTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "CanvasRenderingContext2D"));
    ctorTmpl->Set(ConvertToV8String(isolate, "withCpu"), v8::FunctionTemplate::New(isolate, WithCpu));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);


    SetFastMethod(isolate, tmpl, "__startRaf", __StartRaf, &fast_start_raf_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "__stopRaf", __StopRaf, &fast_stop_raf_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "drawPoint", DrawPoint, &fast_draw_point_, v8::Local<v8::Value>());

    tmpl->Set(ConvertToV8String(isolate, "drawPoints"),
              v8::FunctionTemplate::New(isolate, &DrawPoints));
    tmpl->Set(ConvertToV8String(isolate, "drawPaint"),
              v8::FunctionTemplate::New(isolate, &DrawPaint));


    tmpl->Set(ConvertToV8String(isolate, "__makeDirty"),
              v8::FunctionTemplate::New(isolate, __MakeDirty));
    tmpl->Set(ConvertToV8String(isolate, "__getPointer"),
              v8::FunctionTemplate::New(isolate, __GetPointer));
    tmpl->Set(ConvertToV8String(isolate, "__resize"), v8::FunctionTemplate::New(isolate, __Resize));

    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "continuousRenderMode"), GetContinuousRenderMode,
                      SetContinuousRenderMode,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    // True from the first draw of a frame until it is presented.
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "__presentPending"), GetPresentPending);

    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "filter"), GetFilter, SetFilter,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "font"), GetFont, SetFont,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "letterSpacing"), GetLetterSpacing,
                      SetLetterSpacing,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "wordSpacing"), GetWordSpacing, SetWordSpacing,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "globalAlpha"), GetGlobalAlpha, SetGlobalAlpha,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "imageSmoothingEnabled"), GetImageSmoothingEnabled,
                      SetImageSmoothingEnabled,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "imageSmoothingQuality"), GetImageSmoothingQuality,
                      SetImageSmoothingQuality,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "lineDashOffset"), GetLineDashOffset,
                      SetLineDashOffset,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "lineJoin"), GetLineJoin, SetLineJoin,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "lineCap"), GetLineCap, SetLineCap,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "miterLimit"), GetMiterLimit, SetMiterLimit,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "shadowColor"), GetShadowColor, SetShadowColor,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "shadowBlur"), GetShadowBlur, SetShadowBlur,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "shadowOffsetX"), GetShadowOffsetX,
                      SetShadowOffsetX,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "shadowOffsetY"), GetShadowOffsetY,
                      SetShadowOffsetY,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "textAlign"), GetTextAlign, SetTextAlign,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "textBaseline"), GetTextBaseline,
                      SetTextBaseline,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "globalCompositeOperation"),
                      GetGlobalCompositeOperation, SetGlobalCompositeOperation,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "fillStyle"), GetFillStyle, SetFillStyle,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "strokeStyle"), GetStrokeStyle, SetStrokeStyle,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);
    tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "lineWidth"), GetLineWidth, SetLineWidth,
                      v8::Local<v8::Value>(), v8::PropertyAttribute::DontDelete);


    tmpl->Set(ConvertToV8String(isolate, "addHitRegion"),
              v8::FunctionTemplate::New(isolate, &AddHitRegion));

    SetFastMethod(isolate, tmpl, "arc", Arc, &fast_arc_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "arcTo", ArcTo, &fast_arc_to_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "beginPath", BeginPath, &fast_begin_path_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "bezierCurveTo", BezierCurveTo, &fast_bezier_curve_to_,
                  v8::Local<v8::Value>());

    tmpl->Set(ConvertToV8String(isolate, "clearHitRegions"),
              v8::FunctionTemplate::New(isolate, &ClearHitRegions));

    SetFastMethod(isolate, tmpl, "clearRect", ClearRect, &fast_clear_rect_, v8::Local<v8::Value>());

    SetFastMethodWithOverLoads(isolate, tmpl, "clip", Clip, fast_clip_overloads_,
                               v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "closePath", ClosePath, &fast_close_path_, v8::Local<v8::Value>());

    tmpl->Set(ConvertToV8String(isolate, "createImageData"),
              v8::FunctionTemplate::New(isolate, &CreateImageData));
    tmpl->Set(ConvertToV8String(isolate, "createPattern"),
              v8::FunctionTemplate::New(isolate, &CreatePattern));
    tmpl->Set(ConvertToV8String(isolate, "createLinearGradient"),
              v8::FunctionTemplate::New(isolate, &CreateLinearGradient));
    tmpl->Set(ConvertToV8String(isolate, "createConicGradient"),
              v8::FunctionTemplate::New(isolate, &CreateConicGradient));
    tmpl->Set(ConvertToV8String(isolate, "__createPatternWithNative"),
              v8::FunctionTemplate::New(isolate, &__CreatePatternWithNative));
    tmpl->Set(ConvertToV8String(isolate, "createRadialGradient"),
              v8::FunctionTemplate::New(isolate, &CreateRadialGradient));
    tmpl->Set(ConvertToV8String(isolate, "drawFocusIfNeeded"),
              v8::FunctionTemplate::New(isolate, &DrawFocusIfNeeded));

    tmpl->Set(ConvertToV8String(isolate, "drawAtlas"),
              v8::FunctionTemplate::New(isolate, &DrawAtlas));


//    SetFastMethod(isolate, tmpl, "drawAtlas", DrawAtlas, &fast_draw_atlas_, v8::Local<v8::Value>());

    SetFastMethodWithOverLoads(isolate, tmpl, "drawImage", DrawImage, fast_draw_overloads_,
                               v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "ellipse", Ellipse, &fast_ellipse_, v8::Local<v8::Value>());

    SetFastMethodWithOverLoads(isolate, tmpl, "fill", Fill, fast_fill_overloads_,
                               v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "fillRect", FillRect, &fast_fill_rect_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "fillText", FillText, &fast_fill_text_, v8::Local<v8::Value>());


    SetFastMethod(isolate, tmpl, "fillOval", FillOval, &fast_fill_oval_, v8::Local<v8::Value>());

    tmpl->Set(ConvertToV8String(isolate, "getImageData"),
              v8::FunctionTemplate::New(isolate, &GetImageData));
    tmpl->Set(ConvertToV8String(isolate, "getLineDash"),
              v8::FunctionTemplate::New(isolate, &GetLineDash));

    SetFastMethodWithOverLoads(isolate, tmpl, "isPointInPath", IsPointInPath,
                               fast_is_point_in_path_overloads_,
                               v8::Local<v8::Value>());


    SetFastMethodWithOverLoads(isolate, tmpl, "isPointInStroke", IsPointInStroke,
                               fast_is_point_in_stroke_overloads_,
                               v8::Local<v8::Value>());


    SetFastMethod(isolate, tmpl, "lineTo", LineTo, &fast_line_to_, v8::Local<v8::Value>());


    tmpl->Set(ConvertToV8String(isolate, "measureText"),
              v8::FunctionTemplate::New(isolate, &MeasureText));

    SetFastMethod(isolate, tmpl, "moveTo", MoveTo, &fast_move_to_, v8::Local<v8::Value>());


    SetFastMethodWithOverLoads(isolate, tmpl, "putImageData", PutImageData,
                               fast_put_image_data_overloads_,
                               v8::Local<v8::Value>());


    SetFastMethod(isolate, tmpl, "quadraticCurveTo", QuadraticCurveTo, &fast_quadratic_curve_to_,
                  v8::Local<v8::Value>());

    // No fast path: these overloads differ only by argument type, which V8 cannot
    // resolve. RoundRect dispatches on the argument type itself.
    SetFastMethod(isolate, tmpl, "roundRect", RoundRect, nullptr, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "rect", Rect, &fast_rect_, v8::Local<v8::Value>());


    tmpl->Set(ConvertToV8String(isolate, "removeHitRegion"),
              v8::FunctionTemplate::New(isolate, &RemoveHitRegion));


    SetFastMethod(isolate, tmpl, "resetTransform", ResetTransform, &fast_reset_transform_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "restore", Restore, &fast_restore_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "rotate", Rotate, &fast_rotate_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "save", Save, &fast_save_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "scale", Scale, &fast_scale_, v8::Local<v8::Value>());


    tmpl->Set(ConvertToV8String(isolate, "scrollPathIntoView"),
              v8::FunctionTemplate::New(isolate, &ScrollPathIntoView));

    SetFastMethod(isolate, tmpl, "setLineDash", SetLineDash, &fast_set_line_dash_,
                  v8::Local<v8::Value>());

    SetFastMethodWithOverLoads(isolate, tmpl, "setTransform", SetTransform,
                               fast_set_transform_overloads_, v8::Local<v8::Value>());


    tmpl->Set(ConvertToV8String(isolate, "getTransform"),
              v8::FunctionTemplate::New(isolate, &GetTransform));


    SetFastMethodWithOverLoads(isolate, tmpl, "stroke", Stroke, fast_stroke_overloads_,
                               v8::Local<v8::Value>());


    SetFastMethod(isolate, tmpl, "strokeRect", StrokeRect, &fast_stroke_rect_,
                  v8::Local<v8::Value>());


    tmpl->Set(ConvertToV8String(isolate, "strokeText"),
              v8::FunctionTemplate::New(isolate, &StrokeText));


    SetFastMethod(isolate, tmpl, "strokeOval", StrokeOval, &fast_stroke_oval_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "transform", Transform, &fast_transform_, v8::Local<v8::Value>());


    SetFastMethod(isolate, tmpl, "translate", Translate, &fast_translate_, v8::Local<v8::Value>());


    tmpl->Set(ConvertToV8String(isolate, "__toDataURL"),
              v8::FunctionTemplate::New(isolate, &__ToDataURL));

    cache->CanvasRenderingContext2DTmpl =
            std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
    return ctorTmpl;
}

void CanvasRenderingContext2DImpl::SetRaf(std::shared_ptr<RafImpl> raf) {
    this->raf_ = std::move(raf);
}

RafImpl *CanvasRenderingContext2DImpl::GetRaf() {
    return this->raf_.get();
}


void CanvasRenderingContext2DImpl::__StartRaf(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    ptr->StartRaf();

}

void CanvasRenderingContext2DImpl::__StopRaf(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    ptr->StopRaf();

}


void CanvasRenderingContext2DImpl::GetContinuousRenderMode(v8::Local<v8::Name> property,
                                                           const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(false);
        return;
    }
    info.GetReturnValue().Set(ptr->continuousRender_);
}

void CanvasRenderingContext2DImpl::SetContinuousRenderMode(v8::Local<v8::Name> property,
                                                           v8::Local<v8::Value> value,
                                                           const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto val = value->BooleanValue(isolate);
    if (val == ptr->continuousRender_) {
        return;
    }
    if (val) {
        ptr->StartRaf();
    } else {
        ptr->StopRaf();
    }
    ptr->continuousRender_ = val;
}


/* Non Standard 2D */

void CanvasRenderingContext2DImpl::DrawPoint(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto x = (float) args[0]->NumberValue(context).ToChecked();
    auto y = (float) args[1]->NumberValue(context).ToChecked();

    canvas_native_context_draw_point(
            ptr->GetContext(), x, y);
    ptr->UpdateInvalidateState();
}

void CanvasRenderingContext2DImpl::DrawPoints(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    auto mode = args[0];
    auto points = args[1].As<v8::Array>();
    auto size = points->Length();

    if (size == 0) { return; }
    uint32_t pointMode = 0;
    if (mode->IsUint32() && mode->Uint32Value(context).To(&pointMode)) {
        std::vector<float> store;
        auto len = size * 2;
        store.reserve(len);
        for (int i = 0; i < size; i++) {

            auto object = points->Get(
                    context, i).ToLocalChecked().As<v8::Object>();

            auto x = object->Get(context,
                                 ConvertToV8String(isolate, "x")).ToLocalChecked()->NumberValue(
                    context).ToChecked();
            auto y = object->Get(context,
                                 ConvertToV8String(isolate, "y")).ToLocalChecked()->NumberValue(
                    context).ToChecked();
            store.emplace_back((float) x);
            store.emplace_back((float) y);
        }

        canvas_native_context_draw_points(
                ptr->GetContext(), (int32_t) pointMode,
                store.data(), store.size());


        ptr->UpdateInvalidateState();
    }
}

void CanvasRenderingContext2DImpl::DrawPaint(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();


    auto color = ConvertFromV8String(isolate, args[0]);
    canvas_native_context_draw_paint(
            ptr->GetContext(), color.c_str());
    ptr->UpdateInvalidateState();
}

/* Non Standard 2D */


void CanvasRenderingContext2DImpl::__MakeDirty(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    ptr->UpdateInvalidateState();
}

void CanvasRenderingContext2DImpl::__GetPointer(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetEmptyString();
        return;
    }

    auto isolate = args.GetIsolate();

    auto pointer = (intptr_t *) ptr->GetContext();
    auto ret = std::to_string((intptr_t) pointer);
    args.GetReturnValue().Set(ConvertToV8String(isolate, ret));
}

void CanvasRenderingContext2DImpl::__Resize(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    auto width = args[0]->NumberValue(context).ToChecked();
    auto height = args[1]->NumberValue(context).ToChecked();
    canvas_native_context_resize(
            ptr->GetContext(),
            static_cast<float>(width),
            static_cast<float>(height));
}


void CanvasRenderingContext2DImpl::GetFilter(v8::Local<v8::Name> property,
                                             const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().SetEmptyString();
        return;
    }
    auto isolate = info.GetIsolate();
    auto filter = canvas_native_context_get_filter(ptr->GetContext());
    info.GetReturnValue().Set(ConvertToV8String(isolate, filter));
    canvas_native_string_destroy((char *) filter);
}

void CanvasRenderingContext2DImpl::SetFilter(v8::Local<v8::Name> property,
                                             v8::Local<v8::Value> value,
                                             const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto val = ConvertFromV8String(isolate, value);
    canvas_native_context_set_filter(ptr->GetContext(), val.c_str());
}

void CanvasRenderingContext2DImpl::GetFont(v8::Local<v8::Name> property,
                                           const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().SetEmptyString();
        return;
    }
    auto isolate = info.GetIsolate();
    if (ptr->font_dirty_) {
        bool accepted = canvas_native_context_set_font(ptr->GetContext(),
                                                       ptr->cached_font_.c_str());
        ptr->font_dirty_ = false;
        if (!accepted) {
            ptr->cached_font_.clear();
        }
    }
    if (!ptr->cached_font_.empty()) {
        info.GetReturnValue().Set(ConvertToV8String(isolate, ptr->cached_font_));
        return;
    }
    auto font = canvas_native_context_get_font(ptr->GetContext());
    info.GetReturnValue().Set(ConvertToV8String(isolate, font));

    canvas_native_string_destroy((char *) font);
}

void CanvasRenderingContext2DImpl::SetFont(v8::Local<v8::Name> property,
                                           v8::Local<v8::Value> value,
                                           const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto val = ConvertFromV8String(isolate, value);
    if (val == ptr->cached_font_) return;
    if (ptr->font_dirty_) {
        bool accepted = canvas_native_context_set_font(ptr->GetContext(),
                                                       ptr->cached_font_.c_str());
        ptr->font_dirty_ = false;
        if (!accepted) {
            ptr->cached_font_.clear();
        }
    }
    ptr->cached_font_ = std::move(val);
    ptr->font_dirty_ = true;
}


void CanvasRenderingContext2DImpl::GetLetterSpacing(v8::Local<v8::Name> property,
                                                    const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().SetEmptyString();
        return;
    }
    auto isolate = info.GetIsolate();
    auto font = canvas_native_context_get_letter_spacing(ptr->GetContext());
    info.GetReturnValue().Set(ConvertToV8String(isolate, font));

    canvas_native_string_destroy((char *) font);
}

void CanvasRenderingContext2DImpl::SetLetterSpacing(v8::Local<v8::Name> property,
                                                    v8::Local<v8::Value> value,
                                                    const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto val = ConvertFromV8String(isolate, value);
    if (val == ptr->cached_letter_spacing_) return;
    ptr->cached_letter_spacing_ = std::move(val);
    ptr->letter_spacing_dirty_ = true;
}


void CanvasRenderingContext2DImpl::GetWordSpacing(v8::Local<v8::Name> property,
                                                  const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().SetEmptyString();
        return;
    }
    auto isolate = info.GetIsolate();
    auto font = canvas_native_context_get_word_spacing(ptr->GetContext());
    info.GetReturnValue().Set(ConvertToV8String(isolate, font));

    canvas_native_string_destroy((char *) font);
}

void CanvasRenderingContext2DImpl::SetWordSpacing(v8::Local<v8::Name> property,
                                                  v8::Local<v8::Value> value,
                                                  const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto val = ConvertFromV8String(isolate, value);
    if (val == ptr->cached_word_spacing_) return;
    ptr->cached_word_spacing_ = std::move(val);
    ptr->word_spacing_dirty_ = true;
}


void CanvasRenderingContext2DImpl::GetGlobalAlpha(v8::Local<v8::Name> property,
                                                  const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(1);
        return;
    }
    auto alpha = canvas_native_context_get_global_alpha(ptr->GetContext());
    info.GetReturnValue().Set((double) alpha);
}

void CanvasRenderingContext2DImpl::SetGlobalAlpha(v8::Local<v8::Name> property,
                                                  v8::Local<v8::Value> value,
                                                  const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    canvas_native_context_set_global_alpha(ptr->GetContext(),
                                           (float) value->NumberValue(context).ToChecked());
}

void CanvasRenderingContext2DImpl::GetImageSmoothingEnabled(v8::Local<v8::Name> property,
                                                            const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(false);
        return;
    }
    auto enabled = canvas_native_context_get_image_smoothing_enabled(ptr->GetContext());
    info.GetReturnValue().Set(enabled);
}

void CanvasRenderingContext2DImpl::SetImageSmoothingEnabled(v8::Local<v8::Name> property,
                                                            v8::Local<v8::Value> value,
                                                            const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    canvas_native_context_set_image_smoothing_enabled(ptr->GetContext(),
                                                      value->BooleanValue(isolate));
}

void CanvasRenderingContext2DImpl::GetImageSmoothingQuality(v8::Local<v8::Name> property,
                                                            const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().SetEmptyString();
        return;
    }
    auto isolate = info.GetIsolate();
    auto quality = canvas_native_context_get_image_smoothing_quality(ptr->GetContext());
    info.GetReturnValue().Set(
            ConvertToV8String(isolate, quality));

    canvas_native_string_destroy((char *) quality);

}

void CanvasRenderingContext2DImpl::SetImageSmoothingQuality(v8::Local<v8::Name> property,
                                                            v8::Local<v8::Value> value,
                                                            const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto quality = ConvertFromV8String(isolate, value);
    canvas_native_context_set_image_smoothing_quality(ptr->GetContext(), quality.c_str());
}

void CanvasRenderingContext2DImpl::GetLineDashOffset(v8::Local<v8::Name> property,
                                                     const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto offset = canvas_native_context_get_line_dash_offset(ptr->GetContext());
    info.GetReturnValue().Set((double) offset);
}

void CanvasRenderingContext2DImpl::SetLineDashOffset(v8::Local<v8::Name> property,
                                                     v8::Local<v8::Value> value,
                                                     const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    canvas_native_context_set_line_dash_offset(ptr->GetContext(),
                                               (float) value->NumberValue(context).ToChecked());
}


void CanvasRenderingContext2DImpl::GetLineJoin(v8::Local<v8::Name> property,
                                               const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto isolate = info.GetIsolate();
    auto join = canvas_native_context_get_line_join(ptr->GetContext());
    info.GetReturnValue().Set(ConvertToV8String(isolate, join));

    canvas_native_string_destroy((char *) join);
}

void CanvasRenderingContext2DImpl::SetLineJoin(v8::Local<v8::Name> property,
                                               v8::Local<v8::Value> value,
                                               const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto join = ConvertFromV8String(isolate, value);
    canvas_native_context_set_line_join(ptr->GetContext(), join.c_str());
}

void CanvasRenderingContext2DImpl::GetLineCap(v8::Local<v8::Name> property,
                                              const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto isolate = info.GetIsolate();
    auto cap = canvas_native_context_get_line_cap(ptr->GetContext());
    info.GetReturnValue().Set(ConvertToV8String(isolate, cap));

    canvas_native_string_destroy((char *) cap);
}

void CanvasRenderingContext2DImpl::SetLineCap(v8::Local<v8::Name> property,
                                              v8::Local<v8::Value> value,
                                              const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto cap = ConvertFromV8String(isolate, value);
    canvas_native_context_set_line_cap(ptr->GetContext(), cap.c_str());
}


void CanvasRenderingContext2DImpl::GetMiterLimit(v8::Local<v8::Name> property,
                                                 const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto limit = canvas_native_context_get_miter_limit(ptr->GetContext());
    info.GetReturnValue().Set((double) limit);
}

void CanvasRenderingContext2DImpl::SetMiterLimit(v8::Local<v8::Name> property,
                                                 v8::Local<v8::Value> value,
                                                 const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    canvas_native_context_set_miter_limit(ptr->GetContext(),
                                          (float) value->NumberValue(context).ToChecked());
}


void CanvasRenderingContext2DImpl::GetShadowColor(v8::Local<v8::Name> property,
                                                  const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto isolate = info.GetIsolate();
    auto color = canvas_native_context_get_shadow_color(ptr->GetContext());
    info.GetReturnValue().Set(ConvertToV8String(isolate, color));
    canvas_native_string_destroy((char *) color);
}

void CanvasRenderingContext2DImpl::SetShadowColor(v8::Local<v8::Name> property,
                                                  v8::Local<v8::Value> value,
                                                  const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto color = ConvertFromV8String(isolate, value);
    canvas_native_context_set_shadow_color(ptr->GetContext(), color.c_str());
}


void CanvasRenderingContext2DImpl::GetShadowBlur(v8::Local<v8::Name> property,
                                                 const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto blur = canvas_native_context_get_shadow_blur(ptr->GetContext());
    info.GetReturnValue().Set((double) blur);
}

void CanvasRenderingContext2DImpl::SetShadowBlur(v8::Local<v8::Name> property,
                                                 v8::Local<v8::Value> value,
                                                 const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    canvas_native_context_set_shadow_blur(ptr->GetContext(),
                                          (float) value->NumberValue(context).ToChecked());
}

void CanvasRenderingContext2DImpl::GetShadowOffsetX(v8::Local<v8::Name> property,
                                                    const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto x = canvas_native_context_get_shadow_offset_x(ptr->GetContext());
    info.GetReturnValue().Set((double) x);
}

void CanvasRenderingContext2DImpl::SetShadowOffsetX(v8::Local<v8::Name> property,
                                                    v8::Local<v8::Value> value,
                                                    const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    canvas_native_context_set_shadow_offset_x(ptr->GetContext(),
                                              (float) value->NumberValue(context).ToChecked());
}


void CanvasRenderingContext2DImpl::GetShadowOffsetY(v8::Local<v8::Name> property,
                                                    const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto y = canvas_native_context_get_shadow_offset_y(ptr->GetContext());
    info.GetReturnValue().Set((double) y);
}

void CanvasRenderingContext2DImpl::SetShadowOffsetY(v8::Local<v8::Name> property,
                                                    v8::Local<v8::Value> value,
                                                    const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    canvas_native_context_set_shadow_offset_y(ptr->GetContext(),
                                              (float) value->NumberValue(context).ToChecked());
}


void CanvasRenderingContext2DImpl::GetTextAlign(v8::Local<v8::Name> property,
                                                const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto isolate = info.GetIsolate();
    auto alignment = canvas_native_context_get_text_align(ptr->GetContext());
    info.GetReturnValue().Set(
            ConvertToV8String(isolate, alignment));
    canvas_native_string_destroy((char *) alignment);
}

void CanvasRenderingContext2DImpl::SetTextAlign(v8::Local<v8::Name> property,
                                                v8::Local<v8::Value> value,
                                                const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto alignment = ConvertFromV8String(isolate, value);
    canvas_native_context_set_text_align(ptr->GetContext(), alignment.c_str());
}

void CanvasRenderingContext2DImpl::GetTextBaseline(v8::Local<v8::Name> property,
                                                   const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto baseline = canvas_native_context_get_text_baseline(ptr->GetContext());
    info.GetReturnValue().Set((uint32_t) baseline);
//    info.GetReturnValue().Set(
//            ConvertToV8String(isolate, baseline));
//    canvas_native_string_destroy((char *) baseline);
}

void CanvasRenderingContext2DImpl::SetTextBaseline(v8::Local<v8::Name> property,
                                                   v8::Local<v8::Value> value,
                                                   const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {

        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    uint32_t baseline = 0;
    if (value->Uint32Value(context).To(&baseline)) {
        canvas_native_context_set_text_baseline(ptr->GetContext(), (TextBaseLine) baseline);
    }
//    auto baseline = ConvertFromV8String(isolate, value);
//    canvas_native_context_set_text_baseline(ptr->GetContext(), baseline.c_str());
}


void CanvasRenderingContext2DImpl::GetGlobalCompositeOperation(v8::Local<v8::Name> property,
                                                               const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto operation = canvas_native_context_get_global_composition_int(ptr->GetContext());
    info.GetReturnValue().Set(operation);
}

void CanvasRenderingContext2DImpl::SetGlobalCompositeOperation(v8::Local<v8::Name> property,
                                                               v8::Local<v8::Value> value,
                                                               const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();

    uint32_t operation = 0;
    auto context = isolate->GetCurrentContext();
    if (value->Uint32Value(context).To(&operation)) {
        canvas_native_context_set_global_composition_int(ptr->GetContext(), operation);
    }

//    auto operation = ConvertFromV8String(isolate, value);
//    canvas_native_context_set_global_composition(ptr->GetContext(), operation.c_str());
}


void CanvasRenderingContext2DImpl::GetFillStyle(v8::Local<v8::Name> property,
                                                const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }
    auto isolate = info.GetIsolate();

    PaintStyleType type = canvas_native_context_get_current_fill_style_type(ptr->GetContext());

    switch (type) {
        case PaintStyleType::PaintStyleTypeColor: {
            auto color = canvas_native_paint_style_get_current_fill_color_string(
                    ptr->GetContext());


            auto value = new OneByteStringResource((char *) color);
            auto ret = v8::String::NewExternalOneByte(isolate, value);
            info.GetReturnValue().Set(ret.ToLocalChecked());

            //info.GetReturnValue().Set(ConvertToV8String(isolate, color.c_str()));
            break;
        }
        case PaintStyleType::PaintStyleTypeGradient: {
            auto style = CanvasGradient::NewInstance(isolate, new CanvasGradient(
                    canvas_native_context_get_fill_style(ptr->GetContext())));

            info.GetReturnValue().Set(style);

            break;
        }
        case PaintStyleType::PaintStyleTypePattern: {
            auto style = CanvasPattern::NewInstance(isolate, new CanvasPattern(
                    canvas_native_context_get_fill_style(ptr->GetContext())));

            info.GetReturnValue().Set(style);
            break;
        }
        case PaintStyleType::PaintStyleTypeColor4f: {
            auto color = canvas_native_paint_style_get_current_fill_color_string(
                    ptr->GetContext());

            auto value = new OneByteStringResource((char *) color);
            auto ret = v8::String::NewExternalOneByte(isolate, value);
            info.GetReturnValue().Set(ret.ToLocalChecked());
            break;
        }
    }

}

void CanvasRenderingContext2DImpl::SetFillStyle(v8::Local<v8::Name> property,
                                                v8::Local<v8::Value> value,
                                                const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();

//			const char *val = *result;
//			if (buffer == nullptr) {
//					return;
//			}
    if (value->IsString() || value->IsStringObject()) {
        v8::Local<v8::String> val;
        if (value->IsString()) {
            val = value.As<v8::String>();
        } else {
            val = value.As<v8::StringObject>()->ValueOf();
        }

        size_t slen = 0;
        char *s = extract_color_string(isolate, val, slen);
        std::string_view sv(s, slen);
        if (parse_and_apply_color(ptr, PaintTarget::Fill, sv, s)) {
            return;
        }

        canvas_native_paint_style_set_fill_color_with_c_string(ptr->GetContext(), s);
        g_color_cache.put_fallback(sv);
    } else if (value->IsObject()) {

        auto type = GetNativeType(value);

        switch (type) {
            case NativeType::CanvasGradient: {
                auto gradient = CanvasGradient::GetPointer(value.As<v8::Object>());
                canvas_native_context_set_fill_style(ptr->GetContext(),
                                                     gradient->GetPaintStyle());
            }
                break;
            case NativeType::CanvasPattern: {
                auto pattern = CanvasPattern::GetPointer(value.As<v8::Object>());
                canvas_native_context_set_fill_style(ptr->GetContext(),
                                                     pattern->GetPaintStyle());
            }
                break;
            default:
                // noop
                break;
        }
    }
}

void CanvasRenderingContext2DImpl::GetStrokeStyle(v8::Local<v8::Name> property,
                                                  const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().SetUndefined();
        return;
    }
    auto isolate = info.GetIsolate();

    PaintStyleType type = canvas_native_context_get_current_stroke_style_type(ptr->GetContext());

    switch (type) {
        case PaintStyleType::PaintStyleTypeColor: {
            auto color = canvas_native_paint_style_get_current_stroke_color_string(
                    ptr->GetContext());

            auto value = new OneByteStringResource((char *) color);
            auto ret = v8::String::NewExternalOneByte(isolate, value);
            info.GetReturnValue().Set(ret.ToLocalChecked());

            //info.GetReturnValue().Set(ConvertToV8String(isolate, color.c_str()));
            break;
        }
        case PaintStyleType::PaintStyleTypeGradient: {
            auto style = CanvasGradient::NewInstance(isolate, new CanvasGradient(
                    canvas_native_context_get_stroke_style(ptr->GetContext())));

            info.GetReturnValue().Set(style);

            break;
        }
        case PaintStyleType::PaintStyleTypePattern: {
            auto style = CanvasPattern::NewInstance(isolate, new CanvasPattern(
                    canvas_native_context_get_stroke_style(ptr->GetContext())));

            info.GetReturnValue().Set(style);
            break;
        }
        case PaintStyleType::PaintStyleTypeColor4f: {
            auto color = canvas_native_paint_style_get_current_stroke_color_string(
                    ptr->GetContext());

            auto value = new OneByteStringResource((char *) color);
            auto ret = v8::String::NewExternalOneByte(isolate, value);
            info.GetReturnValue().Set(ret.ToLocalChecked());
            break;
        }
    }

}


void CanvasRenderingContext2DImpl::SetStrokeStyle(v8::Local<v8::Name> property,
                                                  v8::Local<v8::Value> value,
                                                  const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();

    if (value->IsString() || value->IsStringObject()) {
        v8::Local<v8::String> val;
        if (value->IsString()) {
            val = value.As<v8::String>();
        } else {
            val = value.As<v8::StringObject>()->ValueOf();
        }

        size_t slen = 0;
        char *s = extract_color_string(isolate, val, slen);
        std::string_view sv(s, slen);
        if (parse_and_apply_color(ptr, PaintTarget::Stroke, sv, s)) {
            return;
        }

        canvas_native_paint_style_set_stroke_color_with_c_string(ptr->GetContext(), s);
        g_color_cache.put_fallback(sv);
    } else if (value->IsObject()) {

        auto type = GetNativeType(value);

        switch (type) {
            case NativeType::CanvasGradient: {
                auto gradient = CanvasGradient::GetPointer(value.As<v8::Object>());
                canvas_native_context_set_stroke_style(ptr->GetContext(),
                                                       gradient->GetPaintStyle());
            }
                break;
            case NativeType::CanvasPattern: {
                auto pattern = CanvasPattern::GetPointer(value.As<v8::Object>());
                canvas_native_context_set_stroke_style(ptr->GetContext(),
                                                       pattern->GetPaintStyle());
            }
                break;
            default:
                break;
        }
    }
}


void CanvasRenderingContext2DImpl::GetLineWidth(v8::Local<v8::Name> property,
                                                const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }

    auto lineWidth = canvas_native_context_get_line_width(ptr->GetContext());

    info.GetReturnValue().Set((double) lineWidth);

}


void CanvasRenderingContext2DImpl::SetLineWidth(v8::Local<v8::Name> property,
                                                v8::Local<v8::Value> value,
                                                const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto lineWidth = (float) value->NumberValue(context).ToChecked();
    canvas_native_context_set_line_width(ptr->GetContext(), lineWidth);
}

void CanvasRenderingContext2DImpl::GetLineDash(v8::Local<v8::Name> property,
                                               const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(0);
        return;
    }

    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto lineDash = canvas_native_context_get_line_dash(ptr->GetContext());
    auto buf = canvas_native_f32_buffer_get_bytes(lineDash);
    auto size = canvas_native_f32_buffer_get_length(lineDash);
    auto ret = v8::Array::New(isolate, (int) size);
    for (int i = 0; i < size; i++) {
        auto item = buf[i];
        ret->Set(context, i, v8::Number::New(isolate, (double) item)).FromJust();
    }

}


void CanvasRenderingContext2DImpl::SetLineDash(v8::Local<v8::Name> property,
                                               v8::Local<v8::Value> value,
                                               const v8::PropertyCallbackInfo<void> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (!value->IsNullOrUndefined() && value->IsObject()) {
        auto lineDashObject = value.As<v8::Object>();
        if (lineDashObject->IsArray()) {
            auto lineDash = lineDashObject.As<v8::Array>();
            auto size = lineDash->Length();
            std::vector<float> dash;
            dash.resize(size);
            for (int i = 0; i < size; ++i) {
                auto val = lineDash->Get(context, i).ToLocalChecked();
                dash[i] = (float) val->NumberValue(context).ToChecked();
            }
            canvas_native_context_set_line_dash(ptr->GetContext(), dash.data(),
                                                dash.size());
        }
    }
}

void CanvasRenderingContext2DImpl::AddHitRegion(const v8::FunctionCallbackInfo<v8::Value> &args) {
    // todo
    //    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    //    if (ptr == nullptr) {
    //        return;
    //    }
}

void CanvasRenderingContext2DImpl::Arc(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto anti_clockwise = false;
    if (args.Length() == 6) {
        anti_clockwise = args[5]->BooleanValue(isolate);
    }
    canvas_native_context_arc(
            ptr->GetContext(),
            static_cast<float>(args[0]->NumberValue(context).ToChecked()),
            static_cast<float>(args[1]->NumberValue(context).ToChecked()),
            static_cast<float>(args[2]->NumberValue(context).ToChecked()),
            static_cast<float>(args[3]->NumberValue(context).ToChecked()),
            static_cast<float>(args[4]->NumberValue(context).ToChecked()),
            anti_clockwise
    );
}

void CanvasRenderingContext2DImpl::ArcTo(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto x1 = static_cast<float>(args[0]->NumberValue(context).ToChecked());
    auto y1 = static_cast<float>(args[1]->NumberValue(context).ToChecked());
    auto x2 = static_cast<float>(args[2]->NumberValue(context).ToChecked());
    auto y2 = static_cast<float>(args[3]->NumberValue(context).ToChecked());
    auto radius = static_cast<float>(args[4]->NumberValue(context).ToChecked());
    canvas_native_context_arc_to(
            ptr->GetContext(),
            x1,
            y1,
            x2,
            y2,
            radius
    );
}

void CanvasRenderingContext2DImpl::BeginPath(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_context_begin_path(
            ptr->GetContext()
    );
}

void CanvasRenderingContext2DImpl::BezierCurveTo(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    canvas_native_context_bezier_curve_to(
            ptr->GetContext(),
            static_cast<float>(args[0]->NumberValue(context).ToChecked()),
            static_cast<float>(args[1]->NumberValue(context).ToChecked()),
            static_cast<float>(args[2]->NumberValue(context).ToChecked()),
            static_cast<float>(args[3]->NumberValue(context).ToChecked()),
            static_cast<float>(args[4]->NumberValue(context).ToChecked()),
            static_cast<float>(args[5]->NumberValue(context).ToChecked())
    );
}

void
CanvasRenderingContext2DImpl::ClearHitRegions(const v8::FunctionCallbackInfo<v8::Value> &args) {
    // TODO
    //    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    //    if (ptr == nullptr) {
    //        return;
    //    }
}

void CanvasRenderingContext2DImpl::ClearRect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    canvas_native_context_clear_rect(
            ptr->GetContext(),
            static_cast<float>(args[0]->NumberValue(context).ToChecked()),
            static_cast<float>(args[1]->NumberValue(context).ToChecked()),
            static_cast<float>(args[2]->NumberValue(context).ToChecked()),
            static_cast<float>(args[3]->NumberValue(context).ToChecked())
    );
    ptr->UpdateInvalidateState();
}

void CanvasRenderingContext2DImpl::Clip(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto count = args.Length();
    if (count == 0) {
        canvas_native_context_clip_rule(
                ptr->GetContext(), CanvasFillRuleNonZero);
    } else if (count == 1 && args[0]->IsUint32()) {
        uint32_t val = 0;

        if (args[0]->Uint32Value(context).To(&val)) {
            canvas_native_context_clip_rule(
                    ptr->GetContext(), val == 0 ? CanvasFillRuleNonZero : CanvasFillRuleEvenOdd);
        }
    } else if (count == 1 && args[0]->IsObject()) {
        auto type = GetNativeType(args[0].As<v8::Object>());
        if (type == NativeType::Path2D) {
            auto object = Path2D::GetPointer(args[0].As<v8::Object>());

            if (object != nullptr) {
                canvas_native_context_clip(
                        ptr->GetContext(), object->GetPath(), CanvasFillRuleNonZero);
            }
        }
    } else if (count >= 2 && args[0]->IsObject() && args[1]->IsUint32()) {
        auto type = GetNativeType(args[0].As<v8::Object>());
        if (type == NativeType::Path2D) {
            auto object = Path2D::GetPointer(args[0].As<v8::Object>());
            uint32_t rule = 0;

            if (args[1]->Uint32Value(context).To(&rule)) {
                canvas_native_context_clip(
                        ptr->GetContext(), object->GetPath(),
                        rule == 0 ? CanvasFillRuleNonZero : CanvasFillRuleEvenOdd);
            }
        }
    }
}

void CanvasRenderingContext2DImpl::ClosePath(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_context_close_path(
            ptr->GetContext());
}

void
CanvasRenderingContext2DImpl::CreateImageData(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto count = args.Length();
    auto value = args[0];
    if (count == 1 && value->IsObject()) {

        auto typeValue = GetNativeType(value);

        if (typeValue == NativeType::ImageData) {

            auto object = ImageDataImpl::GetPointer(value.As<v8::Object>());

            auto width = canvas_native_image_data_get_width(
                    object->GetImageData());
            auto height = canvas_native_image_data_get_height(
                    object->GetImageData());
            auto data = new ImageDataImpl(
                    canvas_native_image_data_create(
                            width, height));
            auto ret = ImageDataImpl::GetCtor(isolate)->GetFunction(
                    context).ToLocalChecked()->NewInstance(context).ToLocalChecked();


            ret->SetAlignedPointerInInternalField(0, data, ObjectWrapperImpl::kInternalFieldTag);

            SetNativeType(data, NativeType::ImageData);

            args.GetReturnValue().Set(ret);

            return;
        }

    } else if (count > 1) {

        auto width = (int) args[0]->NumberValue(context).ToChecked();
        auto height = (int) args[1]->NumberValue(context).ToChecked();
        auto data = new ImageDataImpl(
                canvas_native_image_data_create(
                        width, height));

        auto ret = ImageDataImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();

        ret->SetAlignedPointerInInternalField(0, data, ObjectWrapperImpl::kInternalFieldTag);

        SetNativeType(data, NativeType::ImageData);

        args.GetReturnValue().Set(ret);
    }

    args.GetReturnValue().SetUndefined();
}

void
CanvasRenderingContext2DImpl::CreatePattern(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetNull();
        return;
    }
    auto isolate = args.GetIsolate();

    if (args.Length() > 1) {
        auto value = args[0];
        auto valueType = GetNativeType(value);

        switch (valueType) {
            case NativeType::ImageAsset: {
                auto image_asset = ImageAssetImpl::GetPointer(value.As<v8::Object>());
                if (image_asset != nullptr) {
                    auto rep = ConvertFromV8String(isolate, args[1]);

                    PaintStyle *style = nullptr;
                    if (rep == "no-repeat") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_asset->GetImageAsset(), CanvasRepetitionNoRepeat);
                    } else if (rep == "repeat") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_asset->GetImageAsset(), CanvasRepetitionRepeat);
                    } else if (rep == "repeat-x") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_asset->GetImageAsset(), CanvasRepetitionRepeatX);
                    } else if (rep == "repeat-y") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_asset->GetImageAsset(), CanvasRepetitionRepeatY);
                    } else {
                        // todo
                        args.GetReturnValue().SetUndefined();
                        return;
                    }
                    if (style == nullptr) {
                        args.GetReturnValue().SetNull();
                        return;
                    }

                    auto data = CanvasPattern::NewInstance(isolate, new CanvasPattern(style));
                    args.GetReturnValue().Set(data);
                }
                return;
            }
            case NativeType::ImageBitmap: {
                auto image_bitmap = ImageBitmapImpl::GetPointer(value.As<v8::Object>());
                if (image_bitmap != nullptr) {
                    auto rep = ConvertFromV8String(isolate, args[1]);
                    PaintStyle *style = nullptr;

                    if (rep == "no-repeat") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_bitmap->GetImageAsset(), CanvasRepetitionNoRepeat);
                    } else if (rep == "repeat") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_bitmap->GetImageAsset(), CanvasRepetitionRepeat);
                    } else if (rep == "repeat-x") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_bitmap->GetImageAsset(), CanvasRepetitionRepeatX);
                    } else if (rep == "repeat-y") {
                        style = canvas_native_context_create_pattern_asset(
                                ptr->GetContext(),
                                image_bitmap->GetImageAsset(), CanvasRepetitionRepeatY);
                    } else {
                        // todo
                        args.GetReturnValue().SetUndefined();
                        return;
                    }
                    if (style == nullptr) {
                        args.GetReturnValue().SetNull();
                        return;
                    }


                    auto data = CanvasPattern::NewInstance(isolate, new CanvasPattern(style));
                    args.GetReturnValue().Set(data);
                }
                return;
            }
            case NativeType::CanvasRenderingContext2D: {
                auto canvas_2d = CanvasRenderingContext2DImpl::GetPointer(
                        value.As<v8::Object>());
                if (canvas_2d != nullptr) {
                    auto rep = ConvertFromV8String(isolate, args[1]);
                    PaintStyle *style = nullptr;

                    if (rep == "no-repeat") {
                        style = canvas_native_context_create_pattern_canvas2d(
                                canvas_2d->GetContext(),
                                ptr->GetContext(), CanvasRepetitionNoRepeat);
                    } else if (rep == "repeat") {
                        style = canvas_native_context_create_pattern_canvas2d(
                                canvas_2d->GetContext(),
                                ptr->GetContext(), CanvasRepetitionRepeat);
                    } else if (rep == "repeat-x") {
                        style = canvas_native_context_create_pattern_canvas2d(
                                canvas_2d->GetContext(),
                                ptr->GetContext(), CanvasRepetitionRepeatX);
                    } else if (rep == "repeat-y") {
                        style = canvas_native_context_create_pattern_canvas2d(
                                canvas_2d->GetContext(),
                                ptr->GetContext(), CanvasRepetitionRepeatY);
                    } else {
                        // todo
                        args.GetReturnValue().SetUndefined();
                        return;
                    }
                    if (style == nullptr) {
                        args.GetReturnValue().SetNull();
                        return;
                    }

                    auto data = CanvasPattern::NewInstance(isolate, new CanvasPattern(style));
                    args.GetReturnValue().Set(data);
                }
                return;
            }
            case NativeType::WebGLRenderingContextBase: {
                auto webgl = WebGLRenderingContextBase::GetPointer(value.As<v8::Object>());
                if (webgl != nullptr) {
                    auto rep = ConvertFromV8String(isolate, args[1]);

                    PaintStyle *style = nullptr;

                    if (rep == "no-repeat") {
                        style = canvas_native_context_create_pattern_webgl(
                                webgl->GetState(),
                                ptr->GetContext(), CanvasRepetitionNoRepeat);
                    } else if (rep == "repeat") {
                        style = canvas_native_context_create_pattern_webgl(
                                webgl->GetState(),
                                ptr->GetContext(), CanvasRepetitionRepeat);
                    } else if (rep == "repeat-x") {
                        style = canvas_native_context_create_pattern_webgl(
                                webgl->GetState(),
                                ptr->GetContext(), CanvasRepetitionRepeatX);
                    } else if (rep == "repeat-y") {
                        style = canvas_native_context_create_pattern_webgl(
                                webgl->GetState(),
                                ptr->GetContext(), CanvasRepetitionRepeatY);
                    } else {
                        // todo
                        args.GetReturnValue().SetUndefined();
                        return;
                    }

                    if (style == nullptr) {
                        args.GetReturnValue().SetNull();
                        return;
                    }

                    auto ret = CanvasPattern::NewInstance(isolate, new CanvasPattern(
                            style));
                    args.GetReturnValue().Set(ret);
                    return;
                }
                return;
            }
            case NativeType::GPUCanvasContext: {
                CanvasSnapshot snapshot(valueType, value.As<v8::Object>());
                if (snapshot.get() == nullptr) {
                    args.GetReturnValue().SetNull();
                    return;
                }
                auto rep = ConvertFromV8String(isolate, args[1]);
                CanvasRepetition repetition;
                if (rep == "no-repeat") {
                    repetition = CanvasRepetitionNoRepeat;
                } else if (rep == "repeat") {
                    repetition = CanvasRepetitionRepeat;
                } else if (rep == "repeat-x") {
                    repetition = CanvasRepetitionRepeatX;
                } else if (rep == "repeat-y") {
                    repetition = CanvasRepetitionRepeatY;
                } else {
                    args.GetReturnValue().SetUndefined();
                    return;
                }
                auto style = canvas_native_context_create_pattern_asset(ptr->GetContext(), snapshot.get(), repetition);
                if (style == nullptr) {
                    args.GetReturnValue().SetNull();
                    return;
                }
                args.GetReturnValue().Set(CanvasPattern::NewInstance(isolate, new CanvasPattern(style)));
                return;
            }
            default:
                args.GetReturnValue().SetNull();
                return;
        }

        return;
    }

    args.GetReturnValue().SetNull();
}

void
CanvasRenderingContext2DImpl::CreateLinearGradient(
        const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 4) {
        auto x0 = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y0 = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto x1 = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto y1 = static_cast<float>(args[3]->NumberValue(context).ToChecked());

        auto gradient = canvas_native_context_create_linear_gradient(
                ptr->GetContext(), x0, y0, x1,
                y1);

        auto data = CanvasGradient::NewInstance(isolate, new CanvasGradient(
                gradient));

        args.GetReturnValue().Set(data);

        return;
    }

    args.GetReturnValue().SetNull();
}


void CanvasRenderingContext2DImpl::CreateConicGradient(
        const v8::FunctionCallbackInfo<v8::Value> &args) {

    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 3) {

        auto startAngle = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto x = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[2]->NumberValue(context).ToChecked());


        auto gradient = canvas_native_context_create_conic_gradient(
                ptr->GetContext(), startAngle, x, y);

        auto data = CanvasGradient::NewInstance(isolate, new CanvasGradient(
                gradient));

        args.GetReturnValue().Set(data);

        return;
    }

    args.GetReturnValue().SetNull();
}

void
CanvasRenderingContext2DImpl::__CreatePatternWithNative(
        const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    auto pointer = args[0]->ToBigInt(context).ToLocalChecked();

    auto pattern = canvas_native_pattern_from_ptr(pointer->Int64Value());

    if (pattern == nullptr) {
        args.GetReturnValue().SetNull();
        return;
    }

    auto data = CanvasPattern::NewInstance(isolate, new CanvasPattern(pattern));

    args.GetReturnValue().Set(data);

}

void
CanvasRenderingContext2DImpl::CreateRadialGradient(
        const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetNull();
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 6) {
        auto x0 = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y0 = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto r0 = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto x1 = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        auto y1 = static_cast<float>(args[4]->NumberValue(context).ToChecked());
        auto r1 = static_cast<float>(args[5]->NumberValue(context).ToChecked());

        auto gradient = canvas_native_context_create_radial_gradient(
                ptr->GetContext(), x0, y0, r0,
                x1, y1, r1);

        auto data = CanvasGradient::NewInstance(isolate, new CanvasGradient(gradient));

        args.GetReturnValue().Set(data);
        return;
    }

    args.GetReturnValue().SetNull();
}


void
CanvasRenderingContext2DImpl::DrawFocusIfNeeded(const v8::FunctionCallbackInfo<v8::Value> &args) {
    // TODO
    //    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    //    if (ptr == nullptr) {
    //        return;
    //    }
}


void
CanvasRenderingContext2DImpl::DrawAtlas(const v8::FunctionCallbackInfo<v8::Value> &args) {

    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto value = args[0];

    if (value->IsNullOrUndefined() || !value->IsObject()) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto image = value.As<v8::Object>();
    auto imageType = GetNativeType(image);


    auto xformValue = args[1];
    auto texValue = args[2];
    auto colorsValue = args[3];
    auto blendValue = args[4];

    if (xformValue->IsArray() && texValue->IsArray()) {

        std::vector<float> xform;
        std::vector<float> tex;

        v8::Local<v8::Array> xformArray = xformValue.As<v8::Array>();
        v8::Local<v8::Array> texArray = texValue.As<v8::Array>();

        auto xformLen = xformArray->Length();
        xform.reserve(xformLen);
        auto texLen = texArray->Length();
        tex.reserve(texLen);


        for (int i = 0; i < xformLen; i++) {
            xform.emplace_back((float) xformArray->Get(context, i).ToLocalChecked()->NumberValue(
                    context).ToChecked());
        }

        for (int i = 0; i < texLen; i++) {
            tex.emplace_back((float) texArray->Get(context, i).ToLocalChecked()->NumberValue(
                    context).ToChecked());
        }

        std::vector<std::string> colors;
        std::vector<const char *> colors_ref;

        // dst-over
        int32_t mode = 4;

        if (blendValue->IsInt32()) {
            auto val = blendValue->Int32Value(context).To(&mode);
        }

        if (colorsValue->IsArray()) {
            auto colorsArray = colorsValue.As<v8::Array>();
            auto colorsLen = colorsArray->Length();
            colors.reserve(colorsLen);
            for (int i = 0; i < colorsLen; i++) {
                colors.emplace_back(
                        ConvertFromV8String(isolate, colorsArray->Get(context, i).ToLocalChecked()));
            }
            // Only once `colors` is filled: its strings own the characters.
            colors_ref.reserve(colors.size());
            for (const auto &color: colors) {
                colors_ref.emplace_back(color.c_str());
            }
        }

        switch (imageType) {
            case NativeType::ImageAsset: {
                auto image_asset = ImageAssetImpl::GetPointer(image);

                if (image_asset != nullptr) {

                    if (colors.empty()) {
                        canvas_native_context_draw_atlas_asset(ptr->GetContext(),
                                                               image_asset->GetImageAsset(),
                                                               xform.data(), xform.size(),
                                                               tex.data(),
                                                               tex.size(), nullptr,
                                                               0, mode);
                    } else {
                        canvas_native_context_draw_atlas_asset(ptr->GetContext(),
                                                               image_asset->GetImageAsset(),
                                                               xform.data(), xform.size(),
                                                               tex.data(),
                                                               tex.size(), colors_ref.data(),
                                                               colors_ref.size(), mode);
                    }


                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::ImageBitmap: {
                auto image_bitmap = ImageBitmapImpl::GetPointer(image);
                if (image_bitmap != nullptr) {
                    if (colors.empty()) {
                        canvas_native_context_draw_atlas_asset(ptr->GetContext(),
                                                               image_bitmap->GetImageAsset(),
                                                               xform.data(), xform.size(),
                                                               tex.data(),
                                                               tex.size(), nullptr,
                                                               0, mode);
                    } else {
                        canvas_native_context_draw_atlas_asset(ptr->GetContext(),
                                                               image_bitmap->GetImageAsset(),
                                                               xform.data(), xform.size(),
                                                               tex.data(),
                                                               tex.size(), colors_ref.data(),
                                                               colors_ref.size(), mode);
                    }
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::WebGLRenderingContextBase:
            case NativeType::GPUCanvasContext: {
                CanvasSnapshot snapshot(imageType, image);
                if (snapshot.get() != nullptr) {
                    canvas_native_context_draw_atlas_asset(ptr->GetContext(), snapshot.get(),
                                                           xform.data(), xform.size(),
                                                           tex.data(), tex.size(),
                                                           colors.empty() ? nullptr
                                                                          : colors_ref.data(),
                                                           colors_ref.size(), mode);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::CanvasRenderingContext2D: {
                auto image_canvas = CanvasRenderingContext2DImpl::GetPointer(image);
                if (image_canvas != nullptr) {
                    canvas_native_context_draw_atlas_context(ptr->GetContext(),
                                                             image_canvas->GetContext(),
                                                             xform.data(), xform.size(),
                                                             tex.data(), tex.size(),
                                                             colors.empty() ? nullptr
                                                                            : colors_ref.data(),
                                                             colors_ref.size(), mode);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            default:
                break;
        }
    }


}


void
CanvasRenderingContext2DImpl::DrawImage(const v8::FunctionCallbackInfo<v8::Value> &args) {

    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto count = args.Length();
    auto value = args[0];

    if (value->IsNullOrUndefined() || !value->IsObject()) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto image = value.As<v8::Object>();
    auto imageType = GetNativeType(image);
    if (count == 3) {
        auto dx = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto dy = static_cast<float>(args[2]->NumberValue(context).ToChecked());

        switch (imageType) {
            case NativeType::ImageAsset: {
                auto image_asset = ImageAssetImpl::GetPointer(image);

                if (image_asset != nullptr) {
                    canvas_native_context_draw_image_dx_dy_asset(
                            ptr->GetContext(),
                            image_asset->GetImageAsset(),
                            dx, dy);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::ImageBitmap: {
                auto image_bitmap = ImageBitmapImpl::GetPointer(image);
                if (image_bitmap != nullptr) {
                    canvas_native_context_draw_image_dx_dy_asset(
                            ptr->GetContext(),
                            image_bitmap->GetImageAsset(),
                            dx, dy);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::CanvasRenderingContext2D: {
                auto image_canvas = CanvasRenderingContext2DImpl::GetPointer(image);
                if (image_canvas != nullptr) {
                    canvas_native_context_draw_image_dx_dy_context(
                            ptr->GetContext(),
                            image_canvas->GetContext(),
                            dx, dy);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::WebGLRenderingContextBase: {
                auto gl = WebGLRenderingContextBase::GetPointer(image);
                if (gl != nullptr) {
                    canvas_native_context_draw_image_dx_dy_webgl(
                            ptr->GetContext(),
                            gl->GetState(),
                            dx, dy
                    );
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::GPUCanvasContext: {
                CanvasSnapshot snapshot(imageType, image);
                if (snapshot.get() != nullptr) {
                    canvas_native_context_draw_image_dx_dy_asset(ptr->GetContext(), snapshot.get(), dx, dy);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            default:
                break;
        }
    } else if (count == 5) {
        auto dx = (float) args[1]->NumberValue(context).ToChecked();
        auto dy = (float) args[2]->NumberValue(context).ToChecked();
        auto dWidth = (float) args[3]->NumberValue(context).ToChecked();
        auto dHeight = (float) args[4]->NumberValue(context).ToChecked();

        switch (imageType) {
            case NativeType::ImageAsset: {
                auto image_asset = ImageAssetImpl::GetPointer(image);

                if (image_asset != nullptr) {
                    canvas_native_context_draw_image_dx_dy_dw_dh_asset(
                            ptr->GetContext(),
                            image_asset->GetImageAsset(),
                            dx, dy,
                            dWidth,
                            dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::ImageBitmap: {
                auto image_bitmap = ImageBitmapImpl::GetPointer(image);
                if (image_bitmap != nullptr) {
                    canvas_native_context_draw_image_dx_dy_dw_dh_asset(
                            ptr->GetContext(),
                            image_bitmap->GetImageAsset(),
                            dx, dy,
                            dWidth,
                            dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::CanvasRenderingContext2D: {
                auto image_canvas = CanvasRenderingContext2DImpl::GetPointer(image);
                if (image_canvas != nullptr) {
                    canvas_native_context_draw_image_dx_dy_dw_dh_context(
                            ptr->GetContext(),
                            image_canvas->GetContext(),
                            dx, dy,
                            dWidth,
                            dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::WebGLRenderingContextBase: {
                auto gl = WebGLRenderingContextBase::GetPointer(image);
                if (gl != nullptr) {
                    canvas_native_context_draw_image_dx_dy_dw_dh_webgl(
                            ptr->GetContext(),
                            gl->GetState(),
                            dx, dy, dWidth, dHeight
                    );
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::GPUCanvasContext: {
                CanvasSnapshot snapshot(imageType, image);
                if (snapshot.get() != nullptr) {
                    canvas_native_context_draw_image_dx_dy_dw_dh_asset(ptr->GetContext(), snapshot.get(), dx, dy, dWidth, dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            default:
                break;
        }

    } else if (count == 9) {
        auto sx = (float) args[1]->NumberValue(context).ToChecked();
        auto sy = (float) args[2]->NumberValue(context).ToChecked();
        auto sWidth = (float) args[3]->NumberValue(context).ToChecked();
        auto sHeight = (float) args[4]->NumberValue(context).ToChecked();
        auto dx = (float) args[5]->NumberValue(context).ToChecked();
        auto dy = (float) args[6]->NumberValue(context).ToChecked();
        auto dWidth = (float) args[7]->NumberValue(context).ToChecked();
        auto dHeight = (float) args[8]->NumberValue(context).ToChecked();

        switch (imageType) {
            case NativeType::ImageAsset: {
                auto image_asset = ImageAssetImpl::GetPointer(image);

                if (image_asset != nullptr) {
                    canvas_native_context_draw_image_asset(
                            ptr->GetContext(),
                            image_asset->GetImageAsset(),
                            sx,
                            sy, sWidth, sHeight,
                            dx,
                            dy, dWidth, dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::ImageBitmap: {
                auto image_bitmap = ImageBitmapImpl::GetPointer(image);
                if (image_bitmap != nullptr) {
                    canvas_native_context_draw_image_asset(
                            ptr->GetContext(),
                            image_bitmap->GetImageAsset(),
                            sx,
                            sy, sWidth, sHeight,
                            dx,
                            dy, dWidth, dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::CanvasRenderingContext2D: {
                auto image_canvas = CanvasRenderingContext2DImpl::GetPointer(image);
                if (image_canvas != nullptr) {
                    canvas_native_context_draw_image_context(
                            ptr->GetContext(),
                            image_canvas->GetContext(),
                            sx,
                            sy, sWidth, sHeight,
                            dx,
                            dy, dWidth, dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::WebGLRenderingContextBase: {
                auto gl = WebGLRenderingContextBase::GetPointer(image);
                if (gl != nullptr) {
                    canvas_native_context_draw_image_webgl(
                            ptr->GetContext(),
                            gl->GetState(),
                            sx,
                            sy, sWidth, sHeight,
                            dx,
                            dy, dWidth, dHeight
                    );
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            case NativeType::GPUCanvasContext: {
                CanvasSnapshot snapshot(imageType, image);
                if (snapshot.get() != nullptr) {
                    canvas_native_context_draw_image_asset(ptr->GetContext(), snapshot.get(), sx, sy, sWidth, sHeight, dx, dy, dWidth, dHeight);
                    ptr->UpdateInvalidateState();
                }
            }
                break;
            default:
                break;
        }
    }
}


void
CanvasRenderingContext2DImpl::Ellipse(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 8) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto radiusX = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto radiusY = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        auto rotation = static_cast<float>(args[4]->NumberValue(context).ToChecked());
        auto startAngle = static_cast<float>(args[5]->NumberValue(context).ToChecked());
        auto endAngle = static_cast<float>(args[6]->NumberValue(context).ToChecked());
        auto anticlockwise = false;
        if (args[7]->IsBoolean()) {
            anticlockwise = args[7]->BooleanValue(isolate);
        }
        canvas_native_context_ellipse(
                ptr->GetContext(), x, y,
                radiusX,
                radiusY, rotation,
                startAngle, endAngle,
                anticlockwise);
    }
}

void
CanvasRenderingContext2DImpl::Fill(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto count = args.Length();
    auto value = args[0];
    if (count == 2) {
        auto type = GetNativeType(value.As<v8::Object>());
        if (type == NativeType::Path2D) {
            auto object = Path2D::GetPointer(value.As<v8::Object>());

            if (object != nullptr) {
                auto rule = args[1]->Uint32Value(context).ToChecked();
                canvas_native_context_fill_with_path(
                        ptr->GetContext(),
                        object->GetPath(),
                        rule == 0 ? CanvasFillRuleNonZero : CanvasFillRuleEvenOdd);
                ptr->UpdateInvalidateState();
            }
        }
    } else if (count == 1) {
        if (value->IsUint32()) {
            auto rule = value->Uint32Value(context).ToChecked();
            canvas_native_context_fill(
                    ptr->GetContext(),
                    rule == 0 ? CanvasFillRuleNonZero : CanvasFillRuleEvenOdd);
            ptr->UpdateInvalidateState();
        } else if (value->IsObject()) {
            auto type = GetNativeType(value.As<v8::Object>());
            if (type == NativeType::Path2D) {
                auto object = Path2D::GetPointer(value.As<v8::Object>());

                canvas_native_context_fill_with_path(
                        ptr->GetContext(),
                        object->GetPath(), CanvasFillRuleNonZero);
                ptr->UpdateInvalidateState();
            }
        }
    } else {
        canvas_native_context_fill(
                ptr->GetContext(), CanvasFillRuleNonZero);
        ptr->UpdateInvalidateState();
    }
}

void
CanvasRenderingContext2DImpl::FillRect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
    auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
    auto width = static_cast<float>(args[2]->NumberValue(context).ToChecked());
    auto height = static_cast<float>(args[3]->NumberValue(context).ToChecked());
    canvas_native_context_fill_rect(
            ptr->GetContext(), x, y, width,
            height);
    ptr->UpdateInvalidateState();
}

void
CanvasRenderingContext2DImpl::FillText(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    FlushTextState(ptr);
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (!args[0]->IsString()) return;
    auto js_str = args[0].As<v8::String>();
    const int text_utf8_len = static_cast<int>(js_str->Utf8LengthV2(isolate));

    auto &scratch = g_tls_scratch;
    scratch.resize(static_cast<size_t>(text_utf8_len) + 1);
    js_str->WriteUtf8V2(isolate, scratch.data(), text_utf8_len,
                        v8::String::WriteFlags::kNone);
    scratch[text_utf8_len] = '\0';

    auto x = static_cast<float>(args[1]->NumberValue(context).ToChecked());
    auto y = static_cast<float>(args[2]->NumberValue(context).ToChecked());

    if (args[3]->IsNumber()) {
        float width = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        canvas_native_context_fill_text_width(
                ptr->GetContext(), scratch.data(), x,
                y, width);
    } else {
        canvas_native_context_fill_text(
                ptr->GetContext(), scratch.data(), x,
                y);
    }

    ptr->UpdateInvalidateState();

}

void
CanvasRenderingContext2DImpl::FastFillText(v8::Local<v8::Object> receiver_obj,
                                           const v8::FastOneByteString &text, float x, float y) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    FlushTextState(ptr);
    auto data = CopyFastOneByteStringToScratch(text, g_tls_scratch);
    canvas_native_context_fill_text(ptr->GetContext(), data, x, y);
    ptr->UpdateInvalidateState();
}


void
CanvasRenderingContext2DImpl::FillOval(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
    auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
    auto width = static_cast<float>(args[2]->NumberValue(context).ToChecked());
    auto height = static_cast<float>(args[3]->NumberValue(context).ToChecked());
    canvas_native_context_fill_oval(
            ptr->GetContext(), x, y, width,
            height);
    ptr->UpdateInvalidateState();
}

void
CanvasRenderingContext2DImpl::GetImageData(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    if (args.Length() == 4) {
        auto sx = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto sy = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto sw = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto sh = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        auto imageData = canvas_native_context_get_image_data(
                ptr->GetContext(), sx, sy, sw,
                sh);

        auto data = new ImageDataImpl(imageData);

        auto ret = ImageDataImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();

        ret->SetAlignedPointerInInternalField(0, data, ObjectWrapperImpl::kInternalFieldTag);

        SetNativeType(data, NativeType::ImageData);

        args.GetReturnValue().Set(ret);
        return;
    }

    args.GetReturnValue().SetUndefined();


}

void
CanvasRenderingContext2DImpl::GetLineDash(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();

    if (ptr == nullptr) {
        auto ret = v8::Array::New(isolate);
        args.GetReturnValue().Set(ret);
        return;
    }
    auto context = isolate->GetCurrentContext();


    auto dash = canvas_native_context_get_line_dash(
            ptr->GetContext());
    auto buf = canvas_native_f32_buffer_get_bytes(dash);
    auto size = canvas_native_f32_buffer_get_length(dash);
    auto array = v8::Array::New(isolate, (int) size);
    for (int i = 0; i < size; ++i) {
        array->Set(context, i,
                   v8::Number::New(isolate,
                                   (double) buf[i])).FromJust();
    }

    args.GetReturnValue().Set(array);
}

void
CanvasRenderingContext2DImpl::IsPointInPath(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto count = args.Length();

    if (count == 2) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto ret = canvas_native_context_is_point_in_path(
                ptr->GetContext(), x, y, CanvasFillRuleNonZero);
        args.GetReturnValue().Set(ret);
        return;
    } else if (count == 3 &&
               args[2]->IsInt32()) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto rule = args[2]->Uint32Value(context).ToChecked();
        bool ret = canvas_native_context_is_point_in_path(
                ptr->GetContext(), x, y, rule == 0 ? CanvasFillRuleNonZero : CanvasFillRuleEvenOdd);
        args.GetReturnValue().Set(ret);
        return;
    } else if (count == 4 &&
               args[0]->IsObject() &&
               args[3]->IsInt32()) {

        auto value = args[0];
        auto type = GetNativeType(value);

        if (type == NativeType::Path2D) {
            auto path = Path2D::GetPointer(value.As<v8::Object>());
            auto x = static_cast<float>(args[1]->NumberValue(context).ToChecked());
            auto y = static_cast<float>(args[2]->NumberValue(context).ToChecked());
            auto rule = args[3]->Uint32Value(context).ToChecked();

            if (path != nullptr) {

                bool ret = canvas_native_context_is_point_in_path_with_path(
                        ptr->GetContext(),
                        path->GetPath(), x, y,
                        rule == 0 ? CanvasFillRuleNonZero : CanvasFillRuleEvenOdd);

                args.GetReturnValue().Set(ret);
                return;
            }
        }

    }


    args.GetReturnValue().Set(false);
}

void
CanvasRenderingContext2DImpl::IsPointInStroke(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto count = args.Length();


    if (count == 2) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto ret = canvas_native_context_is_point_in_stroke(
                ptr->GetContext(), x, y);

        args.GetReturnValue().Set(ret);
        return;
    } else if (count == 3 &&
               args[0]->IsObject()) {


        auto value = args[0];
        auto type = GetNativeType(value);

        if (type == NativeType::Path2D) {
            auto path = Path2D::GetPointer(value.As<v8::Object>());
            auto x = static_cast<float>(args[1]->NumberValue(context).ToChecked());
            auto y = static_cast<float>(args[2]->NumberValue(context).ToChecked());


            if (path != nullptr) {
                auto ret = canvas_native_context_is_point_in_stroke_with_path(
                        ptr->GetContext(),
                        path->GetPath(), x, y);
                args.GetReturnValue().Set(ret);
                return;
            }
        }
    }

    args.GetReturnValue().Set(false);
}

void
CanvasRenderingContext2DImpl::LineTo(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() > 1) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        canvas_native_context_line_to(
                ptr->GetContext(), x, y);
    }
}

void
CanvasRenderingContext2DImpl::MeasureText(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) return;

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (!args[0]->IsString()) return;
    auto js_str = args[0].As<v8::String>();


    if (ptr->cached_font_.empty()) {
        auto *f = canvas_native_context_get_font(ptr->GetContext());
        if (f) {
            ptr->cached_font_ = f;
            canvas_native_string_destroy((char *) f);
        }
    }

    const int text_utf8_len = static_cast<int>(js_str->Utf8LengthV2(isolate));
    // Empty strings still return a TextMetrics instance, as required by Canvas 2D.
    // Pixi 8 CanvasTextSystem reads .width on empty remainder strings.

    auto &scratch = g_tls_scratch;
    const size_t prefix_len = ptr->cached_font_.size() + 1
                              + ptr->cached_letter_spacing_.size() + 1
                              + ptr->cached_word_spacing_.size() + 1;
    scratch.resize(prefix_len + static_cast<size_t>(text_utf8_len));
    char *p = scratch.data();
    std::memcpy(p, ptr->cached_font_.data(), ptr->cached_font_.size());
    p += ptr->cached_font_.size();
    *p++ = '|';
    std::memcpy(p, ptr->cached_letter_spacing_.data(), ptr->cached_letter_spacing_.size());
    p += ptr->cached_letter_spacing_.size();
    *p++ = '|';
    std::memcpy(p, ptr->cached_word_spacing_.data(), ptr->cached_word_spacing_.size());
    p += ptr->cached_word_spacing_.size();
    *p++ = '|';
    js_str->WriteUtf8V2(isolate, p, text_utf8_len,
                        v8::String::WriteFlags::kNone);

    std::string_view text(p, static_cast<size_t>(text_utf8_len));
    std::string_view cache_key(scratch.data(), prefix_len + static_cast<size_t>(text_utf8_len));

    TextMetricsData cached;
    TextMetricsImpl *data;

    if (g_text_metrics_cache.get(cache_key, cached)) {
        data = new TextMetricsImpl(cached);
    } else {
        FlushTextState(ptr);
        std::string text_str(text);
        TextMetricsData tm_data;
        canvas_native_context_measure_text_to(ptr->GetContext(), text_str.c_str(), &tm_data.width,
                                              12);
        g_text_metrics_cache.put(cache_key, tm_data);
        data = new TextMetricsImpl(tm_data);
    }

    if (!ptr->tm_ctor_init_) {
        ptr->tm_ctor_.Set(isolate, TextMetricsImpl::GetCtor(isolate));
        ptr->tm_ctor_init_ = true;
    }

    auto ret = ptr->tm_ctor_.Get(isolate)->InstanceTemplate()
            ->NewInstance(context).ToLocalChecked();
    ret->SetAlignedPointerInInternalField(0, data, ObjectWrapperImpl::kInternalFieldTag);
    data->BindFinalizer(isolate, ret);
    SetNativeType(data, NativeType::TextMetrics);

    args.GetReturnValue().Set(ret);
}

void
CanvasRenderingContext2DImpl::MoveTo(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() > 1) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        canvas_native_context_move_to(
                ptr->GetContext(), x, y);
    }
}

void
CanvasRenderingContext2DImpl::PutImageData(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    auto value = args[0];

    auto count = args.Length();

    auto type = GetNativeType(value.As<v8::Object>());
    if (type == NativeType::ImageData) {


        auto imageData = ImageDataImpl::GetPointer(value.As<v8::Object>());
        if (count == 3) {
            auto dx = static_cast<float>(args[1]->NumberValue(context).ToChecked());
            auto dy = static_cast<float>(args[2]->NumberValue(context).ToChecked());
            float dirtyX = 0;
            float dirtyY = 0;
            auto dirtyWidth = (float) canvas_native_image_data_get_width(
                    imageData->GetImageData());
            auto dirtyHeight = (float) canvas_native_image_data_get_height(
                    imageData->GetImageData());
            canvas_native_context_put_image_data(
                    ptr->GetContext(),
                    imageData->GetImageData(), dx,
                    dy, dirtyX, dirtyY,
                    dirtyWidth, dirtyHeight);
            ptr->UpdateInvalidateState();
        } else if (count == 7) {
            auto dx = static_cast<float>(args[1]->NumberValue(context).ToChecked());
            auto dy = static_cast<float>(args[2]->NumberValue(context).ToChecked());
            auto dirtyX = static_cast<float>(args[3]->NumberValue(context).ToChecked());
            auto dirtyY = static_cast<float>(args[4]->NumberValue(context).ToChecked());
            auto dirtyWidth = static_cast<float>(args[5]->NumberValue(context).ToChecked());
            auto dirtyHeight = static_cast<float>(args[6]->NumberValue(context).ToChecked());
            canvas_native_context_put_image_data(
                    ptr->GetContext(),
                    imageData->GetImageData(), dx,
                    dy, dirtyX, dirtyY,
                    dirtyWidth, dirtyHeight);
            ptr->UpdateInvalidateState();
        }
    }
}

void
CanvasRenderingContext2DImpl::QuadraticCurveTo(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 4) {
        auto cpx = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto cpy = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto x = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        canvas_native_context_quadratic_curve_to(
                ptr->GetContext(), cpx, cpy,
                x, y);
    }

}

void
CanvasRenderingContext2DImpl::RoundRect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 5) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto width = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto height = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        if (args[4]->IsObject()) {
            auto radii = args[4];
            if (radii->IsArray()) {
                auto array = radii.As<v8::Array>();
                auto size = array->Length();
                if (size > 1) {
                    std::vector<float> store;
                    store.resize(size);
                    for (int i = 0;
                         i < size; i++) {
                        store[i] = (float) array->Get(
                                context,
                                i).ToLocalChecked()->NumberValue(context).ToChecked();
                    }


                    canvas_native_context_round_rect(
                            ptr->GetContext(),
                            x, y,
                            width,
                            height, store.data(), store.size());

                }
            }
        } else {
            auto radii = (float) args[4]->NumberValue(context).ToChecked();
            canvas_native_context_round_rect_tl_tr_br_bl(
                    ptr->GetContext(), x, y,
                    width,
                    height, radii, radii,
                    radii, radii);

        }
    }

}

void
CanvasRenderingContext2DImpl::Rect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 4) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto width = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto height = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        canvas_native_context_rect(
                ptr->GetContext(), x, y,
                width,
                height);
    }

}

void
CanvasRenderingContext2DImpl::RemoveHitRegion(const v8::FunctionCallbackInfo<v8::Value> &args) {
    // CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
}

void
CanvasRenderingContext2DImpl::ResetTransform(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_context_reset_transform(
            ptr->GetContext());
}

void
CanvasRenderingContext2DImpl::Restore(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    canvas_native_context_restore(ptr->GetContext());
    ptr->cached_font_.clear();
    ptr->cached_letter_spacing_.clear();
    ptr->cached_word_spacing_.clear();
    ptr->font_dirty_ = false;
    ptr->letter_spacing_dirty_ = false;
    ptr->word_spacing_dirty_ = false;
}

void
CanvasRenderingContext2DImpl::Rotate(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto value = args[0];

    if (args.Length() == 1 && value->IsNumber()) {
        canvas_native_context_rotate(
                ptr->GetContext(),
                (float) args[0]->NumberValue(context).ToChecked());
    }
}

void
CanvasRenderingContext2DImpl::FlushTextState(CanvasRenderingContext2DImpl *ptr) {
    if (ptr->font_dirty_) {
        bool accepted = canvas_native_context_set_font(ptr->GetContext(),
                                                       ptr->cached_font_.c_str());
        ptr->font_dirty_ = false;
        if (!accepted) {
            // Invalid font rejected by Rust; clear cache so the getter falls back to
            // canvas_native_context_get_font and returns the previous valid font.
            ptr->cached_font_.clear();
        }
    }
    if (ptr->letter_spacing_dirty_) {
        canvas_native_context_set_letter_spacing(ptr->GetContext(),
                                                 ptr->cached_letter_spacing_.c_str());
        ptr->letter_spacing_dirty_ = false;
    }
    if (ptr->word_spacing_dirty_) {
        canvas_native_context_set_word_spacing(ptr->GetContext(),
                                               ptr->cached_word_spacing_.c_str());
        ptr->word_spacing_dirty_ = false;
    }
}

void
CanvasRenderingContext2DImpl::Save(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    FlushTextState(ptr);
    canvas_native_context_save(ptr->GetContext());
}

void
CanvasRenderingContext2DImpl::Scale(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 2) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        canvas_native_context_scale(
                ptr->GetContext(), x, y);
    }
}

void
CanvasRenderingContext2DImpl::ScrollPathIntoView(const v8::FunctionCallbackInfo<v8::Value> &args) {
    // CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
}

void
CanvasRenderingContext2DImpl::SetLineDash(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto value = args[0];

    if (value->IsArray()) {
        auto segments = value.As<v8::Array>();
        auto len = segments->Length();
        std::vector<float> data;
        for (int i = 0; i < len; ++i) {
            auto item = segments->Get(
                    context, i).ToLocalChecked()->NumberValue(context).ToChecked();
            data.push_back(
                    static_cast<float>(item));
        }

        canvas_native_context_set_line_dash(
                ptr->GetContext(), data.data(), data.size());
    }
}

void
CanvasRenderingContext2DImpl::SetTransform(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto count = args.Length();
    auto value = args[0];
    if (count == 1 && value->IsObject()) {

        auto type = GetNativeType(value.As<v8::Object>());

        if (type == NativeType::Matrix) {
            auto matrix = MatrixImpl::GetPointer(value.As<v8::Object>());
            if (matrix != nullptr) {
                canvas_native_context_set_transform_matrix(
                        ptr->GetContext(),
                        matrix->GetMatrix());
            }
        }
    } else if (count == 6) {
        auto a = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto b = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto c = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto d = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        auto e = static_cast<float>(args[4]->NumberValue(context).ToChecked());
        auto f = static_cast<float>(args[5]->NumberValue(context).ToChecked());
        canvas_native_context_set_transform(
                ptr->GetContext(), a, b, c, d,
                e,
                f);
    }
}


void
CanvasRenderingContext2DImpl::GetTransform(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto matrix = canvas_native_context_get_transform(ptr->GetContext());


    auto ret = MatrixImpl::GetCtor(isolate)->GetFunction(context).ToLocalChecked()->NewInstance(
            context).ToLocalChecked();
    auto object = new MatrixImpl(matrix);

    ret->SetAlignedPointerInInternalField(0, object, ObjectWrapperImpl::kInternalFieldTag);

    SetNativeType(object, NativeType::Matrix);

    object->BindFinalizer(isolate, ret);

    args.GetReturnValue().Set(ret);
}

void
CanvasRenderingContext2DImpl::Stroke(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto value = args[0];
    auto type = GetNativeType(value);
    if (type == NativeType::Path2D) {
        auto path = Path2D::GetPointer(value.As<v8::Object>());
        if (path != nullptr) {
            canvas_native_context_stroke_with_path(
                    ptr->GetContext(),
                    path->GetPath());
            ptr->UpdateInvalidateState();
        }
    } else {
        canvas_native_context_stroke(
                ptr->GetContext());
        ptr->UpdateInvalidateState();
    }
}

void
CanvasRenderingContext2DImpl::StrokeRect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 4) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto width = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto height = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        canvas_native_context_stroke_rect(
                ptr->GetContext(), x, y,
                width,
                height);
        ptr->UpdateInvalidateState();
    }
}

void
CanvasRenderingContext2DImpl::StrokeText(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    FlushTextState(ptr);
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto count = args.Length();
    if (count >= 3 && args[0]->IsString()) {
        auto js_str = args[0].As<v8::String>();
        const int text_utf8_len = static_cast<int>(js_str->Utf8LengthV2(isolate));

        auto &scratch = g_tls_scratch;
        scratch.resize(static_cast<size_t>(text_utf8_len) + 1);
        js_str->WriteUtf8V2(isolate, scratch.data(), text_utf8_len,
                            v8::String::WriteFlags::kNone);
        scratch[text_utf8_len] = '\0';

        auto x = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        if (count > 3) {
            float maxWidth = static_cast<float>(args[3]->NumberValue(context).ToChecked());
            canvas_native_context_stroke_text_width(
                    ptr->GetContext(), scratch.data(),
                    x, y, maxWidth);
        } else {
            canvas_native_context_stroke_text(
                    ptr->GetContext(), scratch.data(),
                    x, y);
        }

        ptr->UpdateInvalidateState();
    }
}

void
CanvasRenderingContext2DImpl::StrokeOval(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    if (args.Length() == 4) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto width = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto height = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        canvas_native_context_stroke_oval(
                ptr->GetContext(), x, y,
                width,
                height);
        ptr->UpdateInvalidateState();
    }
}


void
CanvasRenderingContext2DImpl::Transform(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    if (args.Length() == 6) {
        auto a = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto b = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        auto c = static_cast<float>(args[2]->NumberValue(context).ToChecked());
        auto d = static_cast<float>(args[3]->NumberValue(context).ToChecked());
        auto e = static_cast<float>(args[4]->NumberValue(context).ToChecked());
        auto f = static_cast<float>(args[5]->NumberValue(context).ToChecked());
        canvas_native_context_transform(
                ptr->GetContext(), a, b, c, d,
                e,
                f);
    }
}

void
CanvasRenderingContext2DImpl::Translate(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    if (args.Length() == 2) {
        auto x = static_cast<float>(args[0]->NumberValue(context).ToChecked());
        auto y = static_cast<float>(args[1]->NumberValue(context).ToChecked());
        canvas_native_context_translate(
                ptr->GetContext(), x, y);
    }
}

void
CanvasRenderingContext2DImpl::__ToDataURL(const v8::FunctionCallbackInfo<v8::Value> &args) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(args.This());

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    std::string type("image/png");
    int quality = 92;
    if (args[0]->IsString()) {
        type = ConvertFromV8String(isolate, args[0]);
    }


    if (args[1]->IsNumber()) {
        quality = (int) (args[1]->NumberValue(context).ToChecked() * 100);
    }


    auto data = canvas_native_to_data_url(
            ptr->GetContext(), type.c_str(),
            quality);

    auto value = new OneByteStringResource((char *) data);
    auto ret = v8::String::NewExternalOneByte(isolate, value);
    args.GetReturnValue().Set(ret.ToLocalChecked());

    // args.GetReturnValue().Set(ConvertToV8String(isolate, data.c_str()));
}

CanvasRenderingContext2DImpl::~CanvasRenderingContext2DImpl() {
    // RafImpl cleanup performs stop + callback clear + release.
    // Reset here to ensure RAF is fully torn down before context release.
    this->raf_.reset();

    auto *context = this->GetContext();
    if (context != nullptr && this->ownsContext_) {
        canvas_native_context_release(context);
    }
    this->context_ = nullptr;
}

void CanvasRenderingContext2DImpl::UpdateInvalidateState() {
    auto state = (int) this->GetInvalidateState();
    if ((state & (int) InvalidateState::InvalidateStatePending) != 0) {
        return;
    }
    this->SetInvalidateState(state | (int) InvalidateState::InvalidateStatePending);
    // Present when this task returns, as a browser does; the vsync callback alone is a
    // frame late on Android. At most once per vsync.
    if (!this->presentedAfterFrame_) {
        auto raf = this->GetRaf();
        if (raf != nullptr) {
            canvas_native_raf_request_after_frame(raf->GetRaf());
        }
    }
}

InvalidateState CanvasRenderingContext2DImpl::GetInvalidateState() const {
    return (InvalidateState)
            this->invalidateState_;
}

void CanvasRenderingContext2DImpl::SetInvalidateState(InvalidateState state) {
    this->invalidateState_ = (int) state;
}

void CanvasRenderingContext2DImpl::SetInvalidateState(int state) {
    this->invalidateState_ = state;
}


void CanvasRenderingContext2DImpl::Flush(bool afterFrame) {
    if (!afterFrame) {
        this->presentedAfterFrame_ = false;
    }
    auto state = (int) this->GetInvalidateState() & (int) InvalidateState::InvalidateStatePending;
    if (state == (int) InvalidateState::InvalidateStatePending) {
        if (afterFrame) {
            this->presentedAfterFrame_ = true;
        }
        this->SetInvalidateState(InvalidateState::InvalidateStateInvalidating);
        canvas_native_context_render(this->GetContext());
        this->SetInvalidateState(InvalidateState::InvalidateStateNone);
    }
}

void CanvasRenderingContext2DImpl::Flush(intptr_t context, bool afterFrame) {
    auto ctx = reinterpret_cast<CanvasRenderingContext2DImpl *>(reinterpret_cast<intptr_t *>(context));
    if (ctx != nullptr) {
        ctx->Flush(afterFrame);
    }
}

void CanvasRenderingContext2DImpl::GetPresentPending(v8::Local<v8::Name> property,
                                                     const v8::PropertyCallbackInfo<v8::Value> &info) {
    CanvasRenderingContext2DImpl *ptr = GetPointer(info.Holder());
    if (ptr == nullptr) {
        info.GetReturnValue().Set(false);
        return;
    }
    info.GetReturnValue().Set(((int) ptr->GetInvalidateState() & (int) InvalidateState::InvalidateStatePending) != 0);
}


CanvasRenderingContext2D *CanvasRenderingContext2DImpl::GetContext() {
    return this->context_;
}
