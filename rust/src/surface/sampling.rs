// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2014 Martin Renold <martinxyz@gmx.ch> et. al.

//! Accumulation of premultiplied canvas colors inside a brush mask.

use super::{
    pigment::SampledReflectance,
    queue::TileIndex,
    submission::{pixel_bounds, tile_bounds},
};

const Q15: u32 = 1 << 15;

/// Nonzero mask weights and their corresponding pixels in one contiguous span.
pub(crate) struct Run<'a> {
    pub weights: &'a [u16],
    pub pixels: &'a [[u16; 4]],
}

#[inline]
fn run_length(mask: &[u16]) -> usize {
    let (blocks, _) = mask.as_chunks::<8>();
    let prefix = blocks
        .iter()
        .take_while(|block| !block.contains(&0))
        .count()
        * 8;
    prefix
        + mask[prefix..]
            .iter()
            .take(8)
            .take_while(|&&word| word != 0)
            .count()
}

/// Walks a sized run-length mask and clips access to the supplied tile.
pub(crate) fn tile_runs<'a>(
    mut mask: &'a [u16],
    mut pixels: &'a [[u16; 4]],
) -> impl Iterator<Item = Run<'a>> {
    core::iter::from_fn(move || {
        loop {
            let (&weight, tail) = mask.split_first()?;
            if weight == 0 {
                let (&skip, rest) = tail.split_first()?;
                if skip == 0 || skip % 4 != 0 {
                    return None;
                }
                pixels = pixels.get(usize::from(skip) / 4..)?;
                mask = rest;
            } else {
                let length = run_length(mask);
                let (weights, remaining_mask) = mask.split_at(length);
                let (run_pixels, remaining_pixels) = pixels.split_at_checked(length)?;
                mask = remaining_mask;
                pixels = remaining_pixels;
                return Some(Run {
                    weights,
                    pixels: run_pixels,
                });
            }
        }
    })
}

/// Visits each covered pixel once, without looking ahead to find the end of a run.
#[inline]
pub(crate) fn tile_samples<'a>(
    mut mask: &'a [u16],
    mut pixels: &'a [[u16; 4]],
) -> impl Iterator<Item = (u16, &'a [u16; 4])> {
    core::iter::from_fn(move || {
        loop {
            let (&weight, tail) = mask.split_first()?;
            if weight == 0 {
                let (&skip, rest) = tail.split_first()?;
                if skip == 0 || skip % 4 != 0 {
                    return None;
                }
                pixels = pixels.get(usize::from(skip) / 4..)?;
                mask = rest;
            } else {
                let (pixel, rest) = pixels.split_first()?;
                pixels = rest;
                mask = tail;
                return Some((weight, pixel));
            }
        }
    })
}

/// Sums a tile using the legacy per-channel Q15 truncation.
#[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
pub(crate) fn legacy<'a>(samples: impl Iterator<Item = (u16, &'a [u16; 4])>) -> [f32; 5] {
    let mut rgba_sum = [0u32; 4];
    let mut weight_sum = 0u32;
    for (weight, pixel) in samples {
        let weight = u32::from(weight);
        weight_sum = weight_sum.wrapping_add(weight);
        for channel in 0..4 {
            let value = weight * u32::from(pixel[channel]) / Q15;
            rgba_sum[channel] = rgba_sum[channel].wrapping_add(value);
        }
    }
    let [r, g, b, a] = rgba_sum;
    [weight_sum, r, g, b, a].map(|sum| sum as f32)
}

/// The four RGBA products share one packed accumulator on x86-64.
#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
#[target_feature(enable = "sse2")]
pub(crate) fn legacy_sse2(samples: impl Iterator<Item = (u16, u64)>) -> [f32; 5] {
    use core::arch::x86_64::{
        _mm_add_epi32, _mm_add_ps, _mm_and_si128, _mm_castsi128_ps, _mm_cvtepi32_ps,
        _mm_cvtsi64_si128, _mm_cvtss_f32, _mm_movemask_ps, _mm_mul_ps, _mm_mulhi_epu16,
        _mm_mullo_epi16, _mm_set1_epi16, _mm_set1_epi32, _mm_set1_ps, _mm_setzero_si128,
        _mm_shuffle_ps, _mm_srli_epi32, _mm_unpacklo_epi16,
    };

    let mut rgba_sum = _mm_setzero_si128();
    let mut weight_sum = 0u32;
    for (weight, pixel) in samples {
        weight_sum = weight_sum.wrapping_add(u32::from(weight));
        let pixel = _mm_cvtsi64_si128(pixel as i64);
        let weights = _mm_set1_epi16(weight as i16);
        let low = _mm_mullo_epi16(pixel, weights);
        let high = _mm_mulhi_epu16(pixel, weights);
        let products = _mm_unpacklo_epi16(low, high);
        rgba_sum = _mm_add_epi32(rgba_sum, _mm_srli_epi32::<15>(products));
    }
    let rgba = if _mm_movemask_ps(_mm_castsi128_ps(rgba_sum)) == 0 {
        _mm_cvtepi32_ps(rgba_sum)
    } else {
        // A caller can pass a mask larger than a tile to the old C symbol.
        // Both halves convert exactly. Only the addition rounds, as for a u32 cast.
        let high = _mm_cvtepi32_ps(_mm_srli_epi32::<16>(rgba_sum));
        let low = _mm_cvtepi32_ps(_mm_and_si128(rgba_sum, _mm_set1_epi32(0xffff)));
        _mm_add_ps(_mm_mul_ps(high, _mm_set1_ps(65536.0)), low)
    };
    [
        weight_sum as f32,
        _mm_cvtss_f32(rgba),
        _mm_cvtss_f32(_mm_shuffle_ps::<0x55>(rgba, rgba)),
        _mm_cvtss_f32(_mm_shuffle_ps::<0xaa>(rgba, rgba)),
        _mm_cvtss_f32(_mm_shuffle_ps::<0xff>(rgba, rgba)),
    ]
}

/// Running totals passed between tiles.
#[derive(Clone, Copy, Default)]
pub(crate) struct Sums {
    pub weight: f32,
    pub rgb: [f32; 3],
    pub alpha: f32,
}

impl Sums {
    pub(crate) fn color(self, paint: f32) -> [f32; 4] {
        debug_assert!(self.weight > 0.0);
        let alpha = self.alpha / self.weight;
        let legacy = paint < 0.0;
        let [r, g, b] = if alpha > 0.0 {
            if legacy {
                self.rgb.map(|c| (c / self.weight / alpha).clamp(0.0, 1.0))
            } else {
                self.rgb.map(|c| c.clamp(0.0, 1.0))
            }
        } else {
            // Preserve the historical visible marker for undefined RGB.
            [0.0, 1.0, 0.0]
        };
        [r, g, b, alpha.clamp(0.0, 1.0)]
    }
}

pub(crate) struct Pickup {
    pub center: [f32; 2],
    pub radius: f32,
    pub paint: f32,
    pub tiles: [TileIndex; 2],
    pub interval: u16,
    pub threshold: i32,
}

impl Pickup {
    pub(crate) fn new(center: [f32; 2], radius: f32, paint: f32, size: i32, rand_max: i32) -> Self {
        let radius = radius.clamp(1.0, f32::INFINITY);
        let tiles = tile_bounds(pixel_bounds(center, radius), size);
        // Sample every pixel for a small dab and bound the expected number
        // of samples linearly in the radius for a large one.
        let interval = if radius <= 2.0 {
            1
        } else {
            (radius * 7.0) as i32
        };
        let threshold = if paint < 0.0 || interval == 1 {
            0
        } else {
            (1.0 / (7.0 * radius) * rand_max as f32) as i32
        };
        Self {
            center,
            radius,
            paint,
            tiles,
            interval: interval as u16,
            threshold,
        }
    }
}

/// Legacy sampling schedule. Random draws occur for every non-guaranteed pixel.
pub(crate) struct Schedule<Random> {
    pub interval: u16,
    pub threshold: i32,
    pub next_random: Random,
}

impl<Random: FnMut() -> i32> Schedule<Random> {
    #[inline]
    pub(crate) fn includes(&mut self, until_guaranteed: &mut u16) -> bool {
        if *until_guaranteed == 0 {
            *until_guaranteed = self.interval - 1;
            true
        } else {
            *until_guaranteed -= 1;
            (self.next_random)() < self.threshold
        }
    }
}

const SAMPLE_BATCH: usize = 32;

#[inline(never)]
fn select_batch(
    cursor: &mut usize,
    length: usize,
    until_guaranteed: &mut u16,
    schedule: &mut Schedule<impl FnMut() -> i32>,
    selected: &mut [usize; SAMPLE_BATCH],
) -> usize {
    let mut count = 0;
    let mut position = *cursor;
    let mut until = *until_guaranteed;
    while position < length && count < SAMPLE_BATCH {
        if schedule.includes(&mut until) {
            selected[count] = position;
            count += 1;
        }
        position += 1;
    }
    *cursor = position;
    *until_guaranteed = until;
    count
}

/// Samples runs in order, batching the random selection separately from the
/// floating-point accumulation so the platform RNG need not spill those totals.
#[inline]
pub(crate) fn accumulate_random<'a>(
    runs: impl Iterator<Item = Run<'a>>,
    sums: Sums,
    paint: f32,
    alias: bool,
    mut schedule: Schedule<impl FnMut() -> i32>,
) -> Sums {
    let mut runs = runs;
    let mut weights: &[u16] = &[];
    let mut pixels: &[[u16; 4]] = &[];
    let mut cursor = 0;
    let mut until_guaranteed = 0;
    let mut selected = [0; SAMPLE_BATCH];
    let mut available = 0..0;
    let samples = core::iter::from_fn(move || {
        loop {
            if let Some(index) = available.next() {
                let position = selected[index];
                return Some((weights[position], &pixels[position]));
            }
            if cursor == weights.len() {
                let run = runs.next()?;
                weights = run.weights;
                pixels = run.pixels;
                cursor = 0;
            }
            let count = select_batch(
                &mut cursor,
                weights.len(),
                &mut until_guaranteed,
                &mut schedule,
                &mut selected,
            );
            available = 0..count;
        }
    });
    accumulate::<false>(samples, sums, paint, alias)
}

#[inline]
pub(crate) fn accumulate<'a, const ADDITIVE_ONLY: bool>(
    samples: impl Iterator<Item = (u16, &'a [u16; 4])>,
    mut sums: Sums,
    paint: f32,
    aliased_weight_and_alpha: bool,
) -> Sums {
    let mut spectral = if !ADDITIVE_ONLY && paint > 0.0 {
        SampledReflectance::from_rgb(sums.rgb)
    } else {
        SampledReflectance::EMPTY
    };
    for (weight, &[r, g, b, alpha]) in samples {
        let weight = f32::from(weight);
        let alpha = f32::from(alpha);
        let sample_alpha = weight * alpha / (Q15 * Q15) as f32;
        let total_alpha = sample_alpha + sums.alpha;
        sums.weight += weight / Q15 as f32;
        if aliased_weight_and_alpha {
            sums.alpha = sums.weight;
        }
        if alpha > 0.0 {
            let (sample_fraction, previous_fraction) = if total_alpha > 0.0 {
                let sample_fraction = sample_alpha / total_alpha;
                (sample_fraction, 1.0 - sample_fraction)
            } else {
                (1.0, 1.0)
            };
            let rgb = [r, g, b].map(f32::from);
            if !ADDITIVE_ONLY && paint > 0.0 {
                spectral.add_sample(
                    rgb.map(|channel| channel / alpha),
                    sample_fraction,
                    previous_fraction,
                );
            }
            if ADDITIVE_ONLY || paint < 1.0 {
                for (average, channel) in sums.rgb.iter_mut().zip(rgb) {
                    *average = channel * sample_fraction / alpha + *average * previous_fraction;
                }
            }
        }
        sums.alpha += sample_alpha;
        if aliased_weight_and_alpha {
            sums.weight = sums.alpha;
        }
    }

    // The C blend uses a float spectral product and a double additive weight.
    let additive = 1.0 - f64::from(paint);
    let spec_rgb = if ADDITIVE_ONLY {
        [0.0; 3]
    } else {
        spectral.to_rgb()
    };
    for (average, spectral) in sums.rgb.iter_mut().zip(spec_rgb) {
        *average = (f64::from(spectral * paint) + additive * f64::from(*average)) as f32;
    }
    sums
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_schedule_crosses_gaps_and_draws_even_at_zero_rate() {
        let full = Q15 as u16;
        let mask = [full, full, 0, 4, full, full, 0, 0];
        let pixels = [
            [full, 0, 0, full],
            [0, full, 0, full],
            [0, 0, 0, full],
            [0, full, 0, full],
            [0, 0, full, full],
        ];
        let mut draws = 0;
        let schedule = Schedule {
            interval: 3,
            threshold: 0,
            next_random: || {
                draws += 1;
                0
            },
        };
        let sums = Sums {
            weight: 0.0,
            rgb: [0.0; 3],
            alpha: 0.0,
        };
        let result = accumulate_random(tile_runs(&mask, &pixels), sums, 0.0, false, schedule);
        assert_eq!(draws, 2);
        assert_eq!(result.weight, 2.0);
        assert_eq!(result.alpha, 2.0);
        assert_eq!(result.rgb, [0.5, 0.0, 0.5]);
    }
}
