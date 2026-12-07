// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! C entry points and translations between C data layouts and Rust types.

#[cfg(not(test))]
mod allocator;
mod blend;
mod brush;
mod brush_settings;
mod color;
mod composite;
mod dab;
mod dab_mask;
mod dynamics;
mod fixed_surface;
mod geometry;
mod mapping;
mod pigment;
mod preset;
mod queue;
mod rectangle;
mod rng;
mod sampling;
mod smudge;
mod stroke;
mod surface;
mod symmetry;
mod tile_request;
mod tiled_sampling;
mod tiled_surface;
mod tiled_transaction;

#[cfg(not(test))]
unsafe extern "C" {
    fn abort() -> !;
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { abort() }
}
