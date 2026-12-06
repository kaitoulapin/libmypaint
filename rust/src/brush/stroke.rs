// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Advance a stroke by one dab or to the end of the current event.

use super::dynamics::Dynamics;
use super::geometry::{INTEGRAL_MAGNITUDE, Point, nearest_integer};
use super::indices::state;
use super::spacing::{Math, Spacing};
use crate::rng::BrushRng;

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

pub(crate) trait TiltMath {
    fn atan2(y: f64, x: f64) -> f64;
    fn hypot(x: f64, y: f64) -> f64;
}

pub(crate) fn tablet_input<M: TiltMath>(
    pressure: f32,
    tilt: Point,
    barrel_rotation: f32,
) -> TabletInput {
    let mut input = TabletInput {
        pressure,
        declination: 90.0,
        declination_x: 90.0,
        declination_y: 90.0,
        ascension: 0.0,
        barrel_rotation: barrel_rotation * 360.0,
    };
    if tilt.x != 0.0 || tilt.y != 0.0 {
        let x = tilt.x.clamp(-1.0, 1.0);
        let y = tilt.y.clamp(-1.0, 1.0);
        debug_assert!(x.is_finite() && y.is_finite());
        let angle = M::atan2(f64::from(-x), f64::from(y));
        input.ascension = ((angle / core::f64::consts::TAU) * 360.0) as f32;
        let radius = M::hypot(f64::from(x), f64::from(y)) as f32;
        input.declination = 90.0 - radius * 60.0;
        input.declination_x = x * 60.0;
        input.declination_y = y * 60.0;
    }
    input
}

pub(crate) struct StrokeState {
    pub reset_requested: bool,
    pub print_inputs: bool,
    pub random: f64,
    painting_seconds: f64,
    idle_seconds: f64,
}

#[derive(Default)]
pub(crate) enum PaintResult {
    #[default]
    NoDab,
    Skipped,
    Painted,
}

impl PaintResult {
    pub(crate) fn record(&mut self, painted: bool) {
        if painted {
            *self = Self::Painted;
        } else if matches!(self, Self::NoDab) {
            *self = Self::Skipped;
        }
    }
}

impl StrokeState {
    pub(crate) const fn new() -> Self {
        Self {
            reset_requested: true,
            print_inputs: false,
            random: 0.0,
            painting_seconds: 0.0,
            idle_seconds: 0.0,
        }
    }

    pub(crate) fn new_stroke(&mut self) {
        self.painting_seconds = 0.0;
        self.idle_seconds = 0.0;
    }

    pub(crate) fn painting_seconds(&self) -> f64 {
        self.painting_seconds
    }

    pub(crate) fn reset_cursor(
        &mut self,
        dynamics: &mut Dynamics,
        rng: &mut BrushRng,
        position: Point,
        pressure: f32,
    ) {
        self.reset_requested = false;
        self.random = rng.next_f64();
        dynamics.states[state::X] = position.x;
        dynamics.states[state::Y] = position.y;
        dynamics.states[state::PRESSURE] = pressure;
        dynamics.states[state::ACTUAL_X] = position.x;
        dynamics.states[state::ACTUAL_Y] = position.y;
        dynamics.states[state::STROKE] = 1.0;
    }

    pub(crate) fn finish_event(
        &mut self,
        painted: PaintResult,
        seconds: f64,
        pressure: f32,
        pressure_delta: f32,
    ) -> bool {
        let painting = match painted {
            PaintResult::NoDab => !(self.idle_seconds > 0.0 || self.painting_seconds == 0.0),
            PaintResult::Skipped => false,
            PaintResult::Painted => true,
        };
        if painting {
            self.painting_seconds += seconds;
            self.idle_seconds = 0.0;
            self.painting_seconds > f64::from(4.0 + 3.0 * pressure) && pressure_delta >= 0.0
        } else {
            self.idle_seconds += seconds;
            if self.painting_seconds == 0.0 {
                self.idle_seconds > 1.0
            } else {
                self.painting_seconds + self.idle_seconds > 0.9 + f64::from(5.0 * pressure)
            }
        }
    }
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
