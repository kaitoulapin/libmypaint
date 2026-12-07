// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2017-2019 The MyPaint Team
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Expands an input dab using the current transaction's cached transforms.

use super::submission::round_index;

#[repr(C)]
pub(crate) struct Transform {
    rows: [[f32; 3]; 3],
}

impl Transform {
    #[inline]
    fn apply(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b, _] = self.rows;
        [a[0] * x + a[1] * y + a[2], b[0] * x + b[1] * y + b[2]]
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Vertical,
    Horizontal,
    BothAxes,
    Rotation,
    Snowflake,
}

pub(crate) struct Symmetry {
    pub kind: Kind,
    pub angle: f32,
    pub lines: f32,
}

impl Symmetry {
    pub(crate) fn matrix_count(&self) -> usize {
        match self.kind {
            Kind::Vertical | Kind::Horizontal => 1,
            Kind::BothAxes => 3,
            Kind::Rotation => (self.lines - 1.0) as usize,
            Kind::Snowflake => (2.0 * self.lines - 1.0) as usize,
        }
    }

    pub(crate) fn expand(
        &self,
        matrices: &[Transform],
        center: [f32; 2],
        angle: f32,
        boxes: usize,
        mut submit: impl FnMut([f32; 2], f32, usize),
    ) -> usize {
        let box_limit = boxes - 1;
        let reflect = |a| (-2.0 * f64::from(a) - f64::from(angle)) as f32;
        let mut emit = |matrix: usize, angle, index: usize| {
            submit(matrices[matrix].apply(center), angle, index.min(box_limit));
        };
        match self.kind {
            Kind::Vertical => {
                emit(0, reflect(90.0 + self.angle), 1);
                2
            }
            Kind::Horizontal => {
                emit(0, reflect(self.angle), 1);
                2
            }
            Kind::BothAxes => {
                let reflected = reflect(self.angle);
                emit(0, reflected, 1);
                emit(1, angle, 2);
                emit(2, reflected, 3);
                4
            }
            Kind::Rotation | Kind::Snowflake => {
                let lines = self.lines as usize;
                let snowflake = matches!(self.kind, Kind::Snowflake);
                let step = (360.0 / f64::from(self.lines)) as f32;
                let total = self.lines * if snowflake { 2.0 } else { 1.0 };
                if snowflake {
                    // Reflections precede rotated dabs in the tile FIFO.
                    let offset = (boxes / 2).min(lines);
                    let per_box = (f64::from(self.lines) * 2.0 / boxes as f64).max(1.0) as f32;
                    let base_angle = -2.0 * self.angle - angle;
                    for i in 0..lines {
                        let index = round_index(i as f32 / per_box);
                        emit(lines - 1 + i, base_angle - i as f32 * step, offset + index);
                    }
                }
                let per_box = (total / boxes as f32).max(1.0);
                for i in 1..lines {
                    let index = round_index(i as f32 / per_box);
                    emit(i - 1, angle - i as f32 * step, index);
                }
                total as usize
            }
        }
        .min(boxes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snowflake_submits_reflections_before_rotations_with_shared_boxes() {
        let matrices: [Transform; 5] = core::array::from_fn(|i| Transform {
            rows: [[1.0, 0.0, i as f32], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        });
        let symmetry = Symmetry {
            kind: Kind::Snowflake,
            angle: 31.0,
            lines: 3.0,
        };
        let mut visits = std::vec::Vec::new();
        let count = symmetry.expand(&matrices, [0.0, 0.0], 12.0, 3, |[x, _], angle, index| {
            visits.push((x, angle, index));
        });
        assert_eq!(count, 3);
        assert_eq!(
            visits,
            [
                (2.0, -74.0, 1),
                (3.0, -194.0, 2),
                (4.0, -314.0, 2),
                (0.0, -108.0, 1),
                (1.0, -228.0, 1),
            ],
        );
    }
}
