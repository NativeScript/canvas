#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32)
#define CG_EXPORT
#else
#define CG_EXPORT __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct CanvasGltfBytes {
    void *data;
    size_t size;
} CanvasGltfBytes;

typedef struct CanvasGltfResult CanvasGltfResult;

/// Runs on a decoder thread.
typedef void (*CanvasGltfDone)(void *user, CanvasGltfResult *result);

enum CanvasGltfInfo {
    CANVAS_GLTF_KTX2,
    /// A basist::basis_tex_format.
    CANVAS_GLTF_ENCODING,
    CANVAS_GLTF_WIDTH,
    CANVAS_GLTF_HEIGHT,
    CANVAS_GLTF_LEVELS,
    CANVAS_GLTF_LAYERS,
    CANVAS_GLTF_FACES,
    CANVAS_GLTF_HAS_ALPHA,
    CANVAS_GLTF_DFD_FLAGS,
    CANVAS_GLTF_TRANSFER_FUNCTION,
    CANVAS_GLTF_COLOR_PRIMARIES,
    CANVAS_GLTF_BLOCK_WIDTH,
    CANVAS_GLTF_BLOCK_HEIGHT,
    CANVAS_GLTF_INFO_COUNT
};

/// Targets beside basist::transcoder_texture_format.
enum CanvasGltfTarget {
    CANVAS_GLTF_R8 = 1000,
    CANVAS_GLTF_RG8,
    /// A normal map with x in alpha and y in green, unpacked to RGB565.
    CANVAS_GLTF_GGGR_RGB565
};

/// False unless `data` is a Basis Universal .ktx2 or .basis file.
bool canvas_gltf_texture_info(const CanvasGltfBytes *data, int32_t info[CANVAS_GLTF_INFO_COUNT]);
/// One buffer per level of each face, its layers one after the other.
void canvas_gltf_transcode(const CanvasGltfBytes *data, int32_t target, CanvasGltfDone done, void *user);

/// `mode`: 0 attributes, 1 triangles, 2 indices. `filter`: 0 none, 1 octahedral, 2 quaternion,
/// 3 exponential, 4 color. Returns meshoptimizer's error, or 1 for a size it cannot decode.
int canvas_gltf_meshopt(const CanvasGltfBytes *target, const CanvasGltfBytes *source, double count, double size, int32_t mode,
                        int32_t filter);
void canvas_gltf_meshopt_async(const CanvasGltfBytes *source, double count, double size, int32_t mode, int32_t filter, CanvasGltfDone done,
                               void *user);

/// The decoded size, or -1.
double canvas_gltf_zstd(const CanvasGltfBytes *target, const CanvasGltfBytes *source);

const char *canvas_gltf_result_error(const CanvasGltfResult *result);
uint32_t canvas_gltf_result_count(const CanvasGltfResult *result);
/// The caller frees `data`.
CanvasGltfBytes canvas_gltf_result_take(CanvasGltfResult *result, uint32_t index);
void canvas_gltf_result_free(CanvasGltfResult *result);
void canvas_gltf_buffer_free(void *data);

#ifdef __cplusplus
}
#endif
