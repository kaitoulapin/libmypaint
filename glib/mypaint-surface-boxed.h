// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

#ifndef MYPAINT_SURFACE_BOXED_H
#define MYPAINT_SURFACE_BOXED_H

#include <glib-object.h>
#include "mypaint-surface.h"

static inline gpointer
mypaint_boxed_surface_copy(gpointer surface)
{
    mypaint_surface_ref(surface);
    return surface;
}

static inline void
mypaint_boxed_surface_free(gpointer surface)
{
    mypaint_surface_unref(surface);
}

#endif // MYPAINT_SURFACE_BOXED_H
