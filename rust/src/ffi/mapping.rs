// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2007-2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C mapping handles and allocation for brush-owned mappings.

use crate::brush::mapping::{self, ActiveSummary, BrushCurves, BrushMappings, MAX_POINTS, Points};
use core::{
    alloc::Layout,
    ffi::{c_int, c_void},
    mem::MaybeUninit,
    ops::{Deref, DerefMut},
    ptr::{self, NonNull},
    slice,
};

unsafe extern "C" {
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/// Owned storage using the same allocator as the C brush.
#[repr(transparent)]
pub(super) struct Heap<T>(NonNull<T>);

impl<T> Heap<T> {
    fn new(value: T) -> Option<Self> {
        let ptr = NonNull::new(unsafe { malloc(Layout::new::<T>().size().max(1)) }.cast::<T>())?;
        if !ptr.as_ptr().is_aligned() {
            unsafe { free(ptr.as_ptr().cast()) };
            return None;
        }
        unsafe { ptr.as_ptr().write(value) };
        Some(Self(ptr))
    }
}

impl<T> Deref for Heap<T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { self.0.as_ref() }
    }
}

impl<T> DerefMut for Heap<T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { self.0.as_mut() }
    }
}

impl<T> Drop for Heap<T> {
    fn drop(&mut self) {
        unsafe {
            ptr::drop_in_place(self.0.as_ptr());
            free(self.0.as_ptr().cast());
        }
    }
}

pub(super) type BrushSettings = BrushMappings<Heap<BrushCurves<Heap<Points>>>>;

fn new_points() -> Option<Heap<Points>> {
    Heap::new([(0.0, 0.0); MAX_POINTS])
}

pub(super) fn new_curves() -> Option<Heap<BrushCurves<Heap<Points>>>> {
    Heap::new(BrushCurves::empty())
}

pub(super) fn set_brush_point(
    settings: &mut BrushSettings,
    setting: usize,
    input: usize,
    index: usize,
    point: (f32, f32),
) {
    if let Some(curve) = settings.curve_mut(setting, input) {
        curve.set_point(index, point, new_points);
    }
}

struct ControlPoints {
    x: [f32; MAX_POINTS],
    y: [f32; MAX_POINTS],
}

/// Counts follow the opaque header. The point buffer is allocated on first write.
pub struct MyPaintMapping {
    base_value: f32,
    inputs: c_int,
    points: *mut ControlPoints,
    active: ActiveSummary,
}

const _: () = assert!(align_of::<MyPaintMapping>() >= align_of::<c_int>());

impl MyPaintMapping {
    /// The owner must be the allocation from mypaint_mapping_new.
    unsafe fn counts(owner: *const Self) -> *const c_int {
        unsafe { owner.add(1).cast() }
    }
}

#[inline]
fn evaluate(curve: &ControlPoints, x: f32, count: usize) -> f32 {
    mapping::evaluate(x, count, |i| (curve.x[i], curve.y[i]))
}

/// `self_` must be a live C mapping with no concurrent mutation.
/// Only active input values need to be initialized.
/// `data` may be null for a constant mapping.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_calculate(
    self_: *const MyPaintMapping,
    data: *const f32,
) -> f32 {
    let mapping = unsafe { &*self_ };
    let mut result = mapping.base_value;
    let active = mapping.active;
    if active.is_empty() {
        return result;
    }

    let counts = unsafe { MyPaintMapping::counts(self_) };
    if mapping.points.is_null() {
        return result + 0.0;
    }
    if mapping.inputs == 1 {
        let count = unsafe { counts.read() } as usize;
        if (2..=MAX_POINTS).contains(&count) {
            let curve = unsafe { &*mapping.points };
            if count == 2 {
                return result + unsafe { evaluate(curve, data.read(), 2) };
            }
            return result + unsafe { evaluate(curve, data.read(), count) };
        }
        return result;
    }

    let counts = unsafe { slice::from_raw_parts(counts, mapping.inputs as usize) };
    let mut mask = active.low;
    while mask != 0 {
        let i = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        let count = counts[i] as usize;
        if (2..=MAX_POINTS).contains(&count) {
            let curve = unsafe { &*mapping.points.add(i) };
            result += unsafe { evaluate(curve, data.add(i).read(), count) };
        }
    }
    if active.high_count != 0 {
        for (i, &count) in counts.iter().enumerate().skip(u64::BITS as usize) {
            let count = count as usize;
            if (2..=MAX_POINTS).contains(&count) {
                let curve = unsafe { &*mapping.points.add(i) };
                result += unsafe { evaluate(curve, data.add(i).read(), count) };
            }
        }
    }
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_mapping_new(inputs: c_int) -> *mut MyPaintMapping {
    let Ok(len) = usize::try_from(inputs) else {
        return ptr::null_mut();
    };
    let Some(layout) = Layout::array::<c_int>(len)
        .ok()
        .and_then(|counts| Layout::new::<MyPaintMapping>().extend(counts).ok())
        .map(|(layout, _)| layout)
    else {
        return ptr::null_mut();
    };
    let owner = unsafe { calloc(1, layout.size()) }.cast::<MyPaintMapping>();
    if owner.is_null() {
        return owner;
    }
    unsafe {
        owner.write(MyPaintMapping {
            base_value: 0.0,
            inputs,
            points: ptr::null_mut(),
            active: ActiveSummary::EMPTY,
        });
    }
    owner
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_free(owner: *mut MyPaintMapping) {
    if !owner.is_null() {
        unsafe {
            free((*owner).points.cast());
            free(owner.cast());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_get_base_value(owner: *const MyPaintMapping) -> f32 {
    unsafe { (*owner).base_value }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_set_base_value(owner: *mut MyPaintMapping, value: f32) {
    unsafe { (*owner).base_value = value };
}

/// The caller must provide a live mapping and a valid input index.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_set_n(
    owner: *mut MyPaintMapping,
    input: c_int,
    len: c_int,
) {
    let index = input as u32;
    debug_assert!(index < unsafe { (*owner).inputs } as u32);
    unsafe {
        let count = &mut *MyPaintMapping::counts(owner).cast_mut().add(index as usize);
        (*owner).active.update(index, count, len);
        *count = len;
    }
}

#[unsafe(no_mangle)]
/// The caller must provide a live mapping and a valid input index.
pub unsafe extern "C" fn mypaint_mapping_get_n(
    owner: *const MyPaintMapping,
    input: c_int,
) -> c_int {
    let index = input as u32;
    debug_assert!(index < unsafe { (*owner).inputs } as u32);
    unsafe { *MyPaintMapping::counts(owner).add(index as usize) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_set_point(
    owner: *mut MyPaintMapping,
    input: c_int,
    index: c_int,
    x: f32,
    y: f32,
) {
    if (input as u32) >= unsafe { (*owner).inputs } as u32
        || (index as usize) >= MAX_POINTS
        || index >= unsafe { mypaint_mapping_get_n(owner, input) }
    {
        return;
    }
    if unsafe { (*owner).points.is_null() } {
        let Ok(layout) = Layout::array::<ControlPoints>(unsafe { (*owner).inputs } as usize) else {
            return;
        };
        let points = unsafe { calloc(1, layout.size()) }.cast::<ControlPoints>();
        if points.is_null() {
            return;
        }
        unsafe { (*owner).points = points };
    }
    let points = unsafe { &mut *(*owner).points.add(input as usize) };
    points.x[index as usize] = x;
    points.y[index as usize] = y;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_get_point(
    owner: *const MyPaintMapping,
    input: c_int,
    index: c_int,
    x: *mut f32,
    y: *mut f32,
) {
    if (input as u32) < unsafe { (*owner).inputs } as u32
        && (index as usize) < MAX_POINTS
        && index < unsafe { mypaint_mapping_get_n(owner, input) }
    {
        let point = if unsafe { (*owner).points.is_null() } {
            (0.0, 0.0)
        } else {
            let points = unsafe { &*(*owner).points.add(input as usize) };
            (points.x[index as usize], points.y[index as usize])
        };
        unsafe { write_point(Some(point), x, y) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_is_constant(owner: *const MyPaintMapping) -> c_int {
    c_int::from(unsafe { (*owner).active.is_empty() })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_get_inputs_used_n(owner: *const MyPaintMapping) -> c_int {
    unsafe { (*owner).active.count() as c_int }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_calculate_single_input(
    owner: *const MyPaintMapping,
    value: f32,
) -> f32 {
    if unsafe { (*owner).inputs } == 1 {
        unsafe { mypaint_mapping_calculate(owner, &value) }
    } else {
        unsafe { (*owner).base_value }
    }
}

pub(super) unsafe fn write_point(point: Option<(f32, f32)>, x: *mut f32, y: *mut f32) {
    if let Some((px, py)) = point {
        unsafe {
            x.write(px);
            y.write(py);
        }
    }
}

/// Retain the legacy batch entry point, including uninitialized output storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_mapping_calculate_many(
    mappings: *const *const MyPaintMapping,
    values: *mut MaybeUninit<f32>,
    count: usize,
    data: *const f32,
) {
    if count != 0 {
        let mappings = unsafe { slice::from_raw_parts(mappings, count) };
        let values = unsafe { slice::from_raw_parts_mut(values, count) };
        for (&mapping, output) in mappings.iter().zip(values) {
            output.write(unsafe { mypaint_mapping_calculate(mapping, data) });
        }
    }
}
