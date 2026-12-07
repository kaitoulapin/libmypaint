// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2007-2014 Martin Renold <martinxyz@gmx.ch> et al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Initialize the caller-owned tiled surface and submit work to its queue.

use super::{
    queue::OperationQueue,
    rectangle::Rectangles,
    surface::{Surface, mypaint_surface_init},
    symmetry::SymmetryData,
    tile_request::{RequestCallback, TiledSurfacePrefix},
    tiled_sampling::get_color,
    tiled_transaction::{
        mypaint_tiled_init_storage, mypaint_tiled_surface_begin_atomic,
        mypaint_tiled_surface_end_atomic,
    },
};
use crate::surface::{
    rectangle::Rectangle,
    submission::{self, DabInput, OperationDataDrawDab},
};
use core::{
    ffi::{c_int, c_void},
    slice,
};

#[repr(C)]
pub(super) struct SurfaceLayout {
    pub(super) symmetry: usize,
    pub(super) queue: usize,
    pub(super) box_count: usize,
    pub(super) dirty_count: usize,
    pub(super) boxes: usize,
    pub(super) default_boxes: usize,
    pub(super) threadsafe_tile_requests: usize,
    tile_size_field: usize,
    pub(super) size: usize,
    pub(super) align: usize,
    pub(super) tile_size: c_int,
    pub(super) rand_max: c_int,
    pub(super) openmp: c_int,
    pub(super) default_box_count: c_int,
    pub(super) max_threads: c_int,
}

unsafe extern "C" {
    pub(super) safe static mypaint_tiled_surface_layout: SurfaceLayout;
    fn mypaint_tiled_warn_symmetry(kind: c_int);
}

#[inline]
pub(super) unsafe fn field<T>(surface: *mut c_void, offset: usize) -> *mut T {
    unsafe { surface.cast::<u8>().add(offset).cast() }
}

unsafe extern "C" fn begin_atomic(surface: *mut Surface) {
    unsafe { mypaint_tiled_surface_begin_atomic(surface.cast()) };
}

unsafe extern "C" fn end_atomic(surface: *mut Surface, roi: *mut Rectangles) {
    unsafe { mypaint_tiled_surface_end_atomic(surface.cast(), roi) };
}

/// # Safety
/// `surface` must point to writable storage for a C `MyPaintTiledSurface`.
/// The subclass installs its own destroy and optional PNG callbacks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_surface_init(
    surface: *mut c_void,
    start: Option<RequestCallback>,
    end: Option<RequestCallback>,
) {
    let prefix = surface.cast::<TiledSurfacePrefix>();
    let base = unsafe { &raw mut (*prefix).parent };
    let layout = &mypaint_tiled_surface_layout;
    unsafe {
        mypaint_surface_init(base);
        (*base).draw_dab = Some(draw_dab);
        (*base).get_color = Some(get_color);
        (*base).begin_atomic = Some(begin_atomic);
        (*base).end_atomic = Some(end_atomic);
        (*prefix).request_start = start;
        (*prefix).request_end = end;
        field::<c_int>(surface, layout.tile_size_field).write(layout.tile_size);
        field::<c_int>(surface, layout.threadsafe_tile_requests).write(0);
        mypaint_tiled_init_storage(surface);
    }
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
    let Some(symmetry) = data.current.symmetry() else {
        unsafe { mypaint_tiled_warn_symmetry(data.current.kind) };
        return 1;
    };
    // Only the matrices used by the current mode were initialized.
    let required = symmetry.matrix_requirement().max(0) as usize;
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
