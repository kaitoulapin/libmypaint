#ifndef BRUSHMODES_H
#define BRUSHMODES_H

#include <stddef.h>
#include <stdint.h>

void draw_dab_pixels_BlendMode_Normal (uint16_t * mask,
                                       uint16_t * rgba,
                                       uint16_t color_r,
                                       uint16_t color_g,
                                       uint16_t color_b,
                                       uint16_t opacity);

void mypaint_blend_normal(const uint16_t *mask, size_t mask_length,
                          uint16_t *rgba, size_t pixels, uint16_t color_r,
                          uint16_t color_g, uint16_t color_b, uint16_t opacity);

void draw_dab_pixels_BlendMode_Normal_Paint (uint16_t * mask,
                                       uint16_t * rgba,
                                       uint16_t color_r,
                                       uint16_t color_g,
                                       uint16_t color_b,
                                       uint16_t opacity);
#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_blend_normal_paint(const uint16_t *mask, size_t mask_length,
                                uint16_t *rgba, size_t pixels, uint16_t color_r,
                                uint16_t color_g, uint16_t color_b, uint16_t opacity);

void
draw_dab_pixels_BlendMode_Color (uint16_t *mask,
                                 uint16_t *rgba, // b=bottom, premult
                                 uint16_t color_r,  // }
                                 uint16_t color_g,  // }-- a=top, !premult
                                 uint16_t color_b,  // }
                                 uint16_t opacity);
void
draw_dab_pixels_BlendMode_Posterize (uint16_t *mask,
                                 uint16_t *rgba, // b=bottom, premult
                                 uint16_t posterize,
                                 uint16_t posterize_num);

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_blend_posterize(const uint16_t *mask, size_t mask_length,
                             uint16_t *rgba, size_t pixels, uint16_t opacity,
                             uint16_t posterize_num);

void draw_dab_pixels_BlendMode_Normal_and_Eraser (uint16_t * mask,
                                                  uint16_t * rgba,
                                                  uint16_t color_r,
                                                  uint16_t color_g,
                                                  uint16_t color_b,
                                                  uint16_t color_a,
                                                  uint16_t opacity);

typedef struct {
    uint16_t r, g, b, a;
} MyPaintBlendColor;

void mypaint_blend_normal_and_eraser(const uint16_t *mask, size_t mask_length,
                                     uint16_t *rgba, size_t pixels, MyPaintBlendColor color,
                                     uint16_t opacity);

void draw_dab_pixels_BlendMode_Normal_and_Eraser_Paint (uint16_t * mask,
                                                  uint16_t * rgba,
                                                  uint16_t color_r,
                                                  uint16_t color_g,
                                                  uint16_t color_b,
                                                  uint16_t color_a,
                                                  uint16_t opacity);

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_blend_normal_and_eraser_paint(const uint16_t *mask, size_t mask_length,
                                            uint16_t *rgba, size_t pixels, MyPaintBlendColor color,
                                            uint16_t opacity);

void draw_dab_pixels_BlendMode_LockAlpha (uint16_t * mask,
                                          uint16_t * rgba,
                                          uint16_t color_r,
                                          uint16_t color_g,
                                          uint16_t color_b,
                                          uint16_t opacity);

void draw_dab_pixels_BlendMode_LockAlpha_Paint (uint16_t * mask,
                                          uint16_t * rgba,
                                          uint16_t color_r,
                                          uint16_t color_g,
                                          uint16_t color_b,
                                          uint16_t opacity);

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_blend_lock_alpha_paint(const uint16_t *mask, size_t mask_length,
                                    uint16_t *rgba, size_t pixels, uint16_t color_r,
                                    uint16_t color_g, uint16_t color_b, uint16_t opacity);

void get_color_pixels_legacy(const uint16_t *mask, const uint16_t *rgba,
                             float *sum_weight, float *sum_r, float *sum_g,
                             float *sum_b, float *sum_a);

void get_color_pixels_accumulate (uint16_t * mask,
                                  uint16_t * rgba,
                                  float * sum_weight,
                                  float * sum_r,
                                  float * sum_g,
                                  float * sum_b,
                                  float * sum_a,
                                  float paint,
                                  uint16_t sample_interval,
                                  float random_sample_rate
                                  );

#if defined(__GNUC__) && !defined(_WIN32)
__attribute__((visibility("hidden")))
#endif
void mypaint_sample_color_tile(const uint16_t *mask, size_t mask_length,
                               const uint16_t *rgba, size_t pixels,
                               float *sum_weight, float *sum_r, float *sum_g,
                               float *sum_b, float *sum_a, float paint,
                               uint16_t sample_interval, int random_sample_threshold);


#endif // BRUSHMODES_H
