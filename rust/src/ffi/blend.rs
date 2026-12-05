// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::surface::blend;
use core::{mem, slice};

/// # Safety
/// The mask must contain `mask_length` initialized words, including its
/// two-word terminator. The RGBA buffer
/// must contain `pixels` initialized pixels of four words. The two buffers
/// must be valid, aligned and disjoint, with exclusive access to the RGBA data.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_blend_normal(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    // A terminated mask this short contains no coverage.
    if mask_length <= 2 {
        return;
    }
    if pixels == 0
        || mask_length > isize::MAX as usize / mem::size_of::<u16>()
        || pixels > isize::MAX as usize / mem::size_of::<[u16; 4]>()
    {
        return;
    }
    let mask = unsafe { slice::from_raw_parts(mask, mask_length) };
    let pixels = unsafe { slice::from_raw_parts_mut(rgba.cast::<[u16; 4]>(), pixels) };
    blend::normal(mask, pixels, [r, g, b], opacity);
}

/// # Safety
/// This legacy entry point requires a terminated mask and enough writable,
/// initialized RGBA words for all covered pixels and skips. The mask and
/// output must be valid, aligned and disjoint, with exclusive access to RGBA.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_Normal(
    mut mask: *const u16,
    mut rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    loop {
        let coverage = unsafe { mask.read() };
        if coverage == 0 {
            let skip = unsafe { mask.add(1).read() };
            if skip == 0 {
                return;
            }
            mask = unsafe { mask.add(2) };
            rgba = unsafe { rgba.add(usize::from(skip)) };
        } else {
            let pixel = unsafe { &mut *rgba.cast::<[u16; 4]>() };
            blend::normal_pixel(pixel, coverage, [r, g, b], opacity);
            mask = unsafe { mask.add(1) };
            rgba = unsafe { rgba.add(4) };
        }
    }
}
