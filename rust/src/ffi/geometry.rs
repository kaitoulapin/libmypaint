// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::geometry::{self, Dab, DirectionalOffsets, Math, Motion, Point};
use crate::rng::BrushRng;

unsafe extern "C" {
    fn expf(value: f32) -> f32;
    fn atan2f(y: f32, x: f32) -> f32;
    fn sin(angle: f64) -> f64;
    fn cos(angle: f64) -> f64;
}

struct Libm;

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

/// # Safety
/// `settings` must point to an initialized Rust-compatible settings record.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_directional_offsets(
    settings: *const DirectionalOffsets,
    base_radius: f32,
) -> Point {
    geometry::directional_offsets::<Libm>(unsafe { &*settings }, base_radius)
}

/// # Safety
/// All four pointers must refer to their initialized types and be valid for
/// the call. The dab and the live generator require exclusive access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_prepare_dab_geometry(
    dab: *mut Dab,
    direction: *const DirectionalOffsets,
    motion: *const Motion,
    rng: *mut BrushRng,
    base_radius_log: f32,
) {
    let rng = unsafe { &mut *rng };
    geometry::prepare::<Libm>(
        unsafe { &mut *dab },
        unsafe { &*direction },
        unsafe { &*motion },
        base_radius_log,
        || rng.next_f64(),
    );
}
