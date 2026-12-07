/* libmypaint - The MyPaint Brush Library
 * Copyright (C) 2007-2014 Martin Renold <martinxyz@gmx.ch> et. al.
 *
 * Permission to use, copy, modify, and/or distribute this software for any
 * purpose with or without fee is hereby granted, provided that the above
 * copyright notice and this permission notice appear in all copies.
 *
 * THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
 * WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
 * MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
 * ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
 * WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
 * ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
 * OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
 */

#include <config.h>

#include <assert.h>
#include <math.h>
#include <stddef.h>

#include "mypaint-config.h"
#include "mypaint-tiled-surface.h"
#include "tiled-surface-private.h"
#include "helpers.h"
#include "operationqueue.h"

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_tiled_init_storage(MyPaintTiledSurface *self);

static void
begin_atomic_default(MyPaintSurface *surface)
{
    mypaint_tiled_surface_begin_atomic((MyPaintTiledSurface *)surface);
}

static void
end_atomic_default(MyPaintSurface *surface, MyPaintRectangles *roi)
{
    mypaint_tiled_surface_end_atomic((MyPaintTiledSurface *)surface, roi);
}

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
size_t mypaint_render_dab_mask(uint16_t *mask, int tile_size,
                               float x, float y, float radius, float hardness,
                               float softness, float aspect_ratio, float cs, float sn);

static inline size_t
render_dab_mask_with_length(uint16_t *mask, float x, float y, float radius, float hardness,
                            float softness, float aspect_ratio, float angle)
{
    assert(!(hardness <= 0.0f));
    // Preserve the platform's libm and the original rounding of the angle.
    const float angle_rad = angle / 360 * 2 * M_PI;
    const float cs = cos(angle_rad);
    const float sn = sin(angle_rad);
    return mypaint_render_dab_mask(mask, MYPAINT_TILE_SIZE, x, y, radius, hardness,
                                  softness, aspect_ratio, cs, sn);
}

void
render_dab_mask(uint16_t *mask, float x, float y, float radius, float hardness,
                float softness, float aspect_ratio, float angle)
{
    render_dab_mask_with_length(mask, x, y, radius, hardness, softness,
                                aspect_ratio, angle);
}

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_composite_dab(uint16_t *rgba, uint16_t *mask, int tile_size,
                           const OperationDataDrawDab *op, float x, float y);

// Must be threadsafe
void
process_op(uint16_t *rgba_p, uint16_t *mask,
           int tx, int ty, OperationDataDrawDab *op)
{
    assert(!(op->hardness <= 0.0f));
    const float x = op->x - tx * MYPAINT_TILE_SIZE;
    const float y = op->y - ty * MYPAINT_TILE_SIZE;
    mypaint_composite_dab(rgba_p, mask, MYPAINT_TILE_SIZE, op, x, y);
}

/* The historical export accepts a dab with only its geometry initialized. */
void
update_dirty_bbox(MyPaintRectangle *bbox, OperationDataDrawDab *op)
{
    const float fringe = op->radius + 1.0f;
    const int x = floor(op->x - fringe);
    const int y = floor(op->y - fringe);
    const int right = floor(op->x + fringe);
    const int bottom = floor(op->y + fringe);
    mypaint_rectangle_expand_to_include_point(bbox, x, y);
    mypaint_rectangle_expand_to_include_point(bbox, right, bottom);
}

int draw_dab(MyPaintSurface *surface, float x, float y, float radius,
             float color_r, float color_g, float color_b,
             float opaque, float hardness, float softness, float color_a,
             float aspect_ratio, float angle, float lock_alpha,
             float colorize, float posterize, float posterize_num, float paint);


void get_color(MyPaintSurface *surface, float x, float y, float radius,
               float *r, float *g, float *b, float *a, float paint);

void
mypaint_tiled_surface_init(MyPaintTiledSurface *self,
                           MyPaintTileRequestStartFunction tile_request_start,
                           MyPaintTileRequestEndFunction tile_request_end)
{
    mypaint_surface_init(&self->parent);
    self->parent.draw_dab = draw_dab;
    self->parent.get_color = get_color;
    self->parent.begin_atomic = begin_atomic_default;
    self->parent.end_atomic = end_atomic_default;

    self->tile_request_end = tile_request_end;
    self->tile_request_start = tile_request_start;

    self->tile_size = MYPAINT_TILE_SIZE;
    self->threadsafe_tile_requests = FALSE;

    mypaint_tiled_init_storage(self);
}
