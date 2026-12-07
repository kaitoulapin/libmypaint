// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Internal Rust components for the MyPaint brush engine.

#![cfg_attr(not(any(test, feature = "rayon")), no_std)]
#![deny(unsafe_code)]

extern crate alloc;

mod brush;
pub mod rng;
mod surface;

// Keep the raw-pointer and C ABI code at the boundary.
#[allow(unsafe_code)]
mod ffi;
