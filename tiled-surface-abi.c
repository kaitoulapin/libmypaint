// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2008 Martin Renold <martinxyz@gmx.ch>
// SPDX-FileCopyrightText: 2012 Jon Nordby <jononor@gmail.com>
// SPDX-FileCopyrightText: 2017-2019 The MyPaint Team
// SPDX-FileCopyrightText: 2026 libmypaint contributors

#include "mypaint-tiled-surface.h"

#include <assert.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdio.h>

#ifdef _OPENMP
#include <omp.h>
#endif

#if defined(__GNUC__) && !defined(_WIN32)
#define MYPAINT_INTERNAL __attribute__((visibility("hidden")))
#else
#define MYPAINT_INTERNAL
#endif

/* Provide offsets from the C headers rather than mirroring the public surface
 * and its subclass layout in Rust. */
struct SurfaceAlignment {
    char padding;
    MyPaintTiledSurface surface;
};

MYPAINT_INTERNAL
const struct {
    size_t symmetry, queue, box_count, dirty_count, boxes, default_boxes;
    size_t threadsafe_tile_requests, request_start, request_end;
    size_t size, align, draw_dab;
    int tile_size, rand_max, openmp, default_box_count;
} mypaint_tiled_surface_layout = {
    offsetof(MyPaintTiledSurface, symmetry_data), offsetof(MyPaintTiledSurface, operation_queue),
    offsetof(MyPaintTiledSurface, num_bboxes), offsetof(MyPaintTiledSurface, num_bboxes_dirtied),
    offsetof(MyPaintTiledSurface, bboxes), offsetof(MyPaintTiledSurface, default_bboxes),
    offsetof(MyPaintTiledSurface, threadsafe_tile_requests),
    offsetof(MyPaintTiledSurface, tile_request_start), offsetof(MyPaintTiledSurface, tile_request_end),
    sizeof(MyPaintTiledSurface), offsetof(struct SurfaceAlignment, surface),
    offsetof(MyPaintSurface, draw_dab),
    MYPAINT_TILE_SIZE, RAND_MAX,
#ifdef _OPENMP
    1,
#else
    0,
#endif
    NUM_BBOXES_DEFAULT
};

void
mypaint_surface_get_color(MyPaintSurface *self,
                        float x, float y,
                        float radius,
                        float * color_r, float * color_g, float * color_b, float * color_a,
                        float paint
                        )
{
    assert(self->get_color);
    self->get_color(self, x, y, radius, color_r, color_g, color_b, color_a, paint);
}

MYPAINT_INTERNAL
void mypaint_tiled_warn_symmetry(int type)
{
    fprintf(stderr, "Warning: Unhandled symmetry type: %d\n", type);
}

void allocation_failure_warning(int count)
{
    fprintf(stderr, "Critical: failed to allocate memory for %d transformation matrices!\n", count);
}

/**
 * mypaint_tiled_surface_tile_request_start:
 *
 * Fetch a tile out from the underlying tile store.
 * When successful, request->data will be set to point to the fetched tile.
 * Consumers must *always* call mypaint_tiled_surface_tile_request_end() with the same
 * request to complete the transaction.
 */
void mypaint_tiled_surface_tile_request_start(MyPaintTiledSurface *self, MyPaintTileRequest *request)
{
    assert(self->tile_request_start);
    self->tile_request_start(self, request);
}

/**
 * mypaint_tiled_surface_tile_request_end:
 *
 * Put a (potentially modified) tile back into the underlying tile store.
 *
 * Consumers must *always* call mypaint_tiled_surface_tile_request_start() with the same
 * request to start the transaction before calling this function.
 */
void mypaint_tiled_surface_tile_request_end(MyPaintTiledSurface *self, MyPaintTileRequest *request)
{
    assert(self->tile_request_end);
    self->tile_request_end(self, request);
}

/**
 * mypaint_tile_request_init:
 *
 * Initialize a request for use with mypaint_tiled_surface_tile_request_start()
 * and mypaint_tiled_surface_tile_request_end()
 */
void
mypaint_tile_request_init(MyPaintTileRequest *data, int level,
                          int tx, int ty, gboolean readonly)
{
    data->tx = tx;
    data->ty = ty;
    data->readonly = readonly;
    data->buffer = NULL;
    data->context = NULL;
#ifdef _OPENMP
    data->thread_id = omp_get_thread_num();
#else
    data->thread_id = -1;
#endif
    data->mipmap_level = level;
}

/* Both calls are synchronous. The Rust caller retains ownership of context. */
MYPAINT_INTERNAL
void mypaint_tiled_foreach(int first, int last, gboolean parallel,
                          void (*visit)(const void *, int), const void *context)
{
#ifndef _OPENMP
    (void)parallel;
#endif
    #pragma omp parallel for schedule(static) if(parallel)
    for (int index = first; index <= last; ++index)
        visit(context, index);
}

MYPAINT_INTERNAL
void mypaint_tiled_pick_accumulate(void (*accumulate)(const void *), const void *context)
{
    #pragma omp critical
    {
        accumulate(context);
    }
}
