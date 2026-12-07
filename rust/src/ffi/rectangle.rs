// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C rectangle entry points and ownership of copies returned to C.

use crate::surface::{
    queue::TileIndex,
    rectangle::{self, Rectangle},
    submission::{OperationDataDrawDab, pixel_bounds},
};
use core::{
    ffi::{c_int, c_void},
    ptr, slice,
};

#[repr(C)]
pub struct Rectangles {
    pub(super) count: c_int,
    pub(super) rectangles: *mut Rectangle,
}

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memdup(source: *const c_void, size: usize) -> *mut c_void {
    let copy = unsafe { malloc(size) };
    if !copy.is_null() && size != 0 {
        unsafe { ptr::copy_nonoverlapping(source.cast::<u8>(), copy.cast::<u8>(), size) };
    }
    copy
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_rectangle_copy(rectangle: *const Rectangle) -> *mut Rectangle {
    unsafe { memdup(rectangle.cast(), size_of::<Rectangle>()).cast() }
}

#[inline]
unsafe fn include_point(rectangle: *mut Rectangle, point: TileIndex) {
    // Legacy callers can mark the rectangle empty by initializing width alone.
    unsafe {
        if (*rectangle).width == 0 {
            rectangle.write(Rectangle::from_point(point));
        } else {
            (&mut *rectangle).expand_to_point(point);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_rectangle_expand_to_include_point(
    rectangle: *mut Rectangle,
    x: c_int,
    y: c_int,
) {
    unsafe { include_point(rectangle, TileIndex { x, y }) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_rectangle_expand_to_include_rect(
    rectangle: *mut Rectangle,
    other: *const Rectangle,
) {
    unsafe {
        // The two pointers may alias. Read the second corner after the first update.
        let first = (*other).origin();
        include_point(rectangle, first);
        let last = (*other).bottom_right();
        include_point(rectangle, last);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn update_dirty_bbox(
    rectangle: *mut Rectangle,
    operation: *const OperationDataDrawDab,
) {
    // Historical callers may initialize only these three fields.
    let corners = unsafe { pixel_bounds([(*operation).x, (*operation).y], (*operation).radius) };
    for corner in corners {
        unsafe { include_point(rectangle, corner) };
    }
}

/// # Safety
/// Positive counts require disjoint arrays of the stated lengths. The source
/// is initialized; destination slots are initialized before they are read.
pub(super) unsafe fn write_roi(
    dirty: *const Rectangle,
    num_dirty: c_int,
    output: *mut Rectangle,
    capacity: c_int,
) -> c_int {
    let count = num_dirty.min(capacity);
    if count <= 0 {
        return 0;
    }
    let dirty = unsafe { slice::from_raw_parts(dirty, num_dirty as usize) };
    unsafe { ptr::write_bytes(output, 0, count as usize) };
    let output = unsafe { slice::from_raw_parts_mut(output, count as usize) };
    rectangle::write_roi(dirty, output);
    count
}
