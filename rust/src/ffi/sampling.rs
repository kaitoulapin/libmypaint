// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C entry points for canvas color sampling.

use super::tiled_surface::mypaint_tiled_surface_layout as layout;
use crate::surface::sampling::{self, Pickup, Schedule, Sums};
use core::{ffi::c_int, ptr::NonNull, slice};

unsafe extern "C" {
    fn rand() -> c_int;
}

struct MaskCursor {
    mask: *const u16,
    rgba: *const u16,
}

impl MaskCursor {
    #[inline]
    unsafe fn next(&mut self, mut include: impl FnMut() -> bool) -> Option<(u16, NonNull<u16>)> {
        let Self { mut mask, mut rgba } = *self;
        loop {
            let weight = unsafe { *mask };
            if weight == 0 {
                let skip = unsafe { *mask.add(1) };
                if skip == 0 {
                    return None;
                }
                mask = unsafe { mask.add(2) };
                // The sentinel ABI permits skips that are not whole RGBA pixels.
                rgba = unsafe { rgba.add(usize::from(skip)) };
            } else {
                let pixel = rgba;
                mask = unsafe { mask.add(1) };
                rgba = unsafe { rgba.add(4) };
                if include() {
                    // Publish the new position once, even after many skipped pixels.
                    *self = Self { mask, rgba };
                    return Some((weight, unsafe { NonNull::new_unchecked(pixel.cast_mut()) }));
                }
            }
        }
    }
}

#[inline]
unsafe fn terminated_pixels<Pixel>(
    mask: *const u16,
    rgba: *const u16,
    mut read: impl FnMut(*const u16) -> Pixel,
) -> impl Iterator<Item = (u16, Pixel)> {
    let mut cursor = MaskCursor { mask, rgba };
    core::iter::from_fn(move || {
        let (weight, pixel) = unsafe { cursor.next(|| true) }?;
        Some((weight, read(pixel.as_ptr())))
    })
}

// Output pointers may alias. Preserve the legacy write order.
#[expect(
    clippy::assign_op_pattern,
    reason = "The operand order lets LLVM fold the destination load into the addition"
)]
unsafe fn add_legacy(output: [*mut f32; 5], totals: [f32; 5]) {
    for (destination, value) in output.into_iter().zip(totals) {
        unsafe { *destination = value + *destination };
    }
}

unsafe fn sample(output: [*mut f32; 5], accumulate: impl FnOnce(Sums, bool) -> Sums) {
    let [weight, r, g, b, alpha] = output;
    let sums = unsafe {
        Sums {
            weight: *weight,
            rgb: [*r, *g, *b],
            alpha: *alpha,
        }
    };
    let sums = accumulate(sums, weight == alpha);
    unsafe {
        *weight = sums.weight;
        *alpha = sums.alpha;
        *r = sums.rgb[0];
        *g = sums.rgb[1];
        *b = sums.rgb[2];
    }
}

fn random_schedule(interval: u16, threshold: c_int) -> Schedule<impl FnMut() -> i32> {
    Schedule {
        interval,
        threshold,
        next_random: || unsafe { rand() },
    }
}

// Advance the sentinel mask in one pass. Keeping selection outside the color
// loop lets one spill of its running totals cover every skipped pixel.
#[inline(never)]
unsafe fn next_selected(
    cursor: &mut MaskCursor,
    schedule: &mut Schedule<impl FnMut() -> i32>,
    until_guaranteed: &mut u16,
) -> Option<(u16, NonNull<u16>)> {
    let mut until = *until_guaranteed;
    let next = unsafe { cursor.next(|| schedule.includes(&mut until)) };
    *until_guaranteed = until;
    next
}

unsafe fn sample_legacy(mask: *const u16, rgba: *const u16, output: [*mut f32; 5]) {
    // An empty mask still adds positive zero to each output in ABI order.
    if unsafe { mask.cast::<u32>().read_unaligned() } == 0 {
        unsafe { add_legacy(output, [0.0; 5]) };
        return;
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    let totals = unsafe {
        let samples = terminated_pixels(mask, rgba, |pixel| pixel.cast::<u64>().read_unaligned());
        // This code is only built for targets that enable SSE2.
        sampling::legacy_sse2(samples)
    };
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
    let totals = unsafe {
        let samples = terminated_pixels(mask, rgba, |pixel| &*pixel.cast::<[u16; 4]>());
        sampling::legacy(samples)
    };
    unsafe { add_legacy(output, totals) };
}

/// # Safety
/// `mask` must contain a valid terminated mask whose covered pixels are readable
/// in `rgba`. The output pointers must be writable and separate from the inputs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_color_pixels_legacy(
    mask: *const u16,
    rgba: *const u16,
    weight: *mut f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    alpha: *mut f32,
) {
    unsafe { sample_legacy(mask, rgba, [weight, r, g, b, alpha]) };
}

#[inline]
fn random_threshold(rate: f32) -> c_int {
    let scaled = rate * layout.rand_max as f32;
    // On x86-64 the C conversion returns INT_MIN when the product is out of
    // range. In particular, float(RAND_MAX) can round up at a rate of 1.
    #[cfg(target_arch = "x86_64")]
    {
        use core::arch::x86_64::{_mm_cvttss_si32, _mm_set_ss};
        unsafe { _mm_cvttss_si32(_mm_set_ss(scaled)) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        scaled as c_int
    }
}

/// # Safety
/// The pointers have the same requirements as for `get_color_pixels_legacy`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_color_pixels_accumulate(
    mask: *const u16,
    rgba: *const u16,
    weight: *mut f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    alpha: *mut f32,
    paint: f32,
    interval: u16,
    random_rate: f32,
) {
    if paint < 0.0 {
        unsafe { get_color_pixels_legacy(mask, rgba, weight, r, g, b, alpha) };
        return;
    }
    let threshold = if interval <= 1 {
        0
    } else {
        random_threshold(random_rate)
    };
    unsafe {
        mypaint_sample_color_terminated(
            mask, rgba, weight, r, g, b, alpha, paint, interval, threshold,
        );
    }
}

/// # Safety
/// The pointers have the same requirements as for `get_color_pixels_legacy`.
#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_sample_color_terminated(
    mask: *const u16,
    rgba: *const u16,
    weight: *mut f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    alpha: *mut f32,
    paint: f32,
    interval: u16,
    threshold: c_int,
) {
    let output = [weight, r, g, b, alpha];
    if interval <= 1 {
        let samples = unsafe { terminated_pixels(mask, rgba, |pixel| &*pixel.cast::<[u16; 4]>()) };
        if paint == 0.0 {
            unsafe {
                sample(output, |sums, alias| {
                    sampling::accumulate::<true>(samples, sums, paint, alias)
                })
            };
        } else {
            unsafe {
                sample(output, |sums, alias| {
                    sampling::accumulate::<false>(samples, sums, paint, alias)
                })
            };
        }
    } else {
        let mut cursor = MaskCursor { mask, rgba };
        let mut schedule = random_schedule(interval, threshold);
        let mut until_guaranteed = 0;
        let samples = core::iter::from_fn(move || {
            let (weight, pixel) =
                unsafe { next_selected(&mut cursor, &mut schedule, &mut until_guaranteed) }?;
            Some((weight, unsafe { pixel.cast::<[u16; 4]>().as_ref() }))
        });
        unsafe {
            sample(output, |sums, alias| {
                if paint == 0.0 {
                    sampling::accumulate::<true>(samples, sums, paint, alias)
                } else {
                    sampling::accumulate::<false>(samples, sums, paint, alias)
                }
            })
        };
    }
}

/// # Safety
/// The generated mask and tile must be valid for the indicated lengths and
/// disjoint from the running totals.
pub(super) unsafe fn accumulate_pickup(
    mask: *const u16,
    mask_length: usize,
    rgba: *const u16,
    pixels: usize,
    sums: &mut Sums,
    pickup: &Pickup,
) {
    if pickup.paint < 0.0 {
        let [r, g, b] = &mut sums.rgb;
        unsafe { sample_legacy(mask, rgba, [&mut sums.weight, r, g, b, &mut sums.alpha]) };
        return;
    }
    let mask = unsafe { slice::from_raw_parts(mask, mask_length) };
    let rgba = unsafe { slice::from_raw_parts(rgba.cast::<[u16; 4]>(), pixels) };
    *sums = if pickup.interval > 1 {
        let runs = sampling::tile_runs(mask, rgba);
        let schedule = random_schedule(pickup.interval, pickup.threshold);
        sampling::accumulate_random(runs, *sums, pickup.paint, false, schedule)
    } else if pickup.paint == 0.0 {
        sampling::accumulate::<true>(
            sampling::tile_samples(mask, rgba),
            *sums,
            pickup.paint,
            false,
        )
    } else {
        sampling::accumulate::<false>(
            sampling::tile_samples(mask, rgba),
            *sums,
            pickup.paint,
            false,
        )
    };
}

// The previous Windows DLL exported this entry point.
/// # Safety
/// `mask` and `rgba` must be readable for `mask_length` words and `pixels`
/// RGBA pixels respectively. Outputs must be writable and separate from inputs.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_sample_color_tile(
    mask: *const u16,
    mask_length: usize,
    rgba: *const u16,
    pixels: usize,
    weight: *mut f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    alpha: *mut f32,
    paint: f32,
    interval: u16,
    threshold: c_int,
) {
    let mask = unsafe { slice::from_raw_parts(mask, mask_length) };
    let rgba = unsafe { slice::from_raw_parts(rgba.cast::<[u16; 4]>(), pixels) };
    let output = [weight, r, g, b, alpha];
    if interval <= 1 && paint == 0.0 {
        let samples = sampling::tile_samples(mask, rgba);
        unsafe {
            sample(output, |sums, alias| {
                sampling::accumulate::<true>(samples, sums, paint, alias)
            })
        };
    } else if interval <= 1 {
        let samples = sampling::tile_samples(mask, rgba);
        unsafe {
            sample(output, |sums, alias| {
                sampling::accumulate::<false>(samples, sums, paint, alias)
            })
        };
    } else {
        let runs = sampling::tile_runs(mask, rgba);
        let schedule = random_schedule(interval, threshold);
        unsafe {
            sample(output, |sums, alias| {
                sampling::accumulate_random(runs, sums, paint, alias, schedule)
            })
        };
    }
}
