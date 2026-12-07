// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2012 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012-2020 MyPaint Development Team
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use serde::Deserialize;
use std::{
    env,
    error::Error,
    fmt::{self, Write},
    fs,
    path::PathBuf,
};

#[derive(Deserialize)]
struct BrushSettings {
    inputs: Vec<Input>,
    settings: Vec<Setting>,
    states: Vec<String>,
}

#[derive(Deserialize)]
struct Input {
    id: String,
    displayed_name: String,
    hard_minimum: Option<f64>,
    soft_minimum: f64,
    normal: f64,
    soft_maximum: f64,
    hard_maximum: Option<f64>,
    tooltip: String,
}

#[derive(Deserialize)]
struct Setting {
    internal_name: String,
    displayed_name: String,
    constant: bool,
    minimum: Option<f64>,
    default: f64,
    maximum: Option<f64>,
    tooltip: String,
}

impl BrushSettings {
    fn validate(&self) -> Result<(), String> {
        for input in &self.inputs {
            let [min, normal, max] = [input.soft_minimum, input.normal, input.soft_maximum];
            if !(min < max
                && (min..=max).contains(&normal)
                && input.hard_minimum.is_none_or(|hard_min| hard_min <= min)
                && input.hard_maximum.is_none_or(|hard_max| hard_max >= max))
            {
                return Err(format!("invalid range for brush input {:?}", input.id));
            }
        }
        for setting in &self.settings {
            // Match the C generator's range check for nonzero bounds.
            if let (Some(min), Some(max)) = (setting.minimum, setting.maximum)
                && min != 0.0
                && max != 0.0
                && !(min < max && (min..=max).contains(&setting.default))
            {
                return Err(format!(
                    "invalid range for brush setting {:?}",
                    setting.internal_name
                ));
            }
        }
        Ok(())
    }

    fn indices(&self) -> Result<String, fmt::Error> {
        let mut code = String::new();
        // Array order must agree with the public C enums and saved brush state.
        for (module, names) in [
            (
                "input",
                self.inputs
                    .iter()
                    .map(|input| input.id.as_str())
                    .collect::<Vec<_>>(),
            ),
            (
                "setting",
                self.settings
                    .iter()
                    .map(|setting| setting.internal_name.as_str())
                    .collect(),
            ),
            ("state", self.states.iter().map(String::as_str).collect()),
        ] {
            writeln!(code, "pub(crate) mod {module} {{")?;
            writeln!(code, "    pub(crate) const COUNT: usize = {};", names.len())?;
            for (index, name) in names.iter().enumerate() {
                writeln!(
                    code,
                    "    pub(crate) const {}: usize = {index};",
                    name.to_ascii_uppercase()
                )?;
            }
            if module == "setting" {
                writeln!(code, "    pub(crate) const DEFAULTS: [f32; COUNT] = [")?;
                for setting in &self.settings {
                    writeln!(code, "        {:?},", setting.default)?;
                }
                writeln!(code, "    ];")?;
            }
            if module != "state" {
                writeln!(
                    code,
                    "    pub(crate) fn by_name(name: &[u8]) -> Option<usize> {{"
                )?;
                writeln!(code, "        match name {{")?;
                for name in names {
                    writeln!(
                        code,
                        "            b{name:?} => Some({}),",
                        name.to_ascii_uppercase()
                    )?;
                }
                writeln!(code, "            _ => None,\n        }}\n    }}")?;
            }
            writeln!(code, "}}")?;
        }
        Ok(code)
    }

    fn metadata(&self) -> Result<String, fmt::Error> {
        let mut code = String::from("use super::{InputInfo, SettingInfo, input, setting};\n\n");
        let setting_name_limit = self
            .settings
            .iter()
            .map(|setting| setting.internal_name.len())
            .max()
            .unwrap_or(0)
            + 1;
        let input_name_limit = self
            .inputs
            .iter()
            .map(|input| input.id.len())
            .max()
            .unwrap_or(0)
            + 1;
        writeln!(
            code,
            "pub(super) const SETTING_NAME_LIMIT: usize = {setting_name_limit};"
        )?;
        writeln!(
            code,
            "pub(super) const INPUT_NAME_LIMIT: usize = {input_name_limit};"
        )?;

        writeln!(
            code,
            "pub(super) static SETTINGS: [SettingInfo; setting::COUNT] = ["
        )?;
        for setting in &self.settings {
            let min = limit(setting.minimum, "f32::MIN");
            let max = limit(setting.maximum, "f32::MAX");
            writeln!(
                code,
                "    SettingInfo::new(c{:?}, c{:?}, {}, [{min}, {:?}, {max}], c{:?}),",
                setting.internal_name,
                setting.displayed_name,
                setting.constant,
                setting.default,
                setting.tooltip,
            )?;
        }
        writeln!(code, "];\n")?;

        writeln!(
            code,
            "pub(super) static INPUTS: [InputInfo; input::COUNT] = ["
        )?;
        for input in &self.inputs {
            let min = limit(input.hard_minimum, "f32::MIN");
            let max = limit(input.hard_maximum, "f32::MAX");
            writeln!(
                code,
                "    InputInfo::new(c{:?}, c{:?}, [{min}, {:?}, {:?}, {:?}, {max}], c{:?}),",
                input.id,
                input.displayed_name,
                input.soft_minimum,
                input.normal,
                input.soft_maximum,
                input.tooltip,
            )?;
        }
        writeln!(code, "];")?;
        Ok(code)
    }
}

fn limit(value: Option<f64>, unbounded: &str) -> String {
    value.map_or_else(|| unbounded.to_owned(), |number| format!("{number:?}"))
}

fn main() -> Result<(), Box<dyn Error>> {
    let source = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("../brushsettings.json");
    println!("cargo::rerun-if-changed={}", source.display());
    let bytes =
        fs::read(&source).map_err(|error| format!("reading {}: {error}", source.display()))?;
    let settings: BrushSettings = serde_json::from_slice(&bytes)
        .map_err(|error| format!("parsing {}: {error}", source.display()))?;
    settings.validate()?;

    let output = PathBuf::from(env::var("OUT_DIR")?);
    fs::write(output.join("brush_indices.rs"), settings.indices()?)?;
    fs::write(output.join("brush_metadata.rs"), settings.metadata()?)?;
    Ok(())
}
