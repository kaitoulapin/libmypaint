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

/// Blends premultiplied 15-bit RGBA pixels using a run-length encoded dab mask.
pub(crate) fn normal(mut mask: &[u16], mut pixels: &mut [[u16; 4]], color: [u16; 3], opacity: u16) {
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
            normal_pixel(pixel, coverage, color, opacity);
            pixels = rest_pixels;
            mask = tail;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normal;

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
}
