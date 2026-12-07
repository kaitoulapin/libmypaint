#include "mypaint-fixed-tiled-surface.h"

#include <stddef.h>

#if defined(__GNUC__) && !defined(_WIN32)
#define MYPAINT_INTERNAL __attribute__((visibility("hidden")))
#else
#define MYPAINT_INTERNAL
#endif

MYPAINT_INTERNAL
MyPaintFixedTiledSurface *mypaint_fixed_alloc(int width, int height);

MYPAINT_INTERNAL
void mypaint_fixed_drop(MyPaintFixedTiledSurface *surface);

MYPAINT_INTERNAL
void mypaint_fixed_tile_request_start(MyPaintTiledSurface *surface, MyPaintTileRequest *request);

MYPAINT_INTERNAL
void mypaint_fixed_tile_request_end(MyPaintTiledSurface *surface, MyPaintTileRequest *request);

void free_simple_tiledsurf(MyPaintSurface *surface);

MyPaintFixedTiledSurface *
mypaint_fixed_tiled_surface_new(int width, int height)
{
    MyPaintFixedTiledSurface *self = mypaint_fixed_alloc(width, height);
    if (self == NULL)
        return NULL;

    MyPaintTiledSurface *base = (MyPaintTiledSurface *)self;
    mypaint_tiled_surface_init(base, mypaint_fixed_tile_request_start, mypaint_fixed_tile_request_end);
    base->parent.destroy = free_simple_tiledsurf;
    base->parent.save_png = NULL;
    return self;
}

void free_simple_tiledsurf(MyPaintSurface *surface)
{
    mypaint_tiled_surface_destroy((MyPaintTiledSurface *)surface);
    mypaint_fixed_drop((MyPaintFixedTiledSurface *)surface);
}
