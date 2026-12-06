// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Random streams for brush dynamics.

#[cfg(feature = "legacy-rng")]
mod knuth;
#[cfg(not(feature = "legacy-rng"))]
mod xoshiro256_plus;

#[cfg(feature = "legacy-rng")]
pub use knuth::KnuthRng as RngDouble;

#[cfg(feature = "legacy-rng")]
pub(crate) use RngDouble as BrushRng;
#[cfg(not(feature = "legacy-rng"))]
pub(crate) use xoshiro256_plus::Xoshiro256Plus as BrushRng;

#[cfg(feature = "legacy-rng")]
pub(crate) use RngDouble as FfiRng;
#[cfg(not(feature = "legacy-rng"))]
pub(crate) use xoshiro256_plus::BufferedXoshiro256Plus as FfiRng;
