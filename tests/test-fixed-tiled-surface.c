
#include <stddef.h>
#include <stdio.h>

#include "mypaint-fixed-tiled-surface.h"
#include "mypaint-test-surface.h"

MyPaintSurface *
fixed_surface_factory(gpointer user_data)
{
    MyPaintFixedTiledSurface * surface = mypaint_fixed_tiled_surface_new(1000, 1000);
    return (MyPaintSurface *)surface;
}

int
main(int argc, char **argv)
{
    MyPaintTiledSurface storage = {0};
    storage.num_bboxes_dirtied = 7;
    mypaint_tiled_surface_init(&storage, NULL, NULL);
    const int initialized = storage.num_bboxes_dirtied == 0 &&
                            storage.bboxes == storage.default_bboxes;
    mypaint_tiled_surface_destroy(&storage);
    if (!initialized) {
        fputs("Tiled surface did not initialize its dirty rectangles\n", stderr);
        return 1;
    }
    return mypaint_test_surface_run(argc, argv, fixed_surface_factory, "MyPaintFixedSurface", NULL);
}

