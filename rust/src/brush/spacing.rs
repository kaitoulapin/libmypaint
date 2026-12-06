// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Spatial and temporal dab spacing.

use super::geometry::{Math as GeometryMath, Point, radians};

pub(crate) trait Math: GeometryMath {
    fn hypot(x: f32, y: f32) -> f32;
    fn sqrt(value: f64) -> f64;
}

#[inline]
pub(crate) fn base_radius<M: GeometryMath>(radius_log: f32) -> f32 {
    M::exp(radius_log).clamp(0.2, 1000.0)
}

#[repr(C)]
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
mod tests {
    use super::*;

    struct TestMath;

    impl GeometryMath for TestMath {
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

    impl Math for TestMath {
        fn hypot(x: f32, y: f32) -> f32 {
            x.hypot(y)
        }

        fn sqrt(value: f64) -> f64 {
            value.sqrt()
        }
    }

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
        let min_radius = base_radius::<TestMath>(-100.0);
        let max_radius = base_radius::<TestMath>(100.0);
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
