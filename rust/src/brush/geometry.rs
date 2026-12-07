// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Dab geometry for canvas sampling and drawing.

use core::f64::consts::PI;

pub(crate) trait Math {
    fn exp(value: f32) -> f32;
    fn atan2(y: f32, x: f32) -> f32;
    fn sin_cos(angle: f64) -> (f64, f64);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Point {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
pub(crate) struct DirectionalOffsets {
    pub offset: Point,
    pub direction: Point,
    pub angle: f32,
    pub angle_ascension: f32,
    pub angle_view: f32,
    pub mirror: f32,
    pub mirror_ascension: f32,
    pub mirror_view: f32,
    pub angle_adjustment: f32,
    pub log_multiplier: f32,
    pub ascension: f32,
    pub view_rotation: f32,
    pub flip: i32,
}

#[repr(C)]
pub(crate) struct Dab {
    pub position: Point,
    pub radius: f32,
    pub opacity: f32,
}

pub(crate) struct DabEdge {
    pub hardness: f32,
    pub softness: f32,
}

#[repr(C)]
pub(crate) struct Motion {
    pub velocity: Point,
    pub zoom: f32,
    pub offset_by_speed: f32,
    pub offset_by_random: f32,
    pub radius_by_random: f32,
    pub radius_log: f32,
}

#[inline]
pub(super) fn radians(degrees: f32) -> f32 {
    (f64::from(degrees) * PI / 180.0) as f32
}

#[inline]
pub(crate) fn floor_f32(value: f32) -> f32 {
    // At 2²³ all f32 values are integral. Below it, adding a same-sign
    // offset at that magnitude rounds to an integer without a libm call.
    if value.abs() < INTEGRAL_MAGNITUDE {
        let offset = INTEGRAL_MAGNITUDE.copysign(value);
        let nearest = (value + offset) - offset;
        let lower = nearest - f32::from(u8::from(nearest > value));
        lower.copysign(value)
    } else {
        value
    }
}

#[inline]
pub(crate) fn arithmetic_modulo(value: f32, period: f32, floor: impl Fn(f32) -> f32) -> f32 {
    // C divides in float, then promotes for floor and the final subtraction.
    (f64::from(value) - f64::from(period) * f64::from(floor(value / period))) as f32
}

#[inline]
pub(crate) fn angular_difference(from: f32, to: f32, floor: impl Fn(f32) -> f32) -> f32 {
    let delta = arithmetic_modulo((to - from) + 180.0, 360.0, floor) - 180.0;
    delta
        + if delta > 180.0 {
            -360.0
        } else if delta < -180.0 {
            360.0
        } else {
            0.0
        }
}

#[inline]
fn shift(offset: &mut Point, (sin, cos): (f64, f64), amount: f32) {
    let amount = f64::from(amount);
    offset.x = (f64::from(offset.x) + cos * amount) as f32;
    offset.y = (f64::from(offset.y) + sin * amount) as f32;
}

#[inline]
fn nonnegative(value: f32) -> f32 {
    if value < 0.0 { 0.0 } else { value }
}

#[inline]
pub(crate) fn directional_offsets<M: Math>(
    settings: &DirectionalOffsets,
    base_radius: f32,
) -> Point {
    let multiplier = if settings.log_multiplier == 0.0 {
        1.0
    } else {
        M::exp(settings.log_multiplier)
    };
    // Logarithmic mappings can overflow the multiplier.
    if !multiplier.is_finite() {
        return Point { x: 0.0, y: 0.0 };
    }

    let mut offset = settings.offset;
    let mirror = nonnegative(settings.mirror);
    let direction = if settings.angle != 0.0 || mirror != 0.0 {
        let angle = M::atan2(settings.direction.y, settings.direction.x);
        (((f64::from(angle) / (2.0 * PI)) * 360.0 - 90.0) as f32) % 360.0
    } else {
        0.0
    };
    let adjustment = settings.angle_adjustment;
    let ascension = settings.ascension - settings.view_rotation;
    let view = settings.view_rotation + adjustment;
    let flip = settings.flip as f32;

    // Keep the accumulation order of the Anti_Art directional offsets.
    if settings.angle != 0.0 {
        let rotation = M::sin_cos(f64::from(radians(direction + adjustment)));
        shift(&mut offset, rotation, settings.angle);
    }
    if settings.angle_ascension != 0.0 {
        let rotation = M::sin_cos(f64::from(radians(ascension + adjustment)));
        shift(&mut offset, rotation, settings.angle_ascension);
    }
    let mirror_view = nonnegative(settings.mirror_view);
    let view_rotation = if settings.angle_view != 0.0 || mirror_view != 0.0 {
        // The direct and mirrored view offsets use the same rotation.
        M::sin_cos(-f64::from(radians(view)))
    } else {
        (0.0, 0.0)
    };
    if settings.angle_view != 0.0 {
        shift(&mut offset, view_rotation, settings.angle_view);
    }
    if mirror != 0.0 {
        let rotation = M::sin_cos(f64::from(radians(direction + adjustment * flip)));
        shift(&mut offset, rotation, mirror * flip);
    }
    let mirror_ascension = nonnegative(settings.mirror_ascension);
    if mirror_ascension != 0.0 {
        let rotation = M::sin_cos(f64::from(radians(ascension + adjustment * flip)));
        shift(&mut offset, rotation, flip * mirror_ascension);
    }
    if mirror_view != 0.0 {
        shift(&mut offset, view_rotation, flip * mirror_view);
    }

    let scale = base_radius * multiplier;
    // Bound the redraw region even with extreme offset mappings.
    Point {
        x: (offset.x * scale).clamp(-3240.0, 3240.0),
        y: (offset.y * scale).clamp(-3240.0, 3240.0),
    }
}

/// Approximate Gaussian sample made from four consecutive uniform draws.
#[inline]
pub(crate) fn gaussian(mut next: impl FnMut() -> f64) -> f32 {
    let mut sum = 0.0;
    for _ in 0..4 {
        sum += next();
    }
    (sum * 1.73205080757 - 3.46410161514) as f32
}

#[inline]
pub(crate) fn prepare<M: Math>(
    dab: &mut Dab,
    direction: &DirectionalOffsets,
    motion: &Motion,
    base_radius_log: f32,
    mut next: impl FnMut() -> f64,
) {
    let base_radius = M::exp(base_radius_log);
    let offset = directional_offsets::<M>(direction, base_radius);
    dab.position.x += offset.x;
    dab.position.y += offset.y;

    if motion.offset_by_speed != 0.0 {
        let speed = motion.offset_by_speed;
        let zoom = f64::from(motion.zoom);
        dab.position.x =
            (f64::from(dab.position.x) + f64::from(motion.velocity.x * speed) * 0.1 / zoom) as f32;
        dab.position.y =
            (f64::from(dab.position.y) + f64::from(motion.velocity.y * speed) * 0.1 / zoom) as f32;
    }
    if motion.offset_by_random != 0.0 {
        // A negative amplitude still consumes both Gaussian samples.
        let amplitude = nonnegative(motion.offset_by_random);
        dab.position.x += gaussian(&mut next) * amplitude * base_radius;
        dab.position.y += gaussian(&mut next) * amplitude * base_radius;
    }
    if motion.radius_by_random != 0.0 {
        let noise = gaussian(next) * motion.radius_by_random;
        let radius = M::exp(motion.radius_log + noise).clamp(0.2, 1000.0);
        let ratio = dab.radius / radius;
        let correction = ratio * ratio;
        if correction <= 1.0 {
            dab.opacity *= correction;
        }
        dab.radius = radius;
    }
}

/// Adjusts the drawn edge after the brush has sampled the canvas.
#[inline]
pub(crate) fn finalize(
    dab: &mut Dab,
    hardness: f32,
    softness: f32,
    min_fadeout: f32,
    snap: f32,
) -> DabEdge {
    let mut hardness = hardness.clamp(0.0, 1.0);
    let softness = softness.clamp(0.0, 1.0);
    let radius = f64::from(dab.radius);
    let fadeout = radius * (1.0 - f64::from(hardness));
    if (fadeout as f32) < min_fadeout {
        // Increase the fadeout while keeping the optical radius fixed.
        let optical_radius = (radius - fadeout / 2.0) as f32;
        let half_fadeout = f64::from(min_fadeout) / 2.0;
        hardness = ((f64::from(optical_radius) - half_fadeout)
            / (f64::from(optical_radius) + half_fadeout)) as f32;
        dab.radius = if (0.5..=1.0).contains(&hardness) {
            // By Sterbenz's lemma the subtraction is exact in this range.
            // Binary32 division then rounds to the same result as narrowing
            // the original binary64 quotient.
            min_fadeout / (1.0 - hardness)
        } else {
            (f64::from(min_fadeout) / (1.0 - f64::from(hardness))) as f32
        };
    }

    if snap > 0.0 {
        dab.position.x += (pixel_center(dab.position.x) - dab.position.x) * snap;
        dab.position.y += (pixel_center(dab.position.y) - dab.position.y) * snap;
        let mut radius = snapped_radius(dab.radius);
        if f64::from(snap) > 0.9999 {
            // Keep fully snapped edges from painting unintended neighbors.
            radius = (f64::from(radius) - 0.0001) as f32;
        }
        dab.radius += (radius - dab.radius) * snap;
    }

    DabEdge { hardness, softness }
}

// Finite binary32 values at or above this magnitude are already integral.
pub(crate) const INTEGRAL_MAGNITUDE: f32 = 8_388_608.0;

#[inline]
pub(super) fn nearest_integer(magnitude: f32) -> f32 {
    (magnitude + INTEGRAL_MAGNITUDE) - INTEGRAL_MAGNITUDE
}

#[inline]
fn pixel_center(position: f32) -> f32 {
    let magnitude = position.abs();
    if magnitude < INTEGRAL_MAGNITUDE {
        let integer = nearest_integer(magnitude).copysign(position);
        integer + if integer > position { -0.5 } else { 0.5 }
    } else {
        position + 0.5
    }
}

#[inline]
fn snapped_radius(radius: f32) -> f32 {
    let diameter = radius * 2.0;
    if diameter < 1.5 {
        0.5
    } else if diameter < INTEGRAL_MAGNITUDE {
        let rounded = nearest_integer(diameter);
        // The halfway case must round upward even if the addition chose even.
        let increment = if diameter - rounded >= 0.5 { 1.0 } else { 0.0 };
        (rounded + increment) * 0.5
    } else {
        diameter * 0.5
    }
}

#[cfg(test)]
pub(super) struct TestMath;

#[cfg(test)]
impl Math for TestMath {
    fn exp(value: f32) -> f32 {
        value.exp()
    }

    fn atan2(y: f32, x: f32) -> f32 {
        y.atan2(x)
    }

    fn sin_cos(angle: f64) -> (f64, f64) {
        angle.sin_cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_keeps_signed_zero_and_rounds_at_the_integral_cutoff() {
        for magnitude in [
            0.0,
            f32::from_bits(1),
            0.5,
            1.25,
            INTEGRAL_MAGNITUDE.next_down(),
            INTEGRAL_MAGNITUDE,
            f32::INFINITY,
        ] {
            for value in [magnitude, -magnitude] {
                assert_eq!(floor_f32(value).to_bits(), value.floor().to_bits());
            }
        }
    }

    #[test]
    fn negative_position_jitter_consumes_samples_before_radius_jitter() {
        let zero = Point { x: 0.0, y: 0.0 };
        let direction = DirectionalOffsets {
            offset: zero,
            direction: zero,
            angle: 0.0,
            angle_ascension: 0.0,
            angle_view: 0.0,
            mirror: 0.0,
            mirror_ascension: 0.0,
            mirror_view: 0.0,
            angle_adjustment: 0.0,
            log_multiplier: 0.0,
            ascension: 0.0,
            view_rotation: 0.0,
            flip: 1,
        };
        let motion = Motion {
            velocity: zero,
            zoom: 1.0,
            offset_by_speed: 0.0,
            offset_by_random: -1.0,
            radius_by_random: 1.0,
            radius_log: 0.0,
        };
        let mut dab = Dab {
            position: Point { x: 1.0, y: 2.0 },
            radius: 0.5,
            opacity: 0.8,
        };
        let mut draws = 0;
        prepare::<TestMath>(&mut dab, &direction, &motion, 0.0, || {
            draws += 1;
            if draws <= 8 { 0.0 } else { 0.5 }
        });
        assert_eq!(draws, 12);
        assert_eq!([dab.position.x, dab.position.y], [1.0, 2.0]);
        assert_eq!([dab.radius, dab.opacity], [1.0, 0.2]);
    }

    #[test]
    fn full_snap_rounds_radius_ties_and_negative_pixel_centers() {
        let mut dab = Dab {
            position: Point { x: -0.25, y: -1.75 },
            radius: 1.25,
            opacity: 1.0,
        };
        let edge = finalize(&mut dab, 0.5, 2.0, 0.0, 1.0);
        assert_eq!(
            [dab.position.x, dab.position.y, dab.radius],
            [-0.5, -1.5, 1.4999]
        );
        assert_eq!([edge.hardness, edge.softness], [0.5, 1.0]);
    }

    #[test]
    fn feathering_changes_the_radius_before_snapping() {
        let mut dab = Dab {
            position: Point { x: 0.5, y: 0.5 },
            radius: 1.125,
            opacity: 1.0,
        };
        finalize(&mut dab, 1.0, 0.0, 0.75, 1.0);
        assert_eq!(dab.radius, 1.4999);
    }
}
