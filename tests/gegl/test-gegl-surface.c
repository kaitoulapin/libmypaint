#ifdef HAVE_CONFIG_H
#include <config.h>
#endif
#include <stddef.h>
#include <stdio.h>

#include <mypaint-gegl-surface.h>
#include "mypaint-test-surface.h"

MyPaintSurface *
gegl_surface_factory(gpointer user_data)
{
    MyPaintGeglTiledSurface * surface = mypaint_gegl_tiled_surface_new();
    return (MyPaintSurface *)surface;
}

int
main(int argc, char **argv)
{
    babl_init();
    gegl_init(0, NULL);

#if MYPAINT_CONFIG_USE_GLIB
    MyPaintGeglTiledSurface *surface = mypaint_gegl_tiled_surface_new();
    GType type = mypaint_gegl_tiled_surface_get_type();
    MyPaintGeglTiledSurface *copy = g_boxed_copy(type, surface);
    mypaint_surface_unref(mypaint_gegl_tiled_surface_interface(surface));
    if (copy != surface || !mypaint_gegl_tiled_surface_get_buffer(copy)) {
        fputs("GEGL boxed copy did not retain the surface\n", stderr);
        return 1;
    }
    g_boxed_free(type, copy);
#endif

    int retval = mypaint_test_surface_run(argc, argv, gegl_surface_factory, "MyPaintGeglSurface", NULL);

    gegl_exit();
    return retval;
}

