#include "config.h"
#include "mypaint-config.h"

#if MYPAINT_CONFIG_USE_GLIB

#include "mypaint-surface-boxed.h"

GType
mypaint_gegl_tiled_surface_get_type (void)
{
    static GType type = 0;

    if (!type) {
        type = g_boxed_type_register_static("MyPaintGeglTiledSurface",
                                            mypaint_boxed_surface_copy,
                                            mypaint_boxed_surface_free);
    }

    return type;
}

#endif
