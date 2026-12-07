// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C entry points for canvas color sampling.

use crate::surface::sampling::{self, Pickup, Run, Schedule, Sums};
use core::{ffi::c_int, slice};

unsafe extern "C" {
    fn rand() -> c_int;
}

// The original ABI passes a sentinel-terminated mask without either buffer length.
unsafe fn terminated_runs<'a>(
    mut mask: *const u16,
    mut rgba: *const u16,
) -> impl Iterator<Item = Run<'a>> {
    core::iter::from_fn(move || {
        loop {
            if unsafe { *mask } == 0 {
                let skip = unsafe { *mask.add(1) };
                if skip == 0 {
                    return None;
                }
                mask = unsafe { mask.add(2) };
                rgba = unsafe { rgba.add(usize::from(skip)) };
            } else {
                let mut length = 1;
                while unsafe { *mask.add(length) } != 0 {
                    length += 1;
                }
                let weights = unsafe { slice::from_raw_parts(mask, length) };
                let pixels = unsafe { slice::from_raw_parts(rgba.cast::<[u16; 4]>(), length) };
                mask = unsafe { mask.add(length) };
                rgba = unsafe { rgba.add(length * 4) };
                return Some(Run { weights, pixels });
            }
        }
    })
}

// A sentinel mask may use skips that are not whole RGBA pixels.
#[inline]
unsafe fn terminated_pixels<Pixel>(
    mut mask: *const u16,
    mut rgba: *const u16,
    mut read: impl FnMut(*const u16) -> Pixel,
) -> impl Iterator<Item = (u16, Pixel)> {
    core::iter::from_fn(move || {
        loop {
            let weight = unsafe { *mask };
            if weight == 0 {
                let skip = unsafe { *mask.add(1) };
                if skip == 0 {
                    return None;
                }
                mask = unsafe { mask.add(2) };
                rgba = unsafe { rgba.add(usize::from(skip)) };
            } else {
                let pixel = read(rgba);
                mask = unsafe { mask.add(1) };
                rgba = unsafe { rgba.add(4) };
                return Some((weight, pixel));
            }
        }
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

/// # Safety
/// The pointers have the same requirements as for `get_color_pixels_legacy`.
#[unsafe(no_mangle)]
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
        let runs = unsafe { terminated_runs(mask, rgba) };
        let schedule = random_schedule(interval, threshold);
        unsafe {
            sample(output, |sums, alias| {
                sampling::accumulate_random(runs, sums, paint, alias, schedule)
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
