// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2017-2019 The MyPaint Team
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Build the transaction's transforms and use them to expand a dab.

use super::submission::round_index;
use core::{f64::consts::PI, mem::MaybeUninit};

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Transform {
    rows: [[f32; 3]; 3],
}

impl Transform {
    pub(crate) const IDENTITY: Self = Self {
        rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    pub(crate) fn multiply(self, other: Self) -> Self {
        let rows = other.rows.map(|[x, y, z]| {
            core::array::from_fn(|i| {
                self.rows[0][i] * x + self.rows[1][i] * y + self.rows[2][i] * z
            })
        });
        Self { rows }
    }

    pub(crate) fn rotate(self, (sin, cos): (f64, f64)) -> Self {
        let (sin, cos) = (sin as f32, cos as f32);
        self.multiply(Self {
            rows: [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]],
        })
    }

    pub(crate) fn reflect(self, (sin, cos): (f64, f64)) -> Self {
        let (x, y) = (cos as f32, sin as f32);
        let xy = (2.0 * f64::from(x) * f64::from(y)) as f32;
        self.multiply(Self {
            rows: [
                [x * x - y * y, xy, 0.0],
                [xy, y * y - x * x, 0.0],
                [0.0, 0.0, 1.0],
            ],
        })
    }

    pub(crate) fn translate(self, [x, y]: [f32; 2]) -> Self {
        self.multiply(Self {
            rows: [[1.0, 0.0, x], [0.0, 1.0, y], [0.0, 0.0, 1.0]],
        })
    }

    #[inline]
    pub(crate) fn apply(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.apply_axis(0, [x, y]), self.apply_axis(1, [x, y])]
    }

    #[inline]
    pub(crate) fn apply_axis(&self, axis: usize, [x, y]: [f32; 2]) -> f32 {
        let [a, b, offset] = self.rows[axis];
        a * x + b * y + offset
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

impl Kind {
    pub(crate) fn from_raw(value: i32) -> Option<Self> {
        Some(match value {
            0 => Self::Vertical,
            1 => Self::Horizontal,
            2 => Self::BothAxes,
            3 => Self::Rotation,
            4 => Self::Snowflake,
            _ => return None,
        })
    }
}

pub(crate) struct Symmetry {
    pub kind: Kind,
    pub angle: f32,
    pub lines: f32,
}

impl Symmetry {
    pub(crate) fn matrix_requirement(&self) -> i32 {
        match self.kind {
            Kind::Vertical | Kind::Horizontal => 1,
            Kind::BothAxes => 3,
            Kind::Rotation => (self.lines - 1.0) as i32,
            Kind::Snowflake => (2.0 * self.lines - 1.0) as i32,
        }
    }

    pub(crate) fn write_matrices(
        &self,
        [cx, cy]: [f32; 2],
        matrices: &mut [MaybeUninit<Transform>],
        sin_cos: impl Fn(f64) -> (f64, f64),
    ) {
        let base = Transform::IDENTITY.translate([-cx, -cy]);
        let angle = (f64::from(self.angle) * (PI / 180.0)) as f32;
        let rotation = (2.0 * PI / f64::from(self.lines)) as f32;
        let perpendicular = (f64::from(angle) + PI / 2.0) as f32;
        let trig = |angle| sin_cos(f64::from(angle));
        let required = self.matrix_requirement().max(0) as usize;
        let mut write = |index: usize, transform: Transform| {
            if let Some(matrix) = matrices.get_mut(index) {
                // Legacy callers can set fractional line counts directly. Only
                // the required prefix receives the final translation.
                let transform = if index < required {
                    transform.translate([cx, cy])
                } else {
                    transform
                };
                matrix.write(transform);
            }
        };
        match self.kind {
            Kind::Vertical => write(0, base.reflect(trig(-perpendicular))),
            Kind::Horizontal => write(0, base.reflect(trig(-angle))),
            Kind::BothAxes => {
                let horizontal = base.reflect(trig(-angle));
                let both = horizontal.reflect(trig(-perpendicular));
                write(0, horizontal);
                write(1, both);
                write(2, both.reflect(trig(-angle)));
            }
            Kind::Snowflake | Kind::Rotation => {
                let lines = (self.lines as i32).max(0) as usize;
                let samples = lines + usize::from((lines as f32) < self.lines);
                if matches!(self.kind, Kind::Snowflake) {
                    let offset = (self.lines - 1.0) as usize;
                    for i in 0..samples {
                        let radians = rotation * i as f32;
                        let reflection = (-(i as i32)) as f32 * rotation - angle;
                        write(
                            offset + i,
                            base.rotate(trig(radians)).reflect(trig(reflection)),
                        );
                    }
                }
                for i in 1..samples {
                    write(i - 1, base.rotate(trig(rotation * i as f32)));
                }
            }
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
