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

//! Control points and ordered evaluation of brush setting mappings.

use super::indices::{input, setting};
use core::ops::{Deref, DerefMut};

pub(crate) const MASK_WIDTH: usize = u64::BITS as usize;
pub(crate) const MAX_POINTS: usize = 64;
pub(crate) type Points = [(f32, f32); MAX_POINTS];

/// The low inputs can be visited directly in ascending order. Track whether
/// there are higher inputs for standalone mappings with more than 64 inputs.
#[derive(Clone, Copy)]
pub(crate) struct ActiveSummary {
    pub low: u64,
    pub high_count: u32,
}

impl ActiveSummary {
    pub(crate) const EMPTY: Self = Self {
        low: 0,
        high_count: 0,
    };

    pub(crate) fn count(self) -> u32 {
        self.low.count_ones() + self.high_count
    }

    pub(crate) fn is_empty(self) -> bool {
        self.low == 0 && self.high_count == 0
    }

    pub(crate) fn update(&mut self, input: u32, previous: &i32, len: i32) {
        if input < u64::BITS {
            let bit = 1 << input;
            self.low = (self.low & !bit) | (u64::from(len != 0) << input);
        } else {
            self.update_high(*previous, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn update_high(&mut self, previous: i32, len: i32) {
        self.high_count += u32::from(len != 0);
        self.high_count -= u32::from(previous != 0);
    }
}

pub(crate) struct Curve<P> {
    len: u8,
    points: Option<P>,
}

impl<P> Curve<P> {
    pub(crate) const fn empty() -> Self {
        Self {
            len: 0,
            points: None,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.len.into()
    }
}

impl<P: DerefMut<Target = Points>> Curve<P> {
    pub(crate) fn set_point(
        &mut self,
        index: usize,
        point: (f32, f32),
        allocate: impl FnOnce() -> Option<P>,
    ) {
        if index < self.len() {
            if self.points.is_none() {
                self.points = allocate();
            }
            if let Some(points) = &mut self.points {
                points[index] = point;
            }
        }
    }

    pub(crate) fn point(&self, index: usize) -> Option<(f32, f32)> {
        if index >= self.len() {
            return None;
        }
        Some(
            self.points
                .as_ref()
                .map_or((0.0, 0.0), |points| points[index]),
        )
    }
}

pub(crate) fn set_len<P>(curves: &mut [Curve<P>], active: &mut [u64], index: usize, len: usize) {
    if len == 1 || len > MAX_POINTS {
        return;
    }
    let (Some(curve), Some(mask)) = (curves.get_mut(index), active.get_mut(index / MASK_WIDTH))
    else {
        return;
    };
    let changed = (curve.len != 0) != (len != 0);
    *mask ^= u64::from(changed) << (index % MASK_WIDTH);
    curve.len = len as u8;
}

pub(crate) fn active_count(active: &[u64]) -> usize {
    active.iter().map(|word| word.count_ones() as usize).sum()
}

/// Read inputs on demand so legacy callers can leave inactive values uninitialized.
#[inline]
pub(crate) fn calculate<P: Deref<Target = Points>>(
    mut base: f32,
    active: &[u64],
    curves: &[Curve<P>],
    read_input: impl Fn(usize) -> f32,
) -> f32 {
    for (word, &mask) in active.iter().enumerate() {
        let mut mask = mask;
        while mask != 0 {
            let index = word * MASK_WIDTH + mask.trailing_zeros() as usize;
            mask &= mask - 1;
            base += curves[index].calculate(read_input(index));
        }
    }
    base
}

impl<P: Deref<Target = Points>> Curve<P> {
    #[inline]
    pub(crate) fn calculate(&self, input: f32) -> f32 {
        if let Some(points) = &self.points {
            if self.len == 2 {
                interpolate(input, points[0], points[1])
            } else {
                evaluate(input, self.len(), |i| points[i])
            }
        } else {
            0.0
        }
    }
}

pub(crate) struct BrushCurves<P> {
    active: [u64; input::COUNT.div_ceil(MASK_WIDTH)],
    pub inputs: [Curve<P>; input::COUNT],
}

impl<P> BrushCurves<P> {
    pub(crate) const fn empty() -> Self {
        Self {
            active: [0; input::COUNT.div_ceil(MASK_WIDTH)],
            inputs: [const { Curve::empty() }; input::COUNT],
        }
    }
}

/// Keep base values contiguous for batch evaluation. Only settings that
/// have had an active input need storage for curves.
pub(crate) struct BrushMappings<S> {
    pub bases: [f32; setting::COUNT],
    curves: [Option<S>; setting::COUNT],
    active: [u64; setting::COUNT.div_ceil(MASK_WIDTH)],
}

impl<P, S: DerefMut<Target = BrushCurves<P>>> BrushMappings<S> {
    pub(crate) const fn empty() -> Self {
        Self {
            bases: [0.0; setting::COUNT],
            curves: [const { None }; setting::COUNT],
            active: [0; setting::COUNT.div_ceil(MASK_WIDTH)],
        }
    }

    pub(crate) fn curve(&self, setting: usize, input: usize) -> Option<&Curve<P>> {
        self.curves.get(setting)?.as_deref()?.inputs.get(input)
    }

    pub(crate) fn curve_mut(&mut self, setting: usize, input: usize) -> Option<&mut Curve<P>> {
        self.curves
            .get_mut(setting)?
            .as_deref_mut()?
            .inputs
            .get_mut(input)
    }

    pub(crate) fn input_count(&self, setting: usize) -> usize {
        self.curves
            .get(setting)
            .and_then(Option::as_deref)
            .map_or(0, |curves| active_count(&curves.active))
    }

    pub(crate) fn clear_curves(&mut self) {
        // Keep the point buffers available when an application rebuilds a curve.
        for curves in self.curves.iter_mut().flatten() {
            for curve in &mut curves.inputs {
                curve.len = 0;
            }
            curves.active.fill(0);
        }
        self.active.fill(0);
    }

    #[inline]
    pub(crate) fn is_constant(&self, setting: usize) -> bool {
        let width = MASK_WIDTH;
        self.active[setting / width] & (1 << (setting % width)) == 0
    }

    pub(crate) fn set_len(
        &mut self,
        setting: usize,
        index: usize,
        len: usize,
        allocate: impl FnOnce() -> Option<S>,
    ) {
        if len > MAX_POINTS || len == 1 || index >= input::COUNT {
            return;
        }
        let Some(slot) = self.curves.get_mut(setting) else {
            return;
        };
        if slot.is_none() && len != 0 {
            *slot = allocate();
        }
        if let Some(curves) = slot.as_deref_mut() {
            set_len(&mut curves.inputs, &mut curves.active, index, len);
            let width = MASK_WIDTH;
            let bit = 1 << (setting % width);
            let mask = &mut self.active[setting / width];
            if curves.active.iter().all(|&word| word == 0) {
                *mask &= !bit;
            } else {
                *mask |= bit;
            }
        }
    }

    #[inline]
    pub(crate) fn evaluate(&self, inputs: &[f32; input::COUNT], values: &mut [f32; setting::COUNT])
    where
        P: Deref<Target = Points>,
    {
        values.copy_from_slice(&self.bases);
        for (word, mut active) in self.active.into_iter().enumerate() {
            while active != 0 {
                let setting = word * MASK_WIDTH + active.trailing_zeros() as usize;
                active &= active - 1;
                if let Some(curves) = self.curves[setting].as_deref() {
                    values[setting] =
                        calculate(values[setting], &curves.active, &curves.inputs, |i| {
                            inputs[i]
                        });
                }
            }
        }
    }
}

/// Evaluate a piecewise linear curve with at least two points.
///
/// Read only the points needed to find the segment. The first and last
/// segments extend beyond the control points. Every index passed to
/// `point` is less than `count`.
#[inline]
pub(crate) fn evaluate(x: f32, count: usize, point: impl Fn(usize) -> (f32, f32)) -> f32 {
    debug_assert!(count >= 2);
    let (mut x0, mut y0) = point(0);
    let (mut x1, mut y1) = point(1);

    let mut i = 2;
    while i < count && x > x1 {
        (x0, y0) = (x1, y1);
        (x1, y1) = point(i);
        i += 1;
    }

    interpolate(x, (x0, y0), (x1, y1))
}

#[inline]
fn interpolate(x: f32, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) -> f32 {
    if x0 == x1 || y0 == y1 {
        y0
    } else {
        (y1 * (x - x0) + y0 * (x1 - x)) / (x1 - x0)
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate;

    #[test]
    fn only_reads_points_needed_for_the_segment() {
        let first = [(0.0, 0.0), (1.0, 2.0)];
        assert_eq!(evaluate(0.25, 64, |i| first[i]), 0.5);
    }
}
