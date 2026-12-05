// SPDX-License-Identifier: Apache-2.0 OR MIT

//! C ABI for the generator declared in rng-double.h.
//!
//! A handle must refer to a live generator allocated by rng_double_new.
//! Calls that use the handle require exclusive access to that generator.

#[cfg(feature = "legacy-rng")]
use crate::rng::RngDouble;
#[cfg(not(feature = "legacy-rng"))]
use crate::xoshiro::RngDouble;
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
pub extern "C" fn rng_double_new(seed: c_long) -> *mut RngDouble {
    // C owns an opaque handle. malloc provides the required alignment.
    let rng = unsafe { malloc(mem::size_of::<RngDouble>()) }.cast::<RngDouble>();
    if !rng.is_null() {
        unsafe { rng.write(RngDouble::new(seed.into())) };
    }
    rng
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_free(rng: *mut RngDouble) {
    if !rng.is_null() {
        unsafe {
            ptr::drop_in_place(rng);
            free(rng.cast());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_set_seed(rng: *mut RngDouble, seed: c_long) {
    unsafe { (*rng).set_seed(seed.into()) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_next(rng: *mut RngDouble) -> f64 {
    unsafe { (*rng).next_f64() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_cycle(rng: *mut RngDouble) -> f64 {
    unsafe { (*rng).next_cycle() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_double_get_array(rng: *mut RngDouble, out: *mut f64, n: c_int) {
    if n < 10 || n as usize > isize::MAX as usize / mem::size_of::<f64>() {
        return;
    }
    let n = n as usize;
    unsafe {
        #[cfg(feature = "legacy-rng")]
        {
            // Establish valid f64s before borrowing the buffer as a slice of them.
            out.write_bytes(0, n);
            (*rng).get_array(slice::from_raw_parts_mut(out, n));
        }
        #[cfg(not(feature = "legacy-rng"))]
        (*rng).get_array(slice::from_raw_parts_mut(out.cast::<mem::MaybeUninit<f64>>(), n));
    }
}
