// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::brush::mapping;
use core::{ffi::c_int, mem::MaybeUninit, slice};

const MAX_POINTS: usize = 64;

// The C code in mypaint-mapping.c owns and mutates both structures.
#[repr(C)]
struct ControlPoints {
    x: [MaybeUninit<f32>; MAX_POINTS],
    y: [MaybeUninit<f32>; MAX_POINTS],
}

#[repr(C)]
pub struct MyPaintMapping {
    base_value: f32,
    inputs: c_int,
    points: *const ControlPoints,
    pub(super) inputs_used: c_int,
    point_counts: *const c_int,
}

/// The input value and the control points reached during evaluation must be
/// initialized. The count must be between 2 and MAX_POINTS, inclusive.
#[inline]
unsafe fn evaluate(curve: &ControlPoints, x: f32, count: usize) -> f32 {
    mapping::evaluate(x, count, |i| unsafe {
        (curve.x[i].assume_init(), curve.y[i].assume_init())
    })
}

#[inline(never)]
fn sole_active_input(counts: &[c_int]) -> Option<usize> {
    let (groups, tail) = counts.as_chunks::<4>();
    // A single mapping may be sparse even when the brush has many inputs.
    for (i, group) in groups.iter().enumerate() {
        let [a, b, c, d] = *group;
        if (a | b | c | d) != 0 {
            return group.iter().position(|&n| n != 0).map(|j| i * 4 + j);
        }
    }
    tail.iter()
        .position(|&n| n != 0)
        .map(|j| groups.len() * 4 + j)
}

/// `self_` must be a live C mapping with no concurrent mutation.
/// Only active input values and control points reached during evaluation
/// need to be initialized. `data` may be null for a constant mapping.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_calculate(
    self_: *const MyPaintMapping,
    data: *const f32,
) -> f32 {
    let mapping = unsafe { &*self_ };
    let mut result = mapping.base_value;
    if mapping.inputs_used == 0 || mapping.inputs <= 0 {
        return result;
    }

    if mapping.inputs == 1 {
        let count = unsafe { mapping.point_counts.read() } as usize;
        if (2..=MAX_POINTS).contains(&count) {
            let curve = unsafe { &*mapping.points };
            if count == 2 {
                return result + unsafe { evaluate(curve, data.read(), 2) };
            }
            return result + unsafe { evaluate(curve, data.read(), count) };
        }
        return result;
    }

    let counts = unsafe { slice::from_raw_parts(mapping.point_counts, mapping.inputs as usize) };
    if mapping.inputs_used == 1 {
        if let Some(i) = sole_active_input(counts) {
            let count = counts[i] as usize;
            if (2..=MAX_POINTS).contains(&count) {
                let curve = unsafe { &*mapping.points.add(i) };
                result += unsafe { evaluate(curve, data.add(i).read(), count) };
            }
        }
        return result;
    }

    let mut remaining = mapping.inputs_used;
    for (i, &count) in counts.iter().enumerate() {
        let count = count as usize;
        if (2..=MAX_POINTS).contains(&count) {
            let curve = unsafe { &*mapping.points.add(i) };
            let x = unsafe { data.add(i).read() };
            result += unsafe { evaluate(curve, x, count) };
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
    }
    result
}

/// `mappings` and `values` must describe disjoint buffers of `count` entries.
/// Each mapping and its active inputs must obey `mypaint_mapping_calculate`'s
/// requirements. The values buffer may be uninitialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_calculate_many(
    mappings: *const *const MyPaintMapping,
    values: *mut MaybeUninit<f32>,
    count: usize,
    data: *const f32,
) {
    if count == 0 {
        return;
    }
    let mappings = unsafe { slice::from_raw_parts(mappings, count) };
    let values = unsafe { slice::from_raw_parts_mut(values, count) };
    for (&ptr, value) in mappings.iter().zip(values) {
        let mapping = unsafe { &*ptr };
        let setting = if mapping.inputs_used == 0 {
            mapping.base_value
        } else {
            unsafe { mypaint_mapping_calculate(ptr, data) }
        };
        value.write(setting);
    }
}
