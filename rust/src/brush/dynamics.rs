// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Live brush state and the simulation of one interpolated step.

use super::geometry::{Point, gaussian};
use super::indices::{input, setting, state};
use super::motion::{self, FilterSettings, FilterStep, FilterTimes};
use super::spacing::{self, BaseRadius, Spacing};
use super::stroke::{StepOrigin, StrokeEvent, StrokeStep, TabletInput, angular_delta};
use crate::rng::BrushRng;
use core::f64::consts::PI;

pub(crate) trait Math: spacing::Math {
    fn floor(x: f64) -> f64;
    fn log(x: f64) -> f64;
    fn logf(x: f32) -> f32;
    fn fmodf(x: f32, period: f32) -> f32;
}

#[repr(C)]
pub(crate) struct CursorEvent {
    pub seconds: f64,
    pub position: Point,
}

struct SpeedMapping {
    gamma: f32,
    scale: f32,
    offset: f32,
}

impl SpeedMapping {
    fn new<M: Math>(log_gamma: f32) -> Self {
        let gamma = M::exp(log_gamma);
        let c1 = M::log(f64::from(45.0 + gamma)) as f32;
        let scale = 0.015_f32 * (45.0 + gamma);
        let offset = 0.5 - scale * c1;
        Self {
            gamma,
            scale,
            offset,
        }
    }

    #[inline]
    fn apply<M: Math>(&self, speed: f32) -> f32 {
        (M::log(f64::from(self.gamma + speed)) * f64::from(self.scale) + f64::from(self.offset))
            as f32
    }
}

pub(crate) struct Dynamics {
    pub states: [f32; state::COUNT],
    pub settings: [f32; setting::COUNT],
    base_radius: BaseRadius,
    pressure_gain: f32,
    stroke_threshold: f32,
    speed: [SpeedMapping; 2],
    viewzoom_input: Option<(u32, f32)>,
    stroke_duration_log: f32,
    stroke_frequency: f32,
    filter_times: FilterTimes,
    tracking_noise: f32,
    slow_tracking: f32,
    skip_distance: f32,
    skipped_seconds: f32,
    last_skipped_position: Point,
}

impl Dynamics {
    pub(crate) fn new<M: Math>() -> Self {
        Self {
            states: [0.0; state::COUNT],
            // The grid uses the previous step's settings, starting at zero.
            settings: [0.0; setting::COUNT],
            base_radius: BaseRadius::new::<M>(0.0),
            pressure_gain: 1.0,
            stroke_threshold: 0.0,
            speed: [SpeedMapping::new::<M>(0.0), SpeedMapping::new::<M>(0.0)],
            viewzoom_input: None,
            stroke_duration_log: 0.0,
            stroke_frequency: 1.0,
            filter_times: FilterTimes::new(),
            tracking_noise: 0.0,
            slow_tracking: 0.0,
            skip_distance: 0.0,
            skipped_seconds: 0.0,
            last_skipped_position: Point { x: 0.0, y: 0.0 },
        }
    }

    pub(crate) fn reset(&mut self) {
        self.clear_skip();
        self.states.fill(0.0);
        self.states[state::FLIP] = -1.0;
    }

    fn clear_skip(&mut self) {
        self.skip_distance = 0.0;
        self.skipped_seconds = 0.0;
        self.last_skipped_position = Point { x: 0.0, y: 0.0 };
    }

    pub(crate) fn base_changed<M: Math>(&mut self, setting: usize, value: f32) {
        match setting {
            setting::RADIUS_LOGARITHMIC => {
                self.base_radius = BaseRadius::new::<M>(value);
                self.viewzoom_input = None;
            }
            setting::PRESSURE_GAIN_LOG => self.pressure_gain = M::exp(value),
            setting::STROKE_THRESHOLD => self.stroke_threshold = value,
            setting::SPEED1_GAMMA => self.speed[0] = SpeedMapping::new::<M>(value),
            setting::SPEED2_GAMMA => self.speed[1] = SpeedMapping::new::<M>(value),
            setting::TRACKING_NOISE => self.tracking_noise = value,
            setting::SLOW_TRACKING => self.slow_tracking = value,
            _ => {}
        }
    }

    pub(super) fn base_radius_log(&self) -> f32 {
        self.base_radius.log
    }

    fn position(&self) -> Point {
        Point {
            x: self.states[state::X],
            y: self.states[state::Y],
        }
    }

    pub(crate) fn move_cursor<M: Math>(
        &mut self,
        event: &mut CursorEvent,
        reset_requested: bool,
        rng: &mut BrushRng,
    ) -> bool {
        const MIN_SKIP: f64 = 0.001;
        if f64::from(self.skip_distance) > MIN_SKIP {
            let distance = M::hypot(
                self.last_skipped_position.x - event.position.x,
                self.last_skipped_position.y - event.position.y,
            );
            self.last_skipped_position = event.position;
            self.skipped_seconds = (f64::from(self.skipped_seconds) + event.seconds) as f32;
            self.skip_distance -= distance;
            event.seconds = f64::from(self.skipped_seconds);
            if f64::from(self.skip_distance) > MIN_SKIP && !(event.seconds > 5.0 || reset_requested)
            {
                return false;
            }
            self.clear_skip();
        }

        if self.tracking_noise != 0.0 {
            let noise = self.base_radius.unclamped * self.tracking_noise;
            if f64::from(noise) > MIN_SKIP {
                // Skip distance makes the noise independent of event frequency.
                self.skip_distance = 0.5 * noise;
                self.last_skipped_position = event.position;
                event.position.x += noise * gaussian(|| rng.next_f64());
                event.position.y += noise * gaussian(|| rng.next_f64());
            }
        }

        let position = self.position();
        let weight = motion::weight::<M>(self.slow_tracking, (100.0 * event.seconds) as f32);
        event.position.x = position.x + (event.position.x - position.x) * weight;
        event.position.y = position.y + (event.position.y - position.y) * weight;
        true
    }

    #[inline]
    fn spacing(&self) -> Spacing {
        Spacing {
            origin: self.position(),
            ellipse_ratio: self.states[state::ACTUAL_ELLIPTICAL_DAB_RATIO],
            ellipse_angle: self.states[state::ACTUAL_ELLIPTICAL_DAB_ANGLE],
            dabs_per_actual_radius: self.states[state::DABS_PER_ACTUAL_RADIUS],
            dabs_per_base_radius: self.states[state::DABS_PER_BASIC_RADIUS],
            dabs_per_second: self.states[state::DABS_PER_SECOND],
        }
    }

    pub(crate) fn count_dabs<M: Math>(&mut self, target: Point, seconds: f32) -> f32 {
        self.spacing().count_to::<M>(
            target,
            seconds,
            self.base_radius.for_spacing,
            &mut self.states[state::ACTUAL_RADIUS],
        )
    }

    #[inline]
    pub(crate) fn next_step<M: Math>(
        &mut self,
        event: &StrokeEvent,
        seconds_left: f64,
        partial_dabs: &mut f32,
    ) -> (bool, StrokeStep) {
        let origin = StepOrigin {
            spacing: self.spacing(),
            input: TabletInput {
                pressure: self.states[state::PRESSURE],
                declination: self.states[state::DECLINATION],
                declination_x: self.states[state::DECLINATIONX],
                declination_y: self.states[state::DECLINATIONY],
                ascension: self.states[state::ASCENSION],
                barrel_rotation: self.states[state::BARREL_ROTATION],
            },
        };
        origin.next_step::<M>(
            event,
            seconds_left,
            self.base_radius.for_spacing,
            &mut self.states[state::ACTUAL_RADIUS],
            partial_dabs,
        )
    }

    #[inline]
    pub(crate) fn apply_step<M: Math>(
        &mut self,
        step: &StrokeStep,
        zoom: f32,
        rotation: f32,
        random: f64,
        evaluate: impl FnOnce(&[f32; input::COUNT], &mut [f32; setting::COUNT]) -> [bool; 2],
        print_inputs: impl FnOnce(&[f32; input::COUNT], f32, f32),
    ) {
        let seconds = if step.seconds <= 0.0 {
            0.001
        } else {
            step.seconds
        };
        let rotation = modulo::<M>((degrees(rotation) + 180.0) as f32, 360.0) - 180.0;
        self.integrate_input::<M>(step, zoom, rotation);
        let inputs = self.brush_inputs::<M>(zoom, rotation, random);
        print_inputs(
            &inputs,
            rotation,
            self.states[state::ACTUAL_ELLIPTICAL_DAB_ANGLE],
        );
        let constant_filters = evaluate(&inputs, &mut self.settings);
        self.update_from_settings::<M>(step, seconds, zoom, rotation, constant_filters);
    }

    #[inline]
    fn integrate_input<M: Math>(&mut self, step: &StrokeStep, zoom: f32, rotation: f32) {
        let position = self.position();
        let delta = &step.input_delta;
        self.states[state::X] = position.x + step.displacement.x;
        self.states[state::Y] = position.y + step.displacement.y;
        let pressure = self.states[state::PRESSURE] + delta.pressure;
        let pressure = if pressure <= 0.0 { 0.0 } else { pressure };
        self.states[state::PRESSURE] = pressure;
        self.states[state::DECLINATION] += delta.declination;
        self.states[state::ASCENSION] += delta.ascension;
        self.states[state::DECLINATIONX] += delta.declination_x;
        self.states[state::DECLINATIONY] += delta.declination_y;
        self.states[state::BARREL_ROTATION] += delta.barrel_rotation;
        self.states[state::VIEWZOOM] = zoom;
        self.states[state::VIEWROTATION] = rotation;

        let scale = self.settings[setting::GRIDMAP_SCALE];
        let size = if scale == 0.0 {
            256.0
        } else {
            M::exp(scale) * 256.0
        };
        self.states[state::GRIDMAP_X] = grid_coordinate::<M>(
            self.states[state::ACTUAL_X],
            self.settings[setting::GRIDMAP_SCALE_X],
            size,
        );
        self.states[state::GRIDMAP_Y] = grid_coordinate::<M>(
            self.states[state::ACTUAL_Y],
            self.settings[setting::GRIDMAP_SCALE_Y],
            size,
        );

        const THRESHOLD_MARGIN: f32 = 0.0001;
        if self.states[state::STROKE_STARTED] == 0.0 {
            if pressure > self.stroke_threshold + THRESHOLD_MARGIN {
                self.states[state::STROKE_STARTED] = 1.0;
                self.states[state::STROKE] = 0.0;
            }
        } else if f64::from(pressure)
            <= f64::from(self.stroke_threshold) * 0.9 + f64::from(THRESHOLD_MARGIN)
        {
            self.states[state::STROKE_STARTED] = 0.0;
        }
    }

    #[inline]
    fn brush_inputs<M: Math>(
        &mut self,
        zoom: f32,
        rotation: f32,
        random: f64,
    ) -> [f32; input::COUNT] {
        let mut inputs = [0.0; input::COUNT];
        inputs[input::PRESSURE] = self.states[state::PRESSURE] * self.pressure_gain;
        inputs[input::SPEED1] = self.speed[0].apply::<M>(self.states[state::NORM_SPEED1_SLOW]);
        inputs[input::SPEED2] = self.speed[1].apply::<M>(self.states[state::NORM_SPEED2_SLOW]);
        inputs[input::RANDOM] = random as f32;
        let stroke = self.states[state::STROKE];
        inputs[input::STROKE] = if stroke < 1.0 { stroke } else { 1.0 };
        let direction = direction_degrees::<M>(
            self.states[state::DIRECTION_DX],
            self.states[state::DIRECTION_DY],
        );
        inputs[input::DIRECTION] =
            modulo::<M>((direction + f64::from(rotation) + 180.0) as f32, 180.0);
        let direction_angle = direction_degrees::<M>(
            self.states[state::DIRECTION_ANGLE_DX],
            self.states[state::DIRECTION_ANGLE_DY],
        );
        let angle = (direction_angle + f64::from(rotation) + 360.0) as f32;
        inputs[input::DIRECTION_ANGLE] = if (0.0..720.0).contains(&angle) {
            if angle < 360.0 { angle } else { angle - 360.0 }
        } else {
            M::fmodf(angle, 360.0)
        };
        inputs[input::TILT_DECLINATION] = self.states[state::DECLINATION];
        let ascension = self.states[state::ASCENSION];
        inputs[input::TILT_ASCENSION] =
            modulo::<M>((f64::from(ascension + rotation) + 180.0) as f32, 360.0) - 180.0;
        inputs[input::VIEWZOOM] = match self.viewzoom_input {
            Some((bits, value)) if bits == zoom.to_bits() => value,
            _ => {
                let value = self.base_radius.log - M::logf(self.base_radius.unclamped / zoom);
                self.viewzoom_input = Some((zoom.to_bits(), value));
                value
            }
        };
        inputs[input::ATTACK_ANGLE] = angular_delta(
            ascension,
            modulo::<M>((direction_angle + 90.0) as f32, 360.0),
        );
        inputs[input::BRUSH_RADIUS] = self.base_radius.log;
        inputs[input::GRIDMAP_X] = self.states[state::GRIDMAP_X].clamp(0.0, 256.0);
        inputs[input::GRIDMAP_Y] = self.states[state::GRIDMAP_Y].clamp(0.0, 256.0);
        inputs[input::TILT_DECLINATIONX] = self.states[state::DECLINATIONX];
        inputs[input::TILT_DECLINATIONY] = self.states[state::DECLINATIONY];
        inputs[input::CUSTOM] = self.states[state::CUSTOM_INPUT];
        inputs[input::BARREL_ROTATION] = modulo::<M>(self.states[state::BARREL_ROTATION], 360.0);
        inputs
    }

    #[inline]
    fn update_from_settings<M: Math>(
        &mut self,
        step: &StrokeStep,
        seconds: f32,
        zoom: f32,
        rotation: f32,
        [constant_offset, constant_direction]: [bool; 2],
    ) {
        self.states[state::DABS_PER_BASIC_RADIUS] = self.settings[setting::DABS_PER_BASIC_RADIUS];
        self.states[state::DABS_PER_ACTUAL_RADIUS] = self.settings[setting::DABS_PER_ACTUAL_RADIUS];
        self.states[state::DABS_PER_SECOND] = self.settings[setting::DABS_PER_SECOND];

        let position = self.position();
        let norm_dist = motion::update::<M>(
            &mut self.states,
            &FilterStep {
                position,
                displacement: step.displacement,
                velocity: Point {
                    x: step.displacement.x / seconds,
                    y: step.displacement.y / seconds,
                },
                zoom,
                seconds,
                dabs: step.dabs,
                base_radius: self.base_radius.unclamped,
            },
            &FilterSettings {
                tracking: self.settings[setting::SLOW_TRACKING_PER_DAB],
                speed: [
                    self.settings[setting::SPEED1_SLOWNESS],
                    self.settings[setting::SPEED2_SLOWNESS],
                ],
                offset: self.settings[setting::OFFSET_BY_SPEED_SLOWNESS],
                direction: self.settings[setting::DIRECTION_FILTER],
                constant_offset,
                constant_direction,
            },
            &mut self.filter_times,
        );

        let custom = &mut self.states[state::CUSTOM_INPUT];
        *custom += (self.settings[setting::CUSTOM_INPUT] - *custom)
            * motion::weight::<M>(self.settings[setting::CUSTOM_INPUT_SLOWNESS], 0.1);
        let duration = self.settings[setting::STROKE_DURATION_LOGARITHMIC];
        if duration != self.stroke_duration_log {
            self.stroke_duration_log = duration;
            self.stroke_frequency = M::exp(-duration);
        }
        let stroke = nonnegative(self.states[state::STROKE] + norm_dist * self.stroke_frequency);
        let wrap = 1.0 + nonnegative(self.settings[setting::STROKE_HOLDTIME]);
        self.states[state::STROKE] = if stroke >= wrap {
            if f64::from(wrap) > 10.9 {
                1.0
            } else {
                M::fmodf(stroke, wrap)
            }
        } else {
            stroke
        };
        let radius_log = self.settings[setting::RADIUS_LOGARITHMIC];
        self.states[state::ACTUAL_RADIUS] = if radius_log == self.base_radius.log {
            self.base_radius.for_spacing
        } else {
            M::exp(radius_log).clamp(0.2, 1000.0)
        };
        self.states[state::ACTUAL_ELLIPTICAL_DAB_RATIO] =
            self.settings[setting::ELLIPTICAL_DAB_RATIO];
        let angle = self.settings[setting::ELLIPTICAL_DAB_ANGLE] - rotation;
        self.states[state::ACTUAL_ELLIPTICAL_DAB_ANGLE] =
            modulo::<M>((f64::from(angle) + 180.0) as f32, 180.0) - 180.0;
    }
}

#[inline]
fn nonnegative(value: f32) -> f32 {
    if value < 0.0 { 0.0 } else { value }
}

#[inline]
fn degrees(angle: f32) -> f64 {
    f64::from(angle) / (2.0 * PI) * 360.0
}

#[inline]
fn direction_degrees<M: Math>(x: f32, y: f32) -> f64 {
    // atan2 preserves signed zero on the nonnegative horizontal axis.
    if y == 0.0 && x.is_sign_positive() && !x.is_nan() {
        f64::from(y)
    } else {
        degrees(M::atan2(y, x))
    }
}

#[inline]
fn modulo<M: Math>(value: f32, period: f32) -> f32 {
    if period.is_finite() && value.is_sign_positive() && value < period {
        value
    } else {
        // The C quotient rounds in f32 before floor and subtraction in f64.
        (f64::from(value) - f64::from(period) * M::floor(f64::from(value / period))) as f32
    }
}

#[inline]
fn grid_coordinate<M: Math>(coordinate: f32, scale: f32, size: f32) -> f32 {
    let wrapped = modulo::<M>((coordinate * scale).abs(), size) / size * 256.0;
    if coordinate < 0.0 {
        256.0 - wrapped
    } else {
        wrapped
    }
}
