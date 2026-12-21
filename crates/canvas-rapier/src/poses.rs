use crate::dynamics::RawRigidBodySet;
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
}
