const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_FLOAT: u32 = 0x1406;
const GL_HALF_FLOAT: u32 = 0x140B;
const GL_HALF_FLOAT_OES: u32 = 0x8D61;
const GL_UNSIGNED_SHORT_5_6_5: u32 = 0x8363;
const GL_UNSIGNED_SHORT_4_4_4_4: u32 = 0x8033;
const GL_UNSIGNED_SHORT_5_5_5_1: u32 = 0x8034;
const GL_LUMINANCE: u32 = 0x1909;
const GL_ALPHA: u32 = 0x1906;
const GL_LUMINANCE_ALPHA: u32 = 0x190A;
const GL_RGB: u32 = 0x1907;
const GL_RGBA: u32 = 0x1908;

pub enum GLImageAssetBytesType {
    RGB,
    RGBA8,
    Luminance,
    Alpha,
    None,
}

pub fn get_image_asset_bytes_type(format: i32, image_type: i32) -> GLImageAssetBytesType {
    match (format as u32, image_type as u32) {
        (GL_RGB, GL_UNSIGNED_BYTE)
        | (GL_RGB, GL_UNSIGNED_SHORT_5_6_5)
        | (GL_RGBA, GL_UNSIGNED_BYTE)
        | (GL_RGBA, GL_UNSIGNED_SHORT_4_4_4_4)
        | (GL_RGBA, GL_UNSIGNED_SHORT_5_5_5_1) => GLImageAssetBytesType::RGBA8,
        (GL_LUMINANCE, GL_UNSIGNED_BYTE) | (GL_LUMINANCE_ALPHA, GL_UNSIGNED_BYTE) => {
            GLImageAssetBytesType::Luminance
        }
        (GL_ALPHA, GL_UNSIGNED_BYTE) => GLImageAssetBytesType::Alpha,
        _ => GLImageAssetBytesType::None,
    }
}

#[allow(unused)]
pub fn flip_in_place_3d(
    pixels: *mut u8,
    length: usize,
    bytes_per_row: usize,
    height: usize,
    depth: usize,
) {
    let slice_size = bytes_per_row * height;
    unsafe {
        for d in 0..depth {
            let data = pixels.add(d * slice_size);
            let remaining = length.saturating_sub(d * slice_size).min(slice_size);
            flip_in_place(data, remaining, bytes_per_row, height);
        }
    }
}

#[allow(unused)]
pub fn flip_in_place(pixels: *mut u8, length: usize, bytes_per_row: usize, height: usize) {
    let mut slice = unsafe { std::slice::from_raw_parts_mut(pixels, length) };
    flip_pixels(slice, height)
}

#[allow(unused)]
pub fn flip_in_place_integer(pixels: *mut u32, length: usize, bytes_per_row: usize, height: usize) {
    let mut slice = unsafe { std::slice::from_raw_parts_mut(pixels, length) };
    flip_pixels(slice, height)
}

fn flip_pixels<T>(pixels: &mut [T], rows: usize) {
    let row = pixels.len().checked_div(rows).unwrap_or(0);
    if row == 0 {
        return;
    }
    let (top, rest) = pixels[..row * rows].split_at_mut(row * (rows / 2));
    for (a, b) in top
        .chunks_exact_mut(row)
        .zip(rest.chunks_exact_mut(row).rev())
    {
        a.swap_with_slice(b);
    }
}

pub fn bytes_per_pixel(pixel_type: u32, format: u32) -> u32 {
    let bytes_per_component = match pixel_type {
        GL_UNSIGNED_BYTE | gl_bindings::BYTE => 1,
        gl_bindings::SHORT | gl_bindings::UNSIGNED_SHORT => 2,
        gl_bindings::INT | gl_bindings::UNSIGNED_INT => 4,
        GL_FLOAT => 4,
        GL_HALF_FLOAT | GL_HALF_FLOAT_OES => 2,
        GL_UNSIGNED_SHORT_5_6_5 | GL_UNSIGNED_SHORT_4_4_4_4 | GL_UNSIGNED_SHORT_5_5_5_1 => 2,
        // Packed: the whole pixel.
        gl_bindings::UNSIGNED_INT_10F_11F_11F_REV
        | gl_bindings::UNSIGNED_INT_2_10_10_10_REV
        | gl_bindings::UNSIGNED_INT_24_8 => 4,
        _ => 4,
    };

    match format {
        gl_bindings::RED | gl_bindings::RED_INTEGER => bytes_per_component, // Only one component for GL_RED and GL_RED_INTEGER
        gl_bindings::RG => 2 * bytes_per_component, // Two components (red and green) for GL_RG
        gl_bindings::RG_INTEGER => 2 * bytes_per_component, // Two components for GL_RG_INTEGER
        GL_RGB => match pixel_type {
            GL_UNSIGNED_BYTE => 3 * bytes_per_component, // 3 components for GL_RGB with GL_UNSIGNED_BYTE
            GL_UNSIGNED_SHORT_5_6_5 => 2,                // Special case for RGB 565 format
            gl_bindings::UNSIGNED_INT_10F_11F_11F_REV => 4, // Special case for RGB 10F 11F 11F format
            _ => 3 * bytes_per_component,
        },
        gl_bindings::RGB_INTEGER => 3 * bytes_per_component, // Three components for GL_RGB_INTEGER
        GL_RGBA => match pixel_type {
            GL_UNSIGNED_SHORT_4_4_4_4 | GL_UNSIGNED_SHORT_5_5_5_1 => 2, // 16-bit RGBA formats
            gl_bindings::UNSIGNED_INT_2_10_10_10_REV => 4, // RGBA 2_10_10_10 format (32 bits)
            _ => 4 * bytes_per_component,
        },
        gl_bindings::RGBA_INTEGER => 4 * bytes_per_component, // Four components for GL_RGBA_INTEGER
        GL_LUMINANCE | GL_ALPHA => 1 * bytes_per_component,
        GL_LUMINANCE_ALPHA => 2 * bytes_per_component,
        gl_bindings::DEPTH_COMPONENT => 4, // Typically 32 bits for depth
        gl_bindings::DEPTH_STENCIL => 4,   // 32 bits for depth and stencil
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::flip_pixels;

    #[test]
    fn flips_even_and_odd_heights() {
        let mut even = [1u8, 2, 3, 4, 5, 6, 7, 8];
        flip_pixels(&mut even, 4);
        assert_eq!(even, [7, 8, 5, 6, 3, 4, 1, 2]);

        let mut odd = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
        flip_pixels(&mut odd, 3);
        assert_eq!(odd, [7, 8, 9, 4, 5, 6, 1, 2, 3]);
    }

    #[test]
    fn leaves_one_row_and_empty_buffers() {
        let mut one = [1u8, 2, 3];
        flip_pixels(&mut one, 1);
        assert_eq!(one, [1, 2, 3]);
        flip_pixels::<u8>(&mut [], 0);
        flip_pixels::<u8>(&mut [], 4);
    }
}
