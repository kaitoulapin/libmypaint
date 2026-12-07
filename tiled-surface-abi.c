// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

#include "mypaint-tiled-surface.h"

#include <stddef.h>
#include <stdio.h>

/* Provide offsets from the C headers rather than mirroring the public surface
 * and its subclass layout in Rust. */
#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
const struct {
    size_t symmetry, queue, box_count, dirty_count, boxes;
    int tile_size;
} mypaint_tiled_surface_layout = {
    offsetof(MyPaintTiledSurface, symmetry_data), offsetof(MyPaintTiledSurface, operation_queue),
    offsetof(MyPaintTiledSurface, num_bboxes), offsetof(MyPaintTiledSurface, num_bboxes_dirtied),
    offsetof(MyPaintTiledSurface, bboxes), MYPAINT_TILE_SIZE
};

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_tiled_warn_symmetry(int type)
{
    fprintf(stderr, "Warning: Unhandled symmetry type: %d\n", type);
}
