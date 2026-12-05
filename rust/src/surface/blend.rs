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

#[cfg(test)]
mod tests {
    use super::{apply_mask, erase_pixel, normal_and_eraser_pixel, normal_pixel};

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
    fn smudging_truncates_dab_alpha_before_scaling_source_alpha() {
        let mut pixel = [8000, 8000, 8000, 16000];
        normal_and_eraser_pixel::<false>(&mut pixel, 3, [32768; 3], 24576, 16384);
        assert_eq!(pixel, [7999, 7999, 7999, 15999]);
    }
}
