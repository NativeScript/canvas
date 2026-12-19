//
// Created by Osei Fortune on 10/06/2022.
//

#pragma once

#include "Common.h"
#include "ConcurrentMap.h"

#ifdef __APPLE__
#include "NSOperationQueueWrapper.h"
#endif

class Caches {
public:
    Caches(v8::Isolate *isolate);

    ~Caches();

    static std::shared_ptr<Caches> Get(v8::Isolate *isolate);

    static void Remove(v8::Isolate *isolate);

    void SetContext(v8::Local<v8::Context> context);

    v8::Local<v8::Context> GetContext();

#ifdef __APPLE__
        NSOperationQueueWrapper* GetMainQueue();
        NSOperationQueueWrapper* GetWorkerQueue();
#endif

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> TextDecoderTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> TextEncoderTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> Path2DTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> ImageDataTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> ImageAssetTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> CanvasGradientTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> CanvasPatternTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> MatrixTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> TextMetricsTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> CanvasRenderingContext2DTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> ImageBitmapTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OffscreenSurfaceTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> ANGLE_instanced_arraysTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_blend_minmaxTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_color_buffer_half_floatTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLQueryTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_disjoint_timer_queryTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_shader_texture_lodTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLActiveInfoTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLBufferTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLSamplerTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLSyncTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLTransformFeedbackTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLVertexArrayObjectTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLRenderingContextTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGL2RenderingContextTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLProgramTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLShaderTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLFramebufferTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLRenderbufferTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLTextureTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_fbo_render_mipmapTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_sRGBTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_texture_filter_anisotropicTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> KHR_parallel_shader_compileTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_element_index_uintTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_standard_derivativesTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_texture_floatTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_texture_float_linearTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_texture_half_float_linearTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_texture_half_floatTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_color_buffer_floatTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> OES_vertex_array_objectTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_compressed_texture_atcTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_compressed_texture_etc1Tmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_compressed_texture_s3tcTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_compressed_texture_s3tc_srgbTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_texture_compression_bptcTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_multi_drawTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_compressed_texture_astcTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_debug_renderer_infoTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_clip_cull_distanceTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> EXT_disjoint_timer_query_webgl2Tmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_compressed_texture_etcTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_compressed_texture_pvrtcTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_lose_contextTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_depth_textureTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WEBGL_draw_buffersTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLShaderPrecisionFormatTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> WebGLUniformLocationTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUAdapterTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUSupportedLimitsTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUDeviceTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUBufferTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUCanvasContextTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUTextureTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUAdapterInfoTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUCommandEncoderTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUQuerySetTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUBlasTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUTlasTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUComputePassEncoderTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUShaderModuleTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUPipelineLayoutTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPURenderPipelineTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUBindGroupLayoutTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUQueueTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUTextureViewTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUExternalTextureTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPURenderPassEncoderTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUCommandBufferTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUBindGroupTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUComputePipelineTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUSamplerTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPURenderBundleEncoderTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPURenderBundleTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUCompilationInfoTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    std::unique_ptr<v8::Persistent<v8::FunctionTemplate>> GPUCompilationMessageTmpl = std::unique_ptr<v8::Persistent<v8::FunctionTemplate>>(
            nullptr);

    struct WebGPUKeys {
        v8::Eternal<v8::String> label;
        v8::Eternal<v8::String> colorAttachments;
        v8::Eternal<v8::String> clearValue;
        v8::Eternal<v8::String> view;
        v8::Eternal<v8::String> resolveTarget;
        v8::Eternal<v8::String> loadOp;
        v8::Eternal<v8::String> storeOp;
        v8::Eternal<v8::String> maxDrawCount;
        v8::Eternal<v8::String> depthStencilAttachment;
        v8::Eternal<v8::String> depthClearValue;
        v8::Eternal<v8::String> depthLoadOp;
        v8::Eternal<v8::String> depthStoreOp;
        v8::Eternal<v8::String> depthReadOnly;
        v8::Eternal<v8::String> stencilClearValue;
        v8::Eternal<v8::String> stencilLoadOp;
        v8::Eternal<v8::String> stencilStoreOp;
        v8::Eternal<v8::String> stencilReadOnly;
        v8::Eternal<v8::String> occlusionQuerySet;
        v8::Eternal<v8::String> timestampWrites;
        v8::Eternal<v8::String> querySet;
        v8::Eternal<v8::String> beginningOfPassWriteIndex;
        v8::Eternal<v8::String> endOfPassWriteIndex;
        v8::Eternal<v8::String> r;
        v8::Eternal<v8::String> g;
        v8::Eternal<v8::String> b;
        v8::Eternal<v8::String> a;
        v8::Eternal<v8::String> width;
        v8::Eternal<v8::String> height;
        v8::Eternal<v8::String> depthOrArrayLayers;
        v8::Eternal<v8::String> aspect;
        v8::Eternal<v8::String> arrayLayerCount;
        v8::Eternal<v8::String> mipLevelCount;
        v8::Eternal<v8::String> baseArrayLayer;
        v8::Eternal<v8::String> baseMipLevel;
        v8::Eternal<v8::String> format;
        v8::Eternal<v8::String> dimension;
        v8::Eternal<v8::String> usage;
        v8::Eternal<v8::String> texture;
        v8::Eternal<v8::String> mipLevel;
        v8::Eternal<v8::String> origin;
        v8::Eternal<v8::String> x;
        v8::Eternal<v8::String> y;
        v8::Eternal<v8::String> z;
        v8::Eternal<v8::String> offset;
        v8::Eternal<v8::String> bytesPerRow;
        v8::Eternal<v8::String> rowsPerImage;
    } webgpu_keys_;

    inline static v8::Local<v8::String>
    GetKey(v8::Isolate *isolate, v8::Eternal<v8::String> &slot, const char *name) {
        if (slot.IsEmpty()) {
            slot.Set(isolate,
                     v8::String::NewFromUtf8(isolate, name, v8::NewStringType::kInternalized)
                             .ToLocalChecked());
        }
        return slot.Get(isolate);
    }

private:
    static std::shared_ptr<ConcurrentMap<v8::Isolate *,
            std::shared_ptr<Caches>>>
            perIsolateCaches_;
    v8::Isolate *isolate_;
    std::shared_ptr<v8::Persistent<v8::Context>> context_;
#ifdef __APPLE__
        NSOperationQueueWrapper* main_queue_ = nullptr;
        NSOperationQueueWrapper* worker_queue_ = nullptr;
#endif
};
