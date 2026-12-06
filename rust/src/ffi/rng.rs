// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C ABI for the generator declared in rng-double.h.
//!
//! A handle must refer to a live generator allocated by rng_double_new.
//! Calls that use the handle require exclusive access to that generator.

use crate::{brush::geometry::gaussian, rng::BrushRng};
use core::ffi::{c_int, c_long, c_void};
use core::{mem, ptr, slice};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

// The C implementation exported these sentinels as data symbols.
#[unsafe(no_mangle)]
pub static ranf_arr_dummy: f64 = -1.0;
#[unsafe(no_mangle)]
pub static ranf_arr_started: f64 = -1.0;

#[unsafe(no_mangle)]
pub extern "C" fn rng_double_new(seed: c_long) -> *mut BrushRng {
    // C owns an opaque handle. malloc provides the required alignment.
    let rng = unsafe { malloc(mem::size_of::<BrushRng>()) }.cast::<BrushRng>();
    if !rng.is_null() {
        unsafe { rng.write(BrushRng::new(seed.into())) };
    }
    rng
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_free(rng: *mut BrushRng) {
    if !rng.is_null() {
        unsafe {
            ptr::drop_in_place(rng);
            free(rng.cast());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_set_seed(rng: *mut BrushRng, seed: c_long) {
    unsafe { (*rng).set_seed(seed.into()) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_next(rng: *mut BrushRng) -> f64 {
    unsafe { (*rng).next_f64() }
}

/// # Safety
/// `rng` must be a live generator with exclusive access for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rand_gauss(rng: *mut BrushRng) -> f32 {
    let rng = unsafe { &mut *rng };
    gaussian(|| rng.next_f64())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_cycle(rng: *mut BrushRng) -> f64 {
    unsafe { (*rng).next_cycle() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_get_array(rng: *mut BrushRng, out: *mut f64, n: c_int) {
    if n < 10 || n as usize > isize::MAX as usize / mem::size_of::<f64>() {
        return;
    }
    unsafe {
        let output = slice::from_raw_parts_mut(out.cast::<mem::MaybeUninit<f64>>(), n as usize);
        #[cfg(feature = "legacy-rng")]
        (*rng).get_array_uninit(output);
        #[cfg(not(feature = "legacy-rng"))]
        (*rng).get_array(output);
    }
}
