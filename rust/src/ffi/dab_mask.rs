// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use crate::surface::dab_mask::{self, Dab};

/// # Safety
/// `mask` must be aligned and writable through the encoded mask's terminator.
/// A tile buffer of `tile_size * (tile_size + 2)` words suffices.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mypaint_render_dab_mask(
    mask: *mut u16,
    tile_size: core::ffi::c_int,
    x: f32,
    y: f32,
    radius: f32,
    hardness: f32,
    softness: f32,
    aspect_ratio: f32,
    cos: f32,
    sin: f32,
) -> usize {
    let dab = Dab {
        center: [x, y],
        radius,
        hardness,
        softness,
        aspect_ratio,
        axis: [cos, sin],
    };
    let mut len = 0;
    dab_mask::render(dab, tile_size, |words| {
        // The legacy ABI permits storage for only the words actually written.
        unsafe {
            mask.add(len)
                .copy_from_nonoverlapping(words.as_ptr(), words.len())
        };
        len += words.len();
    });
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_dab_only_requires_two_writable_words() {
        let mut terminator = [42; 2];
        let len = unsafe {
            mypaint_render_dab_mask(
                terminator.as_mut_ptr(),
                64,
                -40.0,
                -20.0,
                1.5,
                1.0,
                0.0,
                1.0,
                1.0,
                0.0,
            )
        };
        assert_eq!((len, terminator), (2, [0, 0]));
    }
}
