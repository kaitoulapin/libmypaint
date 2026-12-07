// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Brush ownership and dynamics at the C boundary.

use super::geometry::Libm;
use super::mapping::{self, BrushSettings};
use crate::brush::dab::{BUCKET_WORDS, DabState};
use crate::brush::dynamics::{self, Dynamics};
use crate::brush::geometry::Point;
use crate::brush::indices::{input, setting, state};
use crate::brush::stroke::{StrokeState, StrokeStep};
use crate::rng::BrushRng;
use core::{
    ffi::{c_char, c_int, c_void},
    mem, ptr, slice,
};

// The legacy initializer warms up the generator. Evaluate the brush's fixed
// initial stream at compile time so allocating a brush only copies the state.
const INITIAL_RNG: BrushRng = BrushRng::new(1000);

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
    pub(super) stroke: StrokeState,
    pub(super) rng: BrushRng,
    pub(super) buckets: *mut f32,
    pub(super) bucket_words: usize,
    pub(super) refcount: c_int,
}

impl BrushState {
    pub(super) fn set_base(&mut self, setting: usize, value: f32) {
        if let Some(base) = self.mappings.bases.get_mut(setting) {
            *base = value;
            self.dynamics.base_changed::<Libm>(setting, value);
            self.dab.base_changed(setting, value);
        }
    }

    pub(super) fn dab_parts(&mut self) -> (&mut Dynamics, &mut DabState, &mut [f32]) {
        // The constructor allocates and initializes the disjoint bucket buffer.
        let buckets = unsafe { slice::from_raw_parts_mut(self.buckets, self.bucket_words) };
        (&mut self.dynamics, &mut self.dab, buckets)
    }

    pub(super) fn reset_drawing_state(&mut self) {
        let (dynamics, dab, buckets) = self.dab_parts();
        dynamics.reset();
        dab.reset(buckets);
    }
}

/// C can use the state view when Rust holds no references to it.
#[cfg(windows)]
#[repr(C)]
pub struct StateView {
    owner: *mut BrushState,
    states: *mut f32,
}

fn alloc_brush(
    state_count: usize,
    setting_count: usize,
    input_count: usize,
    bucket_count: c_int,
) -> *mut BrushState {
    if (state_count, setting_count, input_count) != (state::COUNT, setting::COUNT, input::COUNT) {
        return ptr::null_mut();
    }

    let count = bucket_count.max(0) as usize;
    let Ok(layout) = core::alloc::Layout::array::<[f32; BUCKET_WORDS]>(count) else {
        return ptr::null_mut();
    };
    let owner = unsafe { malloc(mem::size_of::<BrushState>()) }.cast::<BrushState>();
    if owner.is_null() {
        return ptr::null_mut();
    }
    let buckets = if count == 0 {
        ptr::NonNull::<f32>::dangling().as_ptr()
    } else {
        unsafe { malloc(layout.size()) }.cast::<f32>()
    };
    if buckets.is_null() {
        unsafe { free(owner.cast()) };
        return ptr::null_mut();
    }

    let bucket_words = count * BUCKET_WORDS;
    unsafe {
        buckets.write_bytes(0, bucket_words);
        owner.write(BrushState {
            dynamics: Dynamics::new::<Libm>(),
            dab: DabState::new(),
            mappings: BrushSettings::empty(),
            stroke: StrokeState::new(),
            rng: INITIAL_RNG,
            buckets,
            bucket_words,
            refcount: 1,
        });
    }
    owner
}

#[cfg_attr(target_env = "msvc", unsafe(no_mangle))]
pub extern "C" fn mypaint_brush_alloc(
    state_count: usize,
    setting_count: usize,
    input_count: usize,
    bucket_count: c_int,
) -> *mut BrushState {
    let brush = alloc_brush(state_count, setting_count, input_count, bucket_count);
    if let Some(brush) = unsafe { brush.as_mut() } {
        brush.reset_drawing_state();
    }
    brush
}

// MinGW historically exports this entry point, including its two-pointer result.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "C" fn mypaint_dynamics_new(
    state_count: usize,
    setting_count: usize,
    input_count: usize,
    bucket_count: c_int,
) -> StateView {
    let owner = alloc_brush(state_count, setting_count, input_count, bucket_count);
    let states = if owner.is_null() {
        ptr::null_mut()
    } else {
        unsafe { ptr::addr_of_mut!((*owner).dynamics.states).cast() }
    };
    StateView { owner, states }
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_dynamics_free(owner: *mut BrushState) {
    unsafe {
        if (*owner).bucket_words != 0 {
            free((*owner).buckets.cast());
        }
        ptr::drop_in_place(owner);
        free(owner.cast());
    }
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_dynamics_reset(owner: *mut BrushState) {
    unsafe { &mut *owner }.reset_drawing_state();
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_dynamics_base_changed(
    owner: *mut BrushState,
    setting: usize,
    value: f32,
) {
    unsafe { &mut *owner }.set_base(setting, value);
}

#[cfg_attr(windows, unsafe(no_mangle))]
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

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_mapping_set_n(
    owner: *mut BrushState,
    setting: usize,
    input: usize,
    len: c_int,
) {
    unsafe { &mut (*owner).mappings }.set_len(setting, input, len as usize, mapping::new_curves);
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_mapping_get_n(
    owner: *const BrushState,
    setting: usize,
    input: usize,
) -> c_int {
    unsafe { &(*owner).mappings }
        .curve(setting, input)
        .map_or(0, |curve| curve.len() as c_int)
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_mapping_input_count(
    owner: *const BrushState,
    setting: usize,
) -> c_int {
    unsafe { &(*owner).mappings }.input_count(setting) as c_int
}

#[cfg_attr(windows, unsafe(no_mangle))]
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

#[cfg_attr(windows, unsafe(no_mangle))]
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

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_dynamics_print_inputs(
    inputs: *const [f32; input::COUNT],
    rotation: f32,
    dab_angle: f32,
) {
    print_inputs(unsafe { &*inputs }, rotation, dab_angle);
}

impl BrushState {
    #[inline]
    pub(super) fn apply_step(&mut self, step: &StrokeStep, zoom: f32, rotation: f32) {
        if step.seconds < 0.0 {
            unsafe { printf(c"Time is running backwards!\n".as_ptr()) };
        }
        let mappings = &self.mappings;
        let should_print = self.stroke.print_inputs;
        self.dynamics.apply_step::<Libm>(
            step,
            zoom,
            rotation,
            self.stroke.random,
            |inputs, values| {
                mappings.evaluate(inputs, values);
                [setting::OFFSET_BY_SPEED_SLOWNESS, setting::DIRECTION_FILTER]
                    .map(|index| mappings.is_constant(index))
            },
            |inputs, rotation, dab_angle| {
                if should_print {
                    print_inputs(inputs, rotation, dab_angle);
                }
            },
        );
    }
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_dynamics_update(
    owner: *mut BrushState,
    step: *const StrokeStep,
    zoom: f32,
    rotation: f32,
) {
    unsafe { (&mut *owner).apply_step(&*step, zoom, rotation) };
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_dynamics_count(
    owner: *mut BrushState,
    x: f32,
    y: f32,
    seconds: f32,
) -> f32 {
    unsafe { &mut (*owner).dynamics }.count_dabs::<Libm>(Point { x, y }, seconds)
}
