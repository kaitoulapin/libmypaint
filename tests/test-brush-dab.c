/* SPDX-License-Identifier: ISC */
/* SPDX-FileCopyrightText: 2026 libmypaint contributors */

#include <stddef.h>

#include "mypaint-brush.h"
#include "testutils.h"

typedef struct {
    MyPaintSurface surface;
    MyPaintBrush *brush;
    unsigned samples;
    unsigned dabs;
    gboolean angle_matches;
} ReentrantSurface;

static void
get_color(MyPaintSurface *surface, float x, float y, float radius,
          float *r, float *g, float *b, float *a, float paint)
{
    ReentrantSurface *self = (ReentrantSurface *)surface;
    *r = 0.3f;
    *g = 0.4f;
    *b = 0.5f;
    *a = 1.0f;
    ++self->samples;
    mypaint_brush_set_state(self->brush, MYPAINT_BRUSH_STATE_ACTUAL_ELLIPTICAL_DAB_ANGLE, -37.0f);
    mypaint_brush_set_base_value(self->brush, MYPAINT_BRUSH_SETTING_COLOR_H, 0.25f);
}

static int
draw_dab(MyPaintSurface *surface, float x, float y, float radius,
         float r, float g, float b, float opaque, float hardness,
         float softness, float eraser_alpha, float ratio, float angle,
         float lock_alpha, float colorize, float posterize, float posterize_num, float paint)
{
    ReentrantSurface *self = (ReentrantSurface *)surface;
    ++self->dabs;
    self->angle_matches &= angle == -37.0f;
    return TRUE;
}

static int
test_pickup_reenters_brush(void *user_data)
{
    MyPaintBrush *brush = mypaint_brush_new_with_buckets(2);
    if (!brush) return FALSE;
    ReentrantSurface surface = {
        .surface = {.get_color = get_color, .draw_dab = draw_dab},
        .brush = brush,
        .angle_matches = TRUE,
    };
    mypaint_brush_from_defaults(brush);
    mypaint_brush_set_base_value(brush, MYPAINT_BRUSH_SETTING_SMUDGE, 0.8f);
    mypaint_brush_set_base_value(brush, MYPAINT_BRUSH_SETTING_SMUDGE_LENGTH, 0.0f);
    mypaint_brush_set_base_value(brush, MYPAINT_BRUSH_SETTING_SMUDGE_LENGTH_LOG, 0.0f);

    mypaint_brush_stroke_to(brush, &surface.surface, 0, 0, 0.75f, 0, 0, 0.01, 1, 0, 0, FALSE);
    mypaint_brush_stroke_to(brush, &surface.surface, 12, 0, 0.75f, 0, 0, 0.01, 1, 0, 0, FALSE);
    mypaint_brush_stroke_to(brush, &surface.surface, 24, 0, 0.75f, 0, 0, 0.01, 1, 0, 0, FALSE);

    const gboolean passed = surface.samples > 0 && surface.samples == surface.dabs && surface.angle_matches;
    mypaint_brush_unref(brush);
    return expect_true(passed, "Draw callbacks use the angle set by the sampling callback");
}

static int
test_stroke_clock_and_reset(void *user_data)
{
    MyPaintBrush *brush = mypaint_brush_new();
    if (!brush) return FALSE;
    ReentrantSurface surface = {
        .surface = {.get_color = get_color, .draw_dab = draw_dab},
        .brush = brush,
        .angle_matches = TRUE,
    };
    mypaint_brush_from_defaults(brush);
    mypaint_brush_set_base_value(brush, MYPAINT_BRUSH_SETTING_DABS_PER_BASIC_RADIUS, 0.0f);
    mypaint_brush_set_base_value(brush, MYPAINT_BRUSH_SETTING_DABS_PER_ACTUAL_RADIUS, 0.0f);
    mypaint_brush_set_base_value(brush, MYPAINT_BRUSH_SETTING_DABS_PER_SECOND, 100.0f);

    const int split = mypaint_brush_stroke_to(
        brush, &surface.surface, 0, 0, 0.75f, 0, 0, 0.0625, 1, 0, 0, FALSE);
    int passed = split && !surface.dabs;
    mypaint_brush_stroke_to(brush, &surface.surface, 1, 0, 0.75f, 0, 0, 0.0625, 1, 0, 0, FALSE);
    mypaint_brush_stroke_to(brush, &surface.surface, 2, 0, 0.75f, 0, 0, 0.0625, 1, 0, 0, FALSE);
    passed &= surface.dabs > 0 && mypaint_brush_get_total_stroke_painting_time(brush) == 0.0625;

    mypaint_brush_new_stroke(brush);
    passed &= mypaint_brush_get_total_stroke_painting_time(brush) == 0.0;

    const unsigned dabs = surface.dabs;
    mypaint_brush_reset(brush);
    passed &= mypaint_brush_stroke_to(
        brush, &surface.surface, 3, 0, 0.75f, 0, 0, 0.125, 1, 0, 0, FALSE) != 0;
    passed &= surface.dabs == dabs && mypaint_brush_get_total_stroke_painting_time(brush) == 0.0;
    mypaint_brush_unref(brush);
    return expect_true(passed, "Stroke time tracks painting events and a queued reset draws no dab");
}

int
main(int argc, char **argv)
{
    TestCase test_cases[] = {
        {"/brush/dab/reentrant-pickup", test_pickup_reenters_brush, NULL},
        {"/brush/stroke/clock-and-reset", test_stroke_clock_and_reset, NULL},
    };
    return test_cases_run(argc, argv, test_cases, TEST_CASES_NUMBER(test_cases), 0);
}
