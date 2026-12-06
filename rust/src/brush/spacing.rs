// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Spatial and temporal dab spacing.

use super::geometry::{Math as GeometryMath, Point, radians};

pub(crate) trait Math: GeometryMath {
    fn hypot(x: f32, y: f32) -> f32;
    fn sqrt(value: f64) -> f64;
}

pub(crate) struct BaseRadius {
    pub(super) log: f32,
    pub(super) unclamped: f32,
    pub(super) for_spacing: f32,
}

impl BaseRadius {
    #[inline]
    pub(crate) fn new<M: GeometryMath>(log: f32) -> Self {
        let unclamped = M::exp(log);
        Self {
            log,
            unclamped,
            for_spacing: unclamped.clamp(0.2, 1000.0),
        }
    }
}

pub(crate) struct Spacing {
    pub origin: Point,
    pub ellipse_ratio: f32,
    pub ellipse_angle: f32,
    pub dabs_per_actual_radius: f32,
    pub dabs_per_base_radius: f32,
    pub dabs_per_second: f32,
}

impl Spacing {
    #[inline]
    pub(crate) fn count_to<M: Math>(
        &self,
        target: Point,
        seconds: f32,
        base_radius: f32,
        actual_radius: &mut f32,
    ) -> f32 {
        if *actual_radius == 0.0 {
            *actual_radius = base_radius;
        }

        let dx = target.x - self.origin.x;
        let dy = target.y - self.origin.y;
        let distance = if self.ellipse_ratio > 1.0 {
            let (sin, cos) = M::sin_cos(f64::from(radians(self.ellipse_angle)));
            let sin = sin as f32;
            let cos = cos as f32;
            let across = (dy * cos - dx * sin) * self.ellipse_ratio;
            let along = dy * sin + dx * cos;
            M::sqrt(f64::from(across * across + along * along)) as f32
        } else if dx == 0.0 {
            dy.abs()
        } else if dy == 0.0 {
            dx.abs()
        } else {
            M::hypot(dx, dy)
        };

        let actual = distance / *actual_radius * self.dabs_per_actual_radius;
        let base = distance / base_radius * self.dabs_per_base_radius;
        let time = seconds * self.dabs_per_second;
        let count = actual + base + time;
        // Keep a NaN from entering the partial-dab accumulator.
        if count >= 0.0 { count } else { 0.0 }
    }
}

#[cfg(test)]
impl Math for super::geometry::TestMath {
    fn hypot(x: f32, y: f32) -> f32 {
        x.hypot(y)
    }

    fn sqrt(value: f64) -> f64 {
        value.sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::super::geometry::TestMath;
    use super::*;

    fn spacing() -> Spacing {
        Spacing {
            origin: Point { x: -3.0, y: 5.0 },
            ellipse_ratio: 1.0,
            ellipse_angle: 0.0,
            dabs_per_actual_radius: 0.25,
            dabs_per_base_radius: 0.125,
            dabs_per_second: 2.0,
        }
    }

    #[test]
    fn initializes_only_an_unset_actual_radius() {
        let spacing = spacing();
        let mut radius = -0.0;
        let min_radius = BaseRadius::new::<TestMath>(-100.0).for_spacing;
        let max_radius = BaseRadius::new::<TestMath>(100.0).for_spacing;
        let count = spacing.count_to::<TestMath>(spacing.origin, 0.0, min_radius, &mut radius);
        assert_eq!(count.to_bits(), 0);
        assert_eq!(radius, 0.2);
        assert_eq!(max_radius, 1000.0);
        spacing.count_to::<TestMath>(spacing.origin, 0.0, max_radius, &mut radius);
        assert_eq!(radius, 0.2);
    }

    #[test]
    fn combines_spatial_and_temporal_spacing() {
        let mut spacing = spacing();
        let target = Point { x: -3.0, y: 9.0 };
        let mut radius = 2.0;
        assert_eq!(
            spacing.count_to::<TestMath>(target, -0.25, 1.0, &mut radius),
            0.5
        );
        spacing.ellipse_ratio = 2.0;
        assert_eq!(
            spacing.count_to::<TestMath>(target, -0.25, 1.0, &mut radius),
            1.5
        );
        assert_eq!(
            spacing.count_to::<TestMath>(target, -2.0, 1.0, &mut radius),
            0.0
        );
        assert_eq!(
            spacing.count_to::<TestMath>(target, f32::NAN, 1.0, &mut radius),
            0.0
        );
    }
}
