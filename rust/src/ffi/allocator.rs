// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Back Rust's heap allocations with the target's C allocator.

use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;
use core::ptr;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn realloc(allocation: *mut c_void, size: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
}

#[cfg(not(windows))]
unsafe extern "C" {
    fn posix_memalign(allocation: *mut *mut c_void, align: usize, size: usize) -> core::ffi::c_int;
}

#[cfg(windows)]
unsafe extern "C" {
    fn _aligned_malloc(size: usize, align: usize) -> *mut c_void;
    fn _aligned_free(allocation: *mut c_void);
}

struct CAllocator;

// malloc supplies at least pointer alignment. Use the platform's aligned API
// when a Rust layout needs a stronger guarantee.
const MALLOC_ALIGNMENT: usize = align_of::<*mut c_void>();

#[global_allocator]
static ALLOCATOR: CAllocator = CAllocator;

unsafe impl GlobalAlloc for CAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() <= MALLOC_ALIGNMENT {
            return unsafe { malloc(layout.size()) }.cast();
        }
        #[cfg(windows)]
        {
            unsafe { _aligned_malloc(layout.size(), layout.align()) }.cast()
        }
        #[cfg(not(windows))]
        {
            let mut allocation = ptr::null_mut();
            if unsafe { posix_memalign(&mut allocation, layout.align(), layout.size()) } == 0 {
                allocation.cast()
            } else {
                ptr::null_mut()
            }
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if layout.align() <= MALLOC_ALIGNMENT {
            return unsafe { calloc(1, layout.size()) }.cast();
        }
        let allocation = unsafe { self.alloc(layout) };
        if !allocation.is_null() {
            unsafe { allocation.write_bytes(0, layout.size()) };
        }
        allocation
    }

    unsafe fn dealloc(&self, allocation: *mut u8, _layout: Layout) {
        #[cfg(windows)]
        if _layout.align() > MALLOC_ALIGNMENT {
            unsafe { _aligned_free(allocation.cast()) };
            return;
        }
        unsafe { free(allocation.cast()) };
    }

    unsafe fn realloc(&self, allocation: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.align() <= MALLOC_ALIGNMENT {
            return unsafe { realloc(allocation.cast(), new_size) }.cast();
        }
        let Ok(new_layout) = Layout::from_size_align(new_size, layout.align()) else {
            return ptr::null_mut();
        };
        let new_allocation = unsafe { self.alloc(new_layout) };
        if !new_allocation.is_null() {
            unsafe {
                ptr::copy_nonoverlapping(allocation, new_allocation, layout.size().min(new_size));
                self.dealloc(allocation, layout);
            }
        }
        new_allocation
    }
}
