// SPDX-License-Identifier: Apache-2.0 OR MIT

#![cfg_attr(not(test), no_std)]
#![deny(unsafe_code)]

mod blend;
mod mapping;
#[cfg(feature = "legacy-rng")]
pub mod rng;
#[cfg(not(feature = "legacy-rng"))]
mod xoshiro;

// Keep the raw-pointer and C ABI code at the boundary.
#[allow(unsafe_code)]
mod ffi;
