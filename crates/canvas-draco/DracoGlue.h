#pragma once

#include <cmath>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

#include "DracoTypes.h"
#include "canvas_draco.h"
#include "draco/mesh/mesh.h"

using CDDelete = void (*)(void *);

uint32_t cd_add(CDType type, void *object, CDDelete destroy);
uint32_t cd_borrow(CDType type, const void *object, uint32_t owner);
void *cd_find(uint32_t handle, CDType type);
void cd_release_borrowed(uint32_t handle);
void cd_destroy(uint32_t handle);
double cd_fail(const char *message);

template <class T>
uint32_t cd_own(CDType type, T *created) {
    std::unique_ptr<T> object(created);
    const uint32_t handle = cd_add(type, created, [](void *p) { delete static_cast<T *>(p); });
    object.release();
    return handle;
}

// ToInt32 / ToUint32, as wasm does.
inline uint32_t cd_u32(double d) {
    if (d >= 0 && d < 4294967296.0) {
        return static_cast<uint32_t>(d);
    }
    if (!std::isfinite(d)) {
        return 0;
    }
    double m = std::fmod(std::trunc(d), 4294967296.0);
    if (m < 0) {
        m += 4294967296.0;
    }
    return static_cast<uint32_t>(m);
}

inline int32_t cd_i32(double d) {
    if (d > -2147483649.0 && d < 2147483648.0) {
        return static_cast<int32_t>(d);
    }
    return static_cast<int32_t>(cd_u32(d));
}

inline bool cd_holds(const CanvasDracoBytes *bytes, double count, size_t item) {
    return bytes != nullptr && count >= 0 && count * static_cast<double>(item) <= static_cast<double>(bytes->size);
}

inline bool cd_owns(const draco::PointCloud &pc, const draco::PointAttribute *attribute) {
    for (int i = 0; i < pc.num_attributes(); i++) {
        if (pc.attribute(i) == attribute) {
            return true;
        }
    }
    return false;
}

template <class Array, class T>
void cd_copy_values(const Array &array, const CanvasDracoBytes *out) {
    size_t count = static_cast<size_t>(const_cast<Array &>(array).size());
    if (out == nullptr || count > out->size / sizeof(T)) {
        count = out == nullptr ? 0 : out->size / sizeof(T);
    }
    auto *values = static_cast<char *>(out == nullptr ? nullptr : out->data);
    for (size_t i = 0; i < count; i++) {
        T value = static_cast<T>(array.GetValue(static_cast<int>(i)));
        std::memcpy(values + i * sizeof(T), &value, sizeof(T));
    }
}

#define CD_TRY try {
#define CD_CATCH(result)                  \
    }                                     \
    catch (const std::exception &e) {     \
        cd_fail(e.what());                \
        return result;                    \
    }
