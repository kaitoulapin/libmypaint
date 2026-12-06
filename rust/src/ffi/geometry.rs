// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::geometry::Math;
use crate::brush::spacing;

unsafe extern "C" {
    fn expf(value: f32) -> f32;
    fn atan2f(y: f32, x: f32) -> f32;
    fn sin(angle: f64) -> f64;
    fn cos(angle: f64) -> f64;
    fn hypotf(x: f32, y: f32) -> f32;
    fn sqrt(value: f64) -> f64;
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
