// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Supply legacy C numeric conversions and report preset diagnostics.

use super::dynamics::BrushState;
use super::mapping;
use crate::brush::preset::{self, Problem, StringNumbers, Target};
use alloc::ffi::CString;
use core::ffi::{CStr, c_char, c_int, c_longlong, c_void};
use core::ptr;

unsafe extern "C" {
    fn mypaint_preset_stderr() -> *mut c_void;
    fn strtoll(text: *const c_char, end: *mut *mut c_char, base: c_int) -> c_longlong;
    fn strtod(text: *const c_char, end: *mut *mut c_char) -> f64;
    fn fprintf(stream: *mut c_void, format: *const c_char, ...) -> c_int;
}

struct LegacyNumbers;

impl StringNumbers for LegacyNumbers {
    fn parse_int(text: &str) -> i32 {
        let text = text.split('\0').next().unwrap_or_default();
        let Ok(text) = CString::new(text) else {
            return 0;
        };
        let value = unsafe { strtoll(text.as_ptr(), ptr::null_mut(), 10) };
        value.clamp(i32::MIN.into(), i32::MAX.into()) as i32
    }

    fn parse_double(text: &str) -> f64 {
        let text = text.split('\0').next().unwrap_or_default();
        let Ok(c_text) = CString::new(text) else {
            return 0.0;
        };
        let mut end = ptr::null_mut();
        let value = unsafe { strtod(c_text.as_ptr(), &mut end) };
        if core::ptr::eq(c_text.as_ptr(), end) || unsafe { *end } != 0 {
            return 0.0;
        }
        // A literal infinity is accepted. An overflowing numeric string yields zero.
        if value.is_infinite() {
            let token = text.trim_ascii_start().trim_start_matches(['+', '-']);
            if !token.eq_ignore_ascii_case("inf") && !token.eq_ignore_ascii_case("infinity") {
                return 0.0;
            }
        }
        value
    }
}

impl Target for BrushState {
    fn set_base(&mut self, setting: usize, value: f32) {
        BrushState::set_base(self, setting, value);
    }

    fn clear_mappings(&mut self) {
        self.mappings.clear_curves();
    }

    fn set_mapping_len(&mut self, setting: usize, input: usize, len: usize) {
        self.mappings
            .set_len(setting, input, len, mapping::new_curves);
    }

    fn set_mapping_point(&mut self, setting: usize, input: usize, index: usize, point: (f32, f32)) {
        mapping::set_brush_point(&mut self.mappings, setting, input, index, point);
    }
}

#[cold]
fn report(stderr: *mut c_void, problem: Problem<'_>) {
    use Problem::*;
    unsafe {
        let (message, name) = match problem {
            NoVersion => (c"Error: No 'version' field for brush\n", None),
            UnsupportedVersion(version) => {
                fprintf(
                    stderr,
                    c"Error: Unsupported brush setting version: %d\n".as_ptr(),
                    version,
                );
                return;
            }
            NoSettings => (c"Error: No 'settings' field for brush\n", None),
            SettingsType => (c"Error: Wrong 'settings' type for brush\n", None),
            UnknownSetting(name) => (
                c"Warning: Unknown setting_id: -1 for setting: %.*s\n",
                Some(name),
            ),
            SettingType(name) => (c"Warning: Wrong type for setting: %.*s\n", Some(name)),
            NoBaseValue(name) => (
                c"Warning: No 'base_value' field for setting: %.*s\n",
                Some(name),
            ),
            NoInputs(name) => (
                c"Warning: No 'inputs' field for setting: %.*s\n",
                Some(name),
            ),
            InputsType(name) => (
                c"Warning: Wrong inputs type for setting: %.*s\n",
                Some(name),
            ),
            UnknownInput(name) => (
                c"Warning: Unknown input_id: -1 for input: %.*s\n",
                Some(name),
            ),
            InvalidPointCount(name) => (
                c"Warning: Invalid mapping point count for input %.*s\n",
                Some(name),
            ),
            InvalidPoint(name) => (
                c"Warning: Invalid mapping point for input %.*s\n",
                Some(name),
            ),
        };
        if let Some(name) = name {
            let length = name.len().min(c_int::MAX as usize) as c_int;
            fprintf(
                stderr,
                message.as_ptr(),
                length,
                name.as_ptr().cast::<c_char>(),
            );
        } else {
            fprintf(stderr, message.as_ptr());
        }
    }
}

/// Load a preset into the brush and write diagnostics to the C runtime's stderr.
///
/// # Safety
/// `owner` must point to a live, exclusively accessible brush. If non-null,
/// `text` must be a readable, NUL-terminated string for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_from_string(
    owner: *mut BrushState,
    text: *const c_char,
) -> c_int {
    unsafe { mypaint_preset_load(owner, text, mypaint_preset_stderr()) }
}

// Windows DLLs also exported the loader taking an explicit diagnostics stream.
#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_preset_load(
    owner: *mut BrushState,
    text: *const c_char,
    stderr: *mut c_void,
) -> c_int {
    if text.is_null() {
        return 0;
    }
    let text = unsafe { CStr::from_ptr(text) };
    c_int::from(preset::load::<LegacyNumbers>(
        unsafe { &mut *owner },
        text.to_bytes(),
        |problem| report(stderr, problem),
    ))
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn mypaint_preset_defaults(owner: *mut BrushState) {
    preset::apply_defaults(unsafe { &mut *owner });
}
