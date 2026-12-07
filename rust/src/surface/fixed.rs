// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Fixed-size RGBA16 storage, rounded up to whole tiles.

use super::queue::TileIndex;
use alloc::vec::Vec;
use core::cell::Cell;

const CACHE_LINE_BYTES: usize = 64;

pub(crate) struct FixedCanvas {
    pub(crate) width: i32,
    pub(crate) height: i32,
    tiles_width: usize,
    tiles_height: usize,
    tile_words: usize,
    tiles: Vec<Cell<u16>>,
}

impl FixedCanvas {
    pub(crate) fn new(width: i32, height: i32, tile_size: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || tile_size <= 0 {
            return None;
        }
        let tile_size = tile_size as usize;
        let tiles_width = (width as usize).div_ceil(tile_size);
        let tiles_height = (height as usize).div_ceil(tile_size);
        let tile_words = tile_size.checked_mul(tile_size)?.checked_mul(4)?;
        let canvas_words = tiles_width
            .checked_mul(tiles_height)?
            .checked_mul(tile_words)?;

        // Align the shared tile so repeatedly clearing it spans the minimum
        // number of cache lines. The drawable tiles keep their original stride.
        let max_padding = CACHE_LINE_BYTES / size_of::<Cell<u16>>() - 1;
        let reserved_words = canvas_words
            .checked_add(tile_words)?
            .checked_add(max_padding)?;
        let mut tiles = Vec::<Cell<u16>>::new();
        tiles.try_reserve_exact(reserved_words).ok()?;
        let end_of_canvas = tiles.as_ptr().wrapping_add(canvas_words);
        let outside_offset =
            canvas_words.checked_add(end_of_canvas.align_offset(CACHE_LINE_BYTES))?;
        tiles.resize_with(outside_offset, || Cell::new(u16::MAX));
        tiles.resize_with(outside_offset + tile_words, || Cell::new(0));

        Some(Self {
            width,
            height,
            tiles_width,
            tiles_height,
            tile_words,
            tiles,
        })
    }

    #[inline]
    fn tile_offset(&self, index: TileIndex) -> Option<usize> {
        let (x, y) = (index.x as usize, index.y as usize);
        if x < self.tiles_width && y < self.tiles_height {
            Some((y * self.tiles_width + x) * self.tile_words)
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn tile_buffer(&self, index: TileIndex) -> *mut u16 {
        // Cells allow C to write into individual tiles while other requests
        // hold pointers into the same allocation.
        let offset = self
            .tile_offset(index)
            .unwrap_or_else(|| self.outside_offset());
        self.tiles.as_ptr().wrapping_add(offset).cast_mut().cast()
    }

    #[inline]
    pub(crate) fn finish_request(&self, index: TileIndex) {
        if self.tile_offset(index).is_none() {
            self.reset_outside();
        }
    }

    #[inline]
    fn outside_offset(&self) -> usize {
        self.tiles.len() - self.tile_words
    }

    pub(crate) fn reset_outside(&self) {
        for word in &self.tiles[self.outside_offset()..] {
            word.set(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_tiles_are_addressable_and_initialized_white() {
        let canvas = FixedCanvas::new(9, 17, 8).unwrap();
        let last = TileIndex { x: 1, y: 2 };
        assert_eq!(canvas.tile_offset(last), Some(5 * 8 * 8 * 4));
        assert!(
            canvas.tiles[..canvas.outside_offset()]
                .iter()
                .all(|word| word.get() == u16::MAX)
        );
    }

    #[test]
    fn finishing_an_outside_request_clears_the_shared_tile() {
        let canvas = FixedCanvas::new(9, 17, 8).unwrap();
        let left = TileIndex { x: -1, y: 2 };
        let right = TileIndex { x: 2, y: 2 };
        assert_eq!(canvas.tile_buffer(left), canvas.tile_buffer(right));
        assert_eq!(canvas.tile_buffer(left).align_offset(CACHE_LINE_BYTES), 0);
        canvas.tiles[canvas.outside_offset()].set(12);
        canvas.finish_request(TileIndex { x: 1, y: 2 });
        assert_eq!(canvas.tiles[canvas.outside_offset()].get(), 12);
        canvas.finish_request(left);
        assert_eq!(canvas.tiles[canvas.outside_offset()].get(), 0);
    }

    #[test]
    fn rejects_invalid_or_unrepresentable_canvas_sizes() {
        assert!(FixedCanvas::new(0, 64, 64).is_none());
        assert!(FixedCanvas::new(i32::MAX, i32::MAX, 64).is_none());
    }
}
