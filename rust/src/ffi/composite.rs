// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use super::{blend::draw_dab_pixels_BlendMode_Color, dab_mask::mypaint_render_dab_mask};
use crate::surface::composite::{DabBlend, misses_tile};
use crate::surface::queue::TileIndex;
use core::{f64::consts::PI, ffi::c_int, num::NonZeroU16, slice};
#[cfg(not(target_os = "linux"))]
use {super::geometry::Libm, crate::brush::geometry::Math};

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn sincos(angle: f64, sin: *mut f64, cos: *mut f64);
}

#[inline]
fn dab_axis(angle: f32) -> [f32; 2] {
    if angle == 0.0 {
        return [1.0, angle];
    }
    // Match the original f32 rotation before calling the platform's libm.
    let radians = f64::from((f64::from(angle / 360.0 * 2.0) * PI) as f32);
    #[cfg(target_os = "linux")]
    let (sin, cos) = {
        let (mut sin, mut cos) = (0.0, 0.0);
        unsafe { sincos(radians, &mut sin, &mut cos) };
        (sin, cos)
    };
    #[cfg(not(target_os = "linux"))]
    let (sin, cos) = Libm::sin_cos(radians);
    [cos as f32, sin as f32]
}

/// Layout of `OperationDataDrawDab` in `operationqueue.h`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OperationDataDrawDab {
    x: f32,
    y: f32,
    radius: f32,
    color: [u16; 3],
    alpha: f32,
    opacity: f32,
    hardness: f32,
    softness: f32,
    aspect_ratio: f32,
    angle: f32,
    normal: f32,
    lock_alpha: f32,
    colorize: f32,
    posterize: f32,
    posterize_levels: f32,
    paint: f32,
}

/// # Safety
/// The same buffer requirements as for `mypaint_composite_dab` apply.
#[inline]
pub(super) unsafe fn composite_queued_dab(
    rgba: *mut u16,
    mask: *mut u16,
    tile_size: c_int,
    tile: TileIndex,
    dab: &OperationDataDrawDab,
) {
    debug_assert!(dab.hardness > 0.0 || dab.hardness.is_nan());
    let x = dab.x - tile.x.wrapping_mul(tile_size) as f32;
    let y = dab.y - tile.y.wrapping_mul(tile_size) as f32;
    unsafe { mypaint_composite_dab(rgba, mask, tile_size, dab, x, y) };
}

/// # Safety
/// `op` must point to an initialized operation. `mask` must be writable
/// through the mask terminator. For a nonempty mask, `rgba` must contain
/// `tile_size * tile_size` initialized RGBA pixels. The tile size must be
/// positive, the three regions aligned and disjoint, and output access exclusive.
/// The byte length of each region must fit in `isize`.
#[cfg_attr(
    all(target_arch = "x86_64", target_feature = "sse2"),
    target_feature(enable = "sse2")
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_composite_dab(
    rgba: *mut u16,
    mask: *mut u16,
    tile_size: c_int,
    op: *const OperationDataDrawDab,
    x: f32,
    y: f32,
) {
    let op = unsafe { &*op };
    let center = [x, y];
    // Small antialiased dabs can use the renderer's inexpensive clipping.
    if op.radius >= 3.0 && misses_tile(center, op.radius, tile_size) && op.angle.is_finite() {
        unsafe { mask.cast::<[u16; 2]>().write([0, 0]) };
        return;
    }
    let [cos, sin] = dab_axis(op.angle);
    let len = unsafe {
        mypaint_render_dab_mask(
            mask,
            tile_size,
            x,
            y,
            op.radius,
            op.hardness,
            op.softness,
            op.aspect_ratio,
            cos,
            sin,
        )
    };
    if len <= 2 {
        return;
    }

    // The C scratch buffer can be uninitialized past the mask terminator.
    let mask = unsafe { slice::from_raw_parts(mask, len) };
    let pixels =
        unsafe { slice::from_raw_parts_mut(rgba.cast::<[u16; 4]>(), (tile_size as usize).pow(2)) };
    DabBlend {
        color: op.color,
        alpha: op.alpha,
        opacity: op.opacity,
        normal: op.normal,
        lock_alpha: op.lock_alpha,
        colorize: op.colorize,
        posterize: op.posterize,
        posterize_levels: NonZeroU16::new(op.posterize_levels as u16),
        paint: op.paint,
    }
    .apply(mask, pixels, |mask, pixels, [r, g, b], opacity| {
        // The renderer emits whole-pixel skips within the tile and a terminator.
        // Reuse the colorize loop that consumes this format directly.
        unsafe {
            draw_dab_pixels_BlendMode_Color(
                mask.as_ptr(),
                pixels.as_mut_ptr().cast(),
                r,
                g,
                b,
                opacity,
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::blend::draw_dab_pixels_BlendMode_LockAlpha;

    const DAB: OperationDataDrawDab = OperationDataDrawDab {
        x: 0.0,
        y: 0.0,
        radius: 5.0,
        color: [32768; 3],
        alpha: 1.0,
        opacity: 1.0,
        hardness: 1.0,
        softness: 0.0,
        aspect_ratio: 1.0,
        angle: 33.0,
        normal: 1.0,
        lock_alpha: 0.0,
        colorize: 0.0,
        posterize: 0.0,
        posterize_levels: 1.0,
        paint: 0.0,
    };

    #[test]
    fn empty_dabs_only_write_the_mask_terminator() {
        for x in [-100.0, -6.5] {
            let mut mask = [42; 2];
            unsafe {
                mypaint_composite_dab(core::ptr::null_mut(), mask.as_mut_ptr(), 64, &DAB, x, 1.0);
            }
            assert_eq!(mask, [0, 0]);
        }
    }

    #[test]
    fn tile_alpha_lock_matches_the_terminated_mask_entry_point() {
        let op = OperationDataDrawDab {
            color: [1, 32768, 65535],
            normal: 0.0,
            lock_alpha: 1.0,
            ..DAB
        };
        let mut actual = core::array::from_fn::<_, 64, _>(|i| {
            [1, 32768, 65535, [0, 1, 24000, 32768, 65535][i % 5]]
        });
        let mut expected = actual;
        let mut mask = [0; 80];
        unsafe {
            mypaint_composite_dab(
                actual.as_mut_ptr().cast(),
                mask.as_mut_ptr(),
                8,
                &op,
                4.0,
                4.0,
            );
            draw_dab_pixels_BlendMode_LockAlpha(
                mask.as_ptr(),
                expected.as_mut_ptr().cast(),
                op.color[0],
                op.color[1],
                op.color[2],
                32768,
            );
        }
        assert_eq!(actual, expected);
    }
}
