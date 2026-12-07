// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Borrow the C surface's queue and scratch arrays for each submission.

use super::queue::OperationQueue;
use crate::surface::{
    submission::{self, DabInput, OperationDataDrawDab, Rectangle},
    symmetry::{Kind, Symmetry, Transform},
};
use core::{
    ffi::{c_int, c_void},
    ptr, slice,
};

/// The `MyPaintSymmetryState` layout uses a float for the line count.
#[repr(C)]
struct SymmetryState {
    kind: c_int,
    center: [f32; 2],
    angle: f32,
    lines: f32,
}

#[repr(C)]
pub struct SymmetryData {
    current: SymmetryState,
    pending: SymmetryState,
    pending_changes: c_int,
    active: c_int,
    matrix_capacity: c_int,
    matrices: *const Transform,
}

#[repr(C)]
pub(super) struct SurfaceLayout {
    symmetry: usize,
    pub(super) queue: usize,
    box_count: usize,
    dirty_count: usize,
    boxes: usize,
    pub(super) threadsafe_tile_requests: usize,
    pub(super) request_start: usize,
    pub(super) request_end: usize,
    pub(super) size: usize,
    pub(super) align: usize,
    pub(super) draw_dab: usize,
    pub(super) tile_size: c_int,
    pub(super) rand_max: c_int,
    pub(super) openmp: c_int,
}

unsafe extern "C" {
    pub(super) safe static mypaint_tiled_surface_layout: SurfaceLayout;
    fn mypaint_tiled_warn_symmetry(kind: c_int);
}

#[inline]
pub(super) unsafe fn field<T>(surface: *mut c_void, offset: usize) -> *mut T {
    unsafe { surface.cast::<u8>().add(offset).cast() }
}

#[inline(always)]
fn enqueue(
    queue: &mut OperationQueue,
    bbox: &mut Rectangle,
    dab: OperationDataDrawDab,
    tile_size: i32,
) {
    let pixels = dab.pixel_bounds();
    queue.push_dab(dab, submission::tile_bounds(pixels, tile_size));
    bbox.include_bounds(pixels);
}

/// # Safety
/// `surface` must be a live C tiled surface with exclusive access to the queue
/// and to its internally owned symmetry and bounding-box arrays.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
    opacity: f32,
    hardness: f32,
    softness: f32,
    alpha: f32,
    aspect_ratio: f32,
    angle: f32,
    lock_alpha: f32,
    colorize: f32,
    posterize: f32,
    posterize_levels: f32,
    paint: f32,
) -> c_int {
    let layout = &mypaint_tiled_surface_layout;
    let dirty = unsafe { field::<c_int>(surface, layout.dirty_count) };
    let Some(dab) = OperationDataDrawDab::prepare(&DabInput {
        center: [x, y],
        radius,
        color: [r, g, b],
        opacity,
        hardness,
        softness,
        alpha,
        aspect_ratio,
        angle,
        lock_alpha,
        colorize,
        posterize,
        posterize_levels,
        paint,
    }) else {
        unsafe { dirty.write(0) };
        return 0;
    };

    let queue = unsafe { &mut **field::<*mut OperationQueue>(surface, layout.queue) };
    let boxes = unsafe { *field::<*mut Rectangle>(surface, layout.boxes) };
    enqueue(queue, unsafe { &mut *boxes }, dab, layout.tile_size);

    let symmetry = unsafe { &*field::<SymmetryData>(surface, layout.symmetry) };
    let count =
        if symmetry.active != 0 && symmetry.matrix_capacity > 0 && !symmetry.matrices.is_null() {
            let count = unsafe { *field::<c_int>(surface, layout.box_count) };
            let boxes = unsafe { slice::from_raw_parts_mut(boxes, count as usize) };
            // The current mode determines the initialized prefix of the C cache.
            unsafe { submit_symmetry(queue, boxes, symmetry, dab, layout.tile_size) }
        } else {
            1
        };
    unsafe { dirty.write(count) };
    1
}

/// # Safety
/// Same requirements as `draw_dab`, with a valid bounding-box index.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_internal(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
    opacity: f32,
    hardness: f32,
    softness: f32,
    alpha: f32,
    aspect_ratio: f32,
    angle: f32,
    lock_alpha: f32,
    colorize: f32,
    posterize: f32,
    posterize_levels: f32,
    paint: f32,
    bbox_index: c_int,
) -> c_int {
    let Some(dab) = OperationDataDrawDab::prepare(&DabInput {
        center: [x, y],
        radius,
        color: [r, g, b],
        opacity,
        hardness,
        softness,
        alpha,
        aspect_ratio,
        angle,
        lock_alpha,
        colorize,
        posterize,
        posterize_levels,
        paint,
    }) else {
        return 0;
    };
    let layout = &mypaint_tiled_surface_layout;
    let queue = unsafe { &mut **field::<*mut OperationQueue>(surface, layout.queue) };
    let boxes = unsafe { *field::<*mut Rectangle>(surface, layout.boxes) };
    let bbox = unsafe { &mut *boxes.offset(bbox_index as isize) };
    enqueue(queue, bbox, dab, layout.tile_size);
    1
}

#[inline(never)]
unsafe fn submit_symmetry(
    queue: &mut OperationQueue,
    boxes: &mut [Rectangle],
    data: &SymmetryData,
    dab: OperationDataDrawDab,
    tile_size: i32,
) -> c_int {
    let kind = match data.current.kind {
        0 => Kind::Vertical,
        1 => Kind::Horizontal,
        2 => Kind::BothAxes,
        3 => Kind::Rotation,
        4 => Kind::Snowflake,
        kind => {
            unsafe { mypaint_tiled_warn_symmetry(kind) };
            return 1;
        }
    };
    let symmetry = Symmetry {
        kind,
        angle: data.current.angle,
        lines: data.current.lines,
    };
    // Only the matrices used by the current mode were initialized by C.
    let required = symmetry.matrix_count();
    if required == 0 || required > data.matrix_capacity as usize {
        return 1;
    }
    let matrices = unsafe { slice::from_raw_parts(data.matrices, required) };
    symmetry.expand(
        matrices,
        [dab.x, dab.y],
        dab.angle,
        boxes.len(),
        |[x, y], angle, index| {
            enqueue(
                queue,
                &mut boxes[index],
                OperationDataDrawDab { x, y, angle, ..dab },
                tile_size,
            );
        },
    ) as c_int
}

/// # Safety
/// Positive counts require disjoint arrays of the stated lengths. The source
/// is initialized; destination slots are initialized before they are read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_write_roi(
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
    submission::write_roi(dirty, output);
    count
}
