// SPDX-License-Identifier: ISC
//
// libmypaint - The MyPaint Brush Library
// Copyright (C) 2007-2014 Martin Renold <martinxyz@gmx.ch> et. al.
//
// Permission to use, copy, modify, and/or distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

//! Ten-band reflectance conversion and pigment mixing.

#![allow(
    clippy::excessive_precision,
    reason = "Keep the original C coefficients"
)]

mod fast_pow;

use super::blend::normal_pixel;

pub(crate) const BANDS: usize = 10;
const PACKED_BANDS: usize = 12;
const EPSILON: f64 = 0.001;
const OFFSET: f32 = (1.0 - EPSILON) as f32;
// The lower adjacent reciprocal preserves the original division's binary32
// result across the entire unclipped range. The nearest reciprocal rounds
// differently at the midpoint for f32::from_bits(0x3d4d_f7cf).
const INVERSE_OFFSET: f64 = (1.0 / OFFSET as f64).next_down();
const ONE: u32 = 1 << 15;

const RED: [f32; PACKED_BANDS] = [
    0.009281362787953,
    0.009732627042016,
    0.011254252737167,
    0.015105578649573,
    0.024797924177217,
    0.083622585502406,
    0.977865045723212,
    1.000000000000000,
    0.999961046144372,
    0.999999992756822,
    0.999961046144372,
    0.999999992756822,
];

const GREEN: [f32; PACKED_BANDS] = [
    0.002854127435775,
    0.003917589679914,
    0.012132151699187,
    0.748259205918013,
    1.000000000000000,
    0.865695937531795,
    0.037477469241101,
    0.022816789725717,
    0.021747419446456,
    0.021384940572308,
    0.021747419446456,
    0.021384940572308,
];

const BLUE: [f32; PACKED_BANDS] = [
    0.537052150373386,
    0.546646402401469,
    0.575501819073983,
    0.258778829633924,
    0.041709923751716,
    0.012662638828324,
    0.007485593127390,
    0.006766900622462,
    0.006699764779016,
    0.006676219883241,
    0.006699764779016,
    0.006676219883241,
];

// Store RGB together so the three independent projection sums can share SIMD lanes.
const TO_RGB: [[f32; 4]; BANDS] = [
    [
        0.026595621243689,
        -0.032601672674412,
        0.339475473216284,
        0.0,
    ],
    [
        0.049779426257903,
        -0.061021043498478,
        0.635401374177222,
        0.0,
    ],
    [
        0.022449850859496,
        -0.052490001018404,
        0.771520797089589,
        0.0,
    ],
    [
        -0.218453689278271,
        0.206659098273522,
        0.113222640692379,
        0.0,
    ],
    [
        -0.256894883201278,
        0.572496335158169,
        -0.055251113343776,
        0.0,
    ],
    [
        0.445881722194840,
        0.317837248815438,
        -0.048222578468680,
        0.0,
    ],
    [
        0.772365886289756,
        -0.021216624031211,
        -0.012966666339586,
        0.0,
    ],
    [
        0.194498761382537,
        -0.019387668756117,
        -0.001523814504223,
        0.0,
    ],
    [
        0.014038157587820,
        -0.001521339050858,
        -0.000094718948810,
        0.0,
    ],
    [
        0.007687264480513,
        -0.000835181622534,
        -0.000051604594741,
        0.0,
    ],
];

/// Upsamples straight RGB into the original weighted-geometric-mean primaries.
#[inline]
pub(crate) fn rgb_to_spectral(rgb: [f32; 3]) -> [f32; BANDS] {
    upsample(rgb)
}

#[inline]
fn upsample<const N: usize>(rgb: [f32; 3]) -> [f32; N] {
    // The C epsilon is double precision, while the products are float.
    let [r, g, b] = rgb.map(|channel| (f64::from(channel * OFFSET) + EPSILON) as f32);
    core::array::from_fn(|i| RED[i] * r + GREEN[i] * g + BLUE[i] * b)
}

/// Projects the reflectance back to straight RGB, with the original gamut clipping.
#[inline]
pub(crate) fn spectral_to_rgb(spectral: &[f32]) -> [f32; 3] {
    let mut rgb = [0.0; 4];
    for (&sample, coefficients) in spectral.iter().zip(&TO_RGB) {
        for (sum, coefficient) in rgb.iter_mut().zip(coefficients) {
            *sum += coefficient * sample;
        }
    }
    let [r, g, b, _] = rgb;
    [r, g, b].map(|sum| ((f64::from(sum) - EPSILON) * INVERSE_OFFSET).clamp(0.0, 1.0) as f32)
}

#[inline(always)]
fn log_reflectance(rgb: [f32; 3]) -> [f32; PACKED_BANDS] {
    let mut reflectance = upsample(rgb);
    for channel in &mut reflectance {
        *channel = fast_pow::log2(*channel);
    }
    reflectance
}

#[inline(always)]
fn mix_reflectance(
    mut top: [f32; PACKED_BANDS],
    bottom: &mut [f32; PACKED_BANDS],
    top_fraction: f32,
    bottom_fraction: f32,
) {
    for band in &mut top {
        *band = fast_pow::exp2(top_fraction * *band);
    }
    for (band, top) in bottom.iter_mut().zip(top) {
        *band = top * fast_pow::exp2(bottom_fraction * fast_pow::log2(*band));
    }
}

/// Running reflectance for a tile's weighted color samples.
pub(crate) struct SampledReflectance([f32; PACKED_BANDS]);

impl SampledReflectance {
    pub(crate) const EMPTY: Self = Self([0.0; PACKED_BANDS]);

    #[inline]
    pub(crate) fn from_rgb(rgb: [f32; 3]) -> Self {
        Self(upsample(rgb))
    }

    #[inline]
    pub(crate) fn add_sample(
        &mut self,
        rgb: [f32; 3],
        sample_fraction: f32,
        previous_fraction: f32,
    ) {
        mix_reflectance(
            log_reflectance(rgb),
            &mut self.0,
            sample_fraction,
            previous_fraction,
        );
    }

    #[inline]
    pub(crate) fn to_rgb(&self) -> [f32; 3] {
        spectral_to_rgb(&self.0)
    }
}

/// Pigment and opacity shared by all covered pixels in a dab.
pub(crate) struct Paint {
    color: [u16; 3],
    opacity: u16,
    log_reflectance: [f32; PACKED_BANDS],
}

impl Paint {
    #[inline(always)]
    pub(crate) fn new(color: [u16; 3], opacity: u16) -> Self {
        // Normal paint and alpha lock share the original opacity floor.
        Self::with_opacity(color, opacity.max(150))
    }

    #[inline(always)]
    pub(crate) fn with_opacity(color: [u16; 3], opacity: u16) -> Self {
        let straight = color.map(|channel| f32::from(channel) / ONE as f32);
        Self {
            color,
            // The source reflectance and its logarithm are constant across the dab.
            log_reflectance: log_reflectance(straight),
            opacity,
        }
    }

    #[inline(always)]
    pub(crate) fn apply(&self, pixel: &mut [u16; 4], coverage: u16) {
        let [r, g, b, alpha] = *pixel;
        if alpha == 0 {
            normal_pixel(pixel, coverage, self.color, self.opacity);
            return;
        }
        let top = u32::from(coverage) * u32::from(self.opacity) / ONE;
        let bottom = ONE.wrapping_sub(top);
        let output_alpha = top + bottom.wrapping_mul(u32::from(alpha)) / ONE;
        self.write_spectral_rgb(
            pixel,
            [r, g, b],
            alpha,
            output_alpha as u16,
            top as f32 / output_alpha as f32,
        );
        pixel[3] = output_alpha as u16;
    }

    #[inline(always)]
    pub(crate) fn apply_lock_alpha(&self, pixel: &mut [u16; 4], coverage: u16) {
        // A premultiplied transparent pixel already has the locked result.
        if *pixel == [0; 4] {
            return;
        }
        let [r, g, b, alpha] = *pixel;
        let top = u32::from(coverage) * u32::from(self.opacity) / ONE;
        let bottom = ONE.wrapping_sub(top);
        let top = top.wrapping_mul(u32::from(alpha)) / ONE;
        if alpha == 0 {
            let rgb = self.additive_rgb([r, g, b], top, bottom);
            pixel[..3].copy_from_slice(&rgb.map(|channel| channel as u16));
            return;
        }
        let total = top + bottom.wrapping_mul(u32::from(alpha)) / ONE;
        if total == 0 {
            // Both Q15 weights can truncate to zero at one unit of alpha.
            pixel[..3].fill(0);
            return;
        }
        self.write_spectral_rgb(pixel, [r, g, b], alpha, alpha, top as f32 / total as f32);
    }

    #[inline(always)]
    pub(crate) fn apply_eraser(&self, pixel: &mut [u16; 4], coverage: u16, source_alpha: u16) {
        let [r, g, b, alpha] = *pixel;
        let top = u32::from(coverage) * u32::from(self.opacity) / ONE;
        let bottom = ONE.wrapping_sub(top);
        let adjusted_top = top.wrapping_mul(u32::from(source_alpha)) / ONE;
        let retained = bottom.wrapping_mul(u32::from(alpha)) / ONE;
        let output_alpha = adjusted_top + retained;

        let rgb = if alpha <= ADDITIVE_ALPHA_MAX {
            self.additive_rgb([r, g, b], adjusted_top, bottom)
                .map(|channel| channel as u16)
        } else {
            let weight =
                (top as f32 / (top + retained) as f32) * (f32::from(source_alpha) / ONE as f32);
            let spectral = self.mix([r, g, b], alpha, weight);
            if alpha >= SPECTRAL_ALPHA_MIN {
                spectral.map(|channel| (channel * output_alpha as f32) as u32 as u16)
            } else {
                let factor = spectral_blend_factor(f32::from(alpha) / ONE as f32);
                let additive = self.additive_rgb([r, g, b], adjusted_top, bottom);
                core::array::from_fn(|i| {
                    let channel = (1.0 - factor) * additive[i] as f32
                        + (factor * spectral[i]) * output_alpha as f32;
                    channel as u32 as u16
                })
            }
        };
        *pixel = [rgb[0], rgb[1], rgb[2], output_alpha as u16];
    }

    #[inline(always)]
    fn additive_rgb(&self, background: [u16; 3], top: u32, bottom: u32) -> [u32; 3] {
        core::array::from_fn(|i| {
            let source = top.wrapping_mul(u32::from(self.color[i]));
            let destination = bottom.wrapping_mul(u32::from(background[i]));
            source.wrapping_add(destination) / ONE
        })
    }

    #[inline(always)]
    fn write_spectral_rgb(
        &self,
        pixel: &mut [u16; 4],
        background: [u16; 3],
        alpha: u16,
        output_alpha: u16,
        top_fraction: f32,
    ) {
        let rgb = self.mix(background, alpha, top_fraction);
        for (dst, reflectance) in pixel[..3].iter_mut().zip(rgb) {
            *dst = round_channel(reflectance * f32::from(output_alpha));
        }
    }

    #[inline(always)]
    fn mix(&self, background: [u16; 3], alpha: u16, top_fraction: f32) -> [f32; 3] {
        let bottom_fraction = 1.0 - top_fraction;
        let background = background.map(|channel| f32::from(channel) / f32::from(alpha));
        // The last two internal bands pad the SIMD groups. The projection
        // only sees the ten bands in TO_RGB.
        let mut mixed: [f32; PACKED_BANDS] = upsample(background);
        mix_reflectance(
            self.log_reflectance,
            &mut mixed,
            top_fraction,
            bottom_fraction,
        );
        spectral_to_rgb(&mixed)
    }
}

// At these Q15 endpoints the clamped transition is purely additive or spectral.
const ADDITIVE_ALPHA_MAX: u16 = 585;
const SPECTRAL_ALPHA_MIN: u16 = 23_991;

/// Smooth transition from additive to spectral blending as canvas alpha rises.
#[inline]
pub(crate) fn spectral_blend_factor(alpha: f32) -> f32 {
    let shifted = alpha * 8.0 - 3.0;
    0.5 + shifted / (1.0 + shifted.abs() * 1.65)
}

#[inline(always)]
fn round_channel(value: f32) -> u16 {
    // At 2^23 f32 numbers are spaced one apart. Correct ties that round
    // down so this agrees with the C double-precision add-and-truncate.
    const BIAS: f32 = 8_388_608.0;
    let biased = value + BIAS;
    let nearest = biased - BIAS;
    let tie_rounded_down = value - nearest == 0.5;
    (biased.to_bits() + u32::from(tie_rounded_down)) as u16
}

#[cfg(test)]
mod tests {
    use super::{
        ADDITIVE_ALPHA_MAX, ONE, Paint, SPECTRAL_ALPHA_MIN, round_channel, spectral_blend_factor,
    };

    #[test]
    fn paint_on_transparent_pixels_keeps_the_minimum_opacity() {
        let mut pixel = [0; 4];
        Paint::new([32768, 16384, 4096], 0).apply(&mut pixel, 32768);
        assert_eq!(pixel, [150, 75, 18, 150]);
    }

    #[test]
    fn pigment_mix_with_partial_alpha_preserves_c_rounding() {
        let mut pixel = [6000, 10000, 12000, 16000];
        Paint::new([12000, 18000, 6000], 19000).apply(&mut pixel, 28000);
        assert_eq!(pixel, [8913, 14039, 7201, 24307]);
    }

    #[test]
    fn channel_rounding_matches_double_precision_on_either_side_of_half() {
        for integer in 0..u16::MAX {
            let half = f32::from(integer) + 0.5;
            for value in [half.next_down(), half, half.next_up()] {
                assert_eq!(round_channel(value), (f64::from(value) + 0.5) as u16);
            }
        }
    }

    #[test]
    fn lock_alpha_keeps_alpha_when_q15_weights_truncate_to_zero() {
        let mut pixel = [1; 4];
        Paint::new([32768, 0, 16384], 16384).apply_lock_alpha(&mut pixel, 32768);
        assert_eq!(pixel, [0, 0, 0, 1]);
    }

    #[test]
    fn lock_alpha_preserves_the_legacy_rgb_attenuation_at_zero_alpha() {
        let paint = Paint::new([32768, 32768, 32768], 16384);
        let mut transparent = [0; 4];
        paint.apply_lock_alpha(&mut transparent, 32768);
        assert_eq!(transparent, [0; 4]);
        let mut unpremultiplied = [1200, 4000, 18000, 0];
        paint.apply_lock_alpha(&mut unpremultiplied, 32768);
        assert_eq!(unpremultiplied, [600, 2000, 9000, 0]);
    }

    #[test]
    fn pigment_alpha_modes_preserve_their_distinct_c_rounding() {
        let original = [2000, 9000, 13000, 26000];
        let paint = Paint::new([30000, 28000, 500], 18000);
        let mut locked = original;
        let mut erased = original;
        paint.apply_lock_alpha(&mut locked, 30000);
        paint.apply_eraser(&mut erased, 30000, 19000);
        assert_eq!(locked, [6932, 14768, 3662, 26000]);
        assert_eq!(erased, [3777, 10889, 5036, 22479]);
    }

    #[test]
    fn high_canvas_alpha_keeps_spectral_mixing_for_a_clear_eraser() {
        let mut pixel = [2000, 9000, 13000, 26000];
        Paint::with_opacity([30000, 28000, 500], 18000).apply_eraser(&mut pixel, 30000, 0);
        assert_eq!(pixel, [994, 4473, 6460, 12924]);
    }

    #[test]
    fn eraser_fast_paths_match_the_clamped_transition() {
        for alpha in 0..=u16::MAX {
            let factor = spectral_blend_factor(f32::from(alpha) / ONE as f32).clamp(0.0, 1.0);
            assert_eq!(factor == 0.0, alpha <= ADDITIVE_ALPHA_MAX);
            assert_eq!(factor == 1.0, alpha >= SPECTRAL_ALPHA_MIN);
        }
    }
}
