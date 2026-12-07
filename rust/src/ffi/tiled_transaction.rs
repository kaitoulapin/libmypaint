// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2014 Martin Renold <martinxyz@gmx.ch> et al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Manage transaction storage in the caller-owned C surface.

use super::{
    parallel,
    queue::{self, OperationQueue},
    rectangle::{Rectangles, write_roi},
    symmetry::{self, SymmetryData, SymmetryState},
    tiled_sampling::{process_tile, surface_queue},
    tiled_surface::{field, mypaint_tiled_surface_layout as layout},
};
use crate::surface::{
    queue::TileIndex, rectangle::Rectangle, symmetry::Kind, transaction::expanded_box_capacity,
};
use core::{
    alloc::Layout,
    ffi::{c_int, c_void},
    ptr, slice,
};

unsafe extern "C" {
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
}

#[cfg_attr(target_env = "msvc", unsafe(no_mangle))]
pub(super) unsafe extern "C" fn mypaint_tiled_init_storage(surface: *mut c_void) {
    unsafe {
        let boxes = field::<Rectangle>(surface, layout.default_boxes);
        boxes.write_bytes(0, layout.default_box_count as usize);
        field::<*mut Rectangle>(surface, layout.boxes).write(boxes);
        field::<c_int>(surface, layout.box_count).write(layout.default_box_count);
        field::<c_int>(surface, layout.dirty_count).write(0);
        field::<SymmetryData>(surface, layout.symmetry)
            .write(symmetry::mypaint_default_symmetry_data());
        field::<*mut OperationQueue>(surface, layout.queue).write(queue::operation_queue_new());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_surface_destroy(surface: *mut c_void) {
    unsafe {
        queue::operation_queue_free(surface_queue(surface));
        let boxes = field::<*mut Rectangle>(surface, layout.boxes).read();
        if boxes != field(surface, layout.default_boxes) {
            free(boxes.cast());
        }
        symmetry::mypaint_symmetry_data_destroy(field(surface, layout.symmetry));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prepare_bounding_boxes(surface: *mut c_void) {
    unsafe {
        let state = (*field::<SymmetryData>(surface, layout.symmetry)).current;
        prepare_boxes(surface, state);
    }
}

#[cold]
unsafe fn grow_boxes(surface: *mut c_void, capacity: c_int) -> bool {
    if Layout::array::<Rectangle>(capacity as usize).is_err() {
        return false;
    }
    let allocation =
        unsafe { calloc(capacity as usize, size_of::<Rectangle>()) }.cast::<Rectangle>();
    if allocation.is_null() {
        return false;
    }
    unsafe {
        let previous = field::<*mut Rectangle>(surface, layout.boxes).replace(allocation);
        if previous != field(surface, layout.default_boxes) {
            free(previous.cast());
        }
        field::<c_int>(surface, layout.box_count).write(capacity);
        field::<c_int>(surface, layout.dirty_count).write(0);
    }
    true
}

#[inline]
unsafe fn prepare_boxes(surface: *mut c_void, state: SymmetryState) {
    unsafe {
        let box_count = field::<c_int>(surface, layout.box_count).read();
        let snowflake = matches!(Kind::from_raw(state.kind), Some(Kind::Snowflake));
        if let Some(capacity) = expanded_box_capacity(state.lines, snowflake, box_count)
            && grow_boxes(surface, capacity)
        {
            return;
        }
        let dirty_count = field::<c_int>(surface, layout.dirty_count);
        let clear = box_count.min(dirty_count.read());
        if clear > 0 {
            let boxes = field::<*mut Rectangle>(surface, layout.boxes).read();
            slice::from_raw_parts_mut(boxes, clear as usize).fill(Rectangle::default());
        }
        dirty_count.write(0);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_surface_begin_atomic(surface: *mut c_void) {
    unsafe {
        let data = &mut *field::<SymmetryData>(surface, layout.symmetry);
        data.update();
        prepare_boxes(surface, data.current);
    }
}

struct FlushContext {
    surface: *mut c_void,
    tiles: *const TileIndex,
}

unsafe extern "C" fn flush_index(context: *const c_void, index: c_int) {
    let context = unsafe { &*context.cast::<FlushContext>() };
    let tile = unsafe { context.tiles.add(index as usize).read() };
    unsafe { process_tile(context.surface, tile.x, tile.y) };
}

#[inline(never)]
unsafe fn flush_dirty(surface: *mut c_void, tiles: *const TileIndex, count: c_int) {
    // Like the C loop, consume a stable dirty list. No Rust reference to the
    // operation queue is held across the tile callbacks.
    if parallel::enabled() {
        let threadsafe =
            unsafe { field::<c_int>(surface, layout.threadsafe_tile_requests).read() != 0 };
        let concurrent = threadsafe && count > 3;
        // Waking workers can cost more than processing a few lightly marked
        // tiles. For small batches, estimate the queued work before dispatch.
        #[cfg(feature = "rayon")]
        let concurrent = concurrent
            && (count > 8
                || unsafe {
                    queue::has_parallel_flush_work(
                        surface_queue(surface),
                        slice::from_raw_parts(tiles, count as usize),
                        layout.tile_size,
                    )
                });
        let context = FlushContext { surface, tiles };
        unsafe {
            parallel::for_each(
                surface,
                0..=count - 1,
                concurrent,
                flush_index,
                ptr::from_ref(&context).cast(),
            )
        };
    } else {
        for index in 0..count {
            let tile = unsafe { tiles.add(index as usize).read() };
            unsafe { process_tile(surface, tile.x, tile.y) };
        }
    }
    unsafe { queue::operation_queue_clear_dirty_tiles(surface_queue(surface)) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_surface_end_atomic(
    surface: *mut c_void,
    roi: *mut Rectangles,
) {
    let mut tiles = ptr::null_mut();
    let count =
        unsafe { queue::operation_queue_get_dirty_tiles(surface_queue(surface), &mut tiles) };
    unsafe {
        if count > 0 {
            flush_dirty(surface, tiles, count);
        }
        if !roi.is_null() {
            (*roi).count = write_roi(
                field::<*mut Rectangle>(surface, layout.boxes).read(),
                field::<c_int>(surface, layout.dirty_count).read(),
                (*roi).rectangles,
                (*roi).count,
            );
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_surface_set_symmetry_state(
    surface: *mut c_void,
    active: c_int,
    center_x: f32,
    center_y: f32,
    angle: f32,
    kind: c_int,
    lines: c_int,
) {
    unsafe {
        symmetry::mypaint_symmetry_set_pending(
            field(surface, layout.symmetry),
            active,
            center_x,
            center_y,
            angle,
            kind,
            lines,
        );
    }
}
