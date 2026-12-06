/* libmypaint - The MyPaint Brush Library
 * Copyright (C) 2007-2011 Martin Renold <martinxyz@gmx.ch>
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

#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <math.h>
#include <assert.h>

#if MYPAINT_CONFIG_USE_GLIB
#include <glib.h>
#include "glib/mypaint-brush.h"
#endif

#include "mypaint-brush.h"

#include "mypaint-brush-settings.h"
#include "helpers.h"

#include <json.h>

/* Named indices for the smudge bucket arrays */
enum {
  SMUDGE_R, SMUDGE_G, SMUDGE_B, SMUDGE_A,
  PREV_COL_R, PREV_COL_G, PREV_COL_B, PREV_COL_A,
  PREV_COL_RECENTNESS
};

typedef struct BrushState BrushState;

typedef struct {
    BrushState *owner;
    float *states;
} BrushDynamicsView;

typedef struct {
    float x, y;
} Offsets;

typedef struct {
    int first, last;
} BucketRange;

typedef struct {
    float pressure, declination, declination_x, declination_y, ascension, barrel_rotation;
} TabletInput;

typedef struct {
    float dx, dy;
    TabletInput input_delta;
    float seconds, dabs;
} StrokeStep;

#if defined(__GNUC__) && !defined(_WIN32)
#define BRUSH_INTERNAL __attribute__((visibility("hidden")))
#else
#define BRUSH_INTERNAL
#endif

BRUSH_INTERNAL BrushDynamicsView mypaint_dynamics_new(size_t state_count, size_t setting_count,
                                                     size_t input_count, int bucket_count);
BRUSH_INTERNAL void mypaint_dynamics_free(BrushState *dynamics);
BRUSH_INTERNAL void mypaint_dynamics_reset(BrushState *dynamics);
BRUSH_INTERNAL void mypaint_dynamics_base_changed(BrushState *dynamics, size_t setting, float value);
BRUSH_INTERNAL int mypaint_stroke_to(BrushState *owner, MyPaintSurface *surface,
                                     MyPaintSurfaceGetColorFunction get_color,
                                     const MyPaintSurfaceDrawDabFunction *draw,
                                     float x, float y, float pressure, float xtilt, float ytilt,
                                     double seconds, float zoom, float rotation,
                                     float barrel_rotation, int linear);
BRUSH_INTERNAL double mypaint_stroke_get_painting_time(const BrushState *owner);
BRUSH_INTERNAL void mypaint_stroke_set_print_inputs(BrushState *owner, int enabled);
BRUSH_INTERNAL void mypaint_stroke_request_reset(BrushState *owner);
BRUSH_INTERNAL void mypaint_stroke_start(BrushState *owner);
BRUSH_INTERNAL void mypaint_dynamics_update(BrushState *dynamics, const StrokeStep *step,
                                            float zoom, float rotation);
BRUSH_INTERNAL float mypaint_dynamics_count(BrushState *dynamics, float x, float y, float seconds);
BRUSH_INTERNAL void mypaint_dynamics_print_inputs(const float *inputs, float rotation, float dab_angle);

BRUSH_INTERNAL int mypaint_draw_brush_dab(BrushState *owner,
                                          MyPaintSurface *surface,
                                          MyPaintSurfaceGetColorFunction get_color,
                                          const MyPaintSurfaceDrawDabFunction *draw, int linear);
BRUSH_INTERNAL Offsets mypaint_brush_dab_offsets(const BrushState *owner, float base_radius, int flip);
BRUSH_INTERNAL float *mypaint_brush_dab_bucket(BrushState *owner);
BRUSH_INTERNAL float *mypaint_brush_dab_bucket_state(const BrushState *owner, int index);
BRUSH_INTERNAL BucketRange mypaint_brush_dab_bucket_range(const BrushState *owner);
BRUSH_INTERNAL int mypaint_brush_dab_update_smudge(const BrushState *owner, MyPaintSurface *surface,
                                                  MyPaintSurfaceGetColorFunction get_color,
                                                  float *bucket, float length, int x, int y,
                                                  float radius, float legacy, float paint);

BRUSH_INTERNAL float mypaint_brush_mapping_base(const BrushState *owner, size_t setting);
BRUSH_INTERNAL void mypaint_brush_mapping_set_n(BrushState *owner, size_t setting, size_t input, int len);
BRUSH_INTERNAL int mypaint_brush_mapping_get_n(const BrushState *owner, size_t setting, size_t input);
BRUSH_INTERNAL int mypaint_brush_mapping_input_count(const BrushState *owner, size_t setting);
BRUSH_INTERNAL void mypaint_brush_mapping_set_point(BrushState *owner, size_t setting, size_t input,
                                                    size_t index, float x, float y);
BRUSH_INTERNAL void mypaint_brush_mapping_get_point(const BrushState *owner, size_t setting, size_t input,
                                                    size_t index, float *x, float *y);

#undef BRUSH_INTERNAL

/* The Brush class stores two things:
   b) settings: constant during a stroke (eg. size, spacing, dynamics, color selected by the user)
   a) states: modified during a stroke (eg. speed, smudge colors, time/distance to next dab, position filter states)

   FIXME: Actually those are two orthogonal things. Should separate them:
          a) brush settings class that is saved/loaded/selected  (without states)
          b) brush core class to draw the dabs (using an instance of the above)

   In python, there are two kinds of instances from this: a "global
   brush" which does the cursor tracking, and the "brushlist" where
   the states are ignored. When a brush is selected, its settings are
   copied into the global one, leaving the state intact.
 */


/**
  * MyPaintBrush:
  *
  * The MyPaint brush engine class.
  */
struct MyPaintBrush {

    /* Rust owns the stroke, RNG and simulation. The state view is for C APIs. */
    BrushDynamicsView dynamics;
    json_object *brush_json;
    int refcount;
};

/* Macros for accessing states and base settings
   Although macros are never nice, simple file-local macros are warranted
   here since it massively improves code readability.
*/
#define STATE(self, state_name) ((self)->dynamics.states[MYPAINT_BRUSH_STATE_##state_name])
#define BASEVAL(self, setting_name) (mypaint_brush_mapping_base((self)->dynamics.owner, MYPAINT_BRUSH_SETTING_##setting_name))

#include "glib/mypaint-brush.c"

void
brush_reset(MyPaintBrush *self)
{
    mypaint_dynamics_reset(self->dynamics.owner);
}

/**
  * mypaint_brush_new:
  *
  * Create a new MyPaint brush engine instance.
  * Initial reference count is 1. Release references using mypaint_brush_unref()
  */
MyPaintBrush *
mypaint_brush_new(void)
{
  return mypaint_brush_new_with_buckets(0);
}

/**
  * mypaint_brush_new_with_buckets:
  *
  * Create a new MyPaint brush engine instance with smudge bucket support.
  * MyPaint 2.0 supports up to 255 buckets per brush.
  * Initial reference count is 1. Release references using mypaint_brush_unref()
  */
MyPaintBrush *
mypaint_brush_new_with_buckets(int num_smudge_buckets)
{
    MyPaintBrush *self = (MyPaintBrush *)malloc(sizeof(MyPaintBrush));

    if (!self) {
      return NULL;
    }

    self->dynamics = mypaint_dynamics_new(MYPAINT_BRUSH_STATES_COUNT, MYPAINT_BRUSH_SETTINGS_COUNT,
                                         MYPAINT_BRUSH_INPUTS_COUNT, num_smudge_buckets);
    if (!self->dynamics.owner) {
      free(self);
      return NULL;
    }

    self->refcount = 1;
    brush_reset(self);
    self->brush_json = json_object_new_object();

    return self;
}

void
brush_free(MyPaintBrush *self)
{
    if (self->brush_json) {
        json_object_put(self->brush_json);
    }

    mypaint_dynamics_free(self->dynamics.owner);
    free(self);
}

/**
  * mypaint_brush_unref: (skip)
  *
  * Decrease the reference count. Will be freed when it hits 0.
  */
void
mypaint_brush_unref(MyPaintBrush *self)
{
    self->refcount--;
    if (self->refcount == 0) {
        brush_free(self);
    }
}
/**
  * mypaint_brush_ref: (skip)
  *
  * Increase the reference count.
  */
void
mypaint_brush_ref(MyPaintBrush *self)
{
    self->refcount++;
}

/**
  * mypaint_brush_get_total_stroke_painting_time:
  *
  * Return the total amount of painting time for the current stroke.
  */
double
mypaint_brush_get_total_stroke_painting_time(MyPaintBrush *self)
{
    return mypaint_stroke_get_painting_time(self->dynamics.owner);
}

/**
  * mypaint_brush_set_print_inputs:
  *
  * Enable/Disable printing of brush engine inputs on stderr. Intended for debugging only.
  */
void
mypaint_brush_set_print_inputs(MyPaintBrush *self, gboolean enabled)
{
    mypaint_stroke_set_print_inputs(self->dynamics.owner, enabled);
}

/**
  * mypaint_brush_reset:
  *
  * Reset the current brush engine state.
  * Used when the next mypaint_brush_stroke_to() call is not related to the current state.
  * Note that the reset request is queued and changes in state will only happen on next stroke_to()
  */
void
mypaint_brush_reset(MyPaintBrush *self)
{
    mypaint_stroke_request_reset(self->dynamics.owner);
}

/**
  * mypaint_brush_new_stroke:
  *
  * Start a new stroke.
  */
void
mypaint_brush_new_stroke(MyPaintBrush *self)
{
    mypaint_stroke_start(self->dynamics.owner);
}

/**
  * mypaint_brush_set_base_value:
  *
  * Set the base value of a brush setting.
  */
void
mypaint_brush_set_base_value(MyPaintBrush *self, MyPaintBrushSetting id, float value)
{
    assert (id < MYPAINT_BRUSH_SETTINGS_COUNT);
    mypaint_dynamics_base_changed(self->dynamics.owner, id, value);
}

/**
  * mypaint_brush_get_base_value:
  *
  * Get the base value of a brush setting.
  */
float
mypaint_brush_get_base_value(MyPaintBrush *self, MyPaintBrushSetting id)
{
    assert (id < MYPAINT_BRUSH_SETTINGS_COUNT);
    return mypaint_brush_mapping_base(self->dynamics.owner, id);
}

/**
  * mypaint_brush_set_mapping_n:
  *
  * Set the number of points used for the dynamics mapping between a #MyPaintBrushInput and #MyPaintBrushSetting.
  */
void
mypaint_brush_set_mapping_n(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input, int n)
{
    assert (id < MYPAINT_BRUSH_SETTINGS_COUNT);
    mypaint_brush_mapping_set_n(self->dynamics.owner, id, input, n);
}

/**
  * mypaint_brush_get_mapping_n:
  *
  * Get the number of points used for the dynamics mapping between a #MyPaintBrushInput and #MyPaintBrushSetting.
  */
int
mypaint_brush_get_mapping_n(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input)
{
    return mypaint_brush_mapping_get_n(self->dynamics.owner, id, input);
}

/**
  * mypaint_brush_is_constant:
  *
  * Returns TRUE if the brush has no dynamics for the given #MyPaintBrushSetting
  */
gboolean
mypaint_brush_is_constant(MyPaintBrush *self, MyPaintBrushSetting id)
{
    assert (id < MYPAINT_BRUSH_SETTINGS_COUNT);
    return mypaint_brush_mapping_input_count(self->dynamics.owner, id) == 0;
}

/**
  * mypaint_brush_get_inputs_used_n:
  *
  * Returns how many inputs are used for the dynamics of a #MyPaintBrushSetting
  */
int
mypaint_brush_get_inputs_used_n(MyPaintBrush *self, MyPaintBrushSetting id)
{
    assert (id < MYPAINT_BRUSH_SETTINGS_COUNT);
    return mypaint_brush_mapping_input_count(self->dynamics.owner, id);
}

/**
  * mypaint_brush_set_mapping_point:
  *
  * Set a X,Y point of a dynamics mapping.
  * The index must be within the number of points set using mypaint_brush_set_mapping_n()
  */
void
mypaint_brush_set_mapping_point(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input, int index, float x, float y)
{
    assert (id < MYPAINT_BRUSH_SETTINGS_COUNT);
    mypaint_brush_mapping_set_point(self->dynamics.owner, id, input, index, x, y);
}

/**
 * mypaint_brush_get_mapping_point:
 * @x: (out): Location to return the X value
 * @y: (out): Location to return the Y value
 *
 * Get a X,Y point of a dynamics mapping.
 **/
void
mypaint_brush_get_mapping_point(MyPaintBrush *self, MyPaintBrushSetting id, MyPaintBrushInput input, int index, float *x, float *y)
{
    assert (id < MYPAINT_BRUSH_SETTINGS_COUNT);
    mypaint_brush_mapping_get_point(self->dynamics.owner, id, input, index, x, y);
}

/**
 * mypaint_brush_get_state:
 *
 * Get an internal brush engine state.
 * Normally used for debugging, but can be used to implement record & replay functionality.
 **/
float
mypaint_brush_get_state(MyPaintBrush *self, MyPaintBrushState i)
{
    assert (i < MYPAINT_BRUSH_STATES_COUNT);
    return self->dynamics.states[i];
}

/**
 * mypaint_brush_set_state:
 *
 * Set an internal brush engine state.
 * Normally used for debugging, but can be used to implement record & replay functionality.
 **/
void
mypaint_brush_set_state(MyPaintBrush *self, MyPaintBrushState i, float value)
{
    assert (i < MYPAINT_BRUSH_STATES_COUNT);
    self->dynamics.states[i] = value;
}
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
    float prev_color_recentness)
{
  float *bucket = mypaint_brush_dab_bucket_state(self->dynamics.owner, bucket_index);
  if (bucket) {
    bucket[SMUDGE_R] = r;
    bucket[SMUDGE_G] = g;
    bucket[SMUDGE_B] = b;
    bucket[SMUDGE_A] = a;
    bucket[PREV_COL_R] = prev_r;
    bucket[PREV_COL_G] = prev_g;
    bucket[PREV_COL_B] = prev_b;
    bucket[PREV_COL_A] = prev_a;
    bucket[PREV_COL_RECENTNESS] = prev_color_recentness;
    return TRUE;
  }
  return FALSE;
}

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
    float* prev_color_recentness)
{
  float *bucket = mypaint_brush_dab_bucket_state(self->dynamics.owner, bucket_index);
  if (bucket) {
    *r = bucket[SMUDGE_R];
    *g = bucket[SMUDGE_G];
    *b = bucket[SMUDGE_B];
    *a = bucket[SMUDGE_A];
    *prev_r = bucket[PREV_COL_R];
    *prev_g = bucket[PREV_COL_G];
    *prev_b = bucket[PREV_COL_B];
    *prev_a = bucket[PREV_COL_A];
    *prev_color_recentness = bucket[PREV_COL_RECENTNESS];
    return TRUE;
  }
  return FALSE;
}

/**
 * mypaint_brush_get_min_smudge_bucket_used: (skip)
 *
 * Get the lowest index of the indices of buckets that have been written to.
 * If no smudge bucket has been written to, -1 is returned.
 *
 */
int mypaint_brush_get_min_smudge_bucket_used(const MyPaintBrush* self)
{
  return mypaint_brush_dab_bucket_range(self->dynamics.owner).first;
}

/**
 * mypaint_brush_get_max_smudge_bucket_used: (skip)
 *
 * Get the largest index of the indices of buckets that have been written to.
 * If no smudge bucket has been written to, -1 is returned.
 *
 */
int mypaint_brush_get_max_smudge_bucket_used(const MyPaintBrush* self)
{
  return mypaint_brush_dab_bucket_range(self->dynamics.owner).last;
}

  // returns the fraction still left after t seconds
  float exp_decay (float T_const, float t)
  {
    if (T_const <= 0.001) {
      return 0.0;
    }

    const float arg = -t / T_const;
    return expf(arg);
  }

  void settings_base_values_have_changed (MyPaintBrush *self)
  {
    mypaint_dynamics_base_changed(self->dynamics.owner, MYPAINT_BRUSH_SETTING_SPEED1_GAMMA,
                                BASEVAL(self, SPEED1_GAMMA));
    mypaint_dynamics_base_changed(self->dynamics.owner, MYPAINT_BRUSH_SETTING_SPEED2_GAMMA,
                                BASEVAL(self, SPEED2_GAMMA));
  }

Offsets
directional_offsets(const MyPaintBrush *self, float base_radius, int brush_flip)
{
    return mypaint_brush_dab_offsets(self->dynamics.owner, base_radius, brush_flip);
}

void print_inputs(MyPaintBrush *self, float *inputs)
{
    mypaint_dynamics_print_inputs(inputs, STATE(self, VIEWROTATION),
                                 STATE(self, ACTUAL_ELLIPTICAL_DAB_ANGLE));
}

// Step amounts describe the motion between the current position and the next dab or event.
void update_states_and_setting_values(MyPaintBrush *self, float step_ddab, float step_dx, float step_dy,
                                      float step_dpressure, float step_declination, float step_ascension,
                                      float step_dtime, float step_viewzoom, float step_viewrotation,
                                      float step_declinationx, float step_declinationy, float step_barrel_rotation)
{
    const StrokeStep step = {
        step_dx, step_dy,
        {step_dpressure, step_declination, step_declinationx, step_declinationy,
         step_ascension, step_barrel_rotation},
        step_dtime, step_ddab,
    };
    mypaint_dynamics_update(self->dynamics.owner, &step, step_viewzoom, step_viewrotation);
}

float *fetch_smudge_bucket(MyPaintBrush *self)
{
    return mypaint_brush_dab_bucket(self->dynamics.owner);
}

gboolean
update_smudge_color(const MyPaintBrush *self, MyPaintSurface *surface, float *bucket, float length,
                    int px, int py, float radius, float legacy, float paint)
{
    return mypaint_brush_dab_update_smudge(self->dynamics.owner, surface,
                                          mypaint_surface_get_color, bucket, length,
                                          px, py, radius, legacy, paint);
}

gboolean
prepare_and_draw_dab(MyPaintBrush *self, MyPaintSurface *surface, gboolean linear)
{
    return mypaint_draw_brush_dab(self->dynamics.owner, surface,
                                  mypaint_surface_get_color, &surface->draw_dab, linear);
}

  // How many dabs will be drawn between the current and the next (x, y, +dt) position?
  float count_dabs_to (MyPaintBrush *self, float x, float y, float dt)
  {
    return mypaint_dynamics_count(self->dynamics.owner, x, y, dt);
  }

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
  int mypaint_brush_stroke_to (MyPaintBrush *self, MyPaintSurface *surface,
                                float x, float y, float pressure,
                               float xtilt, float ytilt, double dtime, float viewzoom, float viewrotation, float barrel_rotation, gboolean linear)
  {
    return mypaint_stroke_to(self->dynamics.owner, surface, mypaint_surface_get_color,
                             &surface->draw_dab, x, y, pressure, xtilt, ytilt, dtime,
                             viewzoom, viewrotation, barrel_rotation, linear);
  }

// Compat wrapper, for supporting libjson
static gboolean
obj_get(json_object *self, const gchar *key, json_object **obj_out) {
#if JSON_C_MINOR_VERSION >= 10
    return json_object_object_get_ex(self, key, obj_out)
        && (obj_out ? (*obj_out != NULL) : TRUE);
#else
    json_object *o = json_object_object_get(self, key);
    if (obj_out) {
        *obj_out = o;
    }
    return (o != NULL);
#endif
}

static gboolean
update_brush_setting_from_json_object(MyPaintBrush *self,
                                      char *setting_name,
                                      json_object *setting_obj)
{
    MyPaintBrushSetting setting_id = mypaint_brush_setting_from_cname(setting_name);

    if (setting_id >= MYPAINT_BRUSH_SETTINGS_COUNT) {
        fprintf(stderr, "Warning: Unknown setting_id: %d for setting: %s\n",
                setting_id, setting_name);
        return FALSE;
    }

    if (!json_object_is_type(setting_obj, json_type_object)) {
        fprintf(stderr, "Warning: Wrong type for setting: %s\n", setting_name);
        return FALSE;
    }

    // Base value
    json_object *base_value_obj = NULL;
    if (! obj_get(setting_obj, "base_value", &base_value_obj)) {
        fprintf(stderr, "Warning: No 'base_value' field for setting: %s\n", setting_name);
        return FALSE;
    }
    const double base_value = json_object_get_double(base_value_obj);
    mypaint_brush_set_base_value(self, setting_id, base_value);

    // Inputs
    json_object *inputs = NULL;
    if (! obj_get(setting_obj, "inputs", &inputs)) {
        fprintf(stderr, "Warning: No 'inputs' field for setting: %s\n", setting_name);
        return FALSE;
    }
    json_object_object_foreach(inputs, input_name, input_obj) {
        MyPaintBrushInput input_id = mypaint_brush_input_from_cname(input_name);

        if (!json_object_is_type(input_obj, json_type_array)) {
            fprintf(stderr, "Warning: Wrong inputs type for setting: %s\n", setting_name);
            return FALSE;
        }

        if (input_id >= MYPAINT_BRUSH_INPUTS_COUNT) {
            fprintf(stderr, "Warning: Unknown input_id: %d for input: %s\n",
                    input_id, input_name);
            return FALSE;
        }

        const size_t number_of_mapping_points = json_object_array_length(input_obj);
        if (number_of_mapping_points == 1 || number_of_mapping_points > 64) {
            fprintf(stderr, "Warning: Invalid mapping point count for input %s\n", input_name);
            return FALSE;
        }

        mypaint_brush_set_mapping_n(self, setting_id, input_id, number_of_mapping_points);

        for (size_t i = 0; i < number_of_mapping_points; ++i) {
            json_object *mapping_point = json_object_array_get_idx(input_obj, i);

            json_object *x_obj = json_object_array_get_idx(mapping_point, 0);
            const float x = json_object_get_double(x_obj);
            json_object *y_obj = json_object_array_get_idx(mapping_point, 1);
            const float y = json_object_get_double(y_obj);

            mypaint_brush_set_mapping_point(self, setting_id, input_id, i, x, y);
        }
    }

    return TRUE;
}

static gboolean
update_brush_from_json_object(MyPaintBrush *self)
{
    // Check version
    json_object *version_object = NULL;
    if (! obj_get(self->brush_json, "version", &version_object)) {
        fprintf(stderr, "Error: No 'version' field for brush\n");
        return FALSE;
    }
    const int version = json_object_get_int(version_object);
    if (version != 3) {
        fprintf(stderr, "Error: Unsupported brush setting version: %d\n", version);
        return FALSE;
    }

    // Set settings
    json_object *settings = NULL;
    if (! obj_get(self->brush_json, "settings", &settings)) {
        fprintf(stderr, "Error: No 'settings' field for brush\n");
        return FALSE;
    }

    gboolean updated_any = FALSE;
    json_object_object_foreach(settings, setting_name, setting_obj) {
      updated_any |= update_brush_setting_from_json_object(self, setting_name, setting_obj);
    }
    return updated_any;
}

gboolean
mypaint_brush_from_string(MyPaintBrush *self, const char *string)
{
    json_object *brush_json = NULL;

    if (self->brush_json) {
        // Free
        json_object_put(self->brush_json);
        self->brush_json = NULL;
    }
    if (string) {
        brush_json = json_tokener_parse(string);
    }

    if (brush_json) {
        self->brush_json = brush_json;
        return update_brush_from_json_object(self);
    }
    else {
        self->brush_json = json_object_new_object();
        return FALSE;
    }
}


void
mypaint_brush_from_defaults(MyPaintBrush *self) {
    for (int s = 0; s < MYPAINT_BRUSH_SETTINGS_COUNT; s++) {
        for (int i = 0; i < MYPAINT_BRUSH_INPUTS_COUNT; i++) {
            mypaint_brush_set_mapping_n(self, s, i, 0);
        }

        const float def = mypaint_brush_setting_info(s)->def;
        mypaint_brush_set_base_value(self, s, def);
    }

    mypaint_brush_set_mapping_n(self, MYPAINT_BRUSH_SETTING_OPAQUE_MULTIPLY, MYPAINT_BRUSH_INPUT_PRESSURE, 2);
    mypaint_brush_set_mapping_point(self, MYPAINT_BRUSH_SETTING_OPAQUE_MULTIPLY, MYPAINT_BRUSH_INPUT_PRESSURE, 0, 0.0, 0.0);
    mypaint_brush_set_mapping_point(self, MYPAINT_BRUSH_SETTING_OPAQUE_MULTIPLY, MYPAINT_BRUSH_INPUT_PRESSURE, 1, 1.0, 1.0);
}
