// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Connect dab preparation and sampling to the public C surface callbacks.

use super::smudge::power;
use super::{dynamics::BrushState, geometry::Libm};
use crate::brush::dab::{self, BUCKET_WORDS, BucketSlot, DabState, DrawArguments};
use crate::brush::geometry::{self, Math, Point};
use crate::brush::indices::{setting, state};
use crate::brush::smudge::{self, Bucket, Rgba};
use core::{
    ffi::{c_int, c_void},
    mem::MaybeUninit,
    ptr, slice,
};

pub(super) type GetColor = unsafe extern "C" fn(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    alpha: *mut f32,
    paint: f32,
);

#[inline]
unsafe fn sample_color(
    get_color: GetColor,
    surface: *mut c_void,
    position: Point,
    radius: f32,
    paint: f32,
) -> Rgba {
    let mut sample = MaybeUninit::<Rgba>::uninit();
    let out = sample.as_mut_ptr().cast::<f32>();
    unsafe {
        get_color(
            surface,
            position.x,
            position.y,
            radius,
            out,
            out.add(1),
            out.add(2),
            out.add(3),
            paint,
        );
        sample.assume_init()
    }
}

pub(super) type DrawDab = unsafe extern "C" fn(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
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

impl dab::Math for Libm {
    #[inline]
    fn pow(value: f32, exponent: f32) -> f32 {
        power(value, exponent)
    }
}

/// The raw owner remains live for the entire call. Each Rust borrow is scoped
/// around one phase, so both surface callbacks can reenter the brush API.
#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_draw_brush_dab(
    owner: *mut BrushState,
    surface: *mut c_void,
    get_color: GetColor,
    draw: *const Option<DrawDab>,
    linear: c_int,
) -> c_int {
    let (pending, request) = {
        let owner = unsafe { &mut *owner };
        let paint_is_constant = owner.mappings.is_constant(setting::PAINT_MODE);
        let smudge_is_constant = owner.mappings.is_constant(setting::SMUDGE);
        // The allocation is disjoint from the drawing state and RNG.
        let buckets = unsafe { slice::from_raw_parts_mut(owner.buckets, owner.bucket_words) };
        let (dynamics, dab) = (&mut owner.dynamics, &mut owner.dab);
        let pending = dab.prepare::<Libm>(dynamics, &mut owner.rng, paint_is_constant);
        let request = if dynamics.settings[setting::SMUDGE_LENGTH] < 1.0
            && (dynamics.settings[setting::SMUDGE] != 0.0 || !smudge_is_constant)
        {
            dab.pickup::<Libm>(dynamics, buckets, &pending)
        } else {
            None
        };
        (pending, request)
    };

    if let Some(request) = request {
        let sample = unsafe {
            sample_color(
                get_color,
                surface,
                request.position,
                request.radius,
                request.paint,
            )
        };
        let (dynamics, _, buckets) = unsafe { &mut *owner }.dab_parts();
        if !DabState::accept_sample::<Libm>(dynamics, buckets, &pending, request, sample) {
            return 0;
        }
    }

    let DrawArguments {
        geometry,
        rgb: [r, g, b],
        hardness,
        softness,
        eraser_alpha,
        ratio,
        angle,
        lock_alpha,
        colorize,
        posterize,
        posterize_num,
        paint,
    } = {
        let (dynamics, dab, buckets) = unsafe { &mut *owner }.dab_parts();
        dab.finish::<Libm>(dynamics, buckets, pending, linear != 0)
    };
    unsafe {
        let draw = draw.read().expect("surface draw callback");
        draw(
            surface,
            geometry.position.x,
            geometry.position.y,
            geometry.radius,
            r,
            g,
            b,
            geometry.opacity,
            hardness,
            softness,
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

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_dab_offsets(
    owner: *const BrushState,
    base_radius: f32,
    flip: c_int,
) -> Point {
    let dynamics = unsafe { &(*owner).dynamics };
    geometry::directional_offsets::<Libm>(&dab::directional_settings(dynamics, flip), base_radius)
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_dab_bucket(owner: *mut BrushState) -> *mut f32 {
    let setting = unsafe { (*owner).dynamics.settings[setting::SMUDGE_BUCKET] };
    let words = unsafe { (*owner).bucket_words };
    let slot = unsafe { (*owner).dab.select_bucket(words, setting) };
    match slot {
        BucketSlot::Default => unsafe {
            ptr::addr_of_mut!((*owner).dynamics.states)
                .cast::<f32>()
                .add(state::SMUDGE_RA)
        },
        BucketSlot::Allocated(offset) => unsafe { (*owner).buckets.add(offset) },
    }
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_dab_bucket_state(
    owner: *const BrushState,
    index: c_int,
) -> *mut f32 {
    let index = index as usize;
    if index >= unsafe { (*owner).bucket_words } / BUCKET_WORDS {
        return ptr::null_mut();
    }
    // The public state accessors historically use the index as a float offset.
    unsafe { (*owner).buckets.add(index) }
}

#[repr(C)]
pub struct BucketRange {
    pub(super) first: c_int,
    pub(super) last: c_int,
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_dab_bucket_range(owner: *const BrushState) -> BucketRange {
    let [first, last] = unsafe { (*owner).dab.used_range() };
    BucketRange { first, last }
}

/// The legacy helper permits the caller to supply its own bucket.
#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_brush_dab_update_smudge(
    owner: *const BrushState,
    surface: *mut c_void,
    get_color: GetColor,
    bucket: *mut Bucket,
    length: f32,
    x: c_int,
    y: c_int,
    radius: f32,
    legacy: f32,
    paint: f32,
) -> c_int {
    let settings = unsafe { ptr::addr_of!((*owner).dynamics.settings).cast::<f32>() };
    let length_log = unsafe { settings.add(setting::SMUDGE_LENGTH_LOG).read() };
    let pickup = smudge::pickup(unsafe { (*bucket).recentness }, length, length_log, power);
    unsafe { (*bucket).recentness = pickup.recentness };
    let sampled = if pickup.resample {
        let radius_log = unsafe { settings.add(setting::SMUDGE_RADIUS_LOG).read() };
        let radius = smudge::sample_radius(radius, Libm::exp(radius_log));
        let sampled = unsafe {
            sample_color(
                get_color,
                surface,
                Point {
                    x: x as f32,
                    y: y as f32,
                },
                radius,
                if legacy != 0.0 { -1.0 } else { paint },
            )
        };
        if smudge::reject_sample(sampled[3], unsafe {
            settings.add(setting::SMUDGE_TRANSPARENCY).read()
        }) {
            return 1;
        }
        Some(sampled)
    } else {
        None
    };
    let bucket = unsafe { &mut *bucket };
    smudge::update(
        &mut bucket.color,
        &mut bucket.previous,
        sampled,
        pickup.factor,
        legacy != 0.0,
        paint,
        power,
    );
    0
}
