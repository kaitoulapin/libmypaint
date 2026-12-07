#include <config.h>

#if MYPAINT_CONFIG_USE_GLIB

#include <stdlib.h>
#include "../mypaint-brush.h"
#include "mypaint-brush.h"
#include "mypaint-surface-boxed.h"

static gpointer
copy_brush(gpointer brush)
{
    mypaint_brush_ref(brush);
    return brush;
}

static void
free_brush(gpointer brush)
{
    mypaint_brush_unref(brush);
}

GType
mypaint_brush_get_type (void)
{
    static GType type = 0;

    if (!type) {
        type = g_boxed_type_register_static("MyPaintBrush", copy_brush, free_brush);
    }

    return type;
}

GType
mypaint_surface_get_type (void)
{
    static GType type = 0;

    if (!type) {
        type = g_boxed_type_register_static("MyPaintSurface",
                                            mypaint_boxed_surface_copy,
                                            mypaint_boxed_surface_free);
    }

    return type;
}

GType
mypaint_fixed_tiled_surface_get_type (void)
{
    static GType type = 0;

    if (!type) {
        type = g_boxed_type_register_static("MyPaintFixedTiledSurface",
                                            mypaint_boxed_surface_copy,
                                            mypaint_boxed_surface_free);
    }

    return type;
}

static gpointer
copy_rectangle(gpointer rectangle)
{
    return mypaint_rectangle_copy(rectangle);
}

GType
mypaint_rectangle_get_type(void)
{
    static GType type = 0;

    if (!type) {
        type = g_boxed_type_register_static("MyPaintRectangle",
                                            copy_rectangle,
                                            free);
    }

    return type;
}

#endif
