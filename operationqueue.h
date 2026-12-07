#ifndef OPERATIONQUEUE_H
#define OPERATIONQUEUE_H

#include <stdint.h>
#include "tilemap.h"

typedef struct {
    float x;
    float y;
    float radius;
    uint16_t color_r;
    uint16_t color_g;
    uint16_t color_b;
    float color_a;
    float opaque;
    float hardness;
    float softness;
    float aspect_ratio;
    float angle;
    float normal;
    float lock_alpha;
    float colorize;
    float posterize;
    float posterize_num;
    float paint;
} OperationDataDrawDab;

typedef struct OperationQueue OperationQueue;

OperationQueue *operation_queue_new(void);
void operation_queue_free(OperationQueue *self);

int operation_queue_get_dirty_tiles(OperationQueue *self, TileIndex** tiles_out);
void operation_queue_clear_dirty_tiles(OperationQueue *self);

void operation_queue_add(OperationQueue *self, TileIndex index, OperationDataDrawDab *op);
OperationDataDrawDab *operation_queue_pop(OperationQueue *self, TileIndex index);

OperationDataDrawDab *operation_queue_peek_first(OperationQueue *self, TileIndex index);
OperationDataDrawDab *operation_queue_peek_last(OperationQueue *self, TileIndex index);

#if defined(__GNUC__) && !defined(_WIN32)
#define MYPAINT_QUEUE_INTERNAL __attribute__((visibility("hidden")))
#else
#define MYPAINT_QUEUE_INTERNAL
#endif

MYPAINT_QUEUE_INTERNAL
void mypaint_queue_dab(OperationQueue *queue, const OperationDataDrawDab *dab,
                       int left, int top, int right, int bottom);

MYPAINT_QUEUE_INTERNAL
int mypaint_queue_pop_dab(const OperationQueue *queue, TileIndex tile, OperationDataDrawDab *out);

MYPAINT_QUEUE_INTERNAL
void mypaint_queue_flush_tile(const OperationQueue *queue, TileIndex tile, int tile_size,
                              const OperationDataDrawDab *first, uint16_t *rgba, uint16_t *mask);

#undef MYPAINT_QUEUE_INTERNAL

#endif // OPERATIONQUEUE_H
