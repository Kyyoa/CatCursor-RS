#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct CatEngineHandle CatEngineHandle;

typedef struct CatFrameOut {
    double x;
    double y;
    double hot_x;
    double hot_y;
    double scale;
    double grip_x;
    double grip_y;
    double grip_g;
    int grip_valid;
    double yaw;
    int motion_tier;
    double yarn_x;
    double yarn_z;
    double yarn_r;
    double yarn_ground_y;
} CatFrameOut;

CatEngineHandle* cat_engine_create(double init_x, double init_y, double scale);
void cat_engine_destroy(CatEngineHandle* h);

void cat_engine_set_bounds(CatEngineHandle* h, double w, double h_px);
void cat_engine_set_scale(CatEngineHandle* h, double scale);
void cat_engine_set_speed(CatEngineHandle* h, int speed);
void cat_engine_set_fun_anims(CatEngineHandle* h, int enabled);
void cat_engine_set_edge_perch(CatEngineHandle* h, int on_edge);
void cat_engine_set_wall_edge(CatEngineHandle* h, int side);

void cat_engine_pointer_move(CatEngineHandle* h, double x, double y, double now_ms);
void cat_engine_press(CatEngineHandle* h, int side, double x, double y, double now_ms);
void cat_engine_scroll(CatEngineHandle* h, double dy, double now_ms);
void cat_engine_meow(CatEngineHandle* h, double loud);
/* action: 0 = meow, 1 = paw_both, 2 = roll, 3 = stretch */
void cat_engine_trigger(CatEngineHandle* h, int action);
const char* cat_engine_last_state(CatEngineHandle* h);
int cat_engine_grab(CatEngineHandle* h, double height, double dy);
void cat_engine_drop(CatEngineHandle* h);

void cat_engine_yarn_begin(CatEngineHandle* h, double px, double py, double view_w, double view_h, double scale);
void cat_engine_yarn_carry(CatEngineHandle* h, double nx, double nz, double dt);
void cat_engine_yarn_release(CatEngineHandle* h);
void cat_engine_yarn_step(CatEngineHandle* h, double dt, int held);

CatFrameOut cat_engine_step(CatEngineHandle* h, double dt, double now_ms);

void cat_engine_render_cat(
    CatEngineHandle* h,
    uint32_t* pixels, int w, int h_px,
    double ideal_x, double ideal_y,
    double view_w, double view_h,
    int coat, int show_paw_pads
);

void cat_engine_render_yarn(
    CatEngineHandle* h,
    uint32_t* pixels, int w, int h_px,
    double ideal_x, double ideal_y
);

void cat_cursor_render(
    uint32_t* pixels, int w, int h_px,
    int style, double unit_scale, double bx, double by
);

double cat_cursor_hot_x(void);
double cat_cursor_hot_y(void);
double cat_yarn_se(void);
double cat_yarn_ce(void);

int cat_render_preview_ppm(
    const char* kind, const char* val,
    int coat, int pads, int opacity_pct, uint32_t bg_rgb,
    const char* out_path
);

#ifdef __cplusplus
}
#endif
