// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Run brush events and release Rust borrows before invoking surface callbacks.

use super::dynamics::BrushState;
use super::geometry::Libm;
use super::{
    dab::mypaint_draw_brush_dab,
    surface::{DrawDab, GetColor},
};
use crate::brush::dynamics::CursorEvent;
use crate::brush::geometry::Point;
use crate::brush::indices::state;
use crate::brush::stroke::{PaintResult, StrokeEvent, TiltMath, tablet_input};
use core::ffi::{c_char, c_int, c_void};

unsafe extern "C" {
    fn atan2(y: f64, x: f64) -> f64;
    fn hypot(x: f64, y: f64) -> f64;
    fn printf(format: *const c_char, ...) -> c_int;
}

impl TiltMath for Libm {
    fn atan2(y: f64, x: f64) -> f64 {
        unsafe { atan2(y, x) }
    }

    fn hypot(x: f64, y: f64) -> f64 {
        unsafe { hypot(x, y) }
    }
}

#[derive(Clone, Copy)]
struct SurfaceCallbacks {
    surface: *mut c_void,
    get_color: GetColor,
    draw: *const Option<DrawDab>,
    linear: c_int,
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_stroke_to(
    owner: *mut BrushState,
    surface: *mut c_void,
    get_color: GetColor,
    draw: *const Option<DrawDab>,
    x: f32,
    y: f32,
    pressure: f32,
    x_tilt: f32,
    y_tilt: f32,
    seconds: f64,
    zoom: f32,
    rotation: f32,
    barrel_rotation: f32,
    linear: c_int,
) -> c_int {
    let callbacks = SurfaceCallbacks {
        surface,
        get_color,
        draw,
        linear,
    };
    let event = StrokeEvent {
        position: Point { x, y },
        input: tablet_input::<Libm>(
            pressure,
            Point {
                x: x_tilt,
                y: y_tilt,
            },
            barrel_rotation,
        ),
    };
    c_int::from(unsafe { stroke_to(owner, callbacks, event, seconds, zoom, rotation) })
}

/// Both pointers must remain live. Borrow the brush only while performing
/// internal calculations so get_color and draw_dab can reenter the C API.
unsafe fn stroke_to(
    owner: *mut BrushState,
    surface: SurfaceCallbacks,
    mut event: StrokeEvent,
    mut seconds: f64,
    mut zoom: f32,
    mut rotation: f32,
) -> bool {
    let Point { x, y } = event.position;
    if event.input.pressure <= 0.0 {
        event.input.pressure = 0.0;
    }
    if !x.is_finite() || !y.is_finite() || x.abs() > 1e10 || y.abs() > 1e10 {
        unsafe {
            printf(
                c"Warning: ignoring brush::stroke_to with insane inputs (x = %f, y = %f)\n"
                    .as_ptr(),
                f64::from(x),
                f64::from(y),
            )
        };
        event.position = Point { x: 0.0, y: 0.0 };
        event.input.pressure = 0.0;
        event.input.barrel_rotation = 0.0;
        zoom = 0.0;
        rotation = 0.0;
    }
    debug_assert!(event.position.x.abs() < 1e8 && event.position.y.abs() < 1e8);

    const MIN_TIME: f64 = 0.0001;
    if seconds < 0.0 {
        unsafe {
            printf(
                c"Time jumped backwards by dtime=%f seconds!\n".as_ptr(),
                seconds,
            )
        };
    }
    if seconds <= 0.0 {
        seconds = MIN_TIME;
    }

    if seconds > 0.100
        && event.input.pressure != 0.0
        && unsafe { (*owner).dynamics.states[state::PRESSURE] } == 0.0
    {
        // Fill the gap before pressure appeared on tablets that omit hover events.
        let hover = StrokeEvent {
            position: event.position,
            input: tablet_input::<Libm>(0.0, Point { x: 90.0, y: 0.0 }, 0.0),
        };
        unsafe { stroke_to(owner, surface, hover, seconds - MIN_TIME, zoom, rotation) };
        seconds = MIN_TIME;
    }

    let (mut partial_dabs, mut seconds_left) = {
        let brush = unsafe { &mut *owner };
        let mut cursor = CursorEvent {
            seconds,
            position: event.position,
        };
        if !brush.dynamics.move_cursor::<Libm>(
            &mut cursor,
            brush.stroke.reset_requested,
            &mut brush.rng,
        ) {
            return false;
        }
        seconds = cursor.seconds;
        event.position = cursor.position;
        if seconds > 5.0 || brush.stroke.reset_requested {
            brush.reset_drawing_state();
            brush.stroke.reset_cursor(
                &mut brush.dynamics,
                &mut brush.rng,
                event.position,
                event.input.pressure,
            );
            return true;
        }
        (brush.dynamics.states[state::PARTIAL_DABS], seconds)
    };

    let mut painted = PaintResult::default();
    let pressure_delta = loop {
        let (draw, step) = {
            let brush = unsafe { &mut *owner };
            let (draw, step) =
                brush
                    .dynamics
                    .next_step::<Libm>(&event, seconds_left, &mut partial_dabs);
            // Apply even the final step, which advances dynamics without making a dab.
            brush.apply_step(&step, zoom, rotation);
            if draw {
                brush.dynamics.states[state::FLIP] *= -1.0;
            }
            (draw, step)
        };
        if !draw {
            break step.input_delta.pressure;
        }
        let painted_now = unsafe {
            mypaint_draw_brush_dab(
                owner,
                surface.surface,
                surface.get_color,
                surface.draw,
                surface.linear,
            )
        };
        painted.record(painted_now != 0);
        let brush = unsafe { &mut *owner };
        brush.stroke.random = brush.rng.next_f64();
        seconds_left -= f64::from(step.seconds);
    };

    let brush = unsafe { &mut *owner };
    brush.dynamics.states[state::PARTIAL_DABS] = partial_dabs;
    brush
        .stroke
        .finish_event(painted, seconds, event.input.pressure, pressure_delta)
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_stroke_get_painting_time(owner: *const BrushState) -> f64 {
    unsafe { (*owner).stroke.painting_seconds() }
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_stroke_set_print_inputs(owner: *mut BrushState, enabled: c_int) {
    unsafe { (*owner).stroke.print_inputs = enabled != 0 };
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_stroke_request_reset(owner: *mut BrushState) {
    unsafe { (*owner).stroke.reset_requested = true };
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_stroke_start(owner: *mut BrushState) {
    unsafe { (*owner).stroke.new_stroke() };
}
