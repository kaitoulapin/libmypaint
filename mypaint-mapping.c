/* libmypaint - The MyPaint Brush Library
 * Copyright (C) 2007-2008 Martin Renold <martinxyz@gmx.ch>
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

#ifndef MAPPING_C
#define MAPPING_C

#include <config.h>

#include <stdlib.h>
#include <assert.h>

#if MYPAINT_CONFIG_USE_GLIB
#include <glib.h>
#endif

#include "mypaint-mapping.h"

#include "helpers.h"

// User-defined mappings (the curves you can edit in the brush settings).
// The Rust evaluator borrows these layouts via rust/src/ffi/mapping.rs.

typedef struct {
  // a set of control points (stepwise linear)
  float xvalues[64];
  float yvalues[64];
} ControlPoints;

struct MyPaintMapping {
    float base_value;

    int inputs;
    ControlPoints * pointsList; // one for each input
    int inputs_used; // optimization
    int * pointCounts; // stored together after pointsList in the same allocation

};


MyPaintMapping *
mypaint_mapping_new(int inputs_)
{
    MyPaintMapping *self = (MyPaintMapping *)malloc(sizeof(MyPaintMapping));

    self->inputs = inputs_;
    self->pointsList = malloc((sizeof(ControlPoints) + sizeof(int)) * self->inputs);
    self->pointCounts = self->inputs > 0 ? (int *)(self->pointsList + self->inputs) : NULL;
    for (int i = 0; i < self->inputs; i++) self->pointCounts[i] = 0;

    self->inputs_used = 0;
    self->base_value = 0;

    return self;
}

void
mypaint_mapping_free(MyPaintMapping *self)
{
    free(self->pointsList);
    free(self);
}

float mypaint_mapping_get_base_value(MyPaintMapping *self)
{
    return self->base_value;
}

void mypaint_mapping_set_base_value(MyPaintMapping *self, float value)
{
    self->base_value = value;
}

void mypaint_mapping_set_n (MyPaintMapping * self, int input, int n)
{
    assert (input >= 0 && input < self->inputs);
    assert (n >= 0 && n <= 64);
    assert (n != 1); // cannot build a linear mapping with only one point
    int *count = &self->pointCounts[input];

    self->inputs_used += (n != 0) - (*count != 0);
    assert(self->inputs_used >= 0);
    assert(self->inputs_used <= self->inputs);

    *count = n;
}


int mypaint_mapping_get_n (MyPaintMapping * self, int input)
{
    assert (input >= 0 && input < self->inputs);
    return self->pointCounts[input];
}

void mypaint_mapping_set_point (MyPaintMapping * self, int input, int index, float x, float y)
{
    assert (input >= 0 && input < self->inputs);
    assert (index >= 0 && index < 64);
    ControlPoints * p = self->pointsList + input;
    assert (index < self->pointCounts[input]);

    if (index > 0) {
      assert (x >= p->xvalues[index-1]);
    }

    p->xvalues[index] = x;
    p->yvalues[index] = y;
}

void mypaint_mapping_get_point (MyPaintMapping * self, int input, int index, float *x, float *y)
{
    assert (input >= 0 && input < self->inputs);
    assert (index >= 0 && index < 64);
    ControlPoints * p = self->pointsList + input;
    assert (index < self->pointCounts[input]);

    *x = p->xvalues[index];
    *y = p->yvalues[index];
}

gboolean mypaint_mapping_is_constant(MyPaintMapping * self)
{
    return self->inputs_used == 0;
}

int
mypaint_mapping_get_inputs_used_n(MyPaintMapping *self)
{
    return self->inputs_used;
}

// used in mypaint itself for the global pressure mapping
float mypaint_mapping_calculate_single_input (MyPaintMapping * self, float input)
{
    assert(self->inputs == 1);
    return mypaint_mapping_calculate(self, &input);
}
#endif //MAPPING_C
