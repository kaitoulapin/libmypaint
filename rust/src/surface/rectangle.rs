// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Rectangle geometry shared by ROI accumulation and the public C API.

use super::{queue::TileIndex, submission::round_index};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Rectangle {
    x: i32,
    y: i32,
    pub(crate) width: i32,
    height: i32,
}

impl Rectangle {
    pub(crate) fn from_point(point: TileIndex) -> Self {
        Self {
            x: point.x,
            y: point.y,
            width: 1,
            height: 1,
        }
    }

    pub(crate) fn origin(&self) -> TileIndex {
        TileIndex {
            x: self.x,
            y: self.y,
        }
    }

    pub(crate) fn bottom_right(&self) -> TileIndex {
        TileIndex {
            x: self.x.wrapping_add(self.width).wrapping_sub(1),
            y: self.y.wrapping_add(self.height).wrapping_sub(1),
        }
    }

    pub(crate) fn expand_to_point(&mut self, point: TileIndex) {
        fn expand(origin: &mut i32, size: &mut i32, point: i32) {
            let distance = point.wrapping_sub(*origin);
            if distance < 0 {
                *size = size.wrapping_sub(distance);
                *origin = point;
            } else if distance >= *size {
                *size = distance.wrapping_add(1);
            }
        }
        expand(&mut self.x, &mut self.width, point.x);
        expand(&mut self.y, &mut self.height, point.y);
    }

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
        let TileIndex { x: left, y: top } = other.origin();
        let TileIndex {
            x: right,
            y: bottom,
        } = other.bottom_right();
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
