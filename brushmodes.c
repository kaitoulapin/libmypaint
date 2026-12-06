/* libmypaint - The MyPaint Brush Library
 * Copyright (C) 2007-2014 Martin Renold <martinxyz@gmx.ch> et. al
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

#include <stdlib.h>

#include "brushmodes.h"

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_sample_color_terminated(const uint16_t *mask, const uint16_t *rgba,
                                      float *sum_weight, float *sum_r, float *sum_g,
                                      float *sum_b, float *sum_a, float paint,
                                      uint16_t sample_interval, int random_sample_threshold);

void get_color_pixels_accumulate(uint16_t *mask, uint16_t *rgba,
                                 float *sum_weight, float *sum_r, float *sum_g,
                                 float *sum_b, float *sum_a, float paint,
                                 uint16_t sample_interval, float random_sample_rate)
{
    if (paint < 0.0f) {
        get_color_pixels_legacy(mask, rgba, sum_weight, sum_r, sum_g, sum_b, sum_a);
        return;
    }
    const int threshold = sample_interval <= 1 ? 0 : (int)(random_sample_rate * RAND_MAX);
    mypaint_sample_color_terminated(mask, rgba, sum_weight, sum_r, sum_g, sum_b, sum_a,
                                    paint, sample_interval, threshold);
}
