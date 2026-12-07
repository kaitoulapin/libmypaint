// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2007-2014 Martin Renold <martinxyz@gmx.ch> et al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use super::tiled_surface::mypaint_tiled_surface_layout as layout;
use crate::surface::dab_mask::{self, Dab};
use core::f64::consts::PI;
#[cfg(not(target_os = "linux"))]
use {super::geometry::Libm, crate::brush::geometry::Math};

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn sincos(angle: f64, sin: *mut f64, cos: *mut f64);
}

#[inline]
pub(super) fn dab_axis(angle: f32) -> [f32; 2] {
    if angle == 0.0 {
        return [1.0, angle];
    }
    // Match the original f32 rotation before calling the platform's libm.
    let radians = f64::from((f64::from(angle / 360.0 * 2.0) * PI) as f32);
    #[cfg(target_os = "linux")]
    let (sin, cos) = {
        let (mut sin, mut cos) = (0.0, 0.0);
        unsafe { sincos(radians, &mut sin, &mut cos) };
        (sin, cos)
    };
    #[cfg(not(target_os = "linux"))]
    let (sin, cos) = Libm::sin_cos(radians);
    [cos as f32, sin as f32]
}

/// # Safety
/// `mask` must be aligned and writable through the encoded mask's terminator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn render_dab_mask(
    mask: *mut u16,
    x: f32,
    y: f32,
    radius: f32,
    hardness: f32,
    softness: f32,
    aspect_ratio: f32,
    angle: f32,
) {
    debug_assert!(hardness > 0.0 || hardness.is_nan());
    let [cos, sin] = dab_axis(angle);
    unsafe {
        mypaint_render_dab_mask(
            mask,
            layout.tile_size,
            x,
            y,
            radius,
            hardness,
            softness,
            aspect_ratio,
            cos,
            sin,
        );
    }
}

/// # Safety
/// `mask` must be aligned and writable through the encoded mask's terminator.
/// A tile buffer of `tile_size * (tile_size + 2)` words suffices.
#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_render_dab_mask(
    mask: *mut u16,
    tile_size: core::ffi::c_int,
    x: f32,
    y: f32,
    radius: f32,
    hardness: f32,
    softness: f32,
    aspect_ratio: f32,
    cos: f32,
    sin: f32,
) -> usize {
    let dab = Dab {
        center: [x, y],
        radius,
        hardness,
        softness,
        aspect_ratio,
        axis: [cos, sin],
    };
    let mut len = 0;
    dab_mask::render(dab, tile_size, |words| {
        // The legacy ABI permits storage for only the words actually written.
        unsafe {
            mask.add(len)
                .copy_from_nonoverlapping(words.as_ptr(), words.len())
        };
        len += words.len();
    });
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_dab_only_requires_two_writable_words() {
        let mut terminator = [42; 2];
        let len = unsafe {
            mypaint_render_dab_mask(
                terminator.as_mut_ptr(),
                64,
                -40.0,
                -20.0,
                1.5,
                1.0,
                0.0,
                1.0,
                1.0,
                0.0,
            )
        };
        assert_eq!((len, terminator), (2, [0, 0]));
    }
}
