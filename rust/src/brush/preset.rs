// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Apply defaults and version 3 brush presets to the live brush settings.

use super::indices::{input, setting};
use super::mapping::MAX_POINTS;
use core::ffi::CStr;

/// Borrowed view of a parsed preset. Numeric conversions follow the parser's
/// v3 coercion rules, including numeric strings and booleans.
pub(crate) trait Value<'a>: Copy {
    fn property(self, key: &CStr) -> Option<Self>;
    fn is_object(self) -> bool;
    fn as_int(self) -> i32;
    fn as_number(self) -> f64;
    /// Visit object properties in file order. Stop when the visitor returns false.
    fn visit_properties<F: FnMut(&'a CStr, Self) -> bool>(self, visit: F);
    fn array_len(self) -> Option<usize>;
    fn mapping_point(self, index: usize) -> Option<(f32, f32)>;
}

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
    UnknownSetting(&'a CStr),
    SettingType(&'a CStr),
    NoBaseValue(&'a CStr),
    NoInputs(&'a CStr),
    InputsType(&'a CStr),
    UnknownInput(&'a CStr),
    InvalidPointCount(&'a CStr),
    InvalidPoint(&'a CStr),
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

pub(crate) fn apply<'a>(
    target: &mut impl Target,
    preset: impl Value<'a>,
    mut report: impl FnMut(Problem<'a>),
) -> bool {
    let Some(version) = preset.property(c"version") else {
        report(Problem::NoVersion);
        return false;
    };
    let version = version.as_int();
    if version != 3 {
        report(Problem::UnsupportedVersion(version));
        return false;
    }
    let Some(settings) = preset.property(c"settings") else {
        report(Problem::NoSettings);
        return false;
    };
    if !settings.is_object() {
        report(Problem::SettingsType);
        return false;
    }

    let mut updated = false;
    settings.visit_properties(|name, value| {
        match apply_setting(target, name, value) {
            Ok(()) => updated = true,
            Err(problem) => report(problem),
        }
        true
    });
    updated
}

fn apply_setting<'a>(
    target: &mut impl Target,
    name: &'a CStr,
    value: impl Value<'a>,
) -> Result<(), Problem<'a>> {
    let setting = setting::by_name(name.to_bytes()).ok_or(Problem::UnknownSetting(name))?;
    if !value.is_object() {
        return Err(Problem::SettingType(name));
    }
    let base = value
        .property(c"base_value")
        .ok_or(Problem::NoBaseValue(name))?;
    // A failure later in this setting leaves its base and earlier curves applied.
    target.set_base(setting, base.as_number() as f32);

    let inputs = value.property(c"inputs").ok_or(Problem::NoInputs(name))?;
    if !inputs.is_object() {
        return Err(Problem::InputsType(name));
    }
    let mut result = Ok(());
    inputs.visit_properties(|input, points| {
        result = apply_mapping(target, setting, name, input, points);
        result.is_ok()
    });
    result
}

fn apply_mapping<'a>(
    target: &mut impl Target,
    setting: usize,
    setting_name: &'a CStr,
    input_name: &'a CStr,
    points: impl Value<'a>,
) -> Result<(), Problem<'a>> {
    let len = points
        .array_len()
        .ok_or(Problem::InputsType(setting_name))?;
    let input = input::by_name(input_name.to_bytes()).ok_or(Problem::UnknownInput(input_name))?;
    if len == 1 || len > MAX_POINTS {
        return Err(Problem::InvalidPointCount(input_name));
    }
    // Validate the curve before replacing it, in case a point is not an array.
    let mut curve = [(0.0, 0.0); MAX_POINTS];
    let curve = &mut curve[..len];
    for (i, point) in curve.iter_mut().enumerate() {
        *point = points
            .mapping_point(i)
            .ok_or(Problem::InvalidPoint(input_name))?;
    }
    target.set_mapping_len(setting, input, len);
    for (i, &point) in curve.iter().enumerate() {
        target.set_mapping_point(setting, input, i, point);
    }
    Ok(())
}
