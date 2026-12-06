// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Position, speed and orientation filters for an interpolated brush step.

use super::geometry::Point;
use super::spacing::Math;

pub(crate) struct FilterState<'a> {
    pub position: &'a mut Point,
    pub velocity: &'a mut Point,
    pub slow_speed: &'a mut [f32; 2],
    pub direction: &'a mut Point,
    pub direction_angle: &'a mut Point,
}

#[repr(C)]
pub(crate) struct FilterStep {
    pub position: Point,
    pub displacement: Point,
    pub velocity: Point,
    pub zoom: f32,
    pub seconds: f32,
    pub dabs: f32,
    pub base_radius: f32,
}

pub(crate) struct FilterSettings {
    pub tracking: f32,
    pub speed: [f32; 2],
    pub offset: f32,
    pub direction: f32,
    pub constant_offset: bool,
    pub constant_direction: bool,
}

#[repr(C)]
pub(crate) struct FilterTimes {
    pub offset_setting: f32,
    pub direction_setting: f32,
    pub offset_time: f32,
    pub direction_time: f32,
}

impl FilterTimes {
    #[inline]
    fn offset<M: Math>(&mut self, settings: &FilterSettings) -> f32 {
        if settings.constant_offset && self.offset_setting == settings.offset {
            return self.offset_time;
        }
        let time = M::exp((f64::from(settings.offset) * 0.01) as f32) - 1.0;
        // Very short time constants can produce extreme speed offsets.
        let time = if f64::from(time) < 0.002 { 0.002 } else { time };
        if settings.constant_offset {
            self.offset_setting = settings.offset;
            self.offset_time = time;
        }
        time
    }

    #[inline]
    fn direction<M: Math>(&mut self, settings: &FilterSettings) -> f32 {
        if settings.constant_direction && self.direction_setting == settings.direction {
            return self.direction_time;
        }
        let time = M::exp(settings.direction * 0.5) - 1.0;
        if settings.constant_direction {
            self.direction_setting = settings.direction;
            self.direction_time = time;
        }
        time
    }
}

#[inline]
fn weight<M: Math>(time: f32, elapsed: f32) -> f32 {
    if f64::from(time) <= 0.001 {
        1.0
    } else {
        1.0 - M::exp(-elapsed / time)
    }
}

#[inline]
fn length<M: Math>(x: f32, y: f32) -> f32 {
    if x == 0.0 && y.is_finite() {
        y.abs()
    } else if y == 0.0 && x.is_finite() {
        x.abs()
    } else {
        M::hypot(x, y)
    }
}

#[inline]
fn follow(position: &mut Point, target: Point, weight: f32) {
    position.x += (target.x - position.x) * weight;
    position.y += (target.y - position.y) * weight;
}

#[inline]
fn squared_distance(from: Point, to: Point) -> f32 {
    let dx = from.x - to.x;
    let dy = from.y - to.y;
    dx * dx + dy * dy
}

impl FilterState<'_> {
    #[inline]
    pub(crate) fn update<M: Math>(
        &mut self,
        step: &FilterStep,
        settings: &FilterSettings,
        times: &mut FilterTimes,
    ) -> f32 {
        follow(
            self.position,
            step.position,
            weight::<M>(settings.tracking, step.dabs),
        );

        let velocity = Point {
            x: step.velocity.x * step.zoom,
            y: step.velocity.y * step.zoom,
        };
        let speed = length::<M>(velocity.x, velocity.y);
        for (slow_speed, time) in self.slow_speed.iter_mut().zip(settings.speed) {
            *slow_speed += (speed - *slow_speed) * weight::<M>(time, step.seconds);
        }
        follow(
            self.velocity,
            velocity,
            weight::<M>(times.offset::<M>(settings), step.seconds),
        );

        // Orientation follows distance in screen space. The folded direction
        // treats a reversal as the same orientation, unlike the full angle.
        let displacement = Point {
            x: step.displacement.x * step.zoom,
            y: step.displacement.y * step.zoom,
        };
        let distance = length::<M>(displacement.x, displacement.y);
        // Settings of at least 0.01 yield an enabled filter, whose weight at
        // zero distance is zero regardless of the exact time constant.
        let direction_weight = if distance == 0.0 && settings.direction >= 0.01 {
            0.0
        } else {
            weight::<M>(times.direction::<M>(settings), distance)
        };
        follow(self.direction_angle, displacement, direction_weight);
        let opposite = Point {
            x: -displacement.x,
            y: -displacement.y,
        };
        let folded = if squared_distance(*self.direction, displacement)
            > squared_distance(*self.direction, opposite)
        {
            opposite
        } else {
            displacement
        };
        follow(self.direction, folded, direction_weight);

        // Stroke length is relative to the base radius.
        length::<M>(
            step.velocity.x / step.base_radius,
            step.velocity.y / step.base_radius,
        ) * step.seconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::geometry::TestMath;

    #[test]
    fn zero_elapsed_time_preserves_an_enabled_filter() {
        let first_enabled = 0.001_f32;
        assert_eq!(weight::<TestMath>(first_enabled.next_down(), 0.0), 1.0);
        assert_eq!(weight::<TestMath>(first_enabled, 0.0), 0.0);
    }

    #[test]
    fn reversal_changes_the_full_angle_but_not_the_folded_direction() {
        let origin = Point { x: 0.0, y: 0.0 };
        let forward = Point { x: 1.0, y: 0.0 };
        let backward = Point { x: -1.0, y: 0.0 };
        let (mut position, mut velocity) = (origin, origin);
        let (mut direction, mut direction_angle) = (forward, forward);
        let mut state = FilterState {
            position: &mut position,
            velocity: &mut velocity,
            slow_speed: &mut [0.0; 2],
            direction: &mut direction,
            direction_angle: &mut direction_angle,
        };
        let mut times = FilterTimes {
            offset_setting: f32::NAN,
            direction_setting: f32::NAN,
            offset_time: 0.0,
            direction_time: 0.0,
        };
        let step = FilterStep {
            position: backward,
            displacement: backward,
            velocity: Point { x: -10.0, y: 0.0 },
            zoom: 1.0,
            seconds: 0.1,
            dabs: 0.25,
            base_radius: 1.0,
        };
        let settings = FilterSettings {
            tracking: 0.0,
            speed: [0.0; 2],
            offset: 0.0,
            direction: 0.0,
            constant_offset: true,
            constant_direction: true,
        };
        state.update::<TestMath>(&step, &settings, &mut times);
        assert_eq!(state.direction.x, 1.0);
        assert_eq!(state.direction_angle.x, -1.0);
        assert_eq!(state.position.x, -1.0);
    }
}
