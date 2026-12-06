// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::color;
use core::ffi::c_int;

unsafe extern "C" {
    fn floor(value: f64) -> f64;
    fn powf(value: f32, exponent: f32) -> f32;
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

#[repr(C)]
pub struct Rgb {
    red: f32,
    green: f32,
    blue: f32,
}

impl From<[f32; 3]> for Rgb {
    fn from([red, green, blue]: [f32; 3]) -> Self {
        Self { red, green, blue }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_brush_base_color(hue: f32, saturation: f32, value: f32) -> Rgb {
    color::hsv_to_rgb([hue, saturation, value], floor_value).into()
}

/// # Safety
/// Each pointer must address an initialized, writable RGB channel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_apply_color_dynamics(
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    linear: c_int,
    use_hsv: c_int,
    use_hsl: c_int,
    hue: f32,
    hsv_saturation: f32,
    value: f32,
    lightness: f32,
    hsl_saturation: f32,
) {
    let hsv = (use_hsv != 0).then_some([hue, hsv_saturation, value]);
    let hsl = (use_hsl != 0).then_some([lightness, hsl_saturation]);
    unsafe {
        convert(r, g, b, |rgb| {
            color::adjust(
                rgb,
                hsv,
                hsl,
                linear != 0,
                floor_value,
                |channel, exponent| powf(channel, exponent),
            )
        })
    };
}
