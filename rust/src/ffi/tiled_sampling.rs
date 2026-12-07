// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Tile lifetimes and the C scheduler for canvas pickup and queue flushing.

use super::{
    dab_mask::mypaint_render_dab_mask,
    queue::{self, OperationQueue},
    sampling::accumulate_pickup,
    tiled_surface::{field, mypaint_tiled_surface_layout as layout},
};
use crate::surface::{
    queue::TileIndex,
    sampling::{Pickup, Sums},
    submission::OperationDataDrawDab,
};
use alloc::vec::Vec;
use core::{
    cell::UnsafeCell,
    ffi::{c_char, c_int, c_void},
    mem::MaybeUninit,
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

type RequestCallback = unsafe extern "C" fn(*mut c_void, *mut TileRequest);

unsafe extern "C" {
    fn mypaint_tile_request_init(
        request: *mut TileRequest,
        level: c_int,
        x: c_int,
        y: c_int,
        readonly: c_int,
    );
    pub(super) fn mypaint_tiled_foreach(
        top: c_int,
        bottom: c_int,
        parallel: c_int,
        sample: unsafe extern "C" fn(*const c_void, c_int),
        context: *const c_void,
    );
    fn mypaint_tiled_pick_accumulate(
        accumulate: unsafe extern "C" fn(*const c_void),
        context: *const c_void,
    );
    fn puts(message: *const c_char) -> c_int;
}

#[inline]
fn with_mask(tile_size: c_int, f: impl FnOnce(*mut u16)) {
    const STACK_WORDS: usize = 64 * 66;
    let size = tile_size as usize;
    let words = size * (size + 2);
    if words <= STACK_WORDS {
        let mut mask = MaybeUninit::<[u16; STACK_WORDS]>::uninit();
        f(mask.as_mut_ptr().cast());
    } else {
        let mut mask = Vec::<u16>::with_capacity(words);
        f(mask.as_mut_ptr());
    }
}

#[inline]
unsafe fn start(
    surface: *mut c_void,
    tile: TileIndex,
    readonly: bool,
    request: *mut TileRequest,
    openmp: bool,
) -> *mut u16 {
    unsafe {
        if openmp {
            mypaint_tile_request_init(request, 0, tile.x, tile.y, c_int::from(readonly));
        } else {
            request.write(TileRequest {
                x: tile.x,
                y: tile.y,
                readonly: c_int::from(readonly),
                buffer: core::ptr::null_mut(),
                context: core::ptr::null_mut(),
                thread_id: -1,
                mipmap_level: 0,
            });
        }
        (*field::<RequestCallback>(surface, layout.request_start))(surface, request);
        (*request).buffer
    }
}

#[cold]
fn warn_missing_tile() {
    unsafe { puts(c"Warning: Unable to get tile!".as_ptr()) };
}

#[inline]
pub(super) unsafe fn surface_queue(surface: *mut c_void) -> *mut OperationQueue {
    unsafe { *field::<*mut OperationQueue>(surface, layout.queue) }
}

unsafe fn flush_requested_tile(
    surface: *mut c_void,
    tile: TileIndex,
    size: c_int,
    first: &OperationDataDrawDab,
    mask: *mut u16,
    openmp: bool,
) {
    let mut request = MaybeUninit::<TileRequest>::uninit();
    let request = request.as_mut_ptr();
    let rgba = unsafe { start(surface, tile, false, request, openmp) };
    if rgba.is_null() {
        warn_missing_tile();
        return;
    }
    // The callback can reenter and drain this tile. Reacquire its queue only
    // after request-start returns, and release it again before request-end.
    unsafe {
        queue::flush_tile(surface_queue(surface), tile, size, first, rgba, mask);
        (*field::<RequestCallback>(surface, layout.request_end))(surface, request);
    }
}

/// # Safety
/// The surface is live. The caller must ensure exclusive access to this tile
/// and a stable queue map while other workers may be active.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn process_tile(surface: *mut c_void, x: c_int, y: c_int) {
    let tile = TileIndex { x, y };
    let Some(first) = (unsafe { queue::pop_dab(surface_queue(surface), tile) }) else {
        return;
    };
    let size = layout.tile_size;
    with_mask(size, |mask| unsafe {
        flush_requested_tile(surface, tile, size, &first, mask, layout.openmp != 0)
    });
}

struct PickContext {
    surface: *mut c_void,
    size: c_int,
    pickup: Pickup,
    sums: UnsafeCell<Sums>,
}

struct TileSample<'a> {
    pick: &'a PickContext,
    rgba: *const u16,
    mask: *const u16,
    length: usize,
}

// OpenMP calls this inside its critical region. The serial path calls it
// directly with exclusive access to the totals.
unsafe extern "C" fn accumulate(context: *const c_void) {
    let sample = unsafe { &*context.cast::<TileSample<'_>>() };
    let pick = sample.pick;
    unsafe {
        accumulate_pickup(
            sample.mask,
            sample.length,
            sample.rgba,
            (pick.size as usize).pow(2),
            &mut *pick.sums.get(),
            &pick.pickup,
        );
    }
}

unsafe fn sample_row<const OPENMP: bool>(pick: &PickContext, y: c_int) {
    let PickContext {
        surface,
        size,
        pickup,
        ..
    } = pick;
    let [left, right] = pickup.tiles;
    with_mask(*size, |mask| {
        for x in left.x..=right.x {
            let tile = TileIndex { x, y };
            if let Some(first) = unsafe { queue::pop_dab(surface_queue(*surface), tile) } {
                unsafe { flush_requested_tile(*surface, tile, *size, &first, mask, OPENMP) };
            }
            let mut request = MaybeUninit::<TileRequest>::uninit();
            let request = request.as_mut_ptr();
            let rgba = unsafe { start(*surface, tile, true, request, OPENMP) };
            if rgba.is_null() {
                warn_missing_tile();
                break;
            }
            let length = unsafe {
                mypaint_render_dab_mask(
                    mask,
                    *size,
                    pickup.center[0] - x.wrapping_mul(*size) as f32,
                    pickup.center[1] - y.wrapping_mul(*size) as f32,
                    pickup.radius,
                    0.5,
                    0.5,
                    1.0,
                    1.0,
                    0.0,
                )
            };
            let sample = TileSample {
                pick,
                rgba,
                mask,
                length,
            };
            let context = (&raw const sample).cast();
            unsafe {
                if OPENMP {
                    mypaint_tiled_pick_accumulate(accumulate, context);
                } else {
                    accumulate(context);
                }
                (*field::<RequestCallback>(*surface, layout.request_end))(*surface, request);
            }
        }
    });
}

unsafe extern "C" fn sample_openmp_row(context: *const c_void, row: c_int) {
    unsafe { sample_row::<true>(&*context.cast::<PickContext>(), row) };
}

/// # Safety
/// The surface and tiles must meet the requirements of the C tile callbacks.
/// Both callbacks must be configured, and concurrent workers must have
/// exclusive ownership of their tiles and a stable queue map.
/// Output pointers must be writable for a single `f32` each. They may alias.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_color(
    surface: *mut c_void,
    x: f32,
    y: f32,
    radius: f32,
    r: *mut f32,
    g: *mut f32,
    b: *mut f32,
    a: *mut f32,
    paint: f32,
) {
    unsafe {
        r.write(0.0);
        g.write(1.0);
        b.write(0.0);
    }
    let size = layout.tile_size;
    let pickup = Pickup::new([x, y], radius, paint, size, layout.rand_max);
    let [min, max] = pickup.tiles;
    let pick = PickContext {
        surface,
        size,
        pickup,
        sums: UnsafeCell::new(Sums::default()),
    };
    if layout.openmp != 0 {
        let threadsafe = unsafe { *field::<c_int>(surface, layout.threadsafe_tile_requests) != 0 };
        // Preserve the original threshold and inactive OpenMP region.
        let tiles = (i64::from(max.x) - i64::from(min.x)) * (i64::from(max.y) - i64::from(min.y));
        unsafe {
            mypaint_tiled_foreach(
                min.y,
                max.y,
                c_int::from(threadsafe && tiles > 3),
                sample_openmp_row,
                (&raw const pick).cast(),
            )
        };
    } else {
        for y in min.y..=max.y {
            unsafe { sample_row::<false>(&pick, y) };
        }
    }
    let [red, green, blue, alpha] = pick.sums.into_inner().color(paint);
    unsafe {
        a.write(alpha);
        r.write(red);
        g.write(green);
        b.write(blue);
    }
}
