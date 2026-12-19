// TLAS instances are kept on the CPU and uploaded by the build, as wgpu does: its instance buffer
// path holds raw BLAS addresses and is unsafe.

use std::borrow::Cow;
use std::os::raw::c_char;
use std::sync::Arc;

use parking_lot::Mutex;

use super::enums::{CanvasOptionalIndexFormat, CanvasVertexFormat};
use wgpu_core::resource::ParentDevice;
use super::gpu::CanvasWebGPUInstance;
use super::gpu_buffer::CanvasGPUBuffer;
use super::gpu_command_encoder::CanvasGPUCommandEncoder;
use super::gpu_device::CanvasGPUDevice;
use super::prelude::{label_to_ptr, ptr_into_label, ptr_into_slice};

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CanvasAccelerationStructureUpdateMode {
    Build,
    PreferUpdate,
}

impl From<CanvasAccelerationStructureUpdateMode> for wgt::AccelerationStructureUpdateMode {
    fn from(value: CanvasAccelerationStructureUpdateMode) -> Self {
        match value {
            CanvasAccelerationStructureUpdateMode::Build => Self::Build,
            CanvasAccelerationStructureUpdateMode::PreferUpdate => Self::PreferUpdate,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct CanvasBlasTriangleGeometrySize {
    pub vertex_format: CanvasVertexFormat,
    pub vertex_count: u32,
    pub index_format: CanvasOptionalIndexFormat,
    pub index_count: u32,
    pub flags: u32,
}

impl From<CanvasBlasTriangleGeometrySize> for wgt::BlasTriangleGeometrySizeDescriptor {
    fn from(value: CanvasBlasTriangleGeometrySize) -> Self {
        let index_format = match value.index_format {
            CanvasOptionalIndexFormat::None => None,
            CanvasOptionalIndexFormat::Some(format) => Some(format.into()),
        };
        Self {
            vertex_format: value.vertex_format.into(),
            vertex_count: value.vertex_count,
            index_count: index_format.map(|_| value.index_count),
            index_format,
            flags: wgt::AccelerationStructureGeometryFlags::from_bits_truncate(value.flags as u8),
        }
    }
}

#[repr(C)]
pub struct CanvasCreateBlasDescriptor {
    pub label: *const c_char,
    pub flags: u32,
    pub update_mode: CanvasAccelerationStructureUpdateMode,
    pub geometries: *const CanvasBlasTriangleGeometrySize,
    pub geometries_size: usize,
}

#[repr(C)]
pub struct CanvasCreateTlasDescriptor {
    pub label: *const c_char,
    pub max_instances: u32,
    pub flags: u32,
    pub update_mode: CanvasAccelerationStructureUpdateMode,
}

pub struct CanvasGPUBlas {
    pub(crate) label: Option<Cow<'static, str>>,
    #[allow(dead_code)]
    pub(crate) instance: Arc<CanvasWebGPUInstance>,
    pub(crate) blas: Mutex<Option<Arc<wgpu_core::resource::Blas>>>,
    pub(crate) sizes: Vec<wgt::BlasTriangleGeometrySizeDescriptor>,
}

impl CanvasGPUBlas {
    fn get(&self) -> Option<Arc<wgpu_core::resource::Blas>> {
        self.blas.lock().clone()
    }
}

pub struct CanvasGPUTlas {
    pub(crate) label: Option<Cow<'static, str>>,
    #[allow(dead_code)]
    pub(crate) instance: Arc<CanvasWebGPUInstance>,
    pub(crate) max_instances: u32,
    pub(crate) state: Mutex<TlasState>,
}

pub(crate) struct TlasState {
    /// Kept after `destroy`: bind groups need a TLAS to point at, wgpu has no invalid one to hand
    /// out. Its memory goes when the handle is released.
    pub(crate) tlas: Arc<wgpu_core::resource::Tlas>,
    pub(crate) destroyed: bool,
    pub(crate) instances: Vec<Option<wgpu_core::ray_tracing::ArcTlasInstance>>,
    lowest_unmodified: u32,
}

impl CanvasGPUTlas {
    pub(crate) fn get(&self) -> Option<Arc<wgpu_core::resource::Tlas>> {
        let state = self.state.lock();
        (!state.destroyed).then(|| Arc::clone(&state.tlas))
    }

    pub(crate) fn raw(&self) -> Arc<wgpu_core::resource::Tlas> {
        Arc::clone(&self.state.lock().tlas)
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct CanvasTlasInstance {
    pub blas: *const CanvasGPUBlas,
    pub transform: [f32; 12],
    pub custom_data: u32,
    pub mask: u8,
    pub flags: u8,
}

#[repr(C)]
pub struct CanvasBlasTriangleGeometry {
    pub vertex_buffer: *const CanvasGPUBuffer,
    pub first_vertex: u32,
    pub vertex_stride: u64,
    pub index_buffer: *const CanvasGPUBuffer,
    pub first_index: u32,
    pub transform_buffer: *const CanvasGPUBuffer,
    pub transform_buffer_offset: u64,
}

#[repr(C)]
pub struct CanvasBlasBuildEntry {
    pub blas: *const CanvasGPUBlas,
    pub geometries: *const CanvasBlasTriangleGeometry,
    pub geometries_size: usize,
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_blas(
    device: *const CanvasGPUDevice,
    descriptor: *const CanvasCreateBlasDescriptor,
) -> *const CanvasGPUBlas {
    if device.is_null() || descriptor.is_null() {
        return std::ptr::null();
    }
    let device = &*device;
    let descriptor = &*descriptor;
    let label = ptr_into_label(descriptor.label);

    let sizes: Vec<wgt::BlasTriangleGeometrySizeDescriptor> =
        ptr_into_slice(descriptor.geometries, descriptor.geometries_size)
            .iter()
            .map(|size| (*size).into())
            .collect();

    let desc = wgpu_core::resource::BlasDescriptor {
        label: label.clone(),
        flags: wgt::AccelerationStructureFlags::from_bits_truncate(descriptor.flags as u8),
        update_mode: descriptor.update_mode.into(),
    };

    let (blas, error) = device.device.create_blas(
        &desc,
        wgt::BlasGeometrySizeDescriptors::Triangles {
            descriptors: sizes.clone(),
        },
    );
    if let Some(error) = error {
        device
            .device
            .handle_error(error, label.as_deref(), "GPUDevice.createBlas");
    }

    Arc::into_raw(Arc::new(CanvasGPUBlas {
        label,
        instance: device.instance.clone(),
        blas: Mutex::new(Some(blas)),
        sizes,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_tlas(
    device: *const CanvasGPUDevice,
    descriptor: *const CanvasCreateTlasDescriptor,
) -> *const CanvasGPUTlas {
    if device.is_null() || descriptor.is_null() {
        return std::ptr::null();
    }
    let device = &*device;
    let descriptor = &*descriptor;
    let label = ptr_into_label(descriptor.label);

    let desc = wgpu_core::resource::TlasDescriptor {
        label: label.clone(),
        max_instances: descriptor.max_instances,
        flags: wgt::AccelerationStructureFlags::from_bits_truncate(descriptor.flags as u8),
        update_mode: descriptor.update_mode.into(),
    };

    let (tlas, error) = device.device.create_tlas(&desc);
    if let Some(error) = error {
        device
            .device
            .handle_error(error, label.as_deref(), "GPUDevice.createTlas");
    }

    Arc::into_raw(Arc::new(CanvasGPUTlas {
        label,
        instance: device.instance.clone(),
        max_instances: descriptor.max_instances,
        state: Mutex::new(TlasState {
            tlas,
            destroyed: false,
            // Allocated on first write, so a large `maxInstances` costs nothing until used.
            instances: Vec::new(),
            lowest_unmodified: 0,
        }),
    }))
}

#[derive(Debug)]
struct TlasInstanceRangeError {
    start: u64,
    end: u64,
    max: u32,
}

impl std::fmt::Display for TlasInstanceRangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Instance range {}..{} is outside the TLAS's {} instances",
            self.start, self.end, self.max
        )
    }
}

impl std::error::Error for TlasInstanceRangeError {}

impl wgt::error::WebGpuError for TlasInstanceRangeError {
    fn webgpu_error_type(&self) -> wgt::error::ErrorType {
        wgt::error::ErrorType::Validation
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_tlas_set_instances(
    tlas: *const CanvasGPUTlas,
    start: u32,
    instances: *const CanvasTlasInstance,
    count: usize,
) -> bool {
    if tlas.is_null() {
        return false;
    }
    let tlas = &*tlas;
    let instances = ptr_into_slice(instances, count);
    let end = start as u64 + instances.len() as u64;
    let mut state = tlas.state.lock();
    if end > tlas.max_instances as u64 {
        state.tlas.device().handle_error(
            TlasInstanceRangeError {
                start: start as u64,
                end,
                max: tlas.max_instances,
            },
            tlas.label.as_deref(),
            "GPUTlas.setInstances",
        );
        return false;
    }

    if state.instances.len() < end as usize {
        state.instances.resize(end as usize, None);
    }
    for (slot, instance) in state.instances[start as usize..end as usize]
        .iter_mut()
        .zip(instances)
    {
        *slot = instance.blas.as_ref().and_then(|blas| {
            Some(wgpu_core::ray_tracing::ArcTlasInstance {
                blas: blas.get()?,
                transform: instance.transform,
                custom_data: instance.custom_data,
                mask: instance.mask,
                intersection_index: 0,
                flags: wgt::AccelerationStructureInstanceFlags::from_bits_truncate(instance.flags),
            })
        });
    }
    state.lowest_unmodified = state.lowest_unmodified.max(end as u32);
    true
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_tlas_clear_instances(
    tlas: *const CanvasGPUTlas,
    start: u32,
    count: u32,
) {
    if tlas.is_null() {
        return;
    }
    let tlas = &*tlas;
    let mut state = tlas.state.lock();
    let len = state.instances.len();
    let start = (start as usize).min(len);
    let end = start.saturating_add(count as usize).min(len);
    state.instances[start..end].fill(None);
    state.lowest_unmodified = state.lowest_unmodified.max(end as u32);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_tlas_get_max_instances(
    tlas: *const CanvasGPUTlas,
) -> u32 {
    if tlas.is_null() {
        return 0;
    }
    (*tlas).max_instances
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_tlas_get_label(
    tlas: *const CanvasGPUTlas,
) -> *mut c_char {
    if tlas.is_null() {
        return std::ptr::null_mut();
    }
    label_to_ptr((*tlas).label.clone())
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_tlas_destroy(tlas: *const CanvasGPUTlas) {
    if tlas.is_null() {
        return;
    }
    let mut state = (*tlas).state.lock();
    state.destroyed = true;
    state.instances = Vec::new();
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_tlas_reference(tlas: *const CanvasGPUTlas) {
    if tlas.is_null() {
        return;
    }
    Arc::increment_strong_count(tlas);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_tlas_release(tlas: *const CanvasGPUTlas) {
    if tlas.is_null() {
        return;
    }
    Arc::decrement_strong_count(tlas);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_blas_get_label(
    blas: *const CanvasGPUBlas,
) -> *mut c_char {
    if blas.is_null() {
        return std::ptr::null_mut();
    }
    label_to_ptr((*blas).label.clone())
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_blas_destroy(blas: *const CanvasGPUBlas) {
    if blas.is_null() {
        return;
    }
    (*blas).blas.lock().take();
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_blas_reference(blas: *const CanvasGPUBlas) {
    if blas.is_null() {
        return;
    }
    Arc::increment_strong_count(blas);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_blas_release(blas: *const CanvasGPUBlas) {
    if blas.is_null() {
        return;
    }
    Arc::decrement_strong_count(blas);
}

#[derive(Debug)]
enum BuildAccelerationStructuresError {
    DestroyedBlas(usize),
    DestroyedTlas(usize),
    GeometryCount {
        index: usize,
        expected: usize,
        actual: usize,
    },
    MissingVertexBuffer {
        blas: usize,
        geometry: usize,
    },
}

impl std::fmt::Display for BuildAccelerationStructuresError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DestroyedBlas(index) => write!(f, "BLAS {index} is destroyed"),
            Self::DestroyedTlas(index) => write!(f, "TLAS {index} is destroyed"),
            Self::GeometryCount {
                index,
                expected,
                actual,
            } => write!(
                f,
                "BLAS {index} was created with {expected} geometries, the build passed {actual}"
            ),
            Self::MissingVertexBuffer { blas, geometry } => {
                write!(f, "BLAS {blas} geometry {geometry} has no vertex buffer")
            }
        }
    }
}

impl std::error::Error for BuildAccelerationStructuresError {}

impl wgt::error::WebGpuError for BuildAccelerationStructuresError {
    fn webgpu_error_type(&self) -> wgt::error::ErrorType {
        wgt::error::ErrorType::Validation
    }
}

#[derive(Debug)]
pub(crate) struct DestroyedTlasError(pub(crate) u32);

impl std::fmt::Display for DestroyedTlasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "The TLAS at binding {} is destroyed", self.0)
    }
}

impl std::error::Error for DestroyedTlasError {}

impl wgt::error::WebGpuError for DestroyedTlasError {
    fn webgpu_error_type(&self) -> wgt::error::ErrorType {
        wgt::error::ErrorType::Validation
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_command_encoder_build_acceleration_structures(
    command_encoder: *const CanvasGPUCommandEncoder,
    blas_entries: *const CanvasBlasBuildEntry,
    blas_entries_size: usize,
    tlases: *const *const CanvasGPUTlas,
    tlases_size: usize,
) {
    if command_encoder.is_null() {
        return;
    }
    let command_encoder = &*command_encoder;
    let report = |error: BuildAccelerationStructuresError| {
        command_encoder.encoder.device().handle_error(
            error,
            command_encoder.label.as_deref(),
            "GPUCommandEncoder.buildAccelerationStructures",
        );
    };

    struct Blas<'a> {
        canvas: &'a CanvasGPUBlas,
        blas: Arc<wgpu_core::resource::Blas>,
        geometries: &'a [CanvasBlasTriangleGeometry],
    }

    let mut blases = Vec::new();
    for (index, entry) in ptr_into_slice(blas_entries, blas_entries_size)
        .iter()
        .enumerate()
    {
        let Some(canvas) = entry.blas.as_ref() else {
            return report(BuildAccelerationStructuresError::DestroyedBlas(index));
        };
        let Some(blas) = canvas.get() else {
            return report(BuildAccelerationStructuresError::DestroyedBlas(index));
        };
        let geometries = ptr_into_slice(entry.geometries, entry.geometries_size);
        if geometries.len() != canvas.sizes.len() {
            return report(BuildAccelerationStructuresError::GeometryCount {
                index,
                expected: canvas.sizes.len(),
                actual: geometries.len(),
            });
        }
        if let Some(geometry) = geometries.iter().position(|g| g.vertex_buffer.is_null()) {
            return report(BuildAccelerationStructuresError::MissingVertexBuffer {
                blas: index,
                geometry,
            });
        }
        blases.push(Blas {
            canvas,
            blas,
            geometries,
        });
    }

    let mut packages = Vec::new();
    for (index, tlas) in ptr_into_slice(tlases, tlases_size).iter().enumerate() {
        let Some(tlas) = tlas.as_ref() else {
            return report(BuildAccelerationStructuresError::DestroyedTlas(index));
        };
        let mut state = tlas.state.lock();
        if state.destroyed {
            return report(BuildAccelerationStructuresError::DestroyedTlas(index));
        }
        let raw = Arc::clone(&state.tlas);
        let lowest_unmodified = std::mem::take(&mut state.lowest_unmodified);
        packages.push(wgpu_core::ray_tracing::ArcTlasPackage {
            tlas: raw,
            instances: state.instances.clone(),
            lowest_unmodified,
        });
    }

    let buffer = |ptr: *const CanvasGPUBuffer| ptr.as_ref().map(|b| Arc::clone(&b.buffer));
    let entries = blases.iter().map(|entry| {
        let geometries = entry
            .geometries
            .iter()
            .zip(&entry.canvas.sizes)
            .map(move |(geometry, size)| wgpu_core::ray_tracing::BlasTriangleGeometry {
                size,
                // Checked non-null above.
                vertex_buffer: buffer(geometry.vertex_buffer).unwrap(),
                index_buffer: buffer(geometry.index_buffer),
                transform_buffer: buffer(geometry.transform_buffer),
                first_vertex: geometry.first_vertex,
                vertex_stride: geometry.vertex_stride,
                first_index: (!geometry.index_buffer.is_null()).then_some(geometry.first_index),
                transform_buffer_offset: (!geometry.transform_buffer.is_null())
                    .then_some(geometry.transform_buffer_offset),
            });
        wgpu_core::ray_tracing::BlasBuildEntry {
            blas: Arc::clone(&entry.blas),
            geometries: wgpu_core::ray_tracing::BlasGeometries::TriangleGeometries(Box::new(
                geometries,
            )),
        }
    });

    command_encoder
        .encoder
        .build_acceleration_structures(entries, packages);
}
