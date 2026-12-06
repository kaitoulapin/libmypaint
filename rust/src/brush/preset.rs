// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Apply defaults and version 3 brush presets to the live brush settings.

use super::indices::{input, setting};
use super::mapping::MAX_POINTS;
mod json;

use json::Value;
pub(crate) use json::{StringNumbers, load};

pub(crate) trait Target {
    fn set_base(&mut self, setting: usize, value: f32);
    fn clear_mappings(&mut self);
    fn set_mapping_len(&mut self, setting: usize, input: usize, len: usize);
    fn set_mapping_point(&mut self, setting: usize, input: usize, index: usize, point: (f32, f32));
}

pub(crate) enum Problem<'a> {
    NoVersion,
    UnsupportedVersion(i32),
    NoSettings,
    SettingsType,
    UnknownSetting(&'a str),
    SettingType(&'a str),
    NoBaseValue(&'a str),
    NoInputs(&'a str),
    InputsType(&'a str),
    UnknownInput(&'a str),
    InvalidPointCount(&'a str),
    InvalidPoint(&'a str),
}

pub(crate) fn apply_defaults(target: &mut impl Target) {
    target.clear_mappings();
    for (setting, value) in setting::DEFAULTS.into_iter().enumerate() {
        target.set_base(setting, value);
    }
    target.set_mapping_len(setting::OPAQUE_MULTIPLY, input::PRESSURE, 2);
    target.set_mapping_point(setting::OPAQUE_MULTIPLY, input::PRESSURE, 0, (0.0, 0.0));
    target.set_mapping_point(setting::OPAQUE_MULTIPLY, input::PRESSURE, 1, (1.0, 1.0));
}

fn apply<'a, N: StringNumbers>(
    target: &mut impl Target,
    preset: impl Value<'a>,
    mut report: impl FnMut(Problem<'a>),
) -> bool {
    let Some(version) = preset.property("version") else {
        report(Problem::NoVersion);
        return false;
    };
    let version = version.number().into_int::<N>();
    if version != 3 {
        report(Problem::UnsupportedVersion(version));
        return false;
    }
    let Some(settings) = preset.property("settings") else {
        report(Problem::NoSettings);
        return false;
    };
    if !settings.is_object() {
        report(Problem::SettingsType);
        return false;
    }

    let mut updated = false;
    settings.visit_properties(|name, value| {
        match apply_setting::<N>(target, name, value) {
            Ok(()) => updated = true,
            Err(problem) => report(problem),
        }
        true
    });
    updated
}

fn apply_setting<'a, N: StringNumbers>(
    target: &mut impl Target,
    name: &'a str,
    value: impl Value<'a>,
) -> Result<(), Problem<'a>> {
    let setting = setting::by_name(name.split('\0').next().unwrap_or(name).as_bytes())
        .ok_or(Problem::UnknownSetting(name))?;
    if !value.is_object() {
        return Err(Problem::SettingType(name));
    }
    let base = value
        .property("base_value")
        .ok_or(Problem::NoBaseValue(name))?;
    // A failure later in this setting leaves its base and earlier curves applied.
    target.set_base(setting, base.number().into_double::<N>() as f32);

    let inputs = value.property("inputs").ok_or(Problem::NoInputs(name))?;
    if !inputs.is_object() {
        return Err(Problem::InputsType(name));
    }
    let mut result = Ok(());
    inputs.visit_properties(|input, points| {
        result = apply_mapping::<N>(target, setting, name, input, points);
        result.is_ok()
    });
    result
}

fn apply_mapping<'a, N: StringNumbers>(
    target: &mut impl Target,
    setting: usize,
    setting_name: &'a str,
    input_name: &'a str,
    points: impl Value<'a>,
) -> Result<(), Problem<'a>> {
    let len = points
        .array_len()
        .ok_or(Problem::InputsType(setting_name))?;
    let input = input::by_name(
        input_name
            .split('\0')
            .next()
            .unwrap_or(input_name)
            .as_bytes(),
    )
    .ok_or(Problem::UnknownInput(input_name))?;
    if len == 1 || len > MAX_POINTS {
        return Err(Problem::InvalidPointCount(input_name));
    }
    // Validate the curve before replacing it, in case a point is not an array.
    let mut curve = [(0.0, 0.0); MAX_POINTS];
    let curve = &mut curve[..len];
    for (i, point) in curve.iter_mut().enumerate() {
        let coordinates = points.element(i).ok_or(Problem::InvalidPoint(input_name))?;
        coordinates
            .array_len()
            .ok_or(Problem::InvalidPoint(input_name))?;
        let coordinate = |index| {
            coordinates
                .element(index)
                .map_or(0.0, |value| value.number().into_double::<N>() as f32)
        };
        *point = (coordinate(0), coordinate(1));
    }
    target.set_mapping_len(setting, input, len);
    for (i, &point) in curve.iter().enumerate() {
        target.set_mapping_point(setting, input, i, point);
    }
    Ok(())
}
