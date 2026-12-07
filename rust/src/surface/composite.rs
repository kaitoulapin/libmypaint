// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2007-2014 Martin Renold <martinxyz@gmx.ch> et. al.
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Ordered blend passes for one brush dab on a premultiplied RGBA tile.

use super::{
    blend::{self, Posterize, apply_tile_mask},
    pigment::Paint,
};
use core::num::NonZeroU16;

const Q15: f32 = 32768.0;

pub(crate) struct DabBlend {
    pub color: [u16; 3],
    pub alpha: f32,
    pub opacity: f32,
    pub normal: f32,
    pub lock_alpha: f32,
    pub colorize: f32,
    pub posterize: f32,
    pub posterize_levels: Option<NonZeroU16>,
    pub paint: f32,
}

impl DabBlend {
    /// Composites all active passes in the order used by the brush engine.
    #[cfg_attr(
        all(target_arch = "x86_64", target_feature = "sse2"),
        target_feature(enable = "sse2")
    )]
    pub(crate) fn apply(
        &self,
        mask: &[u16],
        pixels: &mut [[u16; 4]],
        colorize: impl FnOnce(&[u16], &mut [[u16; 4]], [u16; 3], u16),
    ) {
        let color = self.color;
        let normal = self.normal * self.opacity;
        let locked =
            self.lock_alpha * self.opacity * (1.0 - self.colorize) * (1.0 - self.posterize);
        let locks_alpha = self.lock_alpha != 0.0 && self.alpha != 0.0;
        let opaque = self.alpha == 1.0;
        let alpha = (self.alpha * Q15) as u16;

        if self.paint < 1.0 {
            let weight = 1.0 - self.paint;
            if self.normal != 0.0 {
                let opacity = (normal * weight * Q15) as u16;
                if opaque {
                    apply_tile_mask(mask, pixels, |pixel, coverage| {
                        blend::normal_pixel(pixel, coverage, color, opacity);
                    });
                } else if alpha == 0 {
                    apply_tile_mask(mask, pixels, |pixel, coverage| {
                        blend::erase_pixel(pixel, coverage, opacity);
                    });
                } else {
                    apply_tile_mask(mask, pixels, |pixel, coverage| {
                        blend::normal_and_eraser_pixel::<false>(
                            pixel, coverage, color, alpha, opacity,
                        );
                    });
                }
            }
            if locks_alpha {
                let opacity = (locked * weight * Q15) as u16;
                lock_alpha(mask, pixels, color, opacity);
            }
        }

        if self.paint > 0.0 {
            if self.normal != 0.0 {
                let opacity = (normal * self.paint * Q15) as u16;
                if opaque {
                    let paint = Paint::new(color, opacity);
                    apply_tile_mask(mask, pixels, |pixel, coverage| paint.apply(pixel, coverage));
                } else {
                    let paint = Paint::with_opacity(color, opacity);
                    apply_tile_mask(mask, pixels, |pixel, coverage| {
                        paint.apply_eraser(pixel, coverage, alpha);
                    });
                }
            }
            if locks_alpha {
                let opacity = (locked * self.paint * Q15) as u16;
                let paint = Paint::new(color, opacity);
                apply_tile_mask(mask, pixels, |pixel, coverage| {
                    paint.apply_lock_alpha(pixel, coverage);
                });
            }
        }

        if self.colorize != 0.0 {
            let opacity = (self.colorize * self.opacity * Q15) as u16;
            colorize(mask, pixels, color, opacity);
        }
        if self.posterize != 0.0
            && let Some(levels) = self.posterize_levels
        {
            let opacity = (self.posterize * self.opacity * Q15) as u16;
            let posterize = Posterize::new(levels, opacity);
            apply_tile_mask(mask, pixels, |pixel, coverage| {
                posterize.apply::<true>(pixel, coverage)
            });
        }
    }
}

// Keep the pixel loops separate so their register allocation is independent
// of the other optional blend passes.
#[cfg_attr(
    all(target_arch = "x86_64", target_feature = "sse2"),
    target_feature(enable = "sse2")
)]
#[inline(never)]
fn lock_alpha(mask: &[u16], pixels: &mut [[u16; 4]], color: [u16; 3], opacity: u16) {
    apply_tile_mask(mask, pixels, |pixel, coverage| {
        #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
        blend::lock_alpha_pixel_sse2(pixel, coverage, color, opacity);
        #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
        blend::lock_alpha_pixel(pixel, coverage, color, opacity);
    });
}

/// Conservatively rejects dabs that cannot reach any sample on the tile.
#[inline]
pub(crate) fn misses_tile([x, y]: [f32; 2], radius: f32, tile_size: i32) -> bool {
    // Allow for rounding of the rotated axes and the antialias sample offsets.
    let reach = radius + radius * (32.0 * f32::EPSILON) + 2.0;
    let end = tile_size as f32 + reach;
    radius >= 0.0 && (x < -reach || y < -reach || x > end || y > end)
}
