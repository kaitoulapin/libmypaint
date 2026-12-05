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

/// Evaluate a piecewise linear curve with at least two points.
///
/// Read only the points needed to find the segment. The first and last
/// segments extend beyond the control points. Every index passed to
/// `point` is less than `count`.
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
