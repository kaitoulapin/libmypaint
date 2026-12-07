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

#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>

#include "mypaint-brush.h"

#if MYPAINT_CONFIG_USE_GLIB
#include "glib/mypaint-brush.h"
#endif

#if defined(__GNUC__) && !defined(_WIN32)
#define BRUSH_INTERNAL __attribute__((visibility("hidden")))
#else
#define BRUSH_INTERNAL
#endif

BRUSH_INTERNAL MyPaintBrush *mypaint_brush_alloc(size_t state_count, size_t setting_count,
                                                 size_t input_count, int bucket_count);
BRUSH_INTERNAL int mypaint_preset_load(MyPaintBrush *brush, const char *text, FILE *diagnostics);

#undef BRUSH_INTERNAL

#include "glib/mypaint-brush.c"

MyPaintBrush *
mypaint_brush_new(void)
{
    return mypaint_brush_new_with_buckets(0);
}

MyPaintBrush *
mypaint_brush_new_with_buckets(int num_smudge_buckets)
{
    return mypaint_brush_alloc(MYPAINT_BRUSH_STATES_COUNT, MYPAINT_BRUSH_SETTINGS_COUNT,
                               MYPAINT_BRUSH_INPUTS_COUNT, num_smudge_buckets);
}

gboolean
mypaint_brush_from_string(MyPaintBrush *brush, const char *text)
{
    return mypaint_preset_load(brush, text, stderr);
}
