#pragma once

#include <cstddef>
#include <cstdint>

// Keep in sync with lib.rs. Frame pixels are premultiplied native ARGB.
struct Style {
    uint16_t height = 72, diameter = 18;
    bool ball = false, effects = true, commands = false, baked = false;
    bool reactions = true, stories = true;
};
struct Area {
    int32_t left, top, right, bottom;
    uint32_t dpi, hz;
};
struct Layer {
    const uint32_t *pixels;
    uint64_t revision;
    int32_t x, y;
    uint32_t side, opacity;
};
struct Frame {
    Layer layers[4];
    double next;
};
static_assert(sizeof(Style) == 10 && sizeof(Area) == 24 && sizeof(Frame) == 136);
struct Scene;
extern "C" {
Scene *owl_create(Style, Area, int, int, double);
void owl_destroy(Scene *);
void owl_style(Scene *, Style, double);
void owl_input(Scene *, Area, int, int, int, double);
double owl_due(const Scene *);
Frame owl_draw(Scene *, double);
const uint8_t *owl_icon(size_t *);
}
