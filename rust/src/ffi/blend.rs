// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::surface::blend;
use core::{mem, num::NonZeroU16, slice};

#[repr(C)]
pub struct MyPaintBlendColor {
    pub(super) r: u16,
    pub(super) g: u16,
    pub(super) b: u16,
    pub(super) a: u16,
}

/// # Safety
/// The mask must contain `mask_length` initialized words, including its
/// two-word terminator. The RGBA buffer must contain `pixels` initialized
/// pixels of four words. The buffers must be valid, aligned and disjoint,
/// with exclusive access to the RGBA data. Each buffer's byte length must
/// fit in `isize`.
#[inline]
pub(super) unsafe fn blend_bounded_mask(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    blend_pixel: impl FnMut(&mut [u16; 4], u16),
) {
    let mask = unsafe { slice::from_raw_parts(mask, mask_length) };
    let pixels = unsafe { slice::from_raw_parts_mut(rgba.cast::<[u16; 4]>(), pixels) };
    blend::apply_mask(mask, pixels, blend_pixel);
}

/// # Safety
/// The legacy ABI requires a terminated mask and enough writable,
/// initialized RGBA words for all covered pixels and skips. The mask and
/// output must be valid, aligned and disjoint, with exclusive access to RGBA.
#[inline]
pub(super) unsafe fn blend_terminated_mask(
    mut mask: *const u16,
    mut rgba: *mut u16,
    mut blend_pixel: impl FnMut(&mut [u16; 4], u16),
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
            blend_pixel(pixel, coverage);
            mask = unsafe { mask.add(1) };
            rgba = unsafe { rgba.add(4) };
        }
    }
}

/// # Safety
/// The mask and RGBA buffer must satisfy [`blend_bounded_mask`]'s requirements.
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
    unsafe {
        blend_bounded_mask(mask, mask_length, rgba, pixels, |pixel, coverage| {
            blend::normal_pixel(pixel, coverage, [r, g, b], opacity);
        });
    }
}

/// # Safety
/// The mask and RGBA buffer must satisfy [`blend_bounded_mask`]'s requirements.
/// Coverage, opacity and the source alpha must be Q15 fractions in 0..=32768.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_blend_normal_and_eraser(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    color: MyPaintBlendColor,
    opacity: u16,
) {
    if mask_length <= 2 {
        return;
    }
    unsafe {
        blend_eraser_mask(mask, mask_length, rgba, pixels, color, opacity);
    }
}

// Keep the empty-mask return out of the register-heavy pixel loops.
#[inline(never)]
unsafe fn blend_eraser_mask(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    color: MyPaintBlendColor,
    opacity: u16,
) {
    if pixels == 0 {
        return;
    }
    unsafe {
        let MyPaintBlendColor { r, g, b, a } = color;
        if a == 0 {
            blend_bounded_mask(mask, mask_length, rgba, pixels, |pixel, coverage| {
                blend::erase_pixel(pixel, coverage, opacity);
            });
        } else {
            blend_bounded_mask(mask, mask_length, rgba, pixels, |pixel, coverage| {
                blend::normal_and_eraser_pixel::<false>(pixel, coverage, [r, g, b], a, opacity);
            });
        }
    }
}

/// # Safety
/// The mask and RGBA buffer must satisfy [`blend_terminated_mask`]'s requirements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_Normal(
    mask: *const u16,
    rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            blend::normal_pixel(pixel, coverage, [r, g, b], opacity);
        });
    }
}

/// # Safety
/// The mask and RGBA buffer must satisfy [`blend_terminated_mask`]'s requirements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_Normal_and_Eraser(
    mask: *const u16,
    rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    color_alpha: u16,
    opacity: u16,
) {
    // Every terminated mask has at least two words.
    if unsafe { mask.cast::<u32>().read_unaligned() == 0 } {
        return;
    }
    if color_alpha == 0 {
        unsafe { erase_terminated_mask(mask, rgba, opacity) };
        return;
    }
    unsafe {
        blend_eraser_terminated_mask(mask, rgba, [r, g, b], color_alpha, opacity);
    }
}

// Keep the legacy empty-mask return and erase-only dispatch outside the
// smudging loop's register setup.
#[inline(never)]
unsafe fn blend_eraser_terminated_mask(
    mask: *const u16,
    rgba: *mut u16,
    color: [u16; 3],
    color_alpha: u16,
    opacity: u16,
) {
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            blend::normal_and_eraser_pixel::<true>(pixel, coverage, color, color_alpha, opacity);
        });
    }
}

#[inline(never)]
unsafe fn erase_terminated_mask(mask: *const u16, rgba: *mut u16, opacity: u16) {
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            blend::erase_pixel(pixel, coverage, opacity);
        });
    }
}

/// # Safety
/// The buffers must satisfy [`blend_terminated_mask`]'s requirements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_LockAlpha(
    mask: *const u16,
    rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            blend::lock_alpha_pixel(pixel, coverage, [r, g, b], opacity);
        });
    }
}

/// # Safety
/// The buffers must satisfy [`blend_terminated_mask`]'s requirements.
#[cfg_attr(
    all(target_arch = "x86_64", target_feature = "sse2"),
    target_feature(enable = "sse2")
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_Color(
    mask: *const u16,
    rgba: *mut u16,
    r: u16,
    g: u16,
    b: u16,
    opacity: u16,
) {
    let dab = blend::Colorize::new([r, g, b], opacity);
    unsafe {
        blend_terminated_mask(mask, rgba, |pixel, coverage| {
            dab.apply(pixel, coverage);
        });
    }
}

// This private helper was included by Windows DLL auto-export.
/// # Safety
/// The buffers must satisfy [`blend_bounded_mask`]'s requirements. The tile
/// dispatcher clamps the number of levels to 1..=128.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_blend_posterize(
    mask: *const u16,
    mask_length: usize,
    rgba: *mut u16,
    pixels: usize,
    opacity: u16,
    levels: u16,
) {
    let Some(levels) = NonZeroU16::new(levels) else {
        return;
    };
    let dab = blend::Posterize::new(levels, opacity);
    unsafe {
        blend_bounded_mask(mask, mask_length, rgba, pixels, |pixel, coverage| {
            dab.apply::<true>(pixel, coverage);
        });
    }
}

/// # Safety
/// The buffers must satisfy [`blend_terminated_mask`]'s requirements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn draw_dab_pixels_BlendMode_Posterize(
    mask: *const u16,
    rgba: *mut u16,
    opacity: u16,
    levels: u16,
) {
    let Some(levels) = NonZeroU16::new(levels) else {
        return;
    };
    let dab = blend::Posterize::new(levels, opacity);
    unsafe {
        if levels.get() <= 128 {
            blend_terminated_mask(mask, rgba, |pixel, coverage| {
                dab.apply::<true>(pixel, coverage)
            });
        } else {
            blend_terminated_mask(mask, rgba, |pixel, coverage| {
                dab.apply::<false>(pixel, coverage)
            });
        }
    }
}
