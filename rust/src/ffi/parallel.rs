// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Dispatch synchronous tile work through the selected parallel runtime.

use core::{
    ffi::{c_int, c_void},
    ops::RangeInclusive,
};

use super::tiled_surface::mypaint_tiled_surface_layout as layout;

#[cfg(feature = "rayon")]
mod rayon_pool;
#[cfg(feature = "rayon")]
pub(super) use rayon_pool::PoolLease;

type Visit = unsafe extern "C" fn(*const c_void, c_int);
type Accumulate = unsafe extern "C" fn(*const c_void);

#[cfg(not(feature = "rayon"))]
unsafe extern "C" {
    fn mypaint_tiled_foreach(
        first: c_int,
        last: c_int,
        parallel: c_int,
        visit: Visit,
        context: *const c_void,
    );
    fn mypaint_tiled_pick_accumulate(accumulate: Accumulate, context: *const c_void);
    fn mypaint_tiled_thread_id() -> c_int;
}

#[inline]
pub(super) fn enabled() -> bool {
    cfg!(feature = "rayon") || layout.openmp != 0
}

#[inline]
pub(super) fn thread_id() -> c_int {
    #[cfg(feature = "rayon")]
    {
        rayon_pool::thread_id()
    }
    #[cfg(not(feature = "rayon"))]
    unsafe {
        mypaint_tiled_thread_id()
    }
}

/// # Safety
/// The context must stay live until this call returns. When `concurrent` is
/// true, its callback must support concurrent visits to distinct indices.
#[inline]
pub(super) unsafe fn for_each(
    _surface: *mut c_void,
    indices: RangeInclusive<c_int>,
    concurrent: bool,
    visit: Visit,
    context: *const c_void,
) {
    #[cfg(feature = "rayon")]
    unsafe {
        rayon_pool::for_each(_surface, indices, concurrent, visit, context);
    }
    #[cfg(not(feature = "rayon"))]
    unsafe {
        mypaint_tiled_foreach(
            *indices.start(),
            *indices.end(),
            c_int::from(concurrent),
            visit,
            context,
        );
    }
}

/// # Safety
/// The callback must be valid with access to the shared totals serialized.
#[inline]
pub(super) unsafe fn pick_accumulate(accumulate: Accumulate, context: *const c_void) {
    #[cfg(feature = "rayon")]
    {
        use std::sync::{Mutex, PoisonError};

        static PICK_LOCK: Mutex<()> = Mutex::new(());
        let _guard = PICK_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        unsafe { accumulate(context) };
    }
    #[cfg(not(feature = "rayon"))]
    unsafe {
        mypaint_tiled_pick_accumulate(accumulate, context);
    }
}
