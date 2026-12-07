// SPDX-License-Identifier: ISC
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Sparse per-tile FIFO storage and ordered tracking of dirty tiles.

use alloc::{
    boxed::Box,
    collections::{BTreeMap, VecDeque},
    vec::Vec,
};

const PAGE_SIDE: i32 = 8;
const PAGE_LEN: usize = (PAGE_SIDE * PAGE_SIDE) as usize;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TileIndex {
    pub x: i32,
    pub y: i32,
}

impl TileIndex {
    fn page_and_offset(self) -> ([i32; 2], usize) {
        let page = [self.x.div_euclid(PAGE_SIDE), self.y.div_euclid(PAGE_SIDE)];
        let offset = self.y.rem_euclid(PAGE_SIDE) * PAGE_SIDE + self.x.rem_euclid(PAGE_SIDE);
        (page, offset as usize)
    }
}

pub(crate) struct TileQueue<Dab> {
    pub dabs: VecDeque<Dab>,
    dirty: bool,
}

impl<Dab> Default for TileQueue<Dab> {
    fn default() -> Self {
        Self {
            dabs: VecDeque::new(),
            dirty: false,
        }
    }
}

/// Owns pages independently of their distance from the canvas origin.
pub(crate) struct OperationQueues<Slot> {
    pages: BTreeMap<[i32; 2], Box<[Slot; PAGE_LEN]>>,
    dirty: Vec<TileIndex>,
}

impl<Slot> Default for OperationQueues<Slot> {
    fn default() -> Self {
        Self {
            pages: BTreeMap::new(),
            dirty: Vec::new(),
        }
    }
}

impl<Slot: Default> OperationQueues<Slot> {
    pub(crate) fn push<Dab>(&mut self, tile: TileIndex, dab: Dab)
    where
        Slot: AsMut<TileQueue<Dab>>,
    {
        let (page, offset) = tile.page_and_offset();
        let page = self
            .pages
            .entry(page)
            .or_insert_with(|| Box::new(core::array::from_fn(|_| Slot::default())));
        let slot = page[offset].as_mut();
        // An early flush may empty this tile before the dirty list is cleared.
        if slot.dabs.is_empty() && !slot.dirty {
            slot.dirty = true;
            self.dirty.push(tile);
        }
        slot.dabs.push_back(dab);
    }

    pub(crate) fn tile(&self, tile: TileIndex) -> Option<&Slot> {
        let (page, offset) = tile.page_and_offset();
        self.pages.get(&page).map(|page| &page[offset])
    }

    pub(crate) fn dirty_tiles(&mut self) -> &mut [TileIndex] {
        &mut self.dirty
    }

    pub(crate) fn clear_dirty<Dab>(&mut self)
    where
        Slot: AsMut<TileQueue<Dab>>,
    {
        for &tile in &self.dirty {
            let (page, offset) = tile.page_and_offset();
            if let Some(page) = self.pages.get_mut(&page) {
                page[offset].as_mut().dirty = false;
            }
        }
        self.dirty.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl AsMut<TileQueue<u32>> for TileQueue<u32> {
        fn as_mut(&mut self) -> &mut Self {
            self
        }
    }

    #[test]
    fn stores_distant_tiles_in_separate_pages_and_keeps_fifo_order() {
        let mut queues = OperationQueues::<TileQueue<u32>>::default();
        let near = TileIndex { x: -1, y: -8 };
        let far = TileIndex {
            x: i32::MAX,
            y: i32::MIN,
        };
        queues.push(near, 1);
        queues.push(far, 2);
        queues.push(near, 3);

        assert_eq!(queues.pages.len(), 2);
        assert_eq!(queues.dirty_tiles(), [near, far]);
        assert_eq!(queues.tile(near).unwrap().dabs, [1, 3]);
    }

    #[test]
    fn early_flush_and_requeue_do_not_change_dirty_order() {
        let mut queues = OperationQueues::<TileQueue<u32>>::default();
        let first = TileIndex { x: 1, y: 0 };
        let second = TileIndex { x: 2, y: 0 };
        queues.push(first, 1);
        queues.push(second, 2);
        let (page, offset) = first.page_and_offset();
        queues.pages.get_mut(&page).unwrap()[offset].dabs.clear();
        queues.push(first, 3);

        assert_eq!(queues.dirty_tiles(), [first, second]);
        queues.clear_dirty();
        queues.pages.get_mut(&page).unwrap()[offset].dabs.clear();
        queues.push(first, 4);
        assert_eq!(queues.dirty_tiles(), [first]);
    }
}
