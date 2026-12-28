#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <limits>
#include <map>
#include <mutex>
#include <stdexcept>
#include <string>
#include <system_error>
#include <thread>
#include <vector>

#include "basisu/transcoder/basisu_transcoder.h"
#include "basisu/zstd/zstd.h"
#include "canvas_gltf.h"
#include "meshoptimizer/src/meshoptimizer.h"

using basist::transcoder_texture_format;

struct CanvasGltfResult {
    std::string error;
    std::vector<CanvasGltfBytes> buffers;

    ~CanvasGltfResult() {
        for (auto &buffer : buffers) {
            std::free(buffer.data);
        }
    }

    uint8_t *Add(size_t size) {
        // Zeroed: PVRTC levels under two blocks are not written to the end.
        void *data = std::calloc(std::max<size_t>(size, 1), 1);
        if (data == nullptr) {
            throw std::runtime_error("Out of memory");
        }
        buffers.push_back({data, size});
        return static_cast<uint8_t *>(data);
    }
};

namespace {

class Pool {
public:
    static Pool &Get() {
        static auto &pool = *new Pool();
        return pool;
    }

    // Largest first.
    void Run(size_t size, std::function<void()> task) {
        std::unique_lock<std::mutex> lock(mutex_);
        tasks_.emplace(size, std::move(task));
        if (threads_ == limit_) {
            return;
        }
        threads_++;
        lock.unlock();
        try {
            std::thread([this] { Work(); }).detach();
        } catch (const std::system_error &) {
            Work();
        }
    }

private:
    void Work() {
        std::unique_lock<std::mutex> lock(mutex_);
        while (!tasks_.empty()) {
            auto task = std::move(tasks_.begin()->second);
            tasks_.erase(tasks_.begin());
            lock.unlock();
            task();
            lock.lock();
        }
        threads_--;
    }

    std::mutex mutex_;
    std::multimap<size_t, std::function<void()>, std::greater<size_t>> tasks_;
    unsigned threads_ = 0;
    const unsigned limit_ = std::min(4u, std::max(1u, std::thread::hardware_concurrency()));
};

void Decode(const CanvasGltfBytes &source, CanvasGltfDone done, void *user,
            std::function<void(const std::vector<uint8_t> &, CanvasGltfResult &)> decode) {
    auto *bytes = static_cast<const uint8_t *>(source.data);
    std::vector<uint8_t> copy(bytes, bytes + source.size);
    Pool::Get().Run(source.size, [copy = std::move(copy), decode = std::move(decode), done, user] {
        auto *result = new CanvasGltfResult();
        try {
            decode(copy, *result);
        } catch (const std::exception &e) {
            result->error = e.what();
        }
        done(user, result);
    });
}

class Texture {
public:
    virtual ~Texture() = default;
    virtual void Info(int32_t *info) const = 0;
    virtual bool Start() = 0;
    virtual void Size(uint32_t level, uint32_t layer, uint32_t face, uint32_t &width, uint32_t &height) const = 0;
    virtual bool Transcode(uint32_t level, uint32_t layer, uint32_t face, uint8_t *out, uint32_t units, transcoder_texture_format format) = 0;

    static std::unique_ptr<Texture> Open(const void *data, size_t size);
};

class Ktx2 : public Texture {
public:
    bool Init(const void *data, uint32_t size) { return ktx2_.init(data, size); }

    void Info(int32_t *info) const override {
        info[CANVAS_GLTF_KTX2] = 1;
        info[CANVAS_GLTF_ENCODING] = static_cast<int32_t>(ktx2_.get_basis_tex_format());
        info[CANVAS_GLTF_WIDTH] = static_cast<int32_t>(ktx2_.get_width());
        info[CANVAS_GLTF_HEIGHT] = static_cast<int32_t>(ktx2_.get_height());
        info[CANVAS_GLTF_LEVELS] = static_cast<int32_t>(ktx2_.get_levels());
        info[CANVAS_GLTF_LAYERS] = static_cast<int32_t>(ktx2_.get_layers());
        info[CANVAS_GLTF_FACES] = static_cast<int32_t>(ktx2_.get_faces());
        info[CANVAS_GLTF_HAS_ALPHA] = ktx2_.get_has_alpha() != 0;
        info[CANVAS_GLTF_DFD_FLAGS] = static_cast<int32_t>(ktx2_.get_dfd_flags());
        info[CANVAS_GLTF_TRANSFER_FUNCTION] = static_cast<int32_t>(ktx2_.get_dfd_transfer_func());
        info[CANVAS_GLTF_COLOR_PRIMARIES] = static_cast<int32_t>(ktx2_.get_dfd_color_primaries());
        info[CANVAS_GLTF_BLOCK_WIDTH] = static_cast<int32_t>(ktx2_.get_block_width());
        info[CANVAS_GLTF_BLOCK_HEIGHT] = static_cast<int32_t>(ktx2_.get_block_height());
    }

    bool Start() override { return ktx2_.start_transcoding(); }

    void Size(uint32_t level, uint32_t layer, uint32_t face, uint32_t &width, uint32_t &height) const override {
        basist::ktx2_image_level_info info;
        if (!ktx2_.get_image_level_info(info, level, layer, face)) {
            throw std::runtime_error("Invalid texture");
        }
        width = info.m_orig_width;
        height = info.m_orig_height;
    }

    bool Transcode(uint32_t level, uint32_t layer, uint32_t face, uint8_t *out, uint32_t units, transcoder_texture_format format) override {
        return ktx2_.transcode_image_level(level, layer, face, out, units, format, 0);
    }

private:
    basist::ktx2_transcoder ktx2_;
};

/// The first image of a .basis file, or its first six for a cubemap.
class Basis : public Texture {
public:
    bool Init(const void *data, uint32_t size) {
        data_ = data;
        size_ = size;
        return basis_.validate_header(data, size) && basis_.get_file_info(data, size, file_) && file_.m_total_images > 0 &&
               basis_.get_image_info(data, size, image_, 0);
    }

    void Info(int32_t *info) const override {
        info[CANVAS_GLTF_ENCODING] = static_cast<int32_t>(file_.m_tex_format);
        info[CANVAS_GLTF_WIDTH] = static_cast<int32_t>(image_.m_orig_width);
        info[CANVAS_GLTF_HEIGHT] = static_cast<int32_t>(image_.m_orig_height);
        info[CANVAS_GLTF_LEVELS] = static_cast<int32_t>(image_.m_total_levels);
        info[CANVAS_GLTF_FACES] = file_.m_tex_type == basist::cBASISTexTypeCubemapArray && file_.m_total_images >= 6 ? 6 : 1;
        info[CANVAS_GLTF_HAS_ALPHA] = file_.m_has_alpha_slices;
        info[CANVAS_GLTF_TRANSFER_FUNCTION] = file_.m_srgb ? basist::KTX2_KHR_DF_TRANSFER_SRGB : basist::KTX2_KHR_DF_TRANSFER_LINEAR;
        info[CANVAS_GLTF_BLOCK_WIDTH] = static_cast<int32_t>(file_.m_block_width);
        info[CANVAS_GLTF_BLOCK_HEIGHT] = static_cast<int32_t>(file_.m_block_height);
    }

    bool Start() override { return basis_.start_transcoding(data_, size_); }

    void Size(uint32_t level, uint32_t, uint32_t face, uint32_t &width, uint32_t &height) const override {
        uint32_t blocks;
        if (!basis_.get_image_level_desc(data_, size_, face, level, width, height, blocks)) {
            throw std::runtime_error("Invalid texture");
        }
    }

    bool Transcode(uint32_t level, uint32_t, uint32_t face, uint8_t *out, uint32_t units, transcoder_texture_format format) override {
        return basis_.transcode_image_level(data_, size_, face, level, out, units, format, 0);
    }

private:
    const void *data_ = nullptr;
    uint32_t size_ = 0;
    basist::basisu_transcoder basis_;
    basist::basisu_file_info file_;
    basist::basisu_image_info image_;
};

std::unique_ptr<Texture> Texture::Open(const void *data, size_t size) {
    static std::once_flag once;
    std::call_once(once, basist::basisu_transcoder_init);
    if (size >= std::numeric_limits<uint32_t>::max()) {
        return nullptr;
    }
    if (size >= sizeof(basist::g_ktx2_file_identifier) &&
        std::memcmp(data, basist::g_ktx2_file_identifier, sizeof(basist::g_ktx2_file_identifier)) == 0) {
        auto ktx2 = std::make_unique<Ktx2>();
        return ktx2->Init(data, static_cast<uint32_t>(size)) ? std::move(ktx2) : nullptr;
    }
    auto basis = std::make_unique<Basis>();
    return basis->Init(data, static_cast<uint32_t>(size)) ? std::move(basis) : nullptr;
}

bool IsTarget(int32_t target) { return target >= CANVAS_GLTF_R8 && target <= CANVAS_GLTF_GGGR_RGB565; }

size_t TargetPixelSize(int32_t target) { return target == CANVAS_GLTF_R8 ? 1 : 2; }

uint8_t NormalZ(uint8_t x, uint8_t y) {
    const double a = x * (2.0 / 255.0) - 1.0;
    const double b = y * (2.0 / 255.0) - 1.0;
    const double z = std::sqrt(1.0 - std::min(1.0, a * a + b * b));
    return static_cast<uint8_t>(std::max(0.0, std::min(255.0, std::floor((z + 1.0) * 0.5 * 255.0))));
}

void Pack(const uint8_t *rgba, size_t pixels, int32_t target, uint8_t *out) {
    for (size_t i = 0; i < pixels; i++, rgba += 4) {
        if (target == CANVAS_GLTF_R8) {
            out[i] = rgba[0];
        } else if (target == CANVAS_GLTF_RG8) {
            out[i * 2] = rgba[0];
            out[i * 2 + 1] = rgba[1];
        } else {
            const uint8_t r = rgba[3], g = rgba[1];
            const auto packed = static_cast<uint16_t>((r & 0xf8) << 8 | (g & 0xfc) << 3 | NormalZ(r, g) >> 3);
            std::memcpy(out + i * 2, &packed, 2);
        }
    }
}

void Transcode(const std::vector<uint8_t> &data, int32_t target, CanvasGltfResult &out) {
    auto texture = Texture::Open(data.data(), data.size());
    if (texture == nullptr) {
        throw std::runtime_error("Not a Basis Universal texture, or an invalid one");
    }
    const bool packed = IsTarget(target);
    if (!packed && (target < 0 || target >= static_cast<int32_t>(transcoder_texture_format::cTFTotalTextureFormats))) {
        throw std::runtime_error("Unknown target format " + std::to_string(target));
    }
    int32_t info[CANVAS_GLTF_INFO_COUNT] = {};
    texture->Info(info);
    const auto format = packed ? transcoder_texture_format::cTFRGBA32 : static_cast<transcoder_texture_format>(target);
    if (!basist::basis_is_format_supported(format, static_cast<basist::basis_tex_format>(info[CANVAS_GLTF_ENCODING]))) {
        throw std::runtime_error("The texture cannot be transcoded to format " + std::to_string(target));
    }
    if (!texture->Start()) {
        throw std::runtime_error("Transcoding failed");
    }
    const auto layers = static_cast<uint32_t>(std::max(1, info[CANVAS_GLTF_LAYERS]));
    std::vector<uint8_t> rgba;
    for (int32_t face = 0; face < info[CANVAS_GLTF_FACES]; face++) {
        for (int32_t level = 0; level < info[CANVAS_GLTF_LEVELS]; level++) {
            uint32_t width, height;
            texture->Size(level, 0, face, width, height);
            const size_t pixels = size_t(width) * height;
            const size_t bytes = basist::basis_compute_transcoded_image_size_in_bytes(format, width, height);
            const size_t unit = basist::basis_get_bytes_per_block_or_pixel(format);
            const size_t size = packed ? pixels * TargetPixelSize(target) : bytes;
            if (size > std::numeric_limits<int32_t>::max() / layers) {
                throw std::runtime_error("The texture is too large");
            }
            uint8_t *buffer = out.Add(size * layers);
            if (packed) {
                rgba.resize(bytes);
            }
            for (uint32_t layer = 0; layer < layers; layer++) {
                uint8_t *image = buffer + layer * size;
                if (!texture->Transcode(level, layer, face, packed ? rgba.data() : image, static_cast<uint32_t>(bytes / unit), format)) {
                    throw std::runtime_error("Transcoding failed");
                }
                if (packed) {
                    Pack(rgba.data(), pixels, target, image);
                }
            }
        }
    }
}

bool IsMultiple(double size, int of, int max) { return size > 0 && size <= max && std::fmod(size, of) == 0; }

bool IsDecodable(double count, double size, int32_t mode, int32_t filter) {
    if (!(count >= 0) || std::floor(count) != count || count * size > std::numeric_limits<int32_t>::max()) {
        return false;
    }
    if (mode != 0) {
        return (size == 2 || size == 4) && (mode != 1 || std::fmod(count, 3) == 0) && (mode == 1 || mode == 2) && filter == 0;
    }
    switch (filter) {
        case 0:
        case 3:
            return IsMultiple(size, 4, 256);
        case 1:
        case 4:
            return size == 4 || size == 8;
        case 2:
            return size == 8;
        default:
            return false;
    }
}

int Meshopt(uint8_t *out, const uint8_t *source, size_t length, size_t count, size_t size, int32_t mode, int32_t filter) {
    if (mode == 1) {
        return meshopt_decodeIndexBuffer(out, count, size, source, length);
    }
    if (mode == 2) {
        return meshopt_decodeIndexSequence(out, count, size, source, length);
    }
    const int error = meshopt_decodeVertexBuffer(out, count, size, source, length);
    if (error == 0) {
        switch (filter) {
            case 1:
                meshopt_decodeFilterOct(out, count, size);
                break;
            case 2:
                meshopt_decodeFilterQuat(out, count, size);
                break;
            case 3:
                meshopt_decodeFilterExp(out, count, size);
                break;
            case 4:
                meshopt_decodeFilterColor(out, count, size);
                break;
            default:
                break;
        }
    }
    return error;
}

}  // namespace

extern "C" {

CG_EXPORT bool canvas_gltf_texture_info(const CanvasGltfBytes *data, int32_t info[CANVAS_GLTF_INFO_COUNT]) {
    std::fill(info, info + CANVAS_GLTF_INFO_COUNT, 0);
    try {
        const auto texture = data->data != nullptr ? Texture::Open(data->data, data->size) : nullptr;
        if (texture == nullptr) {
            return false;
        }
        texture->Info(info);
        return true;
    } catch (const std::exception &) {
        return false;
    }
}

CG_EXPORT void canvas_gltf_transcode(const CanvasGltfBytes *data, int32_t target, CanvasGltfDone done, void *user) {
    Decode(*data, done, user, [target](const std::vector<uint8_t> &source, CanvasGltfResult &out) { Transcode(source, target, out); });
}

CG_EXPORT int canvas_gltf_meshopt(const CanvasGltfBytes *target, const CanvasGltfBytes *source, double count, double size, int32_t mode,
                                  int32_t filter) {
    if (!IsDecodable(count, size, mode, filter) || count * size > static_cast<double>(target->size)) {
        return 1;
    }
    return Meshopt(static_cast<uint8_t *>(target->data), static_cast<const uint8_t *>(source->data), source->size,
                   static_cast<size_t>(count), static_cast<size_t>(size), mode, filter);
}

CG_EXPORT void canvas_gltf_meshopt_async(const CanvasGltfBytes *source, double count, double size, int32_t mode, int32_t filter,
                                         CanvasGltfDone done, void *user) {
    Decode(*source, done, user, [=](const std::vector<uint8_t> &data, CanvasGltfResult &out) {
        const int error = !IsDecodable(count, size, mode, filter)
                              ? 1
                              : Meshopt(out.Add(static_cast<size_t>(count * size)), data.data(), data.size(), static_cast<size_t>(count),
                                        static_cast<size_t>(size), mode, filter);
        if (error != 0) {
            throw std::runtime_error("Malformed buffer data: " + std::to_string(error));
        }
    });
}

CG_EXPORT double canvas_gltf_zstd(const CanvasGltfBytes *target, const CanvasGltfBytes *source) {
    const size_t size = ZSTD_decompress(target->data, target->size, source->data, source->size);
    return ZSTD_isError(size) ? -1 : static_cast<double>(size);
}

CG_EXPORT const char *canvas_gltf_result_error(const CanvasGltfResult *result) {
    return result->error.empty() ? nullptr : result->error.c_str();
}

CG_EXPORT uint32_t canvas_gltf_result_count(const CanvasGltfResult *result) { return static_cast<uint32_t>(result->buffers.size()); }

CG_EXPORT CanvasGltfBytes canvas_gltf_result_take(CanvasGltfResult *result, uint32_t index) {
    if (index >= result->buffers.size()) {
        return {nullptr, 0};
    }
    const CanvasGltfBytes buffer = result->buffers[index];
    result->buffers[index].data = nullptr;
    return buffer;
}

CG_EXPORT void canvas_gltf_result_free(CanvasGltfResult *result) { delete result; }

CG_EXPORT void canvas_gltf_buffer_free(void *data) { std::free(data); }

}  // extern "C"
