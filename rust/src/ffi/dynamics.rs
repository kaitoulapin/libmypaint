// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Private exchange of brush events and state with the C rendering loop.

use super::geometry::Libm;
use super::mapping::{MyPaintMapping, mypaint_mapping_calculate_many};
use crate::brush::dynamics::{self, CursorEvent, Dynamics};
use crate::brush::geometry::Point;
use crate::brush::indices::{input, setting, state};
use crate::brush::stroke::{StrokeEvent, StrokeStep};
use crate::rng::BrushRng;
use core::{
    ffi::{c_char, c_int, c_void},
    mem, ptr,
};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn floor(value: f64) -> f64;
    fn log(value: f64) -> f64;
    fn logf(value: f32) -> f32;
    fn fmodf(value: f32, period: f32) -> f32;
    fn printf(format: *const c_char, ...) -> c_int;
}

impl dynamics::Math for Libm {
    #[inline]
    fn floor(x: f64) -> f64 {
        unsafe { floor(x) }
    }

    #[inline]
    fn log(x: f64) -> f64 {
        unsafe { log(x) }
    }

    #[inline]
    fn logf(x: f32) -> f32 {
        unsafe { logf(x) }
    }

    #[inline]
    fn fmodf(x: f32, period: f32) -> f32 {
        unsafe { fmodf(x, period) }
    }
}

/// The views live as long as their owner. C may use them between calls,
/// including in a drawing callback, when Rust holds no references to them.
#[repr(C)]
pub struct StateView {
    owner: *mut Dynamics,
    states: *mut f32,
    settings: *const f32,
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_dynamics_new(
    state_count: usize,
    setting_count: usize,
    input_count: usize,
) -> StateView {
    let owner = if (state_count, setting_count, input_count)
        == (state::COUNT, setting::COUNT, input::COUNT)
    {
        unsafe { malloc(mem::size_of::<Dynamics>()) }.cast::<Dynamics>()
    } else {
        ptr::null_mut()
    };
    if owner.is_null() {
        return StateView {
            owner,
            states: ptr::null_mut(),
            settings: ptr::null(),
        };
    }
    unsafe {
        owner.write(Dynamics::new::<Libm>());
        StateView {
            owner,
            states: ptr::addr_of_mut!((*owner).states).cast(),
            settings: ptr::addr_of!((*owner).settings).cast(),
        }
    }
}

/// All calls on a live brush require exclusive access to its state for
/// their duration. No view may be used after freeing the brush.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_free(owner: *mut Dynamics) {
    unsafe {
        ptr::drop_in_place(owner);
        free(owner.cast());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_reset(owner: *mut Dynamics) {
    unsafe { &mut *owner }.reset();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_base_changed(
    owner: *mut Dynamics,
    setting: usize,
    value: f32,
) {
    unsafe { &mut *owner }.base_changed::<Libm>(setting, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_move_cursor(
    owner: *mut Dynamics,
    event: *mut CursorEvent,
    reset: c_int,
    rng: *mut BrushRng,
) -> c_int {
    let state = unsafe { &mut *owner };
    c_int::from(state.move_cursor::<Libm>(unsafe { &mut *event }, reset != 0, unsafe { &mut *rng }))
}

#[repr(C)]
pub struct StepContext {
    mappings: *const *const MyPaintMapping,
    random: f64,
    zoom: f32,
    rotation: f32,
    print_inputs: c_int,
}

#[repr(C)]
pub struct AdvanceResult {
    seconds: f32,
    pressure_delta: f32,
    draw: c_int,
}

#[inline]
fn print_inputs(inputs: &[f32; input::COUNT], rotation: f32, dab_angle: f32) {
    unsafe {
        printf(
            c"press=% 4.3f, speed1=% 4.4f\tspeed2=% 4.4f\tstroke=% 4.3f\tcustom=% 4.3f\tviewzoom=% 4.3f\tviewrotation=% 4.3f\tasc=% 4.3f\tdir=% 4.3f\tdec=% 4.3f\tdabang=% 4.3f\txtilt=% 4.3f\tytilt=% 4.3fattack=% 4.3f\n".as_ptr(),
            f64::from(inputs[input::PRESSURE]),
            f64::from(inputs[input::SPEED1]),
            f64::from(inputs[input::SPEED2]),
            f64::from(inputs[input::STROKE]),
            f64::from(inputs[input::CUSTOM]),
            f64::from(inputs[input::VIEWZOOM]),
            f64::from(rotation),
            f64::from(inputs[input::TILT_ASCENSION]),
            f64::from(inputs[input::DIRECTION]),
            f64::from(inputs[input::TILT_DECLINATION]),
            f64::from(dab_angle),
            f64::from(inputs[input::TILT_DECLINATIONX]),
            f64::from(inputs[input::TILT_DECLINATIONY]),
            f64::from(inputs[input::ATTACK_ANGLE]),
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_print_inputs(
    inputs: *const [f32; input::COUNT],
    rotation: f32,
    dab_angle: f32,
) {
    print_inputs(unsafe { &*inputs }, rotation, dab_angle);
}

// The C brush owns the mappings. They remain initialized and unchanged until
// the step returns, after which rendering can invoke user callbacks.
#[inline]
unsafe fn apply_step(owner: &mut Dynamics, step: &StrokeStep, context: &StepContext) {
    if step.seconds < 0.0 {
        unsafe { printf(c"Time is running backwards!\n".as_ptr()) };
    }
    owner.apply_step::<Libm>(
        step,
        context.zoom,
        context.rotation,
        context.random,
        |inputs, values| unsafe {
            mypaint_mapping_calculate_many(
                context.mappings,
                values.as_mut_ptr().cast(),
                setting::COUNT,
                inputs.as_ptr(),
            );
            [setting::OFFSET_BY_SPEED_SLOWNESS, setting::DIRECTION_FILTER].map(|index| {
                let mapping = *context.mappings.add(index);
                (*mapping).inputs_used == 0
            })
        },
        |inputs, rotation, dab_angle| {
            if context.print_inputs != 0 {
                print_inputs(inputs, rotation, dab_angle);
            }
        },
    );
}

/// The event, context and partial dab count must be initialized. The owner
/// and partial dab count must be disjoint and exclusively accessible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_advance(
    owner: *mut Dynamics,
    event: *const StrokeEvent,
    seconds_left: f64,
    partial_dabs: *mut f32,
    context: *const StepContext,
) -> AdvanceResult {
    let owner = unsafe { &mut *owner };
    let (draw, step) = owner.next_step::<Libm>(unsafe { &*event }, seconds_left, unsafe {
        &mut *partial_dabs
    });
    unsafe { apply_step(owner, &step, &*context) };
    AdvanceResult {
        seconds: step.seconds,
        pressure_delta: step.input_delta.pressure,
        draw: c_int::from(draw),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_update(
    owner: *mut Dynamics,
    step: *const StrokeStep,
    context: *const StepContext,
) {
    unsafe { apply_step(&mut *owner, &*step, &*context) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_count(
    owner: *mut Dynamics,
    x: f32,
    y: f32,
    seconds: f32,
) -> f32 {
    unsafe { &mut *owner }.count_dabs::<Libm>(Point { x, y }, seconds)
}
