// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! The public object points to the C tiled-surface base. The Rust storage
//! lives immediately before it in the same allocation.
//! The base's destroy callback releases the allocation after the last tile
//! request ends.

use super::{
    surface::Surface,
    tile_request::TileRequest,
    tiled_surface::{mypaint_tiled_surface_init, mypaint_tiled_surface_layout as parent},
    tiled_transaction::mypaint_tiled_surface_destroy,
};
use crate::surface::{fixed::FixedCanvas, queue::TileIndex};
use alloc::alloc::{Layout, alloc, dealloc};
use core::{
    ffi::{c_int, c_void},
    ptr,
};

fn allocation_layout() -> Option<(Layout, usize)> {
    let base =
        Layout::from_size_align(parent.size, parent.align.max(align_of::<FixedCanvas>())).ok()?;
    let (layout, base_offset) = Layout::new::<FixedCanvas>().extend(base).ok()?;
    Some((layout.pad_to_align(), base_offset))
}

#[inline]
unsafe fn storage(surface: *mut c_void) -> *mut FixedCanvas {
    // The base offset is aligned for both types, so any padding precedes the
    // Rust value. Tile requests can locate that value without reading C layout data.
    unsafe { surface.cast::<FixedCanvas>().sub(1) }
}

#[cfg_attr(target_env = "msvc", unsafe(no_mangle))]
extern "C" fn mypaint_fixed_alloc(width: c_int, height: c_int) -> *mut c_void {
    let Some((layout, base_offset)) = allocation_layout() else {
        return ptr::null_mut();
    };
    let Some(canvas) = FixedCanvas::new(width, height, parent.tile_size) else {
        return ptr::null_mut();
    };
    let allocation = unsafe { alloc(layout) };
    if allocation.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        let surface = allocation.add(base_offset).cast();
        storage(surface).write(canvas);
        surface
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_fixed_tiled_surface_new(width: c_int, height: c_int) -> *mut c_void {
    let surface = mypaint_fixed_alloc(width, height);
    if !surface.is_null() {
        let base = surface.cast::<Surface>();
        unsafe {
            mypaint_tiled_surface_init(
                surface,
                Some(mypaint_fixed_tile_request_start),
                Some(mypaint_fixed_tile_request_end),
            );
            (*base).destroy = Some(free_simple_tiledsurf);
            (*base).save_png = None;
        }
    }
    surface
}

/// # Safety
/// `surface` must be a live fixed tiled surface with no active tile requests.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free_simple_tiledsurf(surface: *mut Surface) {
    unsafe {
        mypaint_tiled_surface_destroy(surface.cast());
        mypaint_fixed_drop(surface.cast());
    }
}

/// # Safety
/// `surface` comes from `mypaint_fixed_alloc`. Its C base has been destroyed
/// and no tile pointers are in use.
#[cfg_attr(target_env = "msvc", unsafe(no_mangle))]
unsafe extern "C" fn mypaint_fixed_drop(surface: *mut c_void) {
    // A live surface was allocated using this same layout.
    if let Some((layout, base_offset)) = allocation_layout() {
        unsafe {
            storage(surface).drop_in_place();
            dealloc(surface.cast::<u8>().sub(base_offset), layout);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mypaint_fixed_tiled_surface_interface(surface: *mut c_void) -> *mut c_void {
    surface
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_fixed_tiled_surface_get_width(surface: *mut c_void) -> c_int {
    unsafe { (*storage(surface)).width }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_fixed_tiled_surface_get_height(surface: *mut c_void) -> c_int {
    unsafe { (*storage(surface)).height }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reset_null_tile(surface: *mut c_void) {
    unsafe { (*storage(surface)).reset_outside() };
}

#[cfg_attr(target_env = "msvc", unsafe(no_mangle))]
unsafe extern "C" fn mypaint_fixed_tile_request_start(
    surface: *mut c_void,
    request: *mut TileRequest,
) {
    unsafe {
        let index = TileIndex {
            x: (*request).x,
            y: (*request).y,
        };
        (*request).buffer = (*storage(surface)).tile_buffer(index);
    }
}

#[cfg_attr(target_env = "msvc", unsafe(no_mangle))]
unsafe extern "C" fn mypaint_fixed_tile_request_end(
    surface: *mut c_void,
    request: *mut TileRequest,
) {
    unsafe {
        let index = TileIndex {
            x: (*request).x,
            y: (*request).y,
        };
        (*storage(surface)).finish_request(index);
    }
}
