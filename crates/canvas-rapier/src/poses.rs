use crate::dynamics::RawRigidBodySet;
use rapier::dynamics::RigidBodyHandle;
use wasm_bindgen::prelude::*;

#[cfg(feature = "dim3")]
pub const POSE_STRIDE: usize = 8;
#[cfg(feature = "dim2")]
pub const POSE_STRIDE: usize = 4;

#[wasm_bindgen]
impl RawRigidBodySet {
    /// Returns the slots needed; writes nothing when `out` is smaller.
    pub fn writePoses(&self, out: &js_sys::Float32Array) -> u32 {
        let slots = self.0.iter().map(|(h, _)| h.into_raw_parts().0 + 1).max().unwrap_or(0);
        let len = out.length() as usize;
        if len < slots as usize * POSE_STRIDE {
            return slots;
        }
        // SAFETY: `out` is a view of `len` floats, valid for this call.
        let out = unsafe { std::slice::from_raw_parts_mut(out.as_slice().as_ptr() as *mut f32, len) };
        out.fill(0.0);
        for (handle, body) in self.0.iter() {
            let (index, generation) = handle.into_raw_parts();
            let slot = &mut out[index as usize * POSE_STRIDE..][..POSE_STRIDE];
            let pos = body.position();
            let t = pos.translation.vector;
            #[cfg(feature = "dim3")]
            {
                let r = pos.rotation.into_inner();
                slot[..7].copy_from_slice(&[t.x, t.y, t.z, r.i, r.j, r.k, r.w]);
            }
            #[cfg(feature = "dim2")]
            slot[..3].copy_from_slice(&[t.x, t.y, pos.rotation.angle()]);
            slot[POSE_STRIDE - 1] = f32::from_bits(generation.wrapping_add(1));
        }
        slots
    }

    /// Column-major 4x4 matrices of the bodies in `handles` (index and generation of each), with one
    /// or three `scales` per body, or none. Bodies that are gone are skipped. Returns how many changed.
    pub fn writeMatrices(&self, handles: Vec<u32>, out: &js_sys::Float32Array, scales: &js_sys::Float32Array) -> u32 {
        let count = handles.len() / 2;
        let scales = scales.as_slice();
        let len = out.length() as usize;
        assert!(len / 16 >= count, "writeMatrices: `out` is too small");
        // SAFETY: `out` is a view of `len` floats, valid for this call.
        let out = unsafe { std::slice::from_raw_parts_mut(out.as_slice().as_ptr() as *mut f32, len) };
        let mut changed = 0;
        for (i, (handle, slot)) in handles.chunks_exact(2).zip(out.chunks_exact_mut(16)).enumerate() {
            let Some(body) = self.0.get(RigidBodyHandle::from_raw_parts(handle[0], handle[1])) else {
                continue;
            };
            let s = match scales.len() {
                0 => [1.0; 3],
                n if n == count => [scales[i]; 3],
                _ => [scales[i * 3], scales[i * 3 + 1], scales[i * 3 + 2]],
            };
            let t = body.position().translation.vector;
            let r = body.position().rotation.to_rotation_matrix();
            #[cfg(feature = "dim3")]
            let matrix = [
                r[(0, 0)] * s[0], r[(1, 0)] * s[0], r[(2, 0)] * s[0], 0.0,
                r[(0, 1)] * s[1], r[(1, 1)] * s[1], r[(2, 1)] * s[1], 0.0,
                r[(0, 2)] * s[2], r[(1, 2)] * s[2], r[(2, 2)] * s[2], 0.0,
                t.x, t.y, t.z, 1.0,
            ];
            // z stays what the caller set, for layers.
            #[cfg(feature = "dim2")]
            let matrix = [
                r[(0, 0)] * s[0], r[(1, 0)] * s[0], 0.0, 0.0,
                r[(0, 1)] * s[1], r[(1, 1)] * s[1], 0.0, 0.0,
                0.0, 0.0, s[2], 0.0,
                t.x, t.y, slot[14], 1.0,
            ];
            if slot != matrix {
                slot.copy_from_slice(&matrix);
                changed += 1;
            }
        }
        changed
    }
}
