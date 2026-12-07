// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

#ifdef HAVE_CONFIG_H
#include <config.h>
#endif
#include "mypaint-fixed-tiled-surface.h"
#if MYPAINT_CONFIG_USE_GLIB
#include "glib/mypaint-brush.h"
#endif

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(condition) do {                                           \
    if (!(condition)) {                                                 \
        fprintf(stderr, "line %d: %s failed\n", __LINE__, #condition);   \
        exit(1);                                                        \
    }                                                                   \
} while (0)

typedef struct {
    MyPaintSurface base;
    int began, drew, picked, ended, saved, destroyed;
} TestSurface;

static void begin(MyPaintSurface *surface)
{
    ++((TestSurface *)surface)->began;
}

static void end(MyPaintSurface *surface, MyPaintRectangles *roi)
{
    ++((TestSurface *)surface)->ended;
    if (roi) {
        CHECK(roi->num_rectangles == 2);
        roi->rectangles[0] = (MyPaintRectangle){1, 2, 3, 4};
        roi->num_rectangles = 1;
    }
}

static void destroy(MyPaintSurface *surface)
{
    ++((TestSurface *)surface)->destroyed;
}

static void save(MyPaintSurface *surface, const char *path, int x, int y, int w, int h)
{
    CHECK(strcmp(path, "surface.png") == 0 && x == -2 && y == 3 && w == 8 && h == 9);
    ++((TestSurface *)surface)->saved;
}

static int draw(MyPaintSurface *surface, float x, float y, float radius, float r, float g,
                float b, float opaque, float hardness, float softness, float eraser_alpha,
                float ratio, float angle, float lock_alpha, float colorize, float posterize,
                float levels, float paint)
{
    const float args[] = {x, y, radius, r, g, b, opaque, hardness, softness, eraser_alpha,
                          ratio, angle, lock_alpha, colorize, posterize, levels, paint};
    for (unsigned i = 0; i < sizeof args / sizeof args[0]; ++i)
        CHECK(args[i] == i + 1);
    ++((TestSurface *)surface)->drew;
    return -3;
}

static void color(MyPaintSurface *surface, float x, float y, float radius,
                  float *r, float *g, float *b, float *a, float paint)
{
    CHECK(x == -2 && y == 3 && radius == 4);
    ++((TestSurface *)surface)->picked;
    mypaint_surface_ref(surface);
    mypaint_surface_unref(surface);
    *r = 0.25f;
    *g = 0.5f;
    *b = 0.75f;
    *a = 0.5f * paint;
}

static void test_subclass(void)
{
    TestSurface object = {.base = {.draw_dab = draw, .get_color = color,
                                    .end_atomic = end, .destroy = destroy}};
    MyPaintSurface *surface = &object.base;
    mypaint_surface_init(surface);
    mypaint_surface_begin_atomic(surface);
    mypaint_surface_save_png(surface, NULL, 0, 0, 0, 0);
    CHECK(object.began == 0 && object.saved == 0 && surface->refcount == 1);
    surface->begin_atomic = begin;
    surface->save_png = save;
    mypaint_surface_begin_atomic(surface);
    mypaint_surface_save_png(surface, "surface.png", -2, 3, 8, 9);
    CHECK(object.began == 1 && object.saved == 1);
    CHECK(mypaint_surface_draw_dab(surface, 1, 2, 3, 4, 5, 6, 7, 8, 9,
                                  10, 11, 12, 13, 14, 15, 16, 17) == -3);
    float pixel[4];
    mypaint_surface_get_color(surface, -2, 3, 4, &pixel[0], &pixel[1], &pixel[2], &pixel[3], 0.5f);
    CHECK(pixel[0] == 0.25f && pixel[1] == 0.5f && pixel[2] == 0.75f && pixel[3] == 0.25f);
    CHECK(mypaint_surface_get_alpha(surface, -2, 3, 4) == 0.5f);
    CHECK(object.drew == 1 && object.picked == 2 && surface->refcount == 1);
    MyPaintRectangle boxes[2] = {{0}, {8, 7, 6, 5}};
    MyPaintRectangles roi = {2, boxes};
    mypaint_surface_end_atomic(surface, &roi);
    mypaint_surface_end_atomic(surface, NULL);
    CHECK(object.ended == 2 && roi.num_rectangles == 1);
    CHECK(boxes[0].width == 3 && boxes[1].width == 6);
#if MYPAINT_CONFIG_USE_GLIB
    GType type = mypaint_surface_get_type();
    MyPaintSurface *copy = g_boxed_copy(type, surface);
    CHECK(copy == surface);
    mypaint_surface_unref(surface);
    CHECK(object.destroyed == 0 && copy->refcount == 1);
    g_boxed_free(type, copy);
#else
    mypaint_surface_unref(surface);
#endif
    CHECK(object.destroyed == 1);
}

typedef struct {
    MyPaintTiledSurface base;
    MyPaintTileRequest *active;
    unsigned started, ended, destroyed;
    guint16 tile[MYPAINT_TILE_SIZE * MYPAINT_TILE_SIZE * 4];
} TestTiledSurface;

static void start_tile(MyPaintTiledSurface *surface, MyPaintTileRequest *request)
{
    TestTiledSurface *object = (TestTiledSurface *)surface;
    CHECK(!object->active && !request->context && !request->buffer);
    object->active = request;
    request->context = object;
    request->buffer = object->tile;
    ++object->started;
    mypaint_surface_ref(&surface->parent);
    mypaint_surface_unref(&surface->parent);
}

static void end_tile(MyPaintTiledSurface *surface, MyPaintTileRequest *request)
{
    TestTiledSurface *object = (TestTiledSurface *)surface;
    CHECK(object->active == request && request->context == object);
    CHECK(request->buffer == object->tile);
    object->active = NULL;
    ++object->ended;
}

static void destroy_tiled_surface(MyPaintSurface *surface)
{
    TestTiledSurface *object = (TestTiledSurface *)surface;
    CHECK(!object->active);
    mypaint_tiled_surface_destroy(&object->base);
    ++object->destroyed;
}

static void test_tiled_subclass(void)
{
    TestTiledSurface object = {0};
    MyPaintTiledSurface *tiled = &object.base;
    MyPaintSurface *surface = &tiled->parent;
    surface->destroy = destroy_tiled_surface;
    surface->save_png = save;
    tiled->threadsafe_tile_requests = 1;
    mypaint_tiled_surface_init(tiled, start_tile, end_tile);
    CHECK(surface->refcount == 1 && surface->destroy == destroy_tiled_surface);
    CHECK(surface->save_png == save && !tiled->threadsafe_tile_requests);
    CHECK(tiled->tile_size == MYPAINT_TILE_SIZE && tiled->operation_queue);
    CHECK(tiled->bboxes == tiled->default_bboxes && tiled->num_bboxes == NUM_BBOXES_DEFAULT);

    MyPaintTileRequest request;
    mypaint_tile_request_init(&request, 2, -3, 4, 7);
    CHECK(request.mipmap_level == 2 && request.tx == -3 && request.ty == 4 && request.readonly == 7);
    CHECK(!request.buffer && !request.context && (request.thread_id == -1 || request.thread_id == 0));
    mypaint_tiled_surface_tile_request_start(tiled, &request);
    mypaint_tiled_surface_tile_request_end(tiled, &request);
    CHECK(object.started == 1 && object.ended == 1);

    mypaint_surface_begin_atomic(surface);
    CHECK(mypaint_surface_draw_dab(surface, 18, 22, 2, 0.5f, 0.25f, 0.75f,
                                  1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0));
    MyPaintRectangle box;
    MyPaintRectangles roi = {1, &box};
    mypaint_surface_end_atomic(surface, &roi);
    CHECK(object.started == 2 && object.ended == 2 && roi.num_rectangles == 1);
    CHECK(object.tile[(22 * MYPAINT_TILE_SIZE + 18) * 4 + 3] > 0);
    CHECK(mypaint_surface_get_alpha(surface, 18, 22, 1) > 0);
    CHECK(object.started == object.ended && object.started > 2);
    mypaint_surface_unref(surface);
    CHECK(object.destroyed == 1);
}

static void test_rectangles(void)
{
    MyPaintRectangle rect;
    rect.width = 0;
    mypaint_rectangle_expand_to_include_point(&rect, 5, -8);
    CHECK(rect.x == 5 && rect.y == -8 && rect.width == 1 && rect.height == 1);
    MyPaintRectangle empty = {3, -10, 0, 0};
    mypaint_rectangle_expand_to_include_rect(&rect, &empty);
    mypaint_rectangle_expand_to_include_rect(&rect, &rect);
    CHECK(rect.x == 2 && rect.y == -11 && rect.width == 4 && rect.height == 4);
    MyPaintRectangle *copy = mypaint_rectangle_copy(&rect);
    CHECK(copy && copy != &rect && copy->x == 2 && copy->height == 4);
    free(copy);
}

int main(void)
{
    test_subclass();
    test_tiled_subclass();
    test_rectangles();
    MyPaintFixedTiledSurface *fixed = mypaint_fixed_tiled_surface_new(5, 7);
    CHECK(fixed);
    MyPaintSurface *base = mypaint_fixed_tiled_surface_interface(fixed);
    mypaint_surface_save_png(base, NULL, 0, 0, 0, 0);
#if MYPAINT_CONFIG_USE_GLIB
    GType type = mypaint_fixed_tiled_surface_get_type();
    MyPaintFixedTiledSurface *copy = g_boxed_copy(type, fixed);
    CHECK(copy == fixed);
    mypaint_surface_unref(base);
    CHECK(mypaint_fixed_tiled_surface_get_width(copy) == 5);
    g_boxed_free(type, copy);
#else
    mypaint_surface_unref(base);
#endif
    return 0;
}
