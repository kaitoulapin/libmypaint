// C ABI for the libmypaint generator from kaitoulapin/knuth_rng, commit
// 624ebd28a70614159acaf18e8ab04ec1944568e6 (see LICENSE in this directory).
#![cfg_attr(not(test), no_std)]

mod mypaint_rng;

use core::ffi::{c_int, c_long, c_void};
use core::{mem, ptr, slice};
use mypaint_rng::RngDouble;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    #[cfg(not(test))]
    fn abort() -> !;
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { abort() }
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
    if n < 10 {
        return;
    }
    let n = n as usize;
    unsafe {
        // A caller may pass uninitialized C storage. Establish valid f64s before
        // borrowing it as a Rust slice.
        out.write_bytes(0, n);
        (*rng).get_array(slice::from_raw_parts_mut(out, n));
    }
}
