// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::smudge::{self, Rgba};
use core::{ffi::c_int, ptr};

unsafe extern "C" {
    fn powf(base: f32, exponent: f32) -> f32;
}

#[inline]
pub(super) fn power(base: f32, exponent: f32) -> f32 {
    unsafe { powf(base, exponent) }
}

/// # Safety
/// `bucket` addresses the four initialized smudge color channels. The output
/// pointers must be initialized and writable and may alias as in the C ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn apply_smudge(
    bucket: *const f32,
    amount: f32,
    legacy: c_int,
    paint: f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
) -> f32 {
    let factor = smudge::dab_factor(amount);
    let alpha = smudge::dab_alpha(unsafe { bucket.add(3).read() }, factor);
    if alpha > 0.0 && legacy != 0 {
        // The legacy symbol observes earlier writes when the outputs alias.
        for (i, out) in [r, g, b].into_iter().enumerate() {
            unsafe {
                out.write(smudge::legacy_channel(
                    out.read(),
                    bucket.add(i).read(),
                    factor,
                    alpha,
                ));
            }
        }
    } else if alpha > 0.0 {
        unsafe { apply_pigment(bucket, factor, paint, r, g, b) };
    } else {
        // The original eraser-only path uses red for debugging.
        unsafe {
            r.write(1.0);
            g.write(0.0);
            b.write(0.0);
        }
    }
    alpha
}

// Keep the libm call frame out of the legacy and eraser-only paths.
#[inline(never)]
unsafe fn apply_pigment(
    bucket: *const f32,
    factor: f32,
    paint: f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
) {
    let previous = unsafe { bucket.cast::<Rgba>().read() };
    let brush = unsafe { [r.read(), g.read(), b.read(), 1.0] };
    let [red, green, blue, _] = smudge::mix_colors(previous, brush, factor, paint, power);
    unsafe {
        r.write(red);
        g.write(green);
        b.write(blue);
    }
}

/// # Safety
/// `a`, `b`, and `result` address four initialized floats. The caller must
/// serialize access to the legacy result buffer. Either input may alias it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mix_colors_into(
    a: *const f32,
    b: *const f32,
    factor: f32,
    paint: f32,
    result: *mut f32,
) {
    // Preserve the old API's buffer lifetime, including chained calls with
    // the prior result as an input. The brush engine uses the value API.
    let alpha = unsafe { smudge::mix_alpha(a.add(3).read(), b.add(3).read(), factor) };
    unsafe { result.add(3).write(alpha) };
    if paint > 0.0 {
        let a = unsafe { a.cast::<Rgba>().read() };
        let b = unsafe { b.cast::<Rgba>().read() };
        let rgb = smudge::mix_spectral(a, b, factor, power);
        unsafe { ptr::copy_nonoverlapping(rgb.as_ptr(), result, rgb.len()) };
    }
    if paint < 1.0 {
        for i in 0..3 {
            let value = unsafe {
                smudge::mix_channel(
                    a.add(i).read(),
                    b.add(i).read(),
                    result.add(i).read(),
                    factor,
                    paint,
                )
            };
            unsafe { result.add(i).write(value) };
        }
    }
}
