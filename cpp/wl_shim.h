#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct WlOverlayCtx WlOverlayCtx;

WlOverlayCtx* wl_ov_connect(void);
void wl_ov_disconnect(WlOverlayCtx* ctx);
int wl_ov_get_error(WlOverlayCtx* ctx);
int wl_ov_poll_dispatch(WlOverlayCtx* ctx);
void wl_ov_flush(WlOverlayCtx* ctx);

/* surface_id: 0 = cat, 1 = cursor, 2 = yarn */
int wl_ov_init_surface(WlOverlayCtx* ctx, int surface_id, int w, int h, const char* ns_name);
int wl_ov_resize_surface(WlOverlayCtx* ctx, int surface_id, int w, int h);
uint32_t* wl_ov_begin_frame(WlOverlayCtx* ctx, int surface_id);
void wl_ov_present(WlOverlayCtx* ctx, int surface_id, int margin_x, int margin_y, uint8_t alpha_mul);
void wl_ov_hide(WlOverlayCtx* ctx, int surface_id);
void wl_ov_roundtrip(WlOverlayCtx* ctx);

#ifdef __cplusplus
}
#endif
