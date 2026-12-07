// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Brush color conversion and per-dab HSV and HSL adjustments.
//!
//! The conversions follow the GIMP colorspace routines used by the C helpers.

use super::geometry::floor_f32;

type Channels = [f32; 3];

#[inline]
fn wrap_hue(hue: f32, floor: impl Fn(f64) -> f64) -> f32 {
    if (0.0..1.0).contains(&hue) {
        hue
    } else if (1.0..2.0).contains(&hue) {
        hue - 1.0
    } else if (-1.0..0.0).contains(&hue) {
        hue + 1.0
    } else {
        let hue = f64::from(hue);
        (hue - floor(hue)) as f32
    }
}

#[inline]
fn extrema([r, g, b]: Channels) -> (f32, f32) {
    // The original MIN3 and MAX3 take the last operand on ties.
    let high = if r > g { r } else { g };
    let low = if r < g { r } else { g };
    (
        if high > b { high } else { b },
        if low < b { low } else { b },
    )
}

// The HCY helpers use these legacy weights independently of the other color models.
const HCY_RED: f32 = 0.2162;
const HCY_GREEN: f32 = 0.7152;
const HCY_BLUE: f32 = 0.0722;

#[inline]
fn hue_remainder(hue: f32, fmod: impl Fn(f64, f64) -> f64) -> f32 {
    if hue.abs() < 1.0 {
        hue
    } else {
        fmod(f64::from(hue), 1.0) as f32
    }
}

#[inline]
pub(crate) fn rgb_to_hcy(rgb: Channels, fmod: impl Fn(f64, f64) -> f64) -> Channels {
    let [r, g, b] = rgb;
    let luma = HCY_RED * r + HCY_GREEN * g + HCY_BLUE * b;
    let (high, low) = extrema(rgb);
    let delta = high - low;
    let hue = if low == high {
        0.0
    } else if high == r {
        let hue = (g - b) / delta;
        if hue < 0.0 { hue + 6.0 } else { hue }
    } else if high == g {
        (f64::from((b - r) / delta) + 2.0) as f32
    } else {
        (f64::from((r - g) / delta) + 4.0) as f32
    };
    let hue = hue_remainder((f64::from(hue) / 6.0) as f32, fmod);

    let chroma = if r == g && g == b {
        0.0
    } else {
        let toward_black = (luma - low) / luma;
        let toward_white = (high - luma) / (1.0 - luma);
        if toward_black > toward_white {
            toward_black
        } else {
            toward_white
        }
    };
    [hue, chroma, luma]
}

#[inline]
pub(crate) fn hcy_to_rgb(
    [hue, chroma, luma]: Channels,
    fmod: impl Fn(f64, f64) -> f64,
) -> Channels {
    let hue = hue_remainder((f64::from(hue) - f64::from(floor_f32(hue))) as f32, fmod) * 6.0;
    let chroma = chroma.clamp(0.0, 1.0);
    let luma = luma.clamp(0.0, 1.0);

    let (sector, middle, first_luma, middle_luma) = if hue < 1.0 {
        (0, hue, HCY_RED, HCY_GREEN)
    } else if hue < 2.0 {
        (1, 2.0 - hue, HCY_GREEN, HCY_RED)
    } else if hue < 3.0 {
        (2, hue - 2.0, HCY_GREEN, HCY_BLUE)
    } else if hue < 4.0 {
        (3, 4.0 - hue, HCY_BLUE, HCY_GREEN)
    } else if hue < 5.0 {
        (4, hue - 4.0, HCY_BLUE, HCY_RED)
    } else {
        (5, 6.0 - hue, HCY_RED, HCY_BLUE)
    };
    let unit_luma = first_luma + middle_luma * middle;
    let (high, mid, low) = if unit_luma >= luma {
        let amount = luma * chroma;
        (
            luma + amount * (1.0 - unit_luma) / unit_luma,
            luma + amount * (middle - unit_luma) / unit_luma,
            luma - amount,
        )
    } else {
        let amount = (1.0 - luma) * chroma;
        (
            luma + amount,
            luma + amount * (middle - unit_luma) / (1.0 - unit_luma),
            luma - amount * unit_luma / (1.0 - unit_luma),
        )
    };

    match sector {
        0 => [high, mid, low],
        1 => [mid, high, low],
        2 => [low, high, mid],
        3 => [low, mid, high],
        4 => [mid, low, high],
        _ => [high, low, mid],
    }
}

#[inline]
pub(crate) fn rgb_to_hsv(rgb: Channels) -> Channels {
    let rgb @ [r, g, b] = rgb.map(|channel| channel.clamp(0.0, 1.0));
    let (value, minimum) = extrema(rgb);
    let delta = value - minimum;
    if f64::from(delta) > 0.0001 {
        let hue = if r == value {
            let h = (g - b) / delta;
            if h < 0.0 { h + 6.0 } else { h }
        } else if g == value {
            (2.0 + f64::from((b - r) / delta)) as f32
        } else {
            (4.0 + f64::from((r - g) / delta)) as f32
        };
        [(f64::from(hue) / 6.0) as f32, delta / value, value]
    } else {
        [0.0, 0.0, value]
    }
}

#[inline]
pub(crate) fn hsv_to_rgb(
    [hue, saturation, value]: Channels,
    floor: impl Fn(f64) -> f64,
) -> Channels {
    let value = value.clamp(0.0, 1.0);
    if saturation <= 0.0 {
        return [value; 3];
    }

    let saturation = if saturation > 1.0 {
        1.0
    } else {
        f64::from(saturation)
    };
    let hue = wrap_hue(hue, floor);
    // Wrapping a small negative hue can round to 1.0.
    let hue = if hue == 1.0 {
        0.0
    } else {
        f64::from(hue) * 6.0
    };
    let sector = hue as i32;
    let fraction = hue - f64::from(sector);
    let v = f64::from(value);
    let low = (v * (1.0 - saturation)) as f32;
    let falling = (v * (1.0 - saturation * fraction)) as f32;
    let rising = (v * (1.0 - saturation * (1.0 - fraction))) as f32;
    match sector {
        0 => [value, rising, low],
        1 => [falling, value, low],
        2 => [low, value, rising],
        3 => [low, falling, value],
        4 => [rising, low, value],
        _ => [value, low, falling],
    }
}

#[inline]
pub(crate) fn rgb_to_hsl(rgb: Channels) -> Channels {
    let rgb @ [r, g, b] = rgb.map(|channel| channel.clamp(0.0, 1.0));
    let (high, low) = extrema(rgb);
    let (high, low) = (f64::from(high), f64::from(low));
    let lightness = ((high + low) / 2.0) as f32;
    if high == low {
        return [0.0, 0.0, lightness];
    }

    let delta = high - low;
    let saturation = if lightness <= 0.5 {
        delta / (high + low)
    } else {
        delta / (2.0 - high - low)
    };
    let hue = if f64::from(r) == high {
        f64::from(g - b) / delta
    } else if f64::from(g) == high {
        2.0 + f64::from(b - r) / delta
    } else if f64::from(b) == high {
        4.0 + f64::from(r - g) / delta
    } else {
        0.0
    };
    let hue = (f64::from(hue as f32) / 6.0) as f32;
    let hue = if hue < 0.0 { hue + 1.0 } else { hue };
    [hue, saturation as f32, lightness]
}

#[inline]
fn hsl_value(low: f64, high: f64, hue: f64) -> f32 {
    let hue = if hue > 6.0 {
        hue - 6.0
    } else if hue < 0.0 {
        hue + 6.0
    } else {
        hue
    };
    if hue < 1.0 {
        (low + (high - low) * hue) as f32
    } else if hue < 3.0 {
        high as f32
    } else if hue < 4.0 {
        (low + (high - low) * (4.0 - hue)) as f32
    } else {
        low as f32
    }
}

#[inline]
pub(crate) fn hsl_to_rgb(
    [hue, saturation, lightness]: Channels,
    floor: impl Fn(f64) -> f64,
) -> Channels {
    let saturation = saturation.clamp(0.0, 1.0);
    let lightness = lightness.clamp(0.0, 1.0);
    if saturation == 0.0 {
        return [lightness; 3];
    }

    let high = if lightness <= 0.5 {
        f64::from(lightness) * (1.0 + f64::from(saturation))
    } else {
        f64::from(lightness + saturation - lightness * saturation)
    };
    let low = 2.0 * f64::from(lightness) - high;
    let hue = f64::from(wrap_hue(hue, floor)) * 6.0;
    [
        hsl_value(low, high, hue + 2.0),
        hsl_value(low, high, hue),
        hsl_value(low, high, hue - 2.0),
    ]
}

#[inline]
pub(crate) fn adjust(
    mut rgb: Channels,
    hsv: Option<Channels>,
    hsl: Option<[f32; 2]>,
    linear: bool,
    floor: impl Fn(f64) -> f64 + Copy,
    pow: impl Fn(f32, f32) -> f32,
) -> Channels {
    if linear {
        rgb = rgb.map(|channel| pow(channel, (1.0_f64 / 2.2) as f32));
    }
    if let Some([hue, saturation, value]) = hsv {
        let [h, s, v] = rgb_to_hsv(rgb);
        rgb = hsv_to_rgb([h + hue, s + s * v * saturation, v + value], floor);
    }
    if let Some([lightness, saturation]) = hsl {
        let [h, s, l] = rgb_to_hsl(rgb);
        let l = l + lightness;
        let above = (1.0 - l).abs();
        let below = l.abs();
        let limit = if above < below { above } else { below };
        let s = s + s * limit * 2.0 * saturation;
        rgb = hsl_to_rgb([h, s, l], floor);
    }
    if linear {
        rgb = rgb.map(|channel| pow(channel, 2.2));
    }
    rgb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_saturation_dynamics_preserve_gray() {
        let rgb = adjust(
            [0.25; 3],
            None,
            Some([0.125, 0.5]),
            false,
            f64::floor,
            f32::powf,
        );
        assert_eq!(rgb, [0.375; 3]);
    }

    #[test]
    fn hsv_wraps_negative_hue_that_rounds_to_one() {
        let rgb = hsv_to_rgb([-f32::EPSILON / 8.0, 1.0, 1.0], f64::floor);
        assert_eq!(rgb, [1.0, 0.0, 0.0]);
    }
}
