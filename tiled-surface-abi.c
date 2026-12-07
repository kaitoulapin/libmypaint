// SPDX-License-Identifier: ISC AND (Apache-2.0 OR MIT)
// SPDX-FileCopyrightText: 2017-2019 The MyPaint Team
// SPDX-FileCopyrightText: 2026 libmypaint contributors

#include "mypaint-tiled-surface.h"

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
    size_t threadsafe_tile_requests, tile_size_field;
    size_t size, align;
    int tile_size, rand_max, openmp, default_box_count, max_threads;
} mypaint_tiled_surface_layout = {
    offsetof(MyPaintTiledSurface, symmetry_data), offsetof(MyPaintTiledSurface, operation_queue),
    offsetof(MyPaintTiledSurface, num_bboxes), offsetof(MyPaintTiledSurface, num_bboxes_dirtied),
    offsetof(MyPaintTiledSurface, bboxes), offsetof(MyPaintTiledSurface, default_bboxes),
    offsetof(MyPaintTiledSurface, threadsafe_tile_requests), offsetof(MyPaintTiledSurface, tile_size),
    sizeof(MyPaintTiledSurface), offsetof(struct SurfaceAlignment, surface),
    MYPAINT_TILE_SIZE, RAND_MAX,
#ifdef _OPENMP
    1,
#else
    0,
#endif
    NUM_BBOXES_DEFAULT, MYPAINT_MAX_THREADS
};

/* The platform's C runtime may define stderr as a macro. */
MYPAINT_INTERNAL
FILE *mypaint_preset_stderr(void)
{
    return stderr;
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

MYPAINT_INTERNAL
int mypaint_tiled_thread_id(void)
{
#ifdef _OPENMP
    return omp_get_thread_num();
#else
    return -1;
#endif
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
