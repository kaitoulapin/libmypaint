// SPDX-License-Identifier: Apache-2.0 OR MIT

mod blend;
mod mapping;
mod rng;

#[cfg(not(test))]
unsafe extern "C" {
    fn abort() -> !;
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { abort() }
}
