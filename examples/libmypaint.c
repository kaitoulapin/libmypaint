/* To embed the brush engine, add the libmypaint sources to the include path
 * and link the Rust RNG object (rng-ffi.rs.o from xmake or rng-ffi.o from
 * Autotools) alongside the translation unit that includes this file. */

#include "helpers.c"
#include "brushmodes.c"
#include "fifo.c"
#include "operationqueue.c"
#include "write_ppm.c"
#include "tilemap.c"

#include "mypaint.c"
#include "mypaint-brush.c"
#include "mypaint-brush-settings.c"
#include "mypaint-fixed-tiled-surface.c"
#include "mypaint-matrix.c"
#include "mypaint-symmetry.c"
#include "mypaint-surface.c"
#include "mypaint-tiled-surface.c"
#include "mypaint-rectangle.c"
#include "mypaint-mapping.c"
