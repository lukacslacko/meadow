#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct MeadowEngine MeadowEngine;

typedef struct {
    const float *data;
    size_t count;
    size_t plants;
    size_t grid;
    size_t organs;
} MeadowSnapshot;

MeadowEngine *meadow_create(void);
void meadow_destroy(MeadowEngine *engine);
size_t meadow_threads(const MeadowEngine *engine);
size_t meadow_available_threads(const MeadowEngine *engine);
bool meadow_set_threads(MeadowEngine *engine, size_t count);
void meadow_reset(MeadowEngine *engine, uint32_t grid, bool empty);
void meadow_conditions(MeadowEngine *engine, float rain, float sun, float temperature, float bees);
void meadow_advance(MeadowEngine *engine, uint32_t days);
size_t meadow_sow(MeadowEngine *engine, uint32_t kind, float x, float z, uint32_t count,
                  float drought, float growth, float height, float pigment);
void meadow_set_view(MeadowEngine *engine, float x, float z, uint32_t selected);
MeadowSnapshot meadow_snapshot(MeadowEngine *engine);
