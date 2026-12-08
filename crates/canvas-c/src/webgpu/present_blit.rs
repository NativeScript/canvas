//! Present when a plain copy can't: the swapchain lacks the canvas's format, or the
//! canvas is opaque and the surface can't composite it so.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

const MAX_CACHED_BIND_GROUPS: usize = 2;

const PRESENT_WGSL: &str = r#"
@group(0) @binding(0) var frame: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_copy(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(frame, vec2<i32>(position.xy), 0);
}

@fragment
fn fs_opaque(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureLoad(frame, vec2<i32>(position.xy), 0).rgb, 1.0);
}
"#;

/// Whether presenting `source` into a `target` swapchain needs a draw instead of a copy.
pub(crate) fn needs_blit(
    source: wgt::TextureFormat,
    target: wgt::TextureFormat,
    force_opaque: bool,
) -> bool {
    force_opaque || source.remove_srgb_suffix() != target.remove_srgb_suffix()
}

/// The swapchain format for a canvas configured with `format`: the same one when the
/// surface has it, else one a present can convert to.
pub(crate) fn swapchain_format(
    format: wgt::TextureFormat,
    supported: &[wgt::TextureFormat],
) -> wgt::TextureFormat {
    use wgt::TextureFormat as Format;
    if supported.is_empty() || supported.contains(&format) {
        return format;
    }
    let preferred = [Format::Rgba8Unorm, Format::Bgra8Unorm];
    preferred
        .into_iter()
        .find(|candidate| supported.contains(candidate))
        .or_else(|| {
            supported
                .iter()
                .copied()
                .find(|candidate| candidate.remove_srgb_suffix() == *candidate)
        })
        .unwrap_or(supported[0])
}

struct CachedBindGroup {
    source: Weak<wgpu_core::resource::Texture>,
    bind_group: Arc<wgpu_core::binding_model::BindGroup>,
}

pub(crate) struct PresentBlit {
    device: Arc<wgpu_core::device::Device>,
    shader: Arc<wgpu_core::pipeline::ShaderModule>,
    bind_group_layout: Arc<wgpu_core::binding_model::BindGroupLayout>,
    pipeline_layout: Arc<wgpu_core::binding_model::PipelineLayout>,
    pipelines: HashMap<(wgt::TextureFormat, bool), Arc<wgpu_core::pipeline::RenderPipeline>>,
    bind_groups: Vec<CachedBindGroup>,
}

impl std::fmt::Debug for PresentBlit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PresentBlit")
    }
}

impl PresentBlit {
    fn new(device: &Arc<wgpu_core::device::Device>) -> Self {
        let shader = device.create_shader_module(
            &wgpu_core::pipeline::ShaderModuleDescriptor {
                label: Some(Cow::Borrowed("PresentBlit:Shader")),
                runtime_checks: Default::default(),
            },
            wgpu_core::pipeline::ShaderModuleSource::Wgsl(Cow::Borrowed(PRESENT_WGSL)),
        );
        let bind_group_layout =
            device.create_bind_group_layout(&wgpu_core::binding_model::BindGroupLayoutDescriptor {
                label: Some(Cow::Borrowed("PresentBlit:BindGroupLayout")),
                entries: Cow::Borrowed(&[wgt::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgt::ShaderStages::FRAGMENT,
                    ty: wgt::BindingType::Texture {
                        sample_type: wgt::TextureSampleType::Float { filterable: false },
                        view_dimension: wgt::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }]),
            });
        let pipeline_layout =
            device.create_pipeline_layout(&wgpu_core::binding_model::PipelineLayoutDescriptor {
                label: Some(Cow::Borrowed("PresentBlit:PipelineLayout")),
                bind_group_layouts: Cow::Borrowed(&[Some(Arc::clone(&bind_group_layout))]),
                immediate_size: 0,
            });
        PresentBlit {
            device: Arc::clone(device),
            shader,
            bind_group_layout,
            pipeline_layout,
            pipelines: HashMap::new(),
            bind_groups: Vec::new(),
        }
    }

    /// The cached blit for `device`, made on first use.
    pub(crate) fn for_device<'a>(
        slot: &'a mut Option<PresentBlit>,
        device: &Arc<wgpu_core::device::Device>,
    ) -> &'a mut PresentBlit {
        if !slot
            .as_ref()
            .is_some_and(|blit| Arc::ptr_eq(&blit.device, device))
        {
            *slot = Some(PresentBlit::new(device));
        }
        slot.as_mut().unwrap()
    }

    fn pipeline(
        &mut self,
        format: wgt::TextureFormat,
        opaque: bool,
    ) -> Arc<wgpu_core::pipeline::RenderPipeline> {
        if let Some(pipeline) = self.pipelines.get(&(format, opaque)) {
            return Arc::clone(pipeline);
        }
        let descriptor = wgpu_core::pipeline::RenderPipelineDescriptor {
            label: Some(Cow::Borrowed("PresentBlit:Pipeline")),
            layout: Some(Arc::clone(&self.pipeline_layout)),
            vertex: wgpu_core::pipeline::VertexState {
                stage: wgpu_core::pipeline::ProgrammableStageDescriptor {
                    module: Arc::clone(&self.shader),
                    entry_point: Some(Cow::Borrowed("vs_main")),
                    constants: Default::default(),
                    zero_initialize_workgroup_memory: false,
                },
                buffers: Cow::Borrowed(&[]),
            },
            primitive: wgt::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgt::MultisampleState::default(),
            fragment: Some(wgpu_core::pipeline::FragmentState {
                stage: wgpu_core::pipeline::ProgrammableStageDescriptor {
                    module: Arc::clone(&self.shader),
                    entry_point: Some(Cow::Borrowed(if opaque { "fs_opaque" } else { "fs_copy" })),
                    constants: Default::default(),
                    zero_initialize_workgroup_memory: false,
                },
                targets: Cow::Owned(vec![Some(wgt::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgt::ColorWrites::ALL,
                })]),
            }),
            multiview_mask: None,
            cache: None,
        };
        let pipeline = self.device.create_render_pipeline(descriptor.into());
        self.pipelines
            .insert((format, opaque), Arc::clone(&pipeline));
        pipeline
    }

    fn bind_group(
        &mut self,
        source: &Arc<wgpu_core::resource::Texture>,
    ) -> Arc<wgpu_core::binding_model::BindGroup> {
        if let Some(pos) = self.bind_groups.iter().position(|entry| {
            entry.source.strong_count() > 0
                && std::ptr::eq(entry.source.as_ptr(), Arc::as_ptr(source))
        }) {
            if pos > 0 {
                self.bind_groups[..=pos].rotate_right(1);
            }
            return Arc::clone(&self.bind_groups[0].bind_group);
        }

        self.bind_groups
            .retain(|entry| entry.source.strong_count() > 0);
        if self.bind_groups.len() >= MAX_CACHED_BIND_GROUPS {
            self.bind_groups.truncate(MAX_CACHED_BIND_GROUPS - 1);
        }

        let source_view = source.create_view(&wgpu_core::resource::TextureViewDescriptor {
            label: Some(Cow::Borrowed("PresentBlit:Source")),
            ..Default::default()
        });
        let bind_group =
            self.device
                .create_bind_group(&wgpu_core::binding_model::BindGroupDescriptor {
                    label: Some(Cow::Borrowed("PresentBlit:BindGroup")),
                    layout: Arc::clone(&self.bind_group_layout),
                    entries: Cow::Owned(vec![wgpu_core::binding_model::BindGroupEntry {
                        binding: 0,
                        resource: wgpu_core::binding_model::BindingResource::TextureView(
                            source_view,
                        ),
                    }]),
                });
        self.bind_groups.insert(
            0,
            CachedBindGroup {
                source: Arc::downgrade(source),
                bind_group: Arc::clone(&bind_group),
            },
        );
        bind_group
    }

    pub(crate) fn record(
        &mut self,
        encoder: &Arc<wgpu_core::command::CommandEncoder>,
        source: &Arc<wgpu_core::resource::Texture>,
        target: &Arc<wgpu_core::resource::Texture>,
        opaque: bool,
    ) {
        let format = target.descriptor().format;
        let pipeline = self.pipeline(format, opaque);
        let bind_group = self.bind_group(source);
        let target_view = target.create_view(&wgpu_core::resource::TextureViewDescriptor {
            label: Some(Cow::Borrowed("PresentBlit:Target")),
            ..Default::default()
        });
        let source_size = source.descriptor().size;
        let target_size = target.descriptor().size;
        let width = source_size.width.min(target_size.width);
        let height = source_size.height.min(target_size.height);
        let load_op = if source_size.width >= target_size.width
            && source_size.height >= target_size.height
        {
            // SAFETY: Scissor covers all of `target` and the full-screen triangle
            // overwrites every pixel before `StoreOp::Store` (`blend: None`).
            wgpu_core::command::LoadOp::DontCare(unsafe { wgt::LoadOpDontCare::enabled() })
        } else {
            wgpu_core::command::LoadOp::Clear(wgt::Color::TRANSPARENT)
        };

        let mut pass =
            encoder.begin_render_pass(wgpu_core::command::ResolvedRenderPassDescriptor {
                label: Some(Cow::Borrowed("PresentBlit:Pass")),
                color_attachments: Cow::Owned(vec![Some(
                    wgpu_core::command::RenderPassColorAttachment {
                        view: target_view,
                        depth_slice: None,
                        resolve_target: None,
                        load_op,
                        store_op: wgpu_core::command::StoreOp::Store,
                    },
                )]),
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_scissor_rect(0, 0, width, height);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, Some(bind_group), &[]);
        pass.draw(3, 1, 0, 0);
        pass.end();
    }
}
