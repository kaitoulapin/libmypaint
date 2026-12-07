// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C ABI for the immutable brush setting and input metadata.

use core::{
    ffi::{CStr, c_char, c_int, c_uint},
    slice,
};

use crate::brush::indices::{input, setting};

mod data {
    include!(concat!(env!("OUT_DIR"), "/brush_metadata.rs"));
}

unsafe extern "C" {
    fn strcmp(left: *const c_char, right: *const c_char) -> c_int;
    fn strnlen(string: *const c_char, limit: usize) -> usize;
}

#[repr(transparent)]
struct StaticString(*const c_char);

// SAFETY: Each pointer is constructed from an immutable C string with static lifetime.
unsafe impl Sync for StaticString {}

impl StaticString {
    const fn new(string: &'static CStr) -> Self {
        Self(string.as_ptr())
    }
}

#[repr(C)]
pub(super) struct SettingInfo {
    cname: StaticString,
    name: StaticString,
    constant: c_int,
    min: f32,
    default: f32,
    max: f32,
    tooltip: StaticString,
}

impl SettingInfo {
    const fn new(
        cname: &'static CStr,
        name: &'static CStr,
        constant: bool,
        [min, default, max]: [f32; 3],
        tooltip: &'static CStr,
    ) -> Self {
        Self {
            cname: StaticString::new(cname),
            name: StaticString::new(name),
            constant: constant as c_int,
            min,
            default,
            max,
            tooltip: StaticString::new(tooltip),
        }
    }
}

#[repr(C)]
pub(super) struct InputInfo {
    cname: StaticString,
    hard_min: f32,
    soft_min: f32,
    normal: f32,
    soft_max: f32,
    hard_max: f32,
    name: StaticString,
    tooltip: StaticString,
}

impl InputInfo {
    const fn new(
        cname: &'static CStr,
        name: &'static CStr,
        [hard_min, soft_min, normal, soft_max, hard_max]: [f32; 5],
        tooltip: &'static CStr,
    ) -> Self {
        Self {
            cname: StaticString::new(cname),
            hard_min,
            soft_min,
            normal,
            soft_max,
            hard_max,
            name: StaticString::new(name),
            tooltip: StaticString::new(tooltip),
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_brush_setting_info(id: c_uint) -> *const SettingInfo {
    &data::SETTINGS[id as usize]
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_brush_input_info(id: c_uint) -> *const InputInfo {
    &data::INPUTS[id as usize]
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_setting_from_cname(cname: *const c_char) -> c_uint {
    let early_names = [
        data::SETTINGS[0].cname.0,
        data::SETTINGS[1].cname.0,
        data::SETTINGS[2].cname.0,
    ];
    // SAFETY: The caller supplies a C string and the table holds static C strings.
    unsafe {
        lookup_cname(
            cname,
            early_names,
            data::SETTING_NAME_LIMIT,
            setting::by_name,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_brush_input_from_cname(cname: *const c_char) -> c_uint {
    let early_names = [
        data::INPUTS[0].cname.0,
        data::INPUTS[1].cname.0,
        data::INPUTS[2].cname.0,
    ];
    // SAFETY: The caller supplies a C string and the table holds static C strings.
    unsafe { lookup_cname(cname, early_names, data::INPUT_NAME_LIMIT, input::by_name) }
}

#[inline]
unsafe fn lookup_cname(
    cname: *const c_char,
    [first, second, third]: [*const c_char; 3],
    limit: usize,
    by_name: impl FnOnce(&[u8]) -> Option<usize>,
) -> c_uint {
    // Avoid length scanning for the first few entries, where linear search was cheapest.
    // SAFETY: cname and the table entries are readable C strings, including their first byte.
    if unsafe { strcmp(first, cname) } == 0 {
        return 0;
    }
    let initial = unsafe { cname.read() };
    for (index, known) in [second, third].into_iter().enumerate() {
        if unsafe { known.read() == initial && strcmp(known, cname) == 0 } {
            return index as c_uint + 1;
        }
    }

    // Bound work for names longer than anything in the table.
    // SAFETY: cname is a readable C string.
    let len = unsafe { strnlen(cname, limit) };
    if len == limit {
        return c_uint::MAX;
    }
    // SAFETY: strnlen found the terminator after exactly len readable bytes.
    let name = unsafe { slice::from_raw_parts(cname.cast(), len) };
    by_name(name).map_or(c_uint::MAX, |id| id as c_uint)
}
