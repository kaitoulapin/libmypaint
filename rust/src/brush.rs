// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Brush dynamics and setting evaluation.

pub(crate) mod color;
pub(crate) mod dab;
pub(crate) mod dynamics;
pub(crate) mod geometry;
#[allow(dead_code)]
pub(crate) mod indices {
    include!(concat!(env!("OUT_DIR"), "/brush_indices.rs"));
}
pub(crate) mod mapping;
pub(crate) mod motion;
pub(crate) mod preset;
pub(crate) mod smudge;
pub(crate) mod spacing;
pub(crate) mod stroke;
