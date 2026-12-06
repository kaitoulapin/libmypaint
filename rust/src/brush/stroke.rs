// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Advance a stroke by one dab or to the end of the current event.

use super::geometry::{INTEGRAL_MAGNITUDE, Point, nearest_integer};
use super::spacing::{Math, Spacing};

#[repr(C)]
pub(crate) struct TabletInput {
    pub pressure: f32,
    pub declination: f32,
    pub declination_x: f32,
    pub declination_y: f32,
    pub ascension: f32,
    pub barrel_rotation: f32,
}

pub(crate) struct StepOrigin {
    pub spacing: Spacing,
    pub input: TabletInput,
}

#[repr(C)]
pub(crate) struct StrokeEvent {
    pub position: Point,
    pub input: TabletInput,
}

#[repr(C)]
pub(crate) struct StrokeStep {
    pub displacement: Point,
    pub input_delta: TabletInput,
    pub seconds: f32,
    pub dabs: f32,
}

#[inline]
pub(super) fn angular_delta(from: f32, to: f32) -> f32 {
    let offset = (to - from) + 180.0;
    // In this range the original quotient rounds below one, so floor is zero.
    if (0.0..360.0).contains(&offset) {
        return offset - 180.0;
    }

    // The C wrap divides in f32, then subtracts whole turns in f64.
    let turns = offset / 360.0;
    let magnitude = turns.abs();
    let whole_turns = if magnitude < INTEGRAL_MAGNITUDE {
        let nearest = nearest_integer(magnitude).copysign(turns);
        nearest - f32::from(nearest > turns)
    } else {
        turns
    };
    let delta = (f64::from(offset) - 360.0 * f64::from(whole_turns)) as f32 - 180.0;
    delta
        + if delta > 180.0 {
            -360.0
        } else if delta < -180.0 {
            360.0
        } else {
            0.0
        }
}

impl StepOrigin {
    #[inline]
    pub(crate) fn next_step<M: Math>(
        &self,
        target: &StrokeEvent,
        seconds_left: f64,
        base_radius: f32,
        actual_radius: &mut f32,
        partial_dabs: &mut f32,
    ) -> (bool, StrokeStep) {
        let todo = self.spacing.count_to::<M>(
            target.position,
            seconds_left as f32,
            base_radius,
            actual_radius,
        );
        let total = *partial_dabs + todo;
        let draw = total >= 1.0;
        let dabs = if draw {
            if *partial_dabs > 0.0 {
                let dabs = 1.0 - *partial_dabs;
                *partial_dabs = 0.0;
                dabs
            } else {
                1.0
            }
        } else {
            *partial_dabs = total;
            todo
        };

        let from = &self.input;
        let to = &target.input;
        let mut step = StrokeStep {
            displacement: Point {
                x: target.position.x - self.spacing.origin.x,
                y: target.position.y - self.spacing.origin.y,
            },
            input_delta: TabletInput {
                pressure: to.pressure - from.pressure,
                declination: to.declination - from.declination,
                declination_x: to.declination_x - from.declination_x,
                declination_y: to.declination_y - from.declination_y,
                ascension: angular_delta(from.ascension, to.ascension),
                barrel_rotation: angular_delta(from.barrel_rotation, to.barrel_rotation),
            },
            seconds: seconds_left as f32,
            dabs,
        };

        if draw {
            let fraction = dabs / todo;
            step.displacement.x *= fraction;
            step.displacement.y *= fraction;
            step.input_delta.pressure *= fraction;
            step.input_delta.declination *= fraction;
            step.input_delta.declination_x *= fraction;
            step.input_delta.declination_y *= fraction;
            step.input_delta.ascension *= fraction;
            step.input_delta.barrel_rotation *= fraction;
            // The event clock stays in double precision until the step is formed.
            step.seconds = (f64::from(fraction) * seconds_left) as f32;
        }
        (draw, step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::geometry::TestMath;

    fn motion(dabs_per_second: f32) -> (StepOrigin, StrokeEvent) {
        let origin = StepOrigin {
            spacing: Spacing {
                origin: Point { x: 0.0, y: 0.0 },
                ellipse_ratio: 1.0,
                ellipse_angle: 0.0,
                dabs_per_actual_radius: 0.0,
                dabs_per_base_radius: 0.0,
                dabs_per_second,
            },
            input: TabletInput {
                pressure: 0.25,
                declination: 30.0,
                declination_x: 20.0,
                declination_y: 10.0,
                ascension: 179.0,
                barrel_rotation: -179.0,
            },
        };
        let target = StrokeEvent {
            position: Point { x: 8.0, y: -4.0 },
            input: TabletInput {
                pressure: 0.75,
                declination: 50.0,
                declination_x: 40.0,
                declination_y: 30.0,
                ascension: -179.0,
                barrel_rotation: 179.0,
            },
        };
        (origin, target)
    }

    #[test]
    fn interpolates_the_first_dab_across_angle_wraps() {
        let (origin, target) = motion(32.0);
        let mut partial = 0.375;
        let (draw, step) =
            origin.next_step::<TestMath>(&target, 0.0312500017, 1.0, &mut 1.0, &mut partial);
        assert!(draw);
        assert_eq!(partial, 0.0);
        assert_eq!(step.dabs, 0.625);
        assert_eq!(step.displacement.x, 5.0);
        assert_eq!(step.input_delta.ascension, 1.25);
        assert_eq!(step.input_delta.barrel_rotation, -1.25);
        assert_eq!(step.seconds, 0.01953125_f32.next_up());
    }

    #[test]
    fn advances_the_event_when_the_fraction_is_below_one_dab() {
        let (origin, target) = motion(16.0);
        let mut partial = 0.25;
        let (draw, step) =
            origin.next_step::<TestMath>(&target, 0.03125, 1.0, &mut 1.0, &mut partial);
        assert!(!draw);
        assert_eq!(partial, 0.75);
        assert_eq!(step.dabs, 0.5);
        assert_eq!(step.displacement.x, 8.0);
        assert_eq!(step.input_delta.pressure, 0.5);
        assert_eq!(step.input_delta.ascension, 2.0);
        assert_eq!(step.seconds, 0.03125);
    }
}
