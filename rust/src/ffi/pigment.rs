// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use super::blend::blend_terminated_mask;
#[cfg(windows)]
use super::blend::{MyPaintBlendColor, blend_bounded_mask};
use crate::surface::pigment::{self, BANDS, Paint};
#[cfg(windows)]
use core::mem;

/// # Safety
/// The caller must provide ten initialized, writable reflectance samples at `output`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rgb_to_spectral(r: f32, g: f32, b: f32, output: *mut f32) {
    let output = unsafe { &mut *output.cast::<[f32; BANDS]>() };
    for (sample, added) in output.iter_mut().zip(pigment::rgb_to_spectral([r, g, b])) {
        *sample += added;
    }
}

/// # Safety
/// `spectral` must point to ten initialized samples and `output` to three
/// writable channels. Both pointers must be aligned. The buffers may overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spectral_to_rgb(spectral: *const f32, output: *mut f32) {
    let spectral = unsafe { spectral.cast::<[f32; BANDS]>().read() };
    let rgb = pigment::spectral_to_rgb(&spectral);
    unsafe { output.cast::<[f32; 3]>().write(rgb) };
}

#[unsafe(no_mangle)]
pub extern "C" fn spectral_blend_factor(alpha: f32) -> f32 {
    pigment::spectral_blend_factor(alpha)
}

/// # Safety
/// The mask and pixel buffers must satisfy [`blend_terminated_mask`]'s requirements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_Normal_and_Eraser_Paint(
    mask: *const u16,
    rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    alpha: u16,
    opacity: u16,
) {
    if unsafe { mask.cast::<u32>().read_unaligned() == 0 } {
        return;
    }
    let paint = Paint::with_opacity([r, g, b], opacity);
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            paint.apply_eraser(pixel, coverage, alpha);
        });
    }
}

/// # Safety
/// The mask and pixel buffers must satisfy [`blend_terminated_mask`]'s requirements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_LockAlpha_Paint(
    mask: *const u16,
    rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    if unsafe { mask.cast::<u32>().read_unaligned() == 0 } {
        return;
    }
    let paint = Paint::new([r, g, b], opacity);
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            paint.apply_lock_alpha(pixel, coverage);
        });
    }
}

/// # Safety
/// The mask and pixel buffers must satisfy [`blend_terminated_mask`]'s requirements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_Normal_Paint(
    mask: *const u16,
    rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    if unsafe { mask.cast::<u32>().read_unaligned() == 0 } {
        return;
    }
    let paint = Paint::new([r, g, b], opacity);
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            paint.apply(pixel, coverage);
        });
    }
}

// These private helpers were included by Windows DLL auto-export.
#[cfg(windows)]
fn nonempty_bounded_mask(mask_length: usize, pixels: usize) -> bool {
    mask_length > 2
        && pixels != 0
        && mask_length <= isize::MAX as usize / mem::size_of::<u16>()
        && pixels <= isize::MAX as usize / mem::size_of::<[u16; 4]>()
}

/// # Safety
/// The mask and pixel buffers must satisfy [`blend_bounded_mask`]'s requirements.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_blend_normal_paint(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    if !nonempty_bounded_mask(mask_length, pixels) {
        return;
    }
    let paint = Paint::new([r, g, b], opacity);
    unsafe {
        blend_bounded_mask(mask, mask_length, rgba, pixels, |pixel, coverage| {
            paint.apply(pixel, coverage);
        });
    }
}

/// # Safety
/// The mask and pixel buffers must satisfy [`blend_bounded_mask`]'s requirements.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_blend_normal_and_eraser_paint(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    color: MyPaintBlendColor,
    opacity: u16,
) {
    if !nonempty_bounded_mask(mask_length, pixels) {
        return;
    }
    let paint = Paint::with_opacity([color.r, color.g, color.b], opacity);
    unsafe {
        blend_bounded_mask(mask, mask_length, rgba, pixels, |pixel, coverage| {
            paint.apply_eraser(pixel, coverage, color.a);
        });
    }
}

/// # Safety
/// The mask and pixel buffers must satisfy [`blend_bounded_mask`]'s requirements.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_blend_lock_alpha_paint(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    if !nonempty_bounded_mask(mask_length, pixels) {
        return;
    }
    let paint = Paint::new([r, g, b], opacity);
    unsafe {
        blend_bounded_mask(mask, mask_length, rgba, pixels, |pixel, coverage| {
            paint.apply_lock_alpha(pixel, coverage);
        });
    }
}
