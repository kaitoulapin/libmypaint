// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Public C brush methods on the Rust-owned brush.

use super::{
    dab::{self, DrawDab},
    dynamics::{self, BrushState},
    geometry::Libm,
    preset, stroke,
    tiled_surface::{field, mypaint_tiled_surface_layout},
};
use crate::brush::{
    dab::BUCKET_WORDS,
    geometry::{Math, Point},
    indices::{input, setting, state},
    smudge::Bucket,
    stroke::{StrokeStep, TabletInput},
};
use core::{
    ffi::{c_int, c_void},
    ptr,
};

unsafe extern "C" {
    fn mypaint_surface_get_color(
        surface: *mut c_void,
        x: f32,
        y: f32,
        radius: f32,
        r: *mut f32,
        g: *mut f32,
        b: *mut f32,
        a: *mut f32,
        paint: f32,
    );
}

#[inline]
unsafe fn draw_callback(surface: *mut c_void) -> *const Option<DrawDab> {
    unsafe { field(surface, mypaint_tiled_surface_layout.draw_dab) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_ref(brush: *mut BrushState) {
    unsafe { (*brush).refcount += 1 };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_unref(brush: *mut BrushState) {
    unsafe {
        (*brush).refcount -= 1;
        if (*brush).refcount == 0 {
            brush_free(brush);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_total_stroke_painting_time(
    brush: *const BrushState,
) -> f64 {
    unsafe { stroke::mypaint_stroke_get_painting_time(brush) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_set_print_inputs(brush: *mut BrushState, enabled: c_int) {
    unsafe { stroke::mypaint_stroke_set_print_inputs(brush, enabled) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_reset(brush: *mut BrushState) {
    unsafe { stroke::mypaint_stroke_request_reset(brush) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_new_stroke(brush: *mut BrushState) {
    unsafe { stroke::mypaint_stroke_start(brush) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_set_base_value(
    brush: *mut BrushState,
    id: c_int,
    value: f32,
) {
    debug_assert!((id as usize) < setting::COUNT);
    unsafe { dynamics::mypaint_dynamics_base_changed(brush, id as usize, value) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_base_value(brush: *const BrushState, id: c_int) -> f32 {
    debug_assert!((id as usize) < setting::COUNT);
    unsafe { dynamics::mypaint_brush_mapping_base(brush, id as usize) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_set_mapping_n(
    brush: *mut BrushState,
    id: c_int,
    input: c_int,
    len: c_int,
) {
    debug_assert!((id as usize) < setting::COUNT);
    unsafe { dynamics::mypaint_brush_mapping_set_n(brush, id as usize, input as usize, len) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_mapping_n(
    brush: *const BrushState,
    id: c_int,
    input: c_int,
) -> c_int {
    debug_assert!((id as usize) < setting::COUNT);
    unsafe { dynamics::mypaint_brush_mapping_get_n(brush, id as usize, input as usize) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_is_constant(brush: *const BrushState, id: c_int) -> c_int {
    debug_assert!((id as usize) < setting::COUNT);
    c_int::from(unsafe { dynamics::mypaint_brush_mapping_input_count(brush, id as usize) } == 0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_inputs_used_n(
    brush: *const BrushState,
    id: c_int,
) -> c_int {
    debug_assert!((id as usize) < setting::COUNT);
    unsafe { dynamics::mypaint_brush_mapping_input_count(brush, id as usize) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_set_mapping_point(
    brush: *mut BrushState,
    id: c_int,
    input: c_int,
    index: c_int,
    x: f32,
    y: f32,
) {
    debug_assert!((id as usize) < setting::COUNT);
    unsafe {
        dynamics::mypaint_brush_mapping_set_point(
            brush,
            id as usize,
            input as usize,
            index as usize,
            x,
            y,
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_mapping_point(
    brush: *const BrushState,
    id: c_int,
    input: c_int,
    index: c_int,
    x: *mut f32,
    y: *mut f32,
) {
    debug_assert!((id as usize) < setting::COUNT);
    unsafe {
        dynamics::mypaint_brush_mapping_get_point(
            brush,
            id as usize,
            input as usize,
            index as usize,
            x,
            y,
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_state(brush: *const BrushState, index: c_int) -> f32 {
    debug_assert!((index as usize) < state::COUNT);
    unsafe { (*brush).dynamics.states.as_ptr().add(index as usize).read() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_set_state(brush: *mut BrushState, index: c_int, value: f32) {
    debug_assert!((index as usize) < state::COUNT);
    unsafe {
        (*brush)
            .dynamics
            .states
            .as_mut_ptr()
            .add(index as usize)
            .write(value)
    };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_set_smudge_bucket_state(
    brush: *mut BrushState,
    index: c_int,
    r: f32,
    g: f32,
    b: f32,
    a: f32,
    prev_r: f32,
    prev_g: f32,
    prev_b: f32,
    prev_a: f32,
    recentness: f32,
) -> c_int {
    let bucket = unsafe { dab::mypaint_brush_dab_bucket_state(brush, index) };
    if bucket.is_null() {
        return 0;
    }
    let values = [r, g, b, a, prev_r, prev_g, prev_b, prev_a, recentness];
    unsafe { ptr::copy_nonoverlapping(values.as_ptr(), bucket, BUCKET_WORDS) };
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_smudge_bucket_state(
    brush: *const BrushState,
    index: c_int,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    a: *mut f32,
    prev_r: *mut f32,
    prev_g: *mut f32,
    prev_b: *mut f32,
    prev_a: *mut f32,
    recentness: *mut f32,
) -> c_int {
    let bucket = unsafe { dab::mypaint_brush_dab_bucket_state(brush, index) };
    if bucket.is_null() {
        return 0;
    }
    for (index, output) in [r, g, b, a, prev_r, prev_g, prev_b, prev_a, recentness]
        .into_iter()
        .enumerate()
    {
        unsafe { output.write(bucket.add(index).read()) };
    }
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_min_smudge_bucket_used(
    brush: *const BrushState,
) -> c_int {
    unsafe { dab::mypaint_brush_dab_bucket_range(brush) }.first
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_get_max_smudge_bucket_used(
    brush: *const BrushState,
) -> c_int {
    unsafe { dab::mypaint_brush_dab_bucket_range(brush) }.last
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_stroke_to(
    brush: *mut BrushState,
    surface: *mut c_void,
    x: f32,
    y: f32,
    pressure: f32,
    xtilt: f32,
    ytilt: f32,
    seconds: f64,
    zoom: f32,
    rotation: f32,
    barrel_rotation: f32,
    linear: c_int,
) -> c_int {
    unsafe {
        stroke::mypaint_stroke_to(
            brush,
            surface,
            mypaint_surface_get_color,
            draw_callback(surface),
            x,
            y,
            pressure,
            xtilt,
            ytilt,
            seconds,
            zoom,
            rotation,
            barrel_rotation,
            linear,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_from_defaults(brush: *mut BrushState) {
    unsafe { preset::mypaint_preset_defaults(brush) };
}

// Historical symbols outside the public header.

#[unsafe(no_mangle)]
pub unsafe extern "C" fn brush_free(brush: *mut BrushState) {
    unsafe { dynamics::mypaint_dynamics_free(brush) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn brush_reset(brush: *mut BrushState) {
    unsafe { dynamics::mypaint_dynamics_reset(brush) };
}

#[unsafe(no_mangle)]
pub extern "C" fn exp_decay(time_constant: f32, seconds: f32) -> f32 {
    if f64::from(time_constant) <= 0.001 {
        return 0.0;
    }
    Libm::exp(-seconds / time_constant)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn settings_base_values_have_changed(brush: *mut BrushState) {
    let brush = unsafe { &mut *brush };
    for id in [setting::SPEED1_GAMMA, setting::SPEED2_GAMMA] {
        brush.set_base(id, brush.mappings.bases[id]);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn directional_offsets(
    brush: *const BrushState,
    base_radius: f32,
    flip: c_int,
) -> Point {
    unsafe { dab::mypaint_brush_dab_offsets(brush, base_radius, flip) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn print_inputs(
    brush: *const BrushState,
    inputs: *const [f32; input::COUNT],
) {
    let states = unsafe { &(*brush).dynamics.states };
    unsafe {
        dynamics::mypaint_dynamics_print_inputs(
            inputs,
            states[state::VIEWROTATION],
            states[state::ACTUAL_ELLIPTICAL_DAB_ANGLE],
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn update_states_and_setting_values(
    brush: *mut BrushState,
    dabs: f32,
    dx: f32,
    dy: f32,
    pressure: f32,
    declination: f32,
    ascension: f32,
    seconds: f32,
    zoom: f32,
    rotation: f32,
    declination_x: f32,
    declination_y: f32,
    barrel_rotation: f32,
) {
    let step = StrokeStep {
        displacement: Point { x: dx, y: dy },
        input_delta: TabletInput {
            pressure,
            declination,
            declination_x,
            declination_y,
            ascension,
            barrel_rotation,
        },
        seconds,
        dabs,
    };
    unsafe { dynamics::mypaint_dynamics_update(brush, &step, zoom, rotation) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fetch_smudge_bucket(brush: *mut BrushState) -> *mut f32 {
    unsafe { dab::mypaint_brush_dab_bucket(brush) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn update_smudge_color(
    brush: *const BrushState,
    surface: *mut c_void,
    bucket: *mut Bucket,
    length: f32,
    x: c_int,
    y: c_int,
    radius: f32,
    legacy: f32,
    paint: f32,
) -> c_int {
    unsafe {
        dab::mypaint_brush_dab_update_smudge(
            brush,
            surface,
            mypaint_surface_get_color,
            bucket,
            length,
            x,
            y,
            radius,
            legacy,
            paint,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prepare_and_draw_dab(
    brush: *mut BrushState,
    surface: *mut c_void,
    linear: c_int,
) -> c_int {
    unsafe {
        dab::mypaint_draw_brush_dab(
            brush,
            surface,
            mypaint_surface_get_color,
            draw_callback(surface),
            linear,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn count_dabs_to(
    brush: *mut BrushState,
    x: f32,
    y: f32,
    seconds: f32,
) -> f32 {
    unsafe { dynamics::mypaint_dynamics_count(brush, x, y, seconds) }
}
