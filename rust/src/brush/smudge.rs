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
    pow: impl FnOnce(f32, f32) -> f32,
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
    color: &mut Rgba,
    previous: &mut Rgba,
    sampled: Option<Rgba>,
    factor: f32,
    legacy: bool,
    paint: f32,
    pow: impl Fn(f32, f32) -> f32,
) {
    if let Some(sample) = sampled {
        *previous = sample;
    }
    let sample = *previous;
    let alpha = sample[3];
    if legacy {
        let fresh = ((1.0 - f64::from(factor)) * f64::from(alpha)) as f32;
        for (channel, sample) in color[..3].iter_mut().zip(sample) {
            *channel = factor * *channel + fresh * sample;
        }
        color[3] = (factor * color[3] + fresh).clamp(0.0, 1.0);
    } else if f64::from(alpha) > 0.001 * 10.0 {
        *color = mix_colors(*color, sample, factor, paint, pow);
    } else {
        // Spectral mixing with nearly transparent samples introduces color noise.
        color[3] = (color[3] + alpha) / 2.0;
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

/// The base brush color and its mixing weight often repeat between dabs.
pub(crate) struct BrushSpectrum {
    rgb: Option<[u32; 3]>,
    unweighted: [f32; BANDS],
    weighted: [f32; BANDS],
    exponent: Option<u32>,
}

impl BrushSpectrum {
    pub(crate) const fn new() -> Self {
        Self {
            rgb: None,
            unweighted: [0.0; BANDS],
            weighted: [0.0; BANDS],
            exponent: None,
        }
    }

    fn weighted(
        &mut self,
        rgb: [f32; 3],
        exponent: f32,
        pow: impl Fn(f32, f32) -> f32,
    ) -> &[f32; BANDS] {
        let rgb_bits = rgb.map(f32::to_bits);
        if self.rgb != Some(rgb_bits) {
            self.rgb = Some(rgb_bits);
            self.unweighted = rgb_to_spectral(rgb);
            self.exponent = None;
        }
        let exponent_bits = exponent.to_bits();
        if self.exponent != Some(exponent_bits) {
            self.exponent = Some(exponent_bits);
            self.weighted = self.unweighted.map(|sample| pow(sample, exponent));
        }
        &self.weighted
    }
}

/// Applies the selected bucket to a dab's brush color.
#[inline]
pub(crate) fn apply(
    bucket: Rgba,
    brush: [f32; 3],
    spectrum: &mut BrushSpectrum,
    amount: f32,
    legacy: bool,
    paint: f32,
    pow: impl Fn(f32, f32) -> f32,
) -> ([f32; 3], f32) {
    let factor = dab_factor(amount);
    let alpha = dab_alpha(bucket[3], factor);
    let rgb = if alpha > 0.0 {
        if legacy {
            core::array::from_fn(|i| legacy_channel(brush[i], bucket[i], factor, alpha))
        } else {
            apply_spectral(bucket, brush, spectrum, factor, paint, pow)
        }
    } else {
        // Use red for debugging the eraser-only path.
        [1.0, 0.0, 0.0]
    };
    (rgb, alpha)
}

// Keep spectral mixing's libm call frame out of ordinary dabs.
#[inline(never)]
fn apply_spectral(
    bucket: Rgba,
    brush: [f32; 3],
    spectrum: &mut BrushSpectrum,
    factor: f32,
    paint: f32,
    pow: impl Fn(f32, f32) -> f32,
) -> [f32; 3] {
    let [r, g, b] = brush;
    let [r, g, b, _] = mix_with(bucket, [r, g, b, 1.0], factor, paint, || {
        let [r, g, b, alpha] = bucket;
        let exponent = mix_exponent(alpha, 1.0, factor);
        let a = rgb_to_spectral([r, g, b]).map(|sample| pow(sample, exponent));
        let b = spectrum.weighted(brush, 1.0 - exponent, &pow);
        combine_spectra(&a, b)
    });
    [r, g, b]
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
    let exponent = mix_exponent(aa, ba, factor);
    let other = 1.0 - exponent;
    // Group the libm calls by exponent and keep the per-band products unchanged.
    let a = rgb_to_spectral([ar, ag, ab]).map(|sample| pow(sample, exponent));
    let b = rgb_to_spectral([br, bg, bb]).map(|sample| pow(sample, other));
    combine_spectra(&a, &b)
}

#[inline]
fn mix_exponent(a: f32, b: f32, factor: f32) -> f32 {
    if a == 0.0 {
        0.0
    } else {
        factor * a / (a + b * (1.0 - factor))
    }
}

#[inline]
fn combine_spectra(a: &[f32; BANDS], b: &[f32; BANDS]) -> [f32; 3] {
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
    mix_with(a, b, factor, paint, || mix_spectral(a, b, factor, pow))
}

#[inline]
fn mix_with(
    a: Rgba,
    b: Rgba,
    factor: f32,
    paint: f32,
    spectral: impl FnOnce() -> [f32; 3],
) -> Rgba {
    let alpha = mix_alpha(a[3], b[3], factor);
    // Compute the additive contribution before the libm calls so the input
    // colors do not need to be kept live across the spectral calculation.
    let additive: [f32; 3] = if paint < 1.0 {
        core::array::from_fn(|i| additive_channel(a[i], b[i], factor, paint))
    } else {
        [0.0; 3]
    };
    let mut rgb = if paint > 0.0 { spectral() } else { [0.0; 3] };
    if paint < 1.0 {
        rgb = core::array::from_fn(|i| rgb[i] * paint + additive[i]);
    }
    [rgb[0], rgb[1], rgb[2], alpha]
}
