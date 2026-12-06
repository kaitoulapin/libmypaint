// SPDX-License-Identifier: ISC
//
// libmypaint - The MyPaint Brush Library
// Copyright (C) 2007-2008 Martin Renold <martinxyz@gmx.ch>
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

//! Ten-band reflectance conversion and normal pigment mixing.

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
    [r, g, b].map(|sum| ((f64::from(sum) - EPSILON) / f64::from(OFFSET)).clamp(0.0, 1.0) as f32)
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
        let straight = color.map(|channel| f32::from(channel) / ONE as f32);
        Self {
            color,
            // The source reflectance and its logarithm are constant across the dab.
            log_reflectance: {
                let mut reflectance = upsample(straight);
                for channel in &mut reflectance {
                    *channel = fast_pow::log2(*channel);
                }
                reflectance
            },
            // Retain the minimum opacity used by the original pigment dab.
            opacity: opacity.max(150),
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
        let top_fraction = top as f32 / output_alpha as f32;
        let bottom_fraction = 1.0 - top_fraction;
        let background = [r, g, b].map(|channel| f32::from(channel) / f32::from(alpha));
        // The last two internal bands pad the SIMD groups. The projection
        // only sees the ten bands in TO_RGB.
        let mut mixed: [f32; PACKED_BANDS] = upsample(background);
        let mut top = self.log_reflectance;
        for band in &mut top {
            *band = fast_pow::exp2(top_fraction * *band);
        }
        for (band, top) in mixed.iter_mut().zip(top) {
            *band = top * fast_pow::exp2(bottom_fraction * fast_pow::log2(*band));
        }
        let scale = f32::from(output_alpha as u16);
        for (dst, reflectance) in pixel[..3].iter_mut().zip(spectral_to_rgb(&mixed)) {
            *dst = round_channel(reflectance * scale);
        }
        pixel[3] = output_alpha as u16;
    }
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
    use super::{Paint, round_channel};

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
}
