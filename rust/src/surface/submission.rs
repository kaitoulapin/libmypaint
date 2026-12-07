// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Prepare dabs for the tile queues and calculate their affected tiles.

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
pub(crate) fn pixel_bounds([x, y]: [f32; 2], radius: f32) -> [TileIndex; 2] {
    let fringe = radius + 1.0;
    let corner = |offset| TileIndex {
        x: floor_pixel(x + offset),
        y: floor_pixel(y + offset),
    };
    [corner(-fringe), corner(fringe)]
}

#[cfg(feature = "rayon")]
pub(crate) fn clipped_pixel_area(
    [min, max]: [TileIndex; 2],
    tile: TileIndex,
    tile_size: i32,
) -> usize {
    let tile_size = i64::from(tile_size);
    let length = |min, max, tile| {
        let origin = i64::from(tile) * tile_size;
        let start = (i64::from(min) - origin).clamp(0, tile_size);
        let end = (i64::from(max) + 1 - origin).clamp(0, tile_size);
        (end - start).max(0) as usize
    };
    length(min.x, max.x, tile.x) * length(min.y, max.y, tile.y)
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

#[inline]
pub(crate) fn round_index(value: f32) -> usize {
    (f64::from(value) + 0.5) as usize
}
