/// A C++ vector's or empty typed array's data() may be null, which a slice must never be.
#[inline]
pub fn ptr_into_slice<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
    if ptr.is_null() || len == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

#[inline]
pub fn ptr_into_slice_mut<'a, T>(ptr: *mut T, len: usize) -> &'a mut [T] {
    if ptr.is_null() || len == 0 {
        return &mut [];
    }
    unsafe { std::slice::from_raw_parts_mut(ptr, len) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_is_empty() {
        assert!(ptr_into_slice::<f32>(std::ptr::null(), 0).is_empty());
        assert!(ptr_into_slice_mut::<u8>(std::ptr::null_mut(), 0).is_empty());
    }

    #[test]
    fn reads_and_writes_through() {
        let mut values = [1u32, 2, 3];
        ptr_into_slice_mut(values.as_mut_ptr(), 3)[1] = 9;
        assert_eq!(ptr_into_slice(values.as_ptr(), 3), &[1, 9, 3]);
    }
}
