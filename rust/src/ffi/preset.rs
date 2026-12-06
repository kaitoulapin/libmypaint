// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2007-2011 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Borrow json-c values while applying a preset through the Rust brush API.

use super::dynamics::BrushState;
use super::mapping;
use crate::brush::preset::{self, Problem, Target, Value};
use core::{
    ffi::{CStr, c_char, c_int, c_void},
    marker::PhantomData,
    ptr::NonNull,
};

type JsonObject = c_void;
type PropertyVisitor = unsafe extern "C" fn(*mut c_void, *const c_char, *mut JsonObject) -> c_int;

unsafe extern "C" {
    fn json_tokener_parse(text: *const c_char) -> *mut JsonObject;
    fn json_object_put(object: *mut JsonObject) -> c_int;
    fn json_object_get_object(object: *const JsonObject) -> *mut c_void;
    fn json_object_object_get(object: *const JsonObject, key: *const c_char) -> *mut JsonObject;
    fn json_object_get_int(object: *const JsonObject) -> c_int;
    fn json_object_get_double(object: *const JsonObject) -> f64;
    fn mypaint_json_visit(object: *mut JsonObject, context: *mut c_void, visit: PropertyVisitor);
    fn mypaint_json_array_len(object: *const JsonObject) -> usize;
    fn mypaint_json_mapping_point(
        object: *const JsonObject,
        index: usize,
        point: *mut f32,
    ) -> c_int;
    fn mypaint_json_stderr() -> *mut c_void;
    fn fprintf(stream: *mut c_void, format: *const c_char, ...) -> c_int;
}

struct Document(NonNull<JsonObject>);

impl Document {
    fn root(&self) -> Json<'_> {
        // The root pointer is owned by this document.
        unsafe { Json::new(self.0.as_ptr()) }
    }
}

impl Drop for Document {
    fn drop(&mut self) {
        unsafe { json_object_put(self.0.as_ptr()) };
    }
}

#[derive(Clone, Copy)]
struct Json<'a> {
    // json-c represents explicit null values as null pointers.
    object: *mut JsonObject,
    document: PhantomData<&'a Document>,
}

impl Json<'_> {
    /// `object` must either be null or belong to a live document for this view's lifetime.
    unsafe fn new(object: *mut JsonObject) -> Self {
        Self {
            object,
            document: PhantomData,
        }
    }
}

impl<'a> Value<'a> for Json<'a> {
    fn property(self, key: &CStr) -> Option<Self> {
        let value = unsafe { json_object_object_get(self.object, key.as_ptr()) };
        NonNull::new(value).map(|value| unsafe { Self::new(value.as_ptr()) })
    }

    fn is_object(self) -> bool {
        !unsafe { json_object_get_object(self.object) }.is_null()
    }

    fn as_int(self) -> i32 {
        unsafe { json_object_get_int(self.object) }
    }

    fn as_number(self) -> f64 {
        unsafe { json_object_get_double(self.object) }
    }

    fn visit_properties<F: FnMut(&'a CStr, Self) -> bool>(self, mut visit: F) {
        unsafe extern "C" fn call<'a, F: FnMut(&'a CStr, Json<'a>) -> bool>(
            context: *mut c_void,
            key: *const c_char,
            object: *mut JsonObject,
        ) -> c_int {
            // json-c owns both pointers until the document is freed.
            let visit = unsafe { &mut *context.cast::<F>() };
            c_int::from(visit(unsafe { CStr::from_ptr(key) }, unsafe {
                Json::new(object)
            }))
        }

        // The shim visits synchronously and does not retain the closure pointer.
        unsafe { mypaint_json_visit(self.object, (&mut visit as *mut F).cast(), call::<F>) };
    }

    fn array_len(self) -> Option<usize> {
        let len = unsafe { mypaint_json_array_len(self.object) };
        (len != usize::MAX).then_some(len)
    }

    fn mapping_point(self, index: usize) -> Option<(f32, f32)> {
        let mut point = [0.0; 2];
        let valid = unsafe { mypaint_json_mapping_point(self.object, index, point.as_mut_ptr()) };
        (valid != 0).then_some((point[0], point[1]))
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
fn report(problem: Problem<'_>) {
    use Problem::*;
    unsafe {
        let stderr = mypaint_json_stderr();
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
                c"Warning: Unknown setting_id: -1 for setting: %s\n",
                Some(name),
            ),
            SettingType(name) => (c"Warning: Wrong type for setting: %s\n", Some(name)),
            NoBaseValue(name) => (
                c"Warning: No 'base_value' field for setting: %s\n",
                Some(name),
            ),
            NoInputs(name) => (c"Warning: No 'inputs' field for setting: %s\n", Some(name)),
            InputsType(name) => (c"Warning: Wrong inputs type for setting: %s\n", Some(name)),
            UnknownInput(name) => (c"Warning: Unknown input_id: -1 for input: %s\n", Some(name)),
            InvalidPointCount(name) => (
                c"Warning: Invalid mapping point count for input %s\n",
                Some(name),
            ),
            InvalidPoint(name) => (c"Warning: Invalid mapping point for input %s\n", Some(name)),
        };
        if let Some(name) = name {
            fprintf(stderr, message.as_ptr(), name.as_ptr());
        } else {
            fprintf(stderr, message.as_ptr());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_preset_load(owner: *mut BrushState, text: *const c_char) -> c_int {
    if text.is_null() {
        return 0;
    }
    let Some(root) = NonNull::new(unsafe { json_tokener_parse(text) }) else {
        return 0;
    };
    let document = Document(root);
    c_int::from(preset::apply(
        unsafe { &mut *owner },
        document.root(),
        report,
    ))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_preset_defaults(owner: *mut BrushState) {
    preset::apply_defaults(unsafe { &mut *owner });
}
