// SPDX-License-Identifier: ISC
//
// libmypaint - The MyPaint Brush Library
// Copyright (C) 2007-2014 Martin Renold <martinxyz@gmx.ch> et. al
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

const FRAC_BITS: u32 = 15;
const ONE: u16 = 1 << FRAC_BITS;

#[inline]
pub(crate) fn normal_pixel(pixel: &mut [u16; 4], coverage: u16, color: [u16; 3], opacity: u16) {
    let top = ((u32::from(coverage) * u32::from(opacity)) >> FRAC_BITS) as i32;
    let [r, g, b] = color;
    for (channel, source) in pixel.iter_mut().zip([r, g, b, ONE]) {
        // Factor out the destination to use one multiply per channel.
        // The signed shift preserves the C rounding for negative differences.
        let destination = i32::from(*channel);
        let difference = i32::from(source) - destination;
        *channel = (destination + (difference.wrapping_mul(top) >> FRAC_BITS)) as u16;
    }
}

#[inline]
pub(crate) fn normal_and_eraser_pixel<const CHECK_WEIGHTS: bool>(
    pixel: &mut [u16; 4],
    coverage: u16,
    color: [u16; 3],
    color_alpha: u16,
    opacity: u16,
) {
    let dab_alpha = (u32::from(coverage) * u32::from(opacity)) >> FRAC_BITS;
    let destination_weight = u32::from(ONE).wrapping_sub(dab_alpha);
    // The dab attenuates the destination independently of the source alpha.
    // Both alpha products are truncated separately in the fixed-point format.
    let source_weight = dab_alpha.wrapping_mul(u32::from(color_alpha)) >> FRAC_BITS;
    if CHECK_WEIGHTS && (dab_alpha > u32::from(ONE) || source_weight > dab_alpha) {
        blend_wrapping_channels(pixel, color, source_weight, destination_weight);
        return;
    }

    // The weights sum to at most 1.0, so two 32-bit lanes can share a
    // multiplication without the low lane carrying into the high lane.
    let [r, g, b] = color;
    let source_weight = u64::from(source_weight);
    let destination_weight = u64::from(destination_weight);
    let [dr, dg, db, da] = *pixel;
    let composite = |source: u64, destination: u64| {
        source
            .wrapping_mul(source_weight)
            .wrapping_add(destination.wrapping_mul(destination_weight))
    };
    let rg = composite(channel_pair(r, g), channel_pair(dr, dg));
    let ba = composite(channel_pair(b, ONE), channel_pair(db, da));
    *pixel = [
        (rg >> FRAC_BITS) as u16,
        (rg >> (32 + FRAC_BITS)) as u16,
        (ba >> FRAC_BITS) as u16,
        (ba >> (32 + FRAC_BITS)) as u16,
    ];
}

#[inline]
fn channel_pair(low: u16, high: u16) -> u64 {
    u64::from(low) | (u64::from(high) << 32)
}

// Keep the compatibility entry point's unsigned wraparound for non-Q15
// arguments as well.
#[cold]
fn blend_wrapping_channels(
    pixel: &mut [u16; 4],
    color: [u16; 3],
    source_weight: u32,
    destination_weight: u32,
) {
    let (rgb, alpha) = pixel.split_at_mut(3);
    let destination_alpha = destination_weight.wrapping_mul(u32::from(alpha[0])) >> FRAC_BITS;
    alpha[0] = (source_weight + destination_alpha) as u16;
    for (channel, source) in rgb.iter_mut().zip(color) {
        let source = source_weight.wrapping_mul(u32::from(source));
        let destination = destination_weight.wrapping_mul(u32::from(*channel));
        *channel = (source.wrapping_add(destination) >> FRAC_BITS) as u16;
    }
}

#[inline]
pub(crate) fn erase_pixel(pixel: &mut [u16; 4], coverage: u16, opacity: u16) {
    let dab_alpha = (u32::from(coverage) * u32::from(opacity)) >> FRAC_BITS;
    let destination_weight = u32::from(ONE).wrapping_sub(dab_alpha);
    for channel in pixel {
        *channel = (destination_weight.wrapping_mul(u32::from(*channel)) >> FRAC_BITS) as u16;
    }
}

#[inline]
pub(crate) fn lock_alpha_pixel(pixel: &mut [u16; 4], coverage: u16, color: [u16; 3], opacity: u16) {
    let dab_alpha = (u32::from(coverage) * u32::from(opacity)) >> FRAC_BITS;
    let [r, g, b, alpha] = *pixel;
    let destination_weight = u32::from(ONE).wrapping_sub(dab_alpha);
    let source_weight = dab_alpha.wrapping_mul(u32::from(alpha)) >> FRAC_BITS;
    if dab_alpha > u32::from(ONE) {
        blend_rgb(
            pixel,
            color.map(u32::from),
            source_weight,
            destination_weight,
        );
        return;
    }

    // With a Q15 dab alpha, source_weight <= 2 * dab_alpha even for a full u16
    // canvas alpha. The weights sum to at most 65536, so neither 32-bit lane carries.
    let [sr, sg, sb] = color;
    let rg = channel_pair(sr, sg) * u64::from(source_weight)
        + channel_pair(r, g) * u64::from(destination_weight);
    let b = u32::from(sb) * source_weight + u32::from(b) * destination_weight;
    *pixel = [
        (rg >> FRAC_BITS) as u16,
        (rg >> (32 + FRAC_BITS)) as u16,
        (b >> FRAC_BITS) as u16,
        alpha,
    ];
}

#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
#[target_feature(enable = "sse2")]
#[inline]
pub(super) fn lock_alpha_pixel_sse2(
    pixel: &mut [u16; 4],
    coverage: u16,
    color: [u16; 3],
    opacity: u16,
) {
    use core::arch::x86_64::{
        _mm_add_epi32, _mm_cvtsi64_si128, _mm_cvtsi128_si64, _mm_extract_epi16, _mm_madd_epi16,
        _mm_set1_epi16, _mm_set1_epi32, _mm_srli_epi32, _mm_unpacklo_epi16, _mm_xor_si128,
    };

    let top = (u32::from(coverage) * u32::from(opacity)) >> FRAC_BITS;
    let source_weight = top.wrapping_mul(u32::from(pixel[3])) >> FRAC_BITS;
    let destination_weight = u32::from(ONE).wrapping_sub(top);
    if (source_weight | destination_weight) >= u32::from(ONE) {
        lock_alpha_pixel(pixel, coverage, color, opacity);
        return;
    }

    let pack = |[r, g, b, a]: [u16; 4]| {
        let [r0, r1] = r.to_le_bytes();
        let [g0, g1] = g.to_le_bytes();
        let [b0, b1] = b.to_le_bytes();
        let [a0, a1] = a.to_le_bytes();
        _mm_cvtsi64_si128(i64::from_le_bytes([r0, r1, g0, g1, b0, b1, a0, a1]))
    };
    let [r, g, b] = color;
    let source = pack([r, g, b, 0]);
    let destination = pack(*pixel);
    let channels = _mm_unpacklo_epi16(source, destination);
    // Bias unsigned channels into signed lanes for the pairwise products.
    let channels = _mm_xor_si128(channels, _mm_set1_epi16(i16::MIN));
    let weights = _mm_set1_epi32((source_weight | (destination_weight << 16)) as i32);
    let bias = ((source_weight + destination_weight) << FRAC_BITS) as i32;
    let mixed = _mm_add_epi32(_mm_madd_epi16(channels, weights), _mm_set1_epi32(bias));
    let channels = _mm_srli_epi32::<{ FRAC_BITS as i32 }>(mixed);
    let rg = _mm_cvtsi128_si64(channels) as u64;
    pixel[0] = rg as u16;
    pixel[1] = (rg >> 32) as u16;
    pixel[2] = _mm_extract_epi16::<4>(channels) as u16;
}

#[inline]
fn blend_rgb(pixel: &mut [u16; 4], color: [u32; 3], source_weight: u32, destination_weight: u32) {
    for (channel, source) in pixel[..3].iter_mut().zip(color) {
        let source = source.wrapping_mul(source_weight);
        let destination = u32::from(*channel).wrapping_mul(destination_weight);
        *channel = (source.wrapping_add(destination) >> FRAC_BITS) as u16;
    }
}

#[inline]
fn interpolate_rgb(pixel: &mut [u16; 4], color: [u32; 3], dab_alpha: u32) {
    for (channel, source) in pixel[..3].iter_mut().zip(color) {
        // Factoring out the destination keeps one multiply. The final u16
        // cast gives the same result for signed shifts and C unsigned wrapping.
        let destination = i32::from(*channel);
        let product = (source as i32 - destination).wrapping_mul(dab_alpha as i32);
        *channel = (destination + (product >> FRAC_BITS)) as u16;
    }
}

/// A colorize dab keeps the target's luminance and alpha.
pub(crate) struct Colorize {
    color: [i32; 3],
    luminance: i32,
    stable_luminance: bool,
    min: i32,
    max: i32,
    opacity: u16,
}

impl Colorize {
    #[cfg_attr(
        all(target_arch = "x86_64", target_feature = "sse2"),
        target_feature(enable = "sse2")
    )]
    #[inline]
    pub(crate) fn new(color: [u16; 3], opacity: u16) -> Self {
        Self::new_with(color, opacity, |lum| {
            #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
            {
                use core::arch::x86_64::{_mm_cvttss_si32, _mm_set_ss};
                _mm_cvttss_si32(_mm_set_ss(lum))
            }
            #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
            {
                lum as i32
            }
        })
    }

    #[inline(always)]
    fn new_with(color: [u16; 3], opacity: u16, truncate: impl FnOnce(f32) -> i32) -> Self {
        let color = color.map(i32::from);
        let lum = luminance(color);
        let integer = truncate(lum);
        let fraction = lum - integer as f32;
        Self {
            color,
            luminance: integer,
            // The exact luma coefficients sum to 1. On u16 RGB plus an i16
            // shift, rounding across both luma evaluations is under 1/16.
            stable_luminance: (fraction - 0.5).abs() <= 7.0 / 16.0,
            min: color[0].min(color[1]).min(color[2]),
            max: color[0].max(color[1]).max(color[2]),
            opacity,
        }
    }

    #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
    #[inline]
    pub(crate) fn apply(&self, pixel: &mut [u16; 4], coverage: u16) {
        self.apply_with(pixel, coverage, |rgb| luminance(rgb) as i32);
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    #[target_feature(enable = "sse2")]
    #[inline]
    pub(crate) fn apply(&self, pixel: &mut [u16; 4], coverage: u16) {
        use core::arch::x86_64::{_mm_cvttss_si32, _mm_set_ss};
        self.apply_with(pixel, coverage, |rgb| {
            _mm_cvttss_si32(_mm_set_ss(luminance(rgb)))
        });
    }

    #[inline(always)]
    fn apply_with(&self, pixel: &mut [u16; 4], coverage: u16, luma: impl Fn([i32; 3]) -> i32) {
        let [r, g, b, alpha] = *pixel;
        let dab_alpha = (u32::from(coverage) * u32::from(self.opacity)) >> FRAC_BITS;
        let color = if alpha == 0 {
            [0; 3]
        } else {
            let straight = if alpha == ONE {
                [r, g, b].map(i32::from)
            } else {
                [r, g, b].map(|channel| {
                    (((u32::from(channel) << FRAC_BITS) / u32::from(alpha)) as u16) as i32
                })
            };
            let shift = i32::from((luma(straight) - self.luminance) as i16);
            let mut rgb = self.color.map(|channel| channel + shift);
            let min = self.min + shift;
            let max = self.max + shift;
            if min < 0 || max > i32::from(ONE) {
                let lum = if self.stable_luminance {
                    let floor = self.luminance + shift;
                    // C truncates non-integral negative luma toward zero.
                    floor + i32::from(floor < 0)
                } else {
                    luma(rgb)
                };
                // A flat shifted color can land outside the gamut after the
                // i16 narrowing. Its zero component deltas need no rescaling.
                if min < 0 {
                    let divisor = (lum - min).max(1);
                    rgb = rgb.map(|channel| lum + (channel - lum).wrapping_mul(lum) / divisor);
                }
                if max > i32::from(ONE) {
                    let divisor = (max - lum).max(1);
                    rgb = rgb.map(|channel| {
                        lum + (channel - lum).wrapping_mul(i32::from(ONE) - lum) / divisor
                    });
                }
            }
            rgb.map(|channel| (u32::from(channel as u16) * u32::from(alpha)) >> FRAC_BITS)
        };
        interpolate_rgb(pixel, color, dab_alpha);
    }
}

#[inline]
fn luminance([r, g, b]: [i32; 3]) -> f32 {
    const SCALE: f32 = ONE as f32;
    const RED: f32 = 0.2126 * SCALE;
    const GREEN: f32 = 0.7152 * SCALE;
    const BLUE: f32 = 0.0722 * SCALE;
    (r as f32 * RED + g as f32 * GREEN + b as f32 * BLUE) / SCALE
}

/// A posterize dab quantizes the canvas RGB directly, preserving alpha.
pub(crate) struct Posterize {
    levels: u16,
    reciprocal: u64,
    opacity: u16,
}

impl Posterize {
    #[inline]
    pub(crate) fn new(levels: core::num::NonZeroU16, opacity: u16) -> Self {
        let levels = levels.get();
        Self {
            levels,
            reciprocal: (1u64 << 32).div_ceil(u64::from(levels)),
            opacity,
        }
    }

    #[inline]
    pub(crate) fn apply<const TILE_LEVELS: bool>(&self, pixel: &mut [u16; 4], coverage: u16) {
        let levels = u32::from(self.levels);
        let [r, g, b, _] = *pixel;
        let quantized = [r, g, b].map(|channel| {
            if TILE_LEVELS {
                // For 1..=128 levels the C float product is exact. The rounded-up
                // reciprocal stays less than 1/levels above the exact quotient.
                let level = (u32::from(channel) * levels + u32::from(ONE) / 2) >> FRAC_BITS;
                ((u64::from(level << FRAC_BITS) * self.reciprocal) >> 32) as u32
            } else {
                let scaled = f32::from(channel) / f32::from(ONE) * f32::from(self.levels);
                let level = (f64::from(scaled) + 0.5) as u32;
                (level << FRAC_BITS) / levels
            }
        });
        let dab_alpha = (u32::from(coverage) * u32::from(self.opacity)) >> FRAC_BITS;
        interpolate_rgb(pixel, quantized, dab_alpha);
    }
}

/// Applies a pixel operation to the covered pixels in a run-length encoded dab.
#[inline]
pub(crate) fn apply_mask(
    mut mask: &[u16],
    mut pixels: &mut [[u16; 4]],
    mut blend_pixel: impl FnMut(&mut [u16; 4], u16),
) {
    while let Some((&coverage, tail)) = mask.split_first() {
        if coverage == 0 {
            let Some((&skip, rest)) = tail.split_first() else {
                return;
            };
            if skip == 0 || skip % 4 != 0 {
                return;
            }
            let Some(rest_pixels) = pixels.get_mut(usize::from(skip) / 4..) else {
                return;
            };
            pixels = rest_pixels;
            mask = rest;
        } else {
            let Some((pixel, rest_pixels)) = pixels.split_first_mut() else {
                return;
            };
            blend_pixel(pixel, coverage);
            pixels = rest_pixels;
            mask = tail;
        }
    }
}

/// Applies a mask produced by the tile renderer, whose skips are whole pixels.
#[inline]
pub(super) fn apply_tile_mask(
    mask: &[u16],
    pixels: &mut [[u16; 4]],
    mut blend_pixel: impl FnMut(&mut [u16; 4], u16),
) {
    let mut words = mask.iter();
    let mut pixels = pixels.iter_mut();
    while let Some(&coverage) = words.next() {
        if coverage == 0 {
            let Some(skip @ 4..) = words.next().copied() else {
                return;
            };
            pixels.nth(usize::from(skip) / 4 - 1);
        } else if let Some(pixel) = pixels.next() {
            blend_pixel(pixel, coverage);
        } else {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Colorize, ONE, Posterize, apply_mask, erase_pixel, lock_alpha_pixel, luminance,
        normal_and_eraser_pixel, normal_pixel,
    };
    use core::num::NonZeroU16;

    fn normal(mask: &[u16], pixels: &mut [[u16; 4]], color: [u16; 3], opacity: u16) {
        apply_mask(mask, pixels, |pixel, coverage| {
            normal_pixel(pixel, coverage, color, opacity);
        });
    }

    #[test]
    fn blends_only_covered_pixels_and_stops_at_the_terminator() {
        let initial = [4000, 6000, 8000, 10000];
        let mut pixels = [initial; 5];
        normal(
            &[0, 4, 16384, 32768, 0, 0, 32768],
            &mut pixels,
            [32000, 16000, 0],
            16384,
        );
        assert_eq!(
            pixels,
            [
                initial,
                [11000, 8500, 6000, 15692],
                [18000, 11000, 4000, 21384],
                initial,
                initial,
            ]
        );
    }

    #[test]
    fn stops_at_truncation_or_invalid_skip() {
        let initial = [4000, 6000, 8000, 10000];
        for mask in [&[0][..], &[0, 2, 32768], &[0, 8, 32768]] {
            let mut pixels = [initial];
            normal(mask, &mut pixels, [32768; 3], 32768);
            assert_eq!(pixels, [initial]);
        }
        normal(&[32768, 32768], &mut [], [32768; 3], 32768);
    }

    #[test]
    fn erasing_attenuates_all_channels() {
        let mut pixel = [4000, 6000, 8000, 10000];
        erase_pixel(&mut pixel, 32768, 16384);
        assert_eq!(pixel, [2000, 3000, 4000, 5000]);
    }

    #[test]
    fn alpha_lock_keeps_q15_truncation_for_full_u16_canvas_alpha() {
        let mut pixel = [65535; 4];
        lock_alpha_pixel(&mut pixel, ONE, [65535, ONE, 1], ONE);
        assert_eq!(pixel, [65532, 65535, 1, 65535]);
    }

    #[test]
    fn smudging_truncates_dab_alpha_before_scaling_source_alpha() {
        let mut pixel = [8000, 8000, 8000, 16000];
        normal_and_eraser_pixel::<false>(&mut pixel, 3, [32768; 3], 24576, 16384);
        assert_eq!(pixel, [7999, 7999, 7999, 15999]);
    }

    #[test]
    fn posterize_rounds_half_up_and_preserves_alpha() {
        let mut pixel = [8191, 8192, 8193, 4000];
        let dab = Posterize::new(NonZeroU16::new(2).unwrap(), 32768);
        dab.apply::<true>(&mut pixel, 32768);
        assert_eq!(pixel, [0, 16384, 16384, 4000]);
    }

    #[test]
    fn colorizing_white_with_black_handles_the_degenerate_luma_clip() {
        let mut pixel = [ONE; 4];
        let dab = Colorize::new_with([0; 3], ONE, |lum| lum as i32);
        dab.apply_with(&mut pixel, ONE, |rgb| luminance(rgb) as i32);
        assert_eq!(pixel, [ONE; 4]);
    }
}
