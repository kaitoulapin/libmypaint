#ifndef MYPAINTBRUSH_H
#define MYPAINTBRUSH_H

/* libmypaint - The MyPaint Brush Library
 * Copyright (C) 2008 Martin Renold <martinxyz@gmx.ch>
 * Copyright (C) 2012 Jon Nordby <jononor@gmail.com>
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

#include "mypaint-config.h"
#include "mypaint-surface.h"
#include "mypaint-brush-settings.h"

G_BEGIN_DECLS

/**
 * MyPaintBrush:
 *
 * The MyPaint brush engine class.
 */
typedef struct MyPaintBrush MyPaintBrush;

/**
 * mypaint_brush_new:
 *
 * Create a new MyPaint brush engine instance.
 * Initial reference count is 1. Release references using mypaint_brush_unref()
 */
MyPaintBrush *
mypaint_brush_new(void);

/**
 * mypaint_brush_new_with_buckets:
 *
 * Create a new MyPaint brush engine instance with smudge bucket support.
 * MyPaint 2.0 supports up to 255 buckets per brush.
 * Initial reference count is 1. Release references using mypaint_brush_unref()
 */
MyPaintBrush *
mypaint_brush_new_with_buckets(int num_smudge_buckets);

/**
 * mypaint_brush_unref: (skip)
 *
 * Decrease the reference count. Will be freed when it hits 0.
 */
void
mypaint_brush_unref(MyPaintBrush *self);
/**
 * mypaint_brush_ref: (skip)
 *
 * Increase the reference count.
 */
void
mypaint_brush_ref(MyPaintBrush *self);

/**
 * mypaint_brush_reset:
 *
 * Reset the current brush engine state.
 * Used when the next mypaint_brush_stroke_to() call is not related to the current state.
 * Note that the reset request is queued and changes in state will only happen on next stroke_to()
 */
void
mypaint_brush_reset(MyPaintBrush *self);

/**
 * mypaint_brush_new_stroke:
 *
 * Start a new stroke.
 */
void
mypaint_brush_new_stroke(MyPaintBrush *self);

/**
 * mypaint_brush_stroke_to:
 * @dtime: Time since last motion event, in seconds.
 * @viewzoom: Canvas zoom; 1.0 = 100% zoom. Zoom value v *must* be in range:
 * 0.0 < v < FLOAT_MAX (reasonable max is probably always below 100).
 *
 * Should be called once for each motion event.
 *
 *
 * Returns: non-0 if the stroke is finished or empty, else 0.
 */
int
mypaint_brush_stroke_to(MyPaintBrush *self, MyPaintSurface *surface, float x, float y,
                        float pressure, float xtilt, float ytilt, double dtime, float viewzoom,
                        float viewrotation, float barrel_rotation, gboolean linear);

/**
 * mypaint_brush_set_base_value:
 *
 * Set the base value of a brush setting.
 */
void
mypaint_brush_set_base_value(MyPaintBrush *self, MyPaintBrushSetting id, float value);

/**
 * mypaint_brush_get_base_value:
 *
 * Get the base value of a brush setting.
 */
float
mypaint_brush_get_base_value(MyPaintBrush *self, MyPaintBrushSetting id);

/**
 * mypaint_brush_is_constant:
 *
 * Returns TRUE if the brush has no dynamics for the given #MyPaintBrushSetting
 */
gboolean
mypaint_brush_is_constant(MyPaintBrush *self, MyPaintBrushSetting id);

/**
 * mypaint_brush_get_inputs_used_n:
 *
 * Returns how many inputs are used for the dynamics of a #MyPaintBrushSetting
 */
int
mypaint_brush_get_inputs_used_n(MyPaintBrush *self, MyPaintBrushSetting id);

/**
 * mypaint_brush_set_mapping_n:
 *
 * Set the number of points used for the dynamics mapping between a #MyPaintBrushInput and #MyPaintBrushSetting.
 */
void
mypaint_brush_set_mapping_n(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input, int n);

/**
 * mypaint_brush_get_mapping_n:
 *
 * Get the number of points used for the dynamics mapping between a #MyPaintBrushInput and #MyPaintBrushSetting.
 */
int
mypaint_brush_get_mapping_n(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input);

/**
 * mypaint_brush_set_mapping_point:
 *
 * Set a X,Y point of a dynamics mapping.
 * The index must be within the number of points set using mypaint_brush_set_mapping_n()
 */
void
mypaint_brush_set_mapping_point(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input, int index, float x, float y);

/**
 * mypaint_brush_get_mapping_point:
 * @x: (out): Location to return the X value
 * @y: (out): Location to return the Y value
 *
 * Get a X,Y point of a dynamics mapping.
 **/
void
mypaint_brush_get_mapping_point(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input, int index, float *x, float *y);

/**
 * mypaint_brush_get_state:
 *
 * Get an internal brush engine state.
 * Normally used for debugging, but can be used to implement record & replay functionality.
 **/
float
mypaint_brush_get_state(MyPaintBrush *self, MyPaintBrushState i);

/**
 * mypaint_brush_set_state:
 *
 * Set an internal brush engine state.
 * Normally used for debugging, but can be used to implement record & replay functionality.
 **/
void
mypaint_brush_set_state(MyPaintBrush *self, MyPaintBrushState i, float value);

/**
 * mypaint_brush_set_smudge_bucket_state: (skip)
 *
 * Set an internal smudge bucket state for the bucket of the given index.
 * Returns true if the state could be updated, false otherwise.
 * Setting the state can only fail if the bucket index lies outside the
 * capacity of the brush.
 *
 **/
gboolean
mypaint_brush_set_smudge_bucket_state(
    MyPaintBrush* self, int bucket_index,
    float r, float g, float b, float a,
    float prev_r, float prev_g, float prev_b, float prev_a,
    float prev_color_recentness);

/**
 * mypaint_brush_get_smudge_bucket_state: (skip)
 *
 * Retrieve the internal state for the smudge bucket of the given index.
 * If the state could be retrieved, populating the out variables, true is returned.
 * Getting the state can only fail if the bucket index lies outside the
 * capacity of the brush.
 *
 **/
gboolean
mypaint_brush_get_smudge_bucket_state(
    const MyPaintBrush* self, int bucket_index,
    float* r, float* g, float* b, float* a,
    float* prev_r, float* prev_g, float* prev_b, float* prev_a,
    float* prev_color_recentness);

/**
 * mypaint_brush_get_min_smudge_bucket_used: (skip)
 *
 * Get the lowest index of the indices of buckets that have been written to.
 * If no smudge bucket has been written to, -1 is returned.
 *
 */
int mypaint_brush_get_min_smudge_bucket_used(const MyPaintBrush* self);

/**
 * mypaint_brush_get_max_smudge_bucket_used: (skip)
 *
 * Get the largest index of the indices of buckets that have been written to.
 * If no smudge bucket has been written to, -1 is returned.
 *
 */
int mypaint_brush_get_max_smudge_bucket_used(const MyPaintBrush* self);

/**
 * mypaint_brush_get_total_stroke_painting_time:
 *
 * Return the total amount of painting time for the current stroke.
 */
double
mypaint_brush_get_total_stroke_painting_time(MyPaintBrush *self);

/**
 * mypaint_brush_set_print_inputs:
 *
 * Enable/Disable printing of brush engine inputs on stderr. Intended for debugging only.
 */
void
mypaint_brush_set_print_inputs(MyPaintBrush *self, gboolean enabled);

void
mypaint_brush_from_defaults(MyPaintBrush *self);


gboolean
mypaint_brush_from_string(MyPaintBrush *self, const char *string);


G_END_DECLS

#endif // MYPAINTBRUSH_H
