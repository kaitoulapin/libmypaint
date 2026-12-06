// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::color;

unsafe extern "C" {
    fn floor(value: f64) -> f64;
}

#[inline]
fn floor_value(value: f64) -> f64 {
    unsafe { floor(value) }
}

// Read all three inputs before writing any output, as the legacy C symbols
// allow overlapping channel pointers.
#[inline]
unsafe fn convert(
    a: *mut f32,
    b: *mut f32,
    c: *mut f32,
    conversion: impl FnOnce([f32; 3]) -> [f32; 3],
) {
    let [x, y, z] = conversion(unsafe { [a.read(), b.read(), c.read()] });
    unsafe {
        a.write(x);
        b.write(y);
        c.write(z);
    }
}

/// # Safety
/// Each pointer must address an initialized, writable float and may alias the others.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hsv_to_rgb_float(h: *mut f32, s: *mut f32, v: *mut f32) {
    unsafe { convert(h, s, v, |hsv| color::hsv_to_rgb(hsv, floor_value)) };
}

/// # Safety
/// Each pointer must address an initialized, writable float and may alias the others.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rgb_to_hsv_float(r: *mut f32, g: *mut f32, b: *mut f32) {
    unsafe { convert(r, g, b, color::rgb_to_hsv) };
}

/// # Safety
/// Each pointer must address an initialized, writable float and may alias the others.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hsl_to_rgb_float(h: *mut f32, s: *mut f32, l: *mut f32) {
    unsafe { convert(h, s, l, |hsl| color::hsl_to_rgb(hsl, floor_value)) };
}

/// # Safety
/// Each pointer must address an initialized, writable float and may alias the others.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rgb_to_hsl_float(r: *mut f32, g: *mut f32, b: *mut f32) {
    unsafe { convert(r, g, b, color::rgb_to_hsl) };
}
