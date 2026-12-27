#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32)
#define CD_EXPORT
#else
#define CD_EXPORT __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
#include <atomic>
extern "C" {
// The number of threads holding an error.
extern std::atomic<int> canvas_draco_pending;
#endif

typedef struct CanvasDracoBytes {
    void *data;
    size_t size;
} CanvasDracoBytes;

const char *canvas_draco_take_error(void);

typedef struct CanvasDracoGeometry CanvasDracoGeometry;

typedef struct CanvasDracoBuffer {
    void *data;
    size_t size;
    uint32_t count;
    int32_t item_size;
    int32_t stride;
} CanvasDracoBuffer;

/// Runs on a decoder thread.
typedef void (*CanvasDracoDone)(void *user, CanvasDracoGeometry *geometry);

/// `attributes`: `count` triples of kind (0 by type, 1 by unique id, 2 interleaved, 3 table), id
/// and DataType (0: as stored).
void canvas_draco_decode_geometry(const CanvasDracoBytes *data, const int32_t *attributes, uint32_t count,
                                  CanvasDracoDone done, void *user);
const char *canvas_draco_geometry_error(const CanvasDracoGeometry *geometry);
/// Buffer 0 is the triangle list. The caller frees `data`.
CanvasDracoBuffer canvas_draco_geometry_take(CanvasDracoGeometry *geometry, uint32_t index);
void canvas_draco_geometry_free(CanvasDracoGeometry *geometry);
void canvas_draco_buffer_free(void *data);

#ifdef __cplusplus
}
#endif
