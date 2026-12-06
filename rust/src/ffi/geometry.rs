// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::geometry::{self, Dab, DirectionalOffsets, Math, Motion, Point};
use crate::brush::spacing::{self, BaseRadius, Spacing};
use crate::brush::stroke::{StepOrigin, StrokeEvent, StrokeStep};
use crate::rng::BrushRng;
use core::ffi::{c_int, c_void};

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

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_brush_base_radius(radius_log: f32) -> BaseRadius {
    BaseRadius::new::<Libm>(radius_log)
}

/// # Safety
/// Both pointers must be valid for the call. The radius must be initialized
/// and exclusively accessible, and the spacing record must be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_count_dabs(
    spacing: *const Spacing,
    actual_radius: *mut f32,
    x: f32,
    y: f32,
    seconds: f32,
    base_radius: f32,
) -> f32 {
    let spacing = unsafe { &*spacing };
    let actual_radius = unsafe { &mut *actual_radius };
    spacing.count_to::<Libm>(Point { x, y }, seconds, base_radius, actual_radius)
}

/// # Safety
/// The origin and event must be initialized. All pointers must be valid for
/// the call, with exclusive access to the initialized radius and partial dab
/// count and to the output storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_next_stroke_step(
    origin: *const StepOrigin,
    target: *const StrokeEvent,
    seconds_left: f64,
    base_radius: f32,
    actual_radius: *mut f32,
    partial_dabs: *mut f32,
    step: *mut StrokeStep,
) -> c_int {
    let (draw, next) = unsafe { &*origin }.next_step::<Libm>(
        unsafe { &*target },
        seconds_left,
        base_radius,
        unsafe { &mut *actual_radius },
        unsafe { &mut *partial_dabs },
    );
    unsafe { step.write(next) };
    c_int::from(draw)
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

type DrawDab = unsafe extern "C" fn(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    red: f32,
    green: f32,
    blue: f32,
    opacity: f32,
    hardness: f32,
    softness: f32,
    eraser_alpha: f32,
    ratio: f32,
    angle: f32,
    lock_alpha: f32,
    colorize: f32,
    posterize: f32,
    posterize_num: f32,
    paint: f32,
) -> c_int;

#[repr(C)]
pub struct DabDrawContext {
    surface: *mut c_void,
    draw: DrawDab,
    min_fadeout: f32,
    snap: f32,
}

/// # Safety
/// `context` must point to initialized settings and a live drawing callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_finalize_and_draw_dab(
    context: *const DabDrawContext,
    x: f32,
    y: f32,
    radius: f32,
    red: f32,
    green: f32,
    blue: f32,
    opacity: f32,
    hardness: f32,
    softness: f32,
    eraser_alpha: f32,
    ratio: f32,
    angle: f32,
    lock_alpha: f32,
    colorize: f32,
    posterize: f32,
    posterize_num: f32,
    paint: f32,
) -> c_int {
    let &DabDrawContext {
        surface,
        draw,
        min_fadeout,
        snap,
    } = unsafe { &*context };
    let mut dab = Dab {
        position: Point { x, y },
        radius,
        opacity,
    };
    let edge = geometry::finalize(&mut dab, hardness, softness, min_fadeout, snap);
    unsafe {
        draw(
            surface,
            dab.position.x,
            dab.position.y,
            dab.radius,
            red,
            green,
            blue,
            opacity,
            edge.hardness,
            edge.softness,
            eraser_alpha,
            ratio,
            angle,
            lock_alpha,
            colorize,
            posterize,
            posterize_num,
            paint,
        )
    }
}
