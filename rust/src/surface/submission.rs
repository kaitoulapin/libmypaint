// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Prepare dabs for the tile queues and accumulate the affected rectangles.

use super::queue::TileIndex;

pub(crate) struct DabInput {
    pub center: [f32; 2],
    pub radius: f32,
    pub color: [f32; 3],
    pub opacity: f32,
    pub hardness: f32,
    pub softness: f32,
    pub alpha: f32,
    pub aspect_ratio: f32,
    pub angle: f32,
    pub lock_alpha: f32,
    pub colorize: f32,
    pub posterize: f32,
    pub posterize_levels: f32,
    pub paint: f32,
}

/// Layout of `OperationDataDrawDab` in `operationqueue.h`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OperationDataDrawDab {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub color: [u16; 3],
    pub alpha: f32,
    pub opacity: f32,
    pub hardness: f32,
    pub softness: f32,
    pub aspect_ratio: f32,
    pub angle: f32,
    pub normal: f32,
    pub lock_alpha: f32,
    pub colorize: f32,
    pub posterize: f32,
    pub posterize_levels: f32,
    pub paint: f32,
}

impl OperationDataDrawDab {
    // Avoid materializing and copying the prepared operation between calls.
    #[inline(always)]
    pub(crate) fn prepare(input: &DabInput) -> Option<Self> {
        let opacity = input.opacity.clamp(0.0, 1.0);
        let hardness = input.hardness.clamp(0.0, 1.0);
        let softness = input.softness.clamp(0.0, 1.0);
        if input.radius < 0.1 || hardness == 0.0 || softness == 1.0 || opacity == 0.0 {
            return None;
        }
        let lock_alpha = input.lock_alpha.clamp(0.0, 1.0);
        let colorize = input.colorize.clamp(0.0, 1.0);
        let posterize = input.posterize.clamp(0.0, 1.0);
        let [x, y] = input.center;
        Some(Self {
            x,
            y,
            radius: input.radius,
            color: input.color.map(|c| (c.clamp(0.0, 1.0) * 32768.0) as u16),
            alpha: input.alpha.clamp(0.0, 1.0),
            opacity,
            hardness,
            softness,
            aspect_ratio: input.aspect_ratio.clamp(1.0, f32::INFINITY),
            angle: input.angle,
            normal: (1.0 - lock_alpha) * (1.0 - colorize) * (1.0 - posterize),
            lock_alpha,
            colorize,
            posterize,
            posterize_levels: ((f64::from(input.posterize_levels) * 100.0 + 0.5) as i32)
                .clamp(1, 128) as f32,
            paint: input.paint.clamp(0.0, 1.0),
        })
    }

    #[inline]
    pub(crate) fn pixel_bounds(&self) -> [TileIndex; 2] {
        pixel_bounds([self.x, self.y], self.radius)
    }
}

#[inline]
pub(super) fn pixel_bounds([x, y]: [f32; 2], radius: f32) -> [TileIndex; 2] {
    let fringe = radius + 1.0;
    let corner = |offset| TileIndex {
        x: floor_pixel(x + offset),
        y: floor_pixel(y + offset),
    };
    [corner(-fringe), corner(fringe)]
}

#[inline]
fn floor_pixel(value: f32) -> i32 {
    let truncated = value as i32;
    truncated.saturating_sub(i32::from(value < truncated as f32))
}

#[inline]
pub(crate) fn tile_bounds(pixels: [TileIndex; 2], tile_size: i32) -> [TileIndex; 2] {
    if tile_size == 64 {
        pixels.map(|p| TileIndex {
            x: p.x.div_euclid(64),
            y: p.y.div_euclid(64),
        })
    } else {
        pixels.map(|p| TileIndex {
            x: p.x.div_euclid(tile_size),
            y: p.y.div_euclid(tile_size),
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Rectangle {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Rectangle {
    #[inline]
    pub(crate) fn include_bounds(&mut self, [min, max]: [TileIndex; 2]) {
        if self.width == 0 {
            *self = Self {
                x: min.x,
                y: min.y,
                width: max.x.wrapping_sub(min.x).wrapping_add(1),
                height: max.y.wrapping_sub(min.y).wrapping_add(1),
            };
            return;
        }
        let right = self.x.wrapping_add(self.width.wrapping_sub(1)).max(max.x);
        let bottom = self.y.wrapping_add(self.height.wrapping_sub(1)).max(max.y);
        self.x = self.x.min(min.x);
        self.y = self.y.min(min.y);
        self.width = right.wrapping_sub(self.x).wrapping_add(1);
        self.height = bottom.wrapping_sub(self.y).wrapping_add(1);
    }

    fn include_rectangle(&mut self, other: &Self) {
        let left = other.x;
        let top = other.y;
        let right = left.wrapping_add(other.width.wrapping_sub(1));
        let bottom = top.wrapping_add(other.height.wrapping_sub(1));
        // An empty source has an inverted edge in the legacy rectangle merge.
        self.include_bounds([
            TileIndex {
                x: left.min(right),
                y: top.min(bottom),
            },
            TileIndex {
                x: left.max(right),
                y: top.max(bottom),
            },
        ]);
    }
}

#[inline]
pub(crate) fn round_index(value: f32) -> usize {
    (f64::from(value) + 0.5) as usize
}

/// Caller passes exactly the initialized output slots it intends to overwrite.
pub(crate) fn write_roi(dirty: &[Rectangle], output: &mut [Rectangle]) {
    if output.is_empty() {
        return;
    }
    let per_slot = (dirty.len() as f32 / output.len() as f32).max(1.0);
    let last = output.len() - 1;
    for (i, rect) in dirty.iter().enumerate() {
        output[round_index(i as f32 / per_slot).min(last)].include_rectangle(rect);
    }
}
