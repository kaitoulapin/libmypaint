// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Prepare a dab, optionally pick up canvas color, and finish the draw arguments.

use super::color;
use super::dynamics::{self, Dynamics};
use super::geometry::{self, Dab, DirectionalOffsets, Motion, Point};
use super::indices::{setting, state};
use super::smudge::{self, BrushSpectrum, Rgba};
use crate::rng::BrushRng;

pub(crate) trait Math: dynamics::Math {
    fn pow(value: f32, exponent: f32) -> f32;
}

pub(crate) const BUCKET_WORDS: usize = 9;

#[derive(Clone, Copy)]
pub(crate) enum BucketSlot {
    Default,
    Allocated(usize),
}

impl BucketSlot {
    fn words<'a>(
        self,
        states: &'a mut [f32; state::COUNT],
        buckets: &'a mut [f32],
    ) -> &'a mut [f32; BUCKET_WORDS] {
        let start = match self {
            Self::Default => {
                return (&mut states[state::SMUDGE_RA..][..BUCKET_WORDS])
                    .try_into()
                    .unwrap();
            }
            Self::Allocated(start) => start,
        };
        (&mut buckets[start..][..BUCKET_WORDS]).try_into().unwrap()
    }
}

pub(crate) struct DabState {
    base_hsv: [f32; 3],
    base_rgb: Option<[f32; 3]>,
    base_spectrum: BrushSpectrum,
    opacity_linearize: f32,
    pickup_power: Option<([u32; 2], f32)>,
    used: Option<(usize, usize)>,
}

impl DabState {
    pub(crate) const fn new() -> Self {
        Self {
            base_hsv: [0.0; 3],
            base_rgb: None,
            base_spectrum: BrushSpectrum::new(),
            opacity_linearize: 0.0,
            pickup_power: None,
            used: None,
        }
    }

    pub(crate) fn base_changed(&mut self, setting: usize, value: f32) {
        let channel = match setting {
            setting::COLOR_H => 0,
            setting::COLOR_S => 1,
            setting::COLOR_V => 2,
            setting::OPAQUE_LINEARIZE => {
                self.opacity_linearize = value;
                return;
            }
            _ => return,
        };
        self.base_hsv[channel] = value;
        self.base_rgb = None;
    }

    pub(crate) fn reset(&mut self, buckets: &mut [f32]) {
        if let Some((first, last)) = self.used.take() {
            // Match the historical reset's float offset and bucket-sized span.
            buckets[first..first + (last - first + 1) * BUCKET_WORDS].fill(0.0);
        }
    }

    pub(crate) fn used_range(&self) -> [i32; 2] {
        match self.used {
            Some((first, last)) => [first as i32, last as i32],
            None => [-1, -1],
        }
    }

    #[inline]
    pub(crate) fn select_bucket(&mut self, bucket_words: usize, setting: f32) -> BucketSlot {
        if bucket_words == 0 {
            return BucketSlot::Default;
        }
        // Negative values select the first bucket. A positive half rounds up.
        let index = ((f64::from(setting) + 0.5) as usize).min(bucket_words / BUCKET_WORDS - 1);
        self.used = Some(match self.used {
            Some((first, last)) => (first.min(index), last.max(index)),
            None => (index, index),
        });
        BucketSlot::Allocated(index * BUCKET_WORDS)
    }

    #[inline]
    pub(crate) fn prepare<M: Math>(
        &mut self,
        dynamics: &Dynamics,
        rng: &mut BrushRng,
        paint_is_constant: bool,
    ) -> PendingDab {
        let settings = &dynamics.settings;
        let states = &dynamics.states;
        let opaque = settings[setting::OPAQUE];
        let opaque = if opaque < 0.0 { 0.0 } else { opaque };
        let mut opacity = (opaque * settings[setting::OPAQUE_MULTIPLY]).clamp(0.0, 1.0);
        if self.opacity_linearize != 0.0 {
            let density = (states[state::DABS_PER_ACTUAL_RADIUS]
                + states[state::DABS_PER_BASIC_RADIUS])
                * 2.0;
            let density = if density < 1.0 { 1.0 } else { density };
            let per_pixel =
                (1.0 + f64::from(self.opacity_linearize) * (f64::from(density) - 1.0)) as f32;
            let beta = (1.0 - f64::from(opacity)) as f32;
            let beta_dab = M::pow(beta, (1.0 / f64::from(per_pixel)) as f32);
            opacity = (1.0 - f64::from(beta_dab)) as f32;
        }

        let mut geometry = Dab {
            position: Point {
                x: states[state::ACTUAL_X],
                y: states[state::ACTUAL_Y],
            },
            radius: states[state::ACTUAL_RADIUS],
            opacity,
        };
        geometry::prepare::<M>(
            &mut geometry,
            &directional_settings(dynamics, states[state::FLIP] as i32),
            &Motion {
                velocity: Point {
                    x: states[state::NORM_DX_SLOW],
                    y: states[state::NORM_DY_SLOW],
                },
                zoom: states[state::VIEWZOOM],
                offset_by_speed: settings[setting::OFFSET_BY_SPEED],
                offset_by_random: settings[setting::OFFSET_BY_RANDOM],
                radius_by_random: settings[setting::RADIUS_BY_RANDOM],
                radius_log: settings[setting::RADIUS_LOGARITHMIC],
            },
            dynamics.base_radius_log(),
            || rng.next_f64(),
        );

        let paint = settings[setting::PAINT_MODE];
        let legacy = paint <= 0.0 && paint_is_constant;
        let rgb = *self
            .base_rgb
            .get_or_insert_with(|| color::hsv_to_rgb(self.base_hsv, M::floor));
        PendingDab {
            geometry,
            rgb,
            paint,
            legacy,
        }
    }

    #[inline]
    pub(crate) fn pickup<M: Math>(
        &mut self,
        dynamics: &mut Dynamics,
        buckets: &mut [f32],
        dab: &PendingDab,
    ) -> Option<SampleRequest> {
        let settings = &dynamics.settings;
        let slot = self.select_bucket(buckets.len(), settings[setting::SMUDGE_BUCKET]);
        let words = slot.words(&mut dynamics.states, buckets);
        let pickup = smudge::pickup(
            words[8],
            settings[setting::SMUDGE_LENGTH],
            settings[setting::SMUDGE_LENGTH_LOG],
            |base, exponent| {
                let key = [base.to_bits(), exponent.to_bits()];
                if let Some((previous, power)) = self.pickup_power
                    && previous == key
                {
                    return power;
                }
                let power = M::pow(base, exponent);
                self.pickup_power = Some((key, power));
                power
            },
        );
        words[8] = pickup.recentness;
        if pickup.resample {
            let Point { x, y } = dab.geometry.position;
            Some(SampleRequest {
                slot,
                factor: pickup.factor,
                // Match the C ROUND macro, including its truncation for negative coordinates.
                position: Point {
                    x: (f64::from(x) + 0.5) as i32 as f32,
                    y: (f64::from(y) + 0.5) as i32 as f32,
                },
                radius: smudge::sample_radius(
                    dab.geometry.radius,
                    M::exp(settings[setting::SMUDGE_RADIUS_LOG]),
                ),
                paint: if dab.legacy { -1.0 } else { dab.paint },
            })
        } else {
            update_bucket::<M>(words, None, pickup.factor, dab);
            None
        }
    }

    #[inline]
    pub(crate) fn accept_sample<M: Math>(
        dynamics: &mut Dynamics,
        buckets: &mut [f32],
        dab: &PendingDab,
        request: SampleRequest,
        sampled: Rgba,
    ) -> bool {
        if smudge::reject_sample(sampled[3], dynamics.settings[setting::SMUDGE_TRANSPARENCY]) {
            return false;
        }
        let words = request.slot.words(&mut dynamics.states, buckets);
        update_bucket::<M>(words, Some(sampled), request.factor, dab);
        true
    }

    #[inline]
    pub(crate) fn finish<M: Math>(
        &mut self,
        dynamics: &mut Dynamics,
        buckets: &mut [f32],
        mut dab: PendingDab,
        linear: bool,
    ) -> DrawArguments {
        let settings = &dynamics.settings;
        let mut eraser_alpha = 1.0;
        let amount = settings[setting::SMUDGE];
        if amount > 0.0 {
            let slot = self.select_bucket(buckets.len(), settings[setting::SMUDGE_BUCKET]);
            let words = slot.words(&mut dynamics.states, buckets);
            let [r, g, b, a, ..] = *words;
            let (rgb, alpha) = smudge::apply(
                [r, g, b, a],
                dab.rgb,
                &mut self.base_spectrum,
                amount,
                dab.legacy,
                dab.paint,
                M::pow,
            );
            dab.rgb = rgb;
            eraser_alpha = alpha;
        }
        let eraser = settings[setting::ERASER];
        if eraser != 0.0 {
            eraser_alpha = (f64::from(eraser_alpha) * (1.0 - f64::from(eraser))) as f32;
        }

        let hsv = [
            settings[setting::CHANGE_COLOR_H],
            settings[setting::CHANGE_COLOR_HSV_S],
            settings[setting::CHANGE_COLOR_V],
        ];
        let hsl = [
            settings[setting::CHANGE_COLOR_L],
            settings[setting::CHANGE_COLOR_HSL_S],
        ];
        let hsv = (hsv != [0.0; 3]).then_some(hsv);
        let hsl = (hsl != [0.0; 2]).then_some(hsl);
        if hsv.is_some() || hsl.is_some() {
            dab.rgb = color::adjust(dab.rgb, hsv, hsl, linear, M::floor, M::pow);
        }

        let edge = geometry::finalize(
            &mut dab.geometry,
            settings[setting::HARDNESS],
            settings[setting::SOFTNESS],
            settings[setting::ANTI_ALIASING],
            settings[setting::SNAP_TO_PIXEL],
        );

        DrawArguments {
            geometry: dab.geometry,
            rgb: dab.rgb,
            hardness: edge.hardness,
            softness: edge.softness,
            eraser_alpha,
            ratio: dynamics.states[state::ACTUAL_ELLIPTICAL_DAB_RATIO],
            angle: dynamics.states[state::ACTUAL_ELLIPTICAL_DAB_ANGLE],
            lock_alpha: settings[setting::LOCK_ALPHA],
            colorize: settings[setting::COLORIZE],
            posterize: settings[setting::POSTERIZE],
            posterize_num: settings[setting::POSTERIZE_NUM],
            paint: dab.paint,
        }
    }
}

#[inline]
fn update_bucket<M: Math>(
    words: &mut [f32; BUCKET_WORDS],
    sample: Option<Rgba>,
    factor: f32,
    dab: &PendingDab,
) {
    let (color, rest) = words.split_first_chunk_mut::<4>().unwrap();
    let previous = rest.first_chunk_mut::<4>().unwrap();
    smudge::update(
        color,
        previous,
        sample,
        factor,
        dab.legacy,
        dab.paint,
        M::pow,
    );
}

#[inline]
pub(crate) fn directional_settings(dynamics: &Dynamics, flip: i32) -> DirectionalOffsets {
    let s = &dynamics.settings;
    let state = &dynamics.states;
    DirectionalOffsets {
        offset: Point {
            x: s[setting::OFFSET_X],
            y: s[setting::OFFSET_Y],
        },
        direction: Point {
            x: state[state::DIRECTION_ANGLE_DX],
            y: state[state::DIRECTION_ANGLE_DY],
        },
        angle: s[setting::OFFSET_ANGLE],
        angle_ascension: s[setting::OFFSET_ANGLE_ASC],
        angle_view: s[setting::OFFSET_ANGLE_VIEW],
        mirror: s[setting::OFFSET_ANGLE_2],
        mirror_ascension: s[setting::OFFSET_ANGLE_2_ASC],
        mirror_view: s[setting::OFFSET_ANGLE_2_VIEW],
        angle_adjustment: s[setting::OFFSET_ANGLE_ADJ],
        log_multiplier: s[setting::OFFSET_MULTIPLIER],
        ascension: state[state::ASCENSION],
        view_rotation: state[state::VIEWROTATION],
        flip,
    }
}

pub(crate) struct PendingDab {
    geometry: Dab,
    rgb: [f32; 3],
    paint: f32,
    legacy: bool,
}

pub(crate) struct SampleRequest {
    slot: BucketSlot,
    factor: f32,
    pub position: Point,
    pub radius: f32,
    pub paint: f32,
}

pub(crate) struct DrawArguments {
    pub geometry: Dab,
    pub rgb: [f32; 3],
    pub hardness: f32,
    pub softness: f32,
    pub eraser_alpha: f32,
    pub ratio: f32,
    pub angle: f32,
    pub lock_alpha: f32,
    pub colorize: f32,
    pub posterize: f32,
    pub posterize_num: f32,
    pub paint: f32,
}
