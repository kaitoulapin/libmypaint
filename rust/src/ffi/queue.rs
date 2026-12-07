// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C ownership and the concurrency boundary for the tiled-surface queues.
//!
//! Producers and dirty-list management have exclusive access to the surface.
//! Workers may consume different tiles concurrently. The map and its pages
//! stay fixed during that phase, and each worker borrows only its tile's cell.

use super::composite::composite_queued_dab;
use crate::surface::queue::{OperationQueues, TileIndex, TileQueue};
use crate::surface::submission::OperationDataDrawDab;
use alloc::{alloc::handle_alloc_error, boxed::Box, collections::VecDeque};
use core::{
    alloc::Layout,
    cell::UnsafeCell,
    ffi::{c_int, c_void},
    mem::ManuallyDrop,
    ptr::{self, NonNull},
};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
}

type Dab = OperationDataDrawDab;

/// Keeps the original malloc-owned pointer for callers of the legacy API.
struct CDab(NonNull<Dab>);

impl CDab {
    fn new(dab: Dab) -> Self {
        let Some(allocation) = NonNull::<Dab>::new(unsafe { malloc(size_of::<Dab>()) }.cast())
        else {
            handle_alloc_error(Layout::new::<Dab>());
        };
        unsafe { allocation.as_ptr().write(dab) };
        Self(allocation)
    }

    fn into_raw(self) -> *mut Dab {
        ManuallyDrop::new(self).0.as_ptr()
    }
}

impl Drop for CDab {
    fn drop(&mut self) {
        unsafe { free(self.0.as_ptr().cast()) };
    }
}

enum PendingDab {
    Inline(Dab),
    External(CDab),
}

impl PendingDab {
    fn as_dab(&self) -> &Dab {
        match self {
            Self::Inline(dab) => dab,
            Self::External(dab) => unsafe { dab.0.as_ref() },
        }
    }

    fn into_raw(self) -> *mut Dab {
        match self {
            Self::Inline(dab) => CDab::new(dab).into_raw(),
            Self::External(dab) => dab.into_raw(),
        }
    }

    fn stable_pointer(&mut self) -> *mut Dab {
        if let Self::Inline(dab) = self {
            *self = Self::External(CDab::new(*dab));
        }
        match self {
            Self::External(dab) => dab.0.as_ptr(),
            Self::Inline(_) => unreachable!(),
        }
    }
}

#[derive(Default)]
struct TileSlot(UnsafeCell<TileQueue<PendingDab>>);

impl AsMut<TileQueue<PendingDab>> for TileSlot {
    fn as_mut(&mut self) -> &mut TileQueue<PendingDab> {
        self.0.get_mut()
    }
}

pub struct OperationQueue(OperationQueues<TileSlot>);

impl OperationQueue {
    #[inline]
    pub(super) fn push_dab(&mut self, dab: Dab, [min, max]: [TileIndex; 2]) {
        if min == max {
            self.0.push(min, PendingDab::Inline(dab));
            return;
        }
        self.push_dab_area(dab, min, max);
    }

    #[inline(never)]
    fn push_dab_area(&mut self, dab: Dab, min: TileIndex, max: TileIndex) {
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                self.0.push(TileIndex { x, y }, PendingDab::Inline(dab));
            }
        }
    }
}

/// # Safety
/// The map must stay live and read-only during the call, and this worker must
/// have exclusive access to the given tile. Do not call a tile request callback
/// while its queue is borrowed.
#[inline]
unsafe fn with_tile<R>(
    queue: *const OperationQueue,
    tile: TileIndex,
    f: impl FnOnce(&mut VecDeque<PendingDab>) -> R,
) -> Option<R> {
    let slot = unsafe { &*queue }.0.tile(tile)?;
    Some(f(unsafe { &mut (*slot.0.get()).dabs }))
}

#[unsafe(no_mangle)]
pub extern "C" fn operation_queue_new() -> *mut OperationQueue {
    Box::into_raw(Box::new(OperationQueue(OperationQueues::default())))
}

/// # Safety
/// The caller owns `queue` and all workers have finished.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_free(queue: *mut OperationQueue) {
    unsafe { drop(Box::from_raw(queue)) };
}

/// # Safety
/// The queue must be live and exclusively owned by the caller during resize.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_resize(queue: *mut OperationQueue, size: c_int) -> c_int {
    // The old helper returned true only for the reset-to-zero operation.
    if size == 0 {
        unsafe { (*queue).0 = OperationQueues::default() };
        1
    } else {
        0
    }
}

/// # Safety
/// The caller has exclusive access to the map and `tiles_out` is writable.
/// The returned list is borrowed until the map is modified or freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_get_dirty_tiles(
    queue: *mut OperationQueue,
    tiles_out: *mut *mut TileIndex,
) -> c_int {
    let tiles = unsafe { &mut *queue }.0.dirty_tiles();
    unsafe { tiles_out.write(tiles.as_mut_ptr()) };
    c_int::try_from(tiles.len()).unwrap_or(c_int::MAX)
}

/// # Safety
/// The caller has exclusive access to the map and all workers have finished.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_clear_dirty_tiles(queue: *mut OperationQueue) {
    unsafe { &mut *queue }.0.clear_dirty();
}

/// # Safety
/// The caller has exclusive access to the map and transfers ownership of the
/// initialized C allocation at `dab`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_add(
    queue: *mut OperationQueue,
    tile: TileIndex,
    dab: *mut Dab,
) {
    if let Some(dab) = NonNull::new(dab) {
        unsafe { &mut *queue }
            .0
            .push(tile, PendingDab::External(CDab(dab)));
    }
}

/// # Safety
/// The map must be live and read-only during the call. Only this worker may
/// consume or peek at this tile. The caller frees a nonnull result with `free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_pop(
    queue: *mut OperationQueue,
    tile: TileIndex,
) -> *mut Dab {
    unsafe { with_tile(queue, tile, VecDeque::pop_front) }
        .flatten()
        .map_or(ptr::null_mut(), PendingDab::into_raw)
}

/// # Safety
/// As for `operation_queue_pop`. The result remains owned by the queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_peek_first(
    queue: *mut OperationQueue,
    tile: TileIndex,
) -> *mut Dab {
    unsafe {
        with_tile(queue, tile, |dabs| {
            dabs.front_mut()
                .map_or(ptr::null_mut(), PendingDab::stable_pointer)
        })
    }
    .unwrap_or(ptr::null_mut())
}

/// # Safety
/// As for `operation_queue_pop`. The result remains owned by the queue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn operation_queue_peek_last(
    queue: *mut OperationQueue,
    tile: TileIndex,
) -> *mut Dab {
    unsafe {
        with_tile(queue, tile, |dabs| {
            dabs.back_mut()
                .map_or(ptr::null_mut(), PendingDab::stable_pointer)
        })
    }
    .unwrap_or(ptr::null_mut())
}

/// # Safety
/// As for `operation_queue_pop`, with writable disjoint storage at `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_queue_pop_dab(
    queue: *const OperationQueue,
    tile: TileIndex,
    out: *mut Dab,
) -> c_int {
    let Some(dab) = unsafe { with_tile(queue, tile, VecDeque::pop_front) }.flatten() else {
        return 0;
    };
    unsafe { out.write(*dab.as_dab()) };
    1
}

/// # Safety
/// This worker exclusively owns the tile's queue, and the map stays live and
/// read-only during the flush. The initial dab, mask and pixel buffers must
/// meet the requirements of `composite_queued_dab` and be disjoint from the map.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_queue_flush_tile(
    queue: *const OperationQueue,
    tile: TileIndex,
    tile_size: c_int,
    first: *const Dab,
    rgba: *mut u16,
    mask: *mut u16,
) {
    // C has completed the request-start callback. The first dab was popped
    // before that callback, so a reentrant request can flush the other dabs.
    unsafe { composite_queued_dab(rgba, mask, tile_size, tile, &*first) };
    unsafe {
        with_tile(queue, tile, |dabs| {
            for dab in dabs.drain(..) {
                composite_queued_dab(rgba, mask, tile_size, tile, dab.as_dab());
            }
        })
    };
}
