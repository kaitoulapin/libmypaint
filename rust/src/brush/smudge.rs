// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.

//! Smudge bucket updates and brush color mixing.

use crate::surface::pigment::{BANDS, rgb_to_spectral, spectral_to_rgb};

pub(crate) type Rgba = [f32; 4];

#[repr(C)]
pub(crate) struct Bucket {
    pub color: Rgba,
    pub previous: Rgba,
    pub recentness: f32,
}

pub(crate) struct Pickup {
    pub factor: f32,
    pub recentness: f32,
    pub resample: bool,
}

/// Determines whether the brush can reuse its most recent canvas sample.
#[inline]
pub(crate) fn pickup(
    recentness: f32,
    length: f32,
    length_log: f32,
    pow: impl Fn(f32, f32) -> f32,
) -> Pickup {
    let factor = if f64::from(length) < 0.01 {
        0.01
    } else {
        length
    };
    let recentness = recentness * factor;
    let threshold = f64::from(pow(0.5 * factor, length_log)) + 1e-16;
    let threshold = if 1.0 < threshold { 1.0 } else { threshold };
    if f64::from(recentness) < threshold {
        Pickup {
            factor: if recentness == 0.0 { 0.0 } else { factor },
            recentness: 1.0,
            resample: true,
        }
    } else {
        Pickup {
            factor,
            recentness,
            resample: false,
        }
    }
}

#[inline]
pub(crate) fn sample_radius(radius: f32, radius_scale: f32) -> f32 {
    (radius * radius_scale).clamp(0.2, 1000.0)
}

#[inline]
pub(crate) fn reject_sample(alpha: f32, transparency: f32) -> bool {
    (transparency > 0.0 && alpha < transparency) || (transparency < 0.0 && alpha > -transparency)
}

#[inline]
pub(crate) fn update(
    bucket: &mut Bucket,
    sampled: Option<Rgba>,
    factor: f32,
    legacy: bool,
    paint: f32,
    pow: impl Fn(f32, f32) -> f32,
) {
    if let Some(sample) = sampled {
        bucket.previous = sample;
    }
    let sample = bucket.previous;
    let alpha = sample[3];
    if legacy {
        let fresh = ((1.0 - f64::from(factor)) * f64::from(alpha)) as f32;
        for (channel, sample) in bucket.color[..3].iter_mut().zip(sample) {
            *channel = factor * *channel + fresh * sample;
        }
        bucket.color[3] = (factor * bucket.color[3] + fresh).clamp(0.0, 1.0);
    } else if f64::from(alpha) > 0.001 * 10.0 {
        bucket.color = mix_colors(bucket.color, sample, factor, paint, pow);
    } else {
        // Spectral mixing with nearly transparent samples introduces color noise.
        bucket.color[3] = (bucket.color[3] + alpha) / 2.0;
    }
}

#[inline]
pub(crate) fn dab_factor(amount: f32) -> f32 {
    if amount > 1.0 { 1.0 } else { amount }
}

#[inline]
pub(crate) fn dab_alpha(alpha: f32, factor: f32) -> f32 {
    ((1.0 - f64::from(factor)) + f64::from(factor * alpha)).clamp(0.0, 1.0) as f32
}

#[inline]
pub(crate) fn legacy_channel(brush: f32, smudge: f32, factor: f32, alpha: f32) -> f32 {
    let brush_weight = (1.0 - f64::from(factor)) as f32;
    (factor * smudge + brush_weight * brush) / alpha
}

#[inline]
pub(crate) fn mix_alpha(a: f32, b: f32, factor: f32) -> f32 {
    (factor * a + (1.0 - factor) * b).clamp(0.0, 1.0)
}

#[inline]
pub(crate) fn mix_spectral(
    a: Rgba,
    b: Rgba,
    factor: f32,
    pow: impl Fn(f32, f32) -> f32,
) -> [f32; 3] {
    let [ar, ag, ab, aa] = a;
    let [br, bg, bb, ba] = b;
    let exponent = if aa == 0.0 {
        0.0
    } else {
        factor * aa / (aa + ba * (1.0 - factor))
    };
    let other = 1.0 - exponent;
    // Group the libm calls by exponent and keep the per-band products unchanged.
    let a = rgb_to_spectral([ar, ag, ab]).map(|sample| pow(sample, exponent));
    let b = rgb_to_spectral([br, bg, bb]).map(|sample| pow(sample, other));
    let reflectance: [_; BANDS] = core::array::from_fn(|i| a[i] * b[i]);
    spectral_to_rgb(&reflectance)
}

#[inline]
pub(crate) fn mix_channel(a: f32, b: f32, spectral: f32, factor: f32, paint: f32) -> f32 {
    spectral * paint + additive_channel(a, b, factor, paint)
}

#[inline]
fn additive_channel(a: f32, b: f32, factor: f32, paint: f32) -> f32 {
    (1.0 - paint) * (a * factor + b * (1.0 - factor))
}

/// Mixes brush colors with the original libm powers and rounding order.
#[inline]
pub(crate) fn mix_colors(
    a: Rgba,
    b: Rgba,
    factor: f32,
    paint: f32,
    pow: impl Fn(f32, f32) -> f32,
) -> Rgba {
    let alpha = mix_alpha(a[3], b[3], factor);
    // Compute the additive contribution before the libm calls so the input
    // colors do not need to be kept live across the spectral calculation.
    let additive: [f32; 3] = if paint < 1.0 {
        core::array::from_fn(|i| additive_channel(a[i], b[i], factor, paint))
    } else {
        [0.0; 3]
    };
    let mut rgb = if paint > 0.0 {
        mix_spectral(a, b, factor, pow)
    } else {
        [0.0; 3]
    };
    if paint < 1.0 {
        rgb = core::array::from_fn(|i| rgb[i] * paint + additive[i]);
    }
    [rgb[0], rgb[1], rgb[2], alpha]
}
