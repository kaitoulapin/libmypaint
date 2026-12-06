// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Private exchange of brush events and state with the C rendering loop.

use super::geometry::Libm;
use super::mapping::{self, BrushSettings};
use crate::brush::dab::{BUCKET_WORDS, DabState};
use crate::brush::dynamics::{self, CursorEvent, Dynamics};
use crate::brush::geometry::Point;
use crate::brush::indices::{input, setting, state};
use crate::brush::stroke::{StrokeEvent, StrokeStep};
use crate::rng::BrushRng;
use core::{
    ffi::{c_char, c_int, c_void},
    mem, ptr, slice,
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

/// Owns the brush simulation and the renderer's bucket allocation. A C
/// callback may use the same owner once all Rust borrows have ended.
pub struct BrushState {
    pub(super) dynamics: Dynamics,
    pub(super) dab: DabState,
    pub(super) mappings: BrushSettings,
    pub(super) buckets: *mut f32,
    pub(super) bucket_words: usize,
}

impl BrushState {
    pub(super) fn dab_parts(&mut self) -> (&mut Dynamics, &mut DabState, &mut [f32]) {
        // The constructor allocates and initializes the disjoint bucket buffer.
        let buckets = unsafe { slice::from_raw_parts_mut(self.buckets, self.bucket_words) };
        (&mut self.dynamics, &mut self.dab, buckets)
    }
}

/// C can use the state view when Rust holds no references to it.
#[repr(C)]
pub struct StateView {
    owner: *mut BrushState,
    states: *mut f32,
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_dynamics_new(
    state_count: usize,
    setting_count: usize,
    input_count: usize,
    bucket_count: c_int,
) -> StateView {
    let failure = StateView {
        owner: ptr::null_mut(),
        states: ptr::null_mut(),
    };
    if (state_count, setting_count, input_count) != (state::COUNT, setting::COUNT, input::COUNT) {
        return failure;
    }

    let count = bucket_count.max(0) as usize;
    let Ok(layout) = core::alloc::Layout::array::<[f32; BUCKET_WORDS]>(count) else {
        return failure;
    };
    let owner = unsafe { malloc(mem::size_of::<BrushState>()) }.cast::<BrushState>();
    if owner.is_null() {
        return failure;
    }
    let buckets = if count == 0 {
        ptr::NonNull::<f32>::dangling().as_ptr()
    } else {
        unsafe { malloc(layout.size()) }.cast::<f32>()
    };
    if buckets.is_null() {
        unsafe { free(owner.cast()) };
        return failure;
    }

    let bucket_words = count * BUCKET_WORDS;
    unsafe {
        buckets.write_bytes(0, bucket_words);
        owner.write(BrushState {
            dynamics: Dynamics::new::<Libm>(),
            dab: DabState::new(),
            mappings: BrushSettings::empty(),
            buckets,
            bucket_words,
        });
        StateView {
            owner,
            states: ptr::addr_of_mut!((*owner).dynamics.states).cast(),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_free(owner: *mut BrushState) {
    unsafe {
        if (*owner).bucket_words != 0 {
            free((*owner).buckets.cast());
        }
        ptr::drop_in_place(owner);
        free(owner.cast());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_reset(owner: *mut BrushState) {
    let (dynamics, dab, buckets) = unsafe { &mut *owner }.dab_parts();
    dynamics.reset();
    dab.reset(buckets);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_base_changed(
    owner: *mut BrushState,
    setting: usize,
    value: f32,
) {
    let owner = unsafe { &mut *owner };
    if let Some(base) = owner.mappings.bases.get_mut(setting) {
        *base = value;
        owner.dynamics.base_changed::<Libm>(setting, value);
        owner.dab.base_changed(setting, value);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_mapping_base(
    owner: *const BrushState,
    setting: usize,
) -> f32 {
    unsafe { &(*owner).mappings }
        .bases
        .get(setting)
        .copied()
        .unwrap_or(0.0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_mapping_set_n(
    owner: *mut BrushState,
    setting: usize,
    input: usize,
    len: c_int,
) {
    unsafe { &mut (*owner).mappings }.set_len(setting, input, len as usize, mapping::new_curves);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_mapping_get_n(
    owner: *const BrushState,
    setting: usize,
    input: usize,
) -> c_int {
    unsafe { &(*owner).mappings }
        .curve(setting, input)
        .map_or(0, |curve| curve.len() as c_int)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_mapping_input_count(
    owner: *const BrushState,
    setting: usize,
) -> c_int {
    unsafe { &(*owner).mappings }.input_count(setting) as c_int
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_mapping_set_point(
    owner: *mut BrushState,
    setting: usize,
    input: usize,
    index: usize,
    x: f32,
    y: f32,
) {
    mapping::set_brush_point(
        unsafe { &mut (*owner).mappings },
        setting,
        input,
        index,
        (x, y),
    );
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_mapping_get_point(
    owner: *const BrushState,
    setting: usize,
    input: usize,
    index: usize,
    x: *mut f32,
    y: *mut f32,
) {
    let point = unsafe { &(*owner).mappings }
        .curve(setting, input)
        .and_then(|curve| curve.point(index));
    unsafe { mapping::write_point(point, x, y) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_move_cursor(
    owner: *mut BrushState,
    event: *mut CursorEvent,
    reset: c_int,
    rng: *mut BrushRng,
) -> c_int {
    let dynamics = unsafe { &mut (*owner).dynamics };
    c_int::from(
        dynamics.move_cursor::<Libm>(unsafe { &mut *event }, reset != 0, unsafe { &mut *rng }),
    )
}

#[repr(C)]
pub struct StepContext {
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

#[inline]
fn apply_step(owner: &mut BrushState, step: &StrokeStep, context: &StepContext) {
    if step.seconds < 0.0 {
        unsafe { printf(c"Time is running backwards!\n".as_ptr()) };
    }
    let mappings = &owner.mappings;
    owner.dynamics.apply_step::<Libm>(
        step,
        context.zoom,
        context.rotation,
        context.random,
        |inputs, values| {
            mappings.evaluate(inputs, values);
            [setting::OFFSET_BY_SPEED_SLOWNESS, setting::DIRECTION_FILTER]
                .map(|index| mappings.is_constant(index))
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
    owner: *mut BrushState,
    event: *const StrokeEvent,
    seconds_left: f64,
    partial_dabs: *mut f32,
    context: *const StepContext,
) -> AdvanceResult {
    let owner = unsafe { &mut *owner };
    let (draw, step) = owner
        .dynamics
        .next_step::<Libm>(unsafe { &*event }, seconds_left, unsafe {
            &mut *partial_dabs
        });
    apply_step(owner, &step, unsafe { &*context });
    AdvanceResult {
        seconds: step.seconds,
        pressure_delta: step.input_delta.pressure,
        draw: c_int::from(draw),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_update(
    owner: *mut BrushState,
    step: *const StrokeStep,
    context: *const StepContext,
) {
    unsafe { apply_step(&mut *owner, &*step, &*context) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_dynamics_count(
    owner: *mut BrushState,
    x: f32,
    y: f32,
    seconds: f32,
) -> f32 {
    unsafe { &mut (*owner).dynamics }.count_dabs::<Libm>(Point { x, y }, seconds)
}
