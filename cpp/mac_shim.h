#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MacOverlayCtx MacOverlayCtx;

MacOverlayCtx* mac_ov_create(void);
void mac_ov_destroy(MacOverlayCtx* ctx);
int mac_ov_poll_dispatch(MacOverlayCtx* ctx);
int mac_ov_init_surface(MacOverlayCtx* ctx, int surface_id, int w, int h, const char* name);
int mac_ov_resize_surface(MacOverlayCtx* ctx, int surface_id, int w, int h);
uint32_t* mac_ov_begin_frame(MacOverlayCtx* ctx, int surface_id);
void mac_ov_present(MacOverlayCtx* ctx, int surface_id, int x, int y, uint8_t alpha_mul);
void mac_ov_hide(MacOverlayCtx* ctx, int surface_id);
void mac_ov_monitor_info(MacOverlayCtx* ctx, int* out_w, int* out_h, int* out_reserved_bottom);
int mac_ov_cursor_pos(MacOverlayCtx* ctx, double* out_x, double* out_y);
int mac_ov_is_fullscreen(MacOverlayCtx* ctx);
int mac_ov_poll_events(MacOverlayCtx* ctx, uint8_t* out_buf, int max_len);

#ifdef __cplusplus
}
#endif
