#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct WinOverlayCtx WinOverlayCtx;

WinOverlayCtx* win_ov_create(void);
void win_ov_destroy(WinOverlayCtx* ctx);
int win_ov_poll_dispatch(WinOverlayCtx* ctx);
int win_ov_init_surface(WinOverlayCtx* ctx, int surface_id, int w, int h, const char* name);
int win_ov_resize_surface(WinOverlayCtx* ctx, int surface_id, int w, int h);
uint32_t* win_ov_begin_frame(WinOverlayCtx* ctx, int surface_id);
void win_ov_present(WinOverlayCtx* ctx, int surface_id, int x, int y, uint8_t alpha_mul);
void win_ov_hide(WinOverlayCtx* ctx, int surface_id);
void win_ov_monitor_info(WinOverlayCtx* ctx, int* out_w, int* out_h, int* out_reserved_bottom);
int win_ov_cursor_pos(WinOverlayCtx* ctx, double* out_x, double* out_y);
int win_ov_is_fullscreen(WinOverlayCtx* ctx);
int win_ov_poll_events(WinOverlayCtx* ctx, uint8_t* out_buf, int max_len);

#ifdef __cplusplus
}
#endif
