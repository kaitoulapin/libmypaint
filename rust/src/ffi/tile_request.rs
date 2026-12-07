// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2017-2019 The MyPaint Team
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Initialize and dispatch a tile request through the public C layouts.

use super::{surface::Surface, tiled_surface::mypaint_tiled_surface_layout as layout};
use core::{
    ffi::{c_int, c_void},
    ptr,
};

#[repr(C)]
pub(super) struct TileRequest {
    pub(super) x: c_int,
    pub(super) y: c_int,
    readonly: c_int,
    pub(super) buffer: *mut u16,
    context: *mut c_void,
    thread_id: c_int,
    mipmap_level: c_int,
}

pub(super) type RequestCallback = unsafe extern "C" fn(*mut c_void, *mut TileRequest);

/// The callback prefix of `MyPaintTiledSurface`, ahead of its storage fields.
#[repr(C)]
pub(super) struct TiledSurfacePrefix {
    pub(super) parent: Surface,
    pub(super) request_start: Option<RequestCallback>,
    pub(super) request_end: Option<RequestCallback>,
}

unsafe extern "C" {
    fn mypaint_tiled_thread_id() -> c_int;
}

impl TileRequest {
    #[inline]
    pub(super) fn new(level: c_int, x: c_int, y: c_int, readonly: c_int, openmp: bool) -> Self {
        Self {
            x,
            y,
            readonly,
            buffer: ptr::null_mut(),
            context: ptr::null_mut(),
            thread_id: if openmp {
                unsafe { mypaint_tiled_thread_id() }
            } else {
                -1
            },
            mipmap_level: level,
        }
    }

    #[inline]
    pub(super) unsafe fn start(surface: *mut c_void, request: *mut Self) {
        let callback = unsafe { (*surface.cast::<TiledSurfacePrefix>()).request_start };
        debug_assert!(callback.is_some());
        unsafe { callback.unwrap_unchecked()(surface, request) };
    }

    #[inline]
    pub(super) unsafe fn end(surface: *mut c_void, request: *mut Self) {
        let callback = unsafe { (*surface.cast::<TiledSurfacePrefix>()).request_end };
        debug_assert!(callback.is_some());
        unsafe { callback.unwrap_unchecked()(surface, request) };
    }
}

#[cold]
#[inline(never)]
unsafe fn set_openmp_thread_id(request: *mut TileRequest) {
    unsafe { (*request).thread_id = mypaint_tiled_thread_id() };
}

/// # Safety
/// `request` must point to aligned, writable storage for a tile request.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tile_request_init(
    request: *mut TileRequest,
    level: c_int,
    x: c_int,
    y: c_int,
    readonly: c_int,
) {
    // Store the request before calling the runtime so the serial path has no
    // arguments to save across a call.
    unsafe { request.write(TileRequest::new(level, x, y, readonly, false)) };
    if layout.openmp != 0 {
        unsafe { set_openmp_thread_id(request) };
    }
}

/// # Safety
/// `surface` is live and has a start callback. `request` is initialized and
/// remains live until the corresponding end call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_surface_tile_request_start(
    surface: *mut c_void,
    request: *mut TileRequest,
) {
    unsafe { TileRequest::start(surface, request) };
}

/// # Safety
/// `surface` is live and has an end callback. `request` is the live request
/// passed to the matching start call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_tiled_surface_tile_request_end(
    surface: *mut c_void,
    request: *mut TileRequest,
) {
    unsafe { TileRequest::end(surface, request) };
}
