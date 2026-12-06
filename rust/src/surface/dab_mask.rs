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

//! Coverage and run-length encoding of a brush dab clipped to one tile.

use core::ops::Range;

const CHANNELS: i32 = 4;
const Q15_SCALE: f32 = 32768.0;
const ANTIALIAS_RADIUS: f32 = 3.0;
const ROW_CHUNK: usize = 64;
// Leave a rounding margin when clipping the rotated footprint to the tile.
const SUBPIXEL_MARGIN: f32 = 1.0 / 1024.0;
// The radius of a circle of unit area, rounded as in the original sqrtf call.
const UNIT_AREA_RADIUS: f32 = f32::from_bits(0x3f10_6eba);

/// Subpixel coordinates are relative to the top-left corner of the tile.
pub(crate) struct Dab {
    pub center: [f32; 2],
    pub radius: f32,
    pub hardness: f32,
    pub softness: f32,
    pub aspect_ratio: f32,
    /// Cosine and sine of the brush angle.
    pub axis: [f32; 2],
}

struct MaskEncoder<Write> {
    write: Write,
    next_pixel: i32,
}

impl<Write: FnMut(&[u16])> MaskEncoder<Write> {
    #[inline(always)]
    fn cover(&mut self, pixel: i32, coverage: u16) {
        if coverage != 0 {
            self.write_run(pixel, &[coverage]);
        }
    }

    #[inline(always)]
    fn write_run(&mut self, pixel: i32, coverage: &[u16]) {
        let skip = pixel - self.next_pixel;
        if skip != 0 {
            (self.write)(&[0, (skip * CHANNELS) as u16]);
        }
        (self.write)(coverage);
        self.next_pixel = pixel + coverage.len() as i32;
    }

    #[inline]
    fn encode_row(&mut self, mut pixel: i32, mut coverage: &[u16]) {
        loop {
            let first = find_word::<false>(coverage);
            if first == coverage.len() {
                break;
            }
            coverage = &coverage[first..];
            pixel += first as i32;
            let end = find_word::<true>(coverage);
            let (run, tail) = coverage.split_at(end);
            self.write_run(pixel, run);
            pixel += end as i32;
            coverage = tail;
        }
    }
}

#[inline]
fn find_word<const ZERO: bool>(coverage: &[u16]) -> usize {
    let (groups, tail) = coverage.as_chunks::<4>();
    for (i, &[a, b, c, d]) in groups.iter().enumerate() {
        let packed =
            u64::from(a) | (u64::from(b) << 16) | (u64::from(c) << 32) | (u64::from(d) << 48);
        // Subtracting one in each lane sets a high bit in at least one lane
        // exactly when the group contains a zero word.
        let matches = if ZERO {
            packed.wrapping_sub(0x0001_0001_0001_0001) & !packed & 0x8000_8000_8000_8000 != 0
        } else {
            packed != 0
        };
        if matches {
            let offset = [a, b, c, d]
                .into_iter()
                .position(|word| (word == 0) == ZERO)
                .unwrap_or(4);
            return i * 4 + offset;
        }
    }
    groups.len() * 4
        + tail
            .iter()
            .position(|&word| (word == 0) == ZERO)
            .unwrap_or(tail.len())
}

struct Opacity {
    hardness: f32,
    inner_offset: f32,
    inner_slope: f32,
    outer_offset: f32,
    outer_slope: f32,
}

impl Opacity {
    fn new(hardness: f32, softness: f32) -> Self {
        // Two linear segments describe the falloff from the center to the edge.
        let peak = 1.0 - softness;
        let outer = hardness / (1.0 - hardness) * peak;
        // Scale the coefficients by a power of two once, before interpolation.
        Self {
            hardness,
            inner_offset: peak * Q15_SCALE,
            inner_slope: (-(1.0 / hardness - 1.0) * peak) * Q15_SCALE,
            outer_offset: outer * Q15_SCALE,
            outer_slope: -outer * Q15_SCALE,
        }
    }

    #[inline(always)]
    fn coverage(&self, distance: f32) -> u16 {
        let opacity = if distance <= self.hardness {
            self.inner_offset + distance * self.inner_slope
        } else if distance <= 1.0 {
            self.outer_offset + distance * self.outer_slope
        } else {
            return 0;
        };
        opacity as u16
    }

    #[inline(always)]
    fn row_coverage(&self, distance: f32) -> u16 {
        let (offset, slope) = if distance <= self.hardness {
            (self.inner_offset, self.inner_slope)
        } else {
            (self.outer_offset, self.outer_slope)
        };
        let opacity = offset + distance * slope;
        let scaled = opacity.max(0.0).min(u16::MAX as f32);
        // At 2^23, f32 spacing is one. Correct the rounding of the
        // biased value to get the same truncation as a float-to-int cast.
        const BIAS: f32 = 8_388_608.0;
        let biased = scaled + BIAS;
        let rounded_up = biased - BIAS > scaled;
        let coverage = biased.to_bits().wrapping_sub(u32::from(rounded_up)) as u16;
        if distance <= 1.0 { coverage } else { 0 }
    }
}

struct Geometry {
    center: [f32; 2],
    axis: [f32; 2],
    aspect_ratio: f32,
    inverse_radius_sq: f32,
    axis_length_sq: f32,
}

impl Geometry {
    #[inline(always)]
    fn radius_squared(&self, x: f32, y: f32) -> f32 {
        let [cos, sin] = self.axis;
        let across = (y * cos - x * sin) * self.aspect_ratio;
        let along = y * sin + x * cos;
        across * across + along * along
    }

    #[inline(always)]
    fn antialiased_distance<const UNIT_AXIS: bool>(&self, x: i32, y: i32, aa_start: f32) -> f32 {
        let [cos, sin] = self.axis;
        let right = self.center[0] - x as f32;
        let bottom = self.center[1] - y as f32;
        let center_x = right - 0.5;
        let center_y = bottom - 0.5;
        let left = right - 1.0;
        let top = bottom - 1.0;

        let (near_x, near_y, near) = if left < 0.0 && right > 0.0 && top < 0.0 && bottom > 0.0 {
            (0.0, 0.0, 0.0)
        } else {
            // Project the pixel center onto the dab's axis, then clip to the pixel.
            let dot = center_x * cos + center_y * sin;
            let projection = if UNIT_AXIS {
                dot
            } else {
                dot / self.axis_length_sq
            };
            let near_x = clip(cos * projection, left, right);
            let near_y = clip(sin * projection, top, bottom);
            let near = self.radius_squared(near_x, near_y) * self.inverse_radius_sq;
            if near > 1.0 {
                return near;
            }
            (near_x, near_y, near)
        };

        let side = (center_x - cos) * sin - cos * (center_y + sin);
        let (far_x, far_y) = if side < 0.0 {
            (
                near_x - sin * UNIT_AREA_RADIUS,
                near_y + cos * UNIT_AREA_RADIUS,
            )
        } else {
            (
                near_x + sin * UNIT_AREA_RADIUS,
                near_y - cos * UNIT_AREA_RADIUS,
            )
        };
        let far_radius_sq = self.radius_squared(far_x, far_y);
        let far = far_radius_sq * self.inverse_radius_sq;
        if far_radius_sq < aa_start {
            (far + near) * 0.5
        } else {
            1.0 - (1.0 - near) / (1.0 + (far - near))
        }
    }
}

#[inline(always)]
fn clip(value: f32, low: f32, high: f32) -> f32 {
    if value > high {
        high
    } else if value < low {
        low
    } else {
        value
    }
}

fn pixel_bounds(center: f32, extent: f32, tile_size: i32, antialias: bool) -> Range<i32> {
    // The antialiased path samples inside the pixel, while the regular path
    // samples its center. Use ceil/floor to keep every possible sample.
    let left = if antialias { 1.0 } else { 0.5 };
    let right = if antialias { 0.0 } else { 0.5 };
    let first = center - extent - left;
    let last = center + extent - right;
    if last < 0.0 {
        return 0..0;
    }
    let floor = (first as i32).max(0);
    let start = floor.saturating_add(i32::from((floor as f32) < first));
    let end = (last as i32).saturating_add(1).min(tile_size);
    start..end
}

/// Writes Q15 coverages, zero-and-skip pairs in channel units, and a final zero pair.
#[inline]
pub(crate) fn render(dab: Dab, tile_size: i32, write: impl FnMut(&[u16])) {
    let antialias = dab.radius < ANTIALIAS_RADIUS;
    let aspect_ratio = dab.aspect_ratio.max(1.0);
    let [cos, sin] = dab.axis;
    let [extent_x, extent_y] = if aspect_ratio > 1.0 {
        let short_axis = 1.0 / aspect_ratio;
        let short_axis_sq = short_axis * short_axis;
        let (cos_sq, sin_sq) = (cos * cos, sin * sin);
        // Bound the two projected ellipse radii using sqrt(t) <= (1 + t) / 2.
        [
            dab.radius * (0.5 + 0.5 * (cos_sq + sin_sq * short_axis_sq)),
            dab.radius * (0.5 + 0.5 * (sin_sq + cos_sq * short_axis_sq)),
        ]
    } else {
        [dab.radius; 2]
    };
    let margin = SUBPIXEL_MARGIN + dab.radius * (16.0 * f32::EPSILON);
    let columns = pixel_bounds(dab.center[0], extent_x + margin, tile_size, antialias);
    let rows = pixel_bounds(dab.center[1], extent_y + margin, tile_size, antialias);
    let mut mask = MaskEncoder {
        write,
        next_pixel: 0,
    };
    if !columns.is_empty() && !rows.is_empty() {
        let opacity = Opacity::new(dab.hardness.clamp(0.0, 1.0), dab.softness);
        let geometry = Geometry {
            center: dab.center,
            axis: dab.axis,
            aspect_ratio,
            inverse_radius_sq: 1.0 / (dab.radius * dab.radius),
            axis_length_sq: cos * cos + sin * sin,
        };
        if antialias {
            let inner = (dab.radius - 1.0).max(0.0);
            let aa_start = inner * (inner / geometry.aspect_ratio);
            if geometry.axis_length_sq == 1.0 {
                render_antialiased::<true>(
                    geometry, opacity, tile_size, aa_start, columns, rows, &mut mask,
                );
            } else {
                render_antialiased::<false>(
                    geometry, opacity, tile_size, aa_start, columns, rows, &mut mask,
                );
            }
        } else {
            render_rows(geometry, opacity, tile_size, columns, rows, &mut mask);
        }
    }
    (mask.write)(&[0, 0]);
}

#[inline]
fn render_antialiased<const UNIT_AXIS: bool>(
    geometry: Geometry,
    opacity: Opacity,
    tile_size: i32,
    aa_start: f32,
    columns: Range<i32>,
    rows: Range<i32>,
    mask: &mut MaskEncoder<impl FnMut(&[u16])>,
) {
    for y in rows {
        let row = y * tile_size;
        for x in columns.clone() {
            let distance = geometry.antialiased_distance::<UNIT_AXIS>(x, y, aa_start);
            mask.cover(row + x, opacity.coverage(distance));
        }
    }
}

#[inline]
fn render_rows(
    geometry: Geometry,
    opacity: Opacity,
    tile_size: i32,
    columns: Range<i32>,
    rows: Range<i32>,
    mask: &mut MaskEncoder<impl FnMut(&[u16])>,
) {
    let [cos, sin] = geometry.axis;
    let mut coverage = [0; ROW_CHUNK];
    let mut x_sin = [0.0; ROW_CHUNK];
    let mut x_cos = [0.0; ROW_CHUNK];
    let width = (columns.end - columns.start) as usize;
    if width <= ROW_CHUNK {
        // Pad the calculation to whole vector groups. Encode only the visible columns.
        let lanes = width.next_multiple_of(4);
        for (i, (x_sin, x_cos)) in x_sin[..lanes]
            .iter_mut()
            .zip(&mut x_cos[..lanes])
            .enumerate()
        {
            let dx = ((columns.start + i as i32) as f32 + 0.5) - geometry.center[0];
            *x_sin = dx * sin;
            *x_cos = dx * cos;
        }
        for y in rows {
            let dy = (y as f32 + 0.5) - geometry.center[1];
            let y_cos = dy * cos;
            let y_sin = dy * sin;
            for ((value, &x_sin), &x_cos) in coverage[..lanes]
                .iter_mut()
                .zip(&x_sin[..lanes])
                .zip(&x_cos[..lanes])
            {
                let across = (y_cos - x_sin) * geometry.aspect_ratio;
                let along = y_sin + x_cos;
                let distance = (across * across + along * along) * geometry.inverse_radius_sq;
                *value = opacity.row_coverage(distance);
            }
            mask.encode_row(y * tile_size + columns.start, &coverage[..width]);
        }
    } else {
        for y in rows {
            let dy = (y as f32 + 0.5) - geometry.center[1];
            let row = y * tile_size;
            for x in columns.clone() {
                let dx = (x as f32 + 0.5) - geometry.center[0];
                let distance = geometry.radius_squared(dx, dy) * geometry.inverse_radius_sq;
                mask.cover(row + x, opacity.coverage(distance));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotated_antialiased_dab_preserves_c_mask_words() {
        let radians = (f64::from(42.0_f32 / 360.0 * 2.0) * core::f64::consts::PI) as f32;
        let angle = f64::from(radians);
        let dab = Dab {
            center: [0.25, 0.9],
            radius: 1.25,
            hardness: 0.7,
            softness: 0.1,
            aspect_ratio: 2.0,
            axis: [angle.cos() as f32, angle.sin() as f32],
        };
        let mut mask = Vec::new();
        render(dab, 64, |words| mask.extend_from_slice(words));
        assert_eq!(mask, [23816, 6377, 0, 248, 22279, 0, 0]);
    }

    #[test]
    fn opaque_dab_encodes_a_full_nondefault_tile() {
        let dab = Dab {
            center: [2.0, 2.0],
            radius: 3.0,
            hardness: 1.0,
            softness: 0.0,
            aspect_ratio: 1.0,
            axis: [1.0, 0.0],
        };
        let mut mask = Vec::new();
        render(dab, 4, |words| mask.extend_from_slice(words));
        assert_eq!(mask, [[32768; 16].as_slice(), &[0, 0]].concat());
    }
}
