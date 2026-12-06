// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Dab position and radius before the brush samples the canvas.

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
fn radians(degrees: f32) -> f32 {
    (f64::from(degrees) * PI / 180.0) as f32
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
    let multiplier = M::exp(settings.log_multiplier);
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

#[cfg(test)]
mod tests {
    use super::*;

    struct TestMath;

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
}
