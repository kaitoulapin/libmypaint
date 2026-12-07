// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::geometry::{self, Math};
use crate::brush::spacing;

unsafe extern "C" {
    fn floor(value: f64) -> f64;
    fn expf(value: f32) -> f32;
    fn atan2f(y: f32, x: f32) -> f32;
    fn sin(angle: f64) -> f64;
    fn cos(angle: f64) -> f64;
    fn hypotf(x: f32, y: f32) -> f32;
    fn sqrt(value: f64) -> f64;
}

#[inline]
pub(super) fn floor_value(value: f64) -> f64 {
    unsafe { floor(value) }
}

#[cfg(target_arch = "x86_64")]
#[inline]
fn floor_modulo(value: f32) -> f32 {
    if value.abs() < geometry::INTEGRAL_MAGNITUDE {
        // This range is representable as i32. Use the native truncation
        // instruction and correct negative fractions to round downward.
        let whole = unsafe { value.to_int_unchecked::<i32>() } as f32;
        (whole - f32::from(u8::from(whole > value))).copysign(value)
    } else {
        value
    }
}

#[cfg(not(target_arch = "x86_64"))]
use geometry::floor_f32 as floor_modulo;

#[unsafe(no_mangle)]
pub extern "C" fn mod_arith(value: f32, period: f32) -> f32 {
    geometry::arithmetic_modulo(value, period, floor_modulo)
}

#[unsafe(no_mangle)]
pub extern "C" fn smallest_angular_difference(from: f32, to: f32) -> f32 {
    geometry::angular_difference(from, to, |value| floor_value(f64::from(value)) as f32)
}

pub(super) struct Libm;

impl Math for Libm {
    #[inline]
    fn exp(value: f32) -> f32 {
        unsafe { expf(value) }
    }

    #[inline]
    fn atan2(y: f32, x: f32) -> f32 {
        unsafe { atan2f(y, x) }
    }

    #[inline]
    fn sin_cos(angle: f64) -> (f64, f64) {
        unsafe { (sin(angle), cos(angle)) }
    }
}

impl spacing::Math for Libm {
    #[inline]
    fn hypot(x: f32, y: f32) -> f32 {
        unsafe { hypotf(x, y) }
    }

    #[inline]
    fn sqrt(value: f64) -> f64 {
        unsafe { sqrt(value) }
    }
}
