#define _GNU_SOURCE
#include "wl_shim.h"

#include <wayland-client.h>
#include "xdg-shell-client-protocol.h"
#include "wlr-layer-shell-unstable-v1-client-protocol.h"

#include <errno.h>
#include <poll.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

typedef struct ShmBuf {
    struct wl_buffer* buf;
    uint32_t* pixels;
    size_t byte_size;
    int busy;
} ShmBuf;

typedef struct OverlaySurf {
    struct wl_surface* surface;
    struct zwlr_layer_surface_v1* layer_surf;
    ShmBuf bufs[2];
    int cur_buf;
    int width;
    int height;
    int configured;
    int mapped;
    int last_mx;
    int last_my;
} OverlaySurf;

struct WlOverlayCtx {
    struct wl_display* display;
    struct wl_registry* registry;
    struct wl_compositor* compositor;
    struct wl_shm* shm;
    struct zwlr_layer_shell_v1* layer_shell;
    OverlaySurf surfs[3];
};

static void on_buf_release(void* data, struct wl_buffer* buf) {
    (void)buf;
    ((ShmBuf*)data)->busy = 0;
}

static const struct wl_buffer_listener k_buf_listener = {
    .release = on_buf_release,
};

static void on_layer_configure(
    void* data, struct zwlr_layer_surface_v1* ls, uint32_t serial, uint32_t w, uint32_t h
) {
    (void)w;
    (void)h;
    zwlr_layer_surface_v1_ack_configure(ls, serial);
    ((OverlaySurf*)data)->configured = 1;
}

static void on_layer_closed(void* data, struct zwlr_layer_surface_v1* ls) {
    (void)ls;
    ((OverlaySurf*)data)->configured = 0;
}

static const struct zwlr_layer_surface_v1_listener k_layer_listener = {
    .configure = on_layer_configure,
    .closed = on_layer_closed,
};

static void on_registry_global(
    void* data, struct wl_registry* reg, uint32_t name, const char* iface, uint32_t ver
) {
    WlOverlayCtx* ctx = (WlOverlayCtx*)data;
    if (strcmp(iface, wl_compositor_interface.name) == 0) {
        uint32_t bind_ver = ver < 4 ? ver : 4;
        ctx->compositor = (struct wl_compositor*)wl_registry_bind(reg, name, &wl_compositor_interface, bind_ver);
    } else if (strcmp(iface, wl_shm_interface.name) == 0) {
        ctx->shm = (struct wl_shm*)wl_registry_bind(reg, name, &wl_shm_interface, 1);
    } else if (strcmp(iface, zwlr_layer_shell_v1_interface.name) == 0) {
        uint32_t bind_ver = ver < 4 ? ver : 4;
        ctx->layer_shell = (struct zwlr_layer_shell_v1*)wl_registry_bind(reg, name, &zwlr_layer_shell_v1_interface, bind_ver);
    }
}

static void on_registry_remove(void* data, struct wl_registry* reg, uint32_t name) {
    (void)data;
    (void)reg;
    (void)name;
}

static const struct wl_registry_listener k_reg_listener = {
    .global = on_registry_global,
    .global_remove = on_registry_remove,
};

static void destroy_bufs(OverlaySurf* s) {
    for (int i = 0; i < 2; ++i) {
        if (s->bufs[i].buf) {
            wl_buffer_destroy(s->bufs[i].buf);
            s->bufs[i].buf = NULL;
        }
        if (s->bufs[i].pixels) {
            munmap(s->bufs[i].pixels, s->bufs[i].byte_size);
            s->bufs[i].pixels = NULL;
        }
        s->bufs[i].byte_size = 0;
        s->bufs[i].busy = 0;
    }
}

static int alloc_bufs(struct wl_shm* shm, OverlaySurf* s, int w, int h) {
    destroy_bufs(s);
    s->width = w;
    s->height = h;
    size_t stride = (size_t)w * 4;
    size_t sz = stride * (size_t)h;
    for (int i = 0; i < 2; ++i) {
        int fd = memfd_create("catcursor-shm", MFD_CLOEXEC);
        if (fd < 0) return -1;
        if (ftruncate(fd, (off_t)sz) < 0) {
            close(fd);
            return -1;
        }
        void* mem = mmap(NULL, sz, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
        if (mem == MAP_FAILED) {
            close(fd);
            return -1;
        }
        memset(mem, 0, sz);
        struct wl_shm_pool* pool = wl_shm_create_pool(shm, fd, (int32_t)sz);
        s->bufs[i].buf = wl_shm_pool_create_buffer(pool, 0, w, h, (int32_t)stride, WL_SHM_FORMAT_ARGB8888);
        wl_shm_pool_destroy(pool);
        close(fd);
        s->bufs[i].pixels = (uint32_t*)mem;
        s->bufs[i].byte_size = sz;
        s->bufs[i].busy = 0;
        wl_buffer_add_listener(s->bufs[i].buf, &k_buf_listener, &s->bufs[i]);
    }
    return 0;
}

WlOverlayCtx* wl_ov_connect(void) {
    WlOverlayCtx* ctx = (WlOverlayCtx*)calloc(1, sizeof(WlOverlayCtx));
    if (!ctx) return NULL;
    for (int i = 0; i < 3; ++i) {
        ctx->surfs[i].last_mx = -99999;
        ctx->surfs[i].last_my = -99999;
    }
    ctx->display = wl_display_connect(NULL);
    if (!ctx->display) {
        free(ctx);
        return NULL;
    }
    ctx->registry = wl_display_get_registry(ctx->display);
    wl_registry_add_listener(ctx->registry, &k_reg_listener, ctx);
    wl_display_roundtrip(ctx->display);
    if (!ctx->compositor || !ctx->shm || !ctx->layer_shell) {
        wl_ov_disconnect(ctx);
        return NULL;
    }
    return ctx;
}

void wl_ov_disconnect(WlOverlayCtx* ctx) {
    if (!ctx) return;
    if (ctx->display && wl_display_get_error(ctx->display) == 0) {
        for (int i = 0; i < 3; ++i) {
            wl_ov_hide(ctx, i);
        }
        wl_display_flush(ctx->display);
    }
    for (int i = 0; i < 3; ++i) {
        OverlaySurf* s = &ctx->surfs[i];
        destroy_bufs(s);
        if (s->layer_surf) { zwlr_layer_surface_v1_destroy(s->layer_surf); s->layer_surf = NULL; }
        if (s->surface) { wl_surface_destroy(s->surface); s->surface = NULL; }
        s->configured = 0;
        s->mapped = 0;
    }
    if (ctx->layer_shell) { zwlr_layer_shell_v1_destroy(ctx->layer_shell); ctx->layer_shell = NULL; }
    if (ctx->shm) { wl_shm_destroy(ctx->shm); ctx->shm = NULL; }
    if (ctx->compositor) { wl_compositor_destroy(ctx->compositor); ctx->compositor = NULL; }
    if (ctx->registry) { wl_registry_destroy(ctx->registry); ctx->registry = NULL; }
    if (ctx->display) { wl_display_disconnect(ctx->display); ctx->display = NULL; }
    free(ctx);
}

int wl_ov_get_error(WlOverlayCtx* ctx) {
    if (!ctx || !ctx->display) return -1;
    return wl_display_get_error(ctx->display);
}

int wl_ov_poll_dispatch(WlOverlayCtx* ctx) {
    if (!ctx || !ctx->display) return -1;
    if (wl_display_get_error(ctx->display) != 0) return -1;
    while (wl_display_prepare_read(ctx->display) != 0) {
        if (wl_display_dispatch_pending(ctx->display) < 0) return -1;
    }
    if (wl_display_flush(ctx->display) < 0 && errno != EAGAIN) {
        wl_display_cancel_read(ctx->display);
        return -1;
    }
    struct pollfd pfd = { .fd = wl_display_get_fd(ctx->display), .events = POLLIN, .revents = 0 };
    if (poll(&pfd, 1, 0) > 0) {
        if (wl_display_read_events(ctx->display) < 0) return -1;
    } else {
        wl_display_cancel_read(ctx->display);
    }
    if (wl_display_dispatch_pending(ctx->display) < 0) return -1;
    return 0;
}

void wl_ov_flush(WlOverlayCtx* ctx) {
    if (ctx && ctx->display) wl_display_flush(ctx->display);
}

void wl_ov_roundtrip(WlOverlayCtx* ctx) {
    if (ctx && ctx->display) wl_display_roundtrip(ctx->display);
}

int wl_ov_init_surface(WlOverlayCtx* ctx, int surface_id, int w, int h, const char* ns_name) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return -1;
    OverlaySurf* s = &ctx->surfs[surface_id];
    s->surface = wl_compositor_create_surface(ctx->compositor);
    if (!s->surface) return -1;

    struct wl_region* empty = wl_compositor_create_region(ctx->compositor);
    wl_surface_set_input_region(s->surface, empty);
    wl_region_destroy(empty);

    s->layer_surf = zwlr_layer_shell_v1_get_layer_surface(
        ctx->layer_shell, s->surface, NULL, ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, ns_name
    );
    if (!s->layer_surf) return -1;

    zwlr_layer_surface_v1_set_size(s->layer_surf, (uint32_t)w, (uint32_t)h);
    zwlr_layer_surface_v1_set_anchor(
        s->layer_surf,
        ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP | ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT
    );
    zwlr_layer_surface_v1_set_exclusive_zone(s->layer_surf, -1);
    zwlr_layer_surface_v1_set_keyboard_interactivity(
        s->layer_surf, ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_NONE
    );
    zwlr_layer_surface_v1_add_listener(s->layer_surf, &k_layer_listener, s);
    wl_surface_commit(s->surface);

    return alloc_bufs(ctx->shm, s, w, h);
}

int wl_ov_resize_surface(WlOverlayCtx* ctx, int surface_id, int w, int h) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return -1;
    OverlaySurf* s = &ctx->surfs[surface_id];
    if (s->width == w && s->height == h) return 0;
    if (!s->layer_surf) return -1;
    zwlr_layer_surface_v1_set_size(s->layer_surf, (uint32_t)w, (uint32_t)h);
    return alloc_bufs(ctx->shm, s, w, h);
}

uint32_t* wl_ov_begin_frame(WlOverlayCtx* ctx, int surface_id) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return NULL;
    OverlaySurf* s = &ctx->surfs[surface_id];
    if (!s->configured) return NULL;
    int idx = s->cur_buf;
    if (s->bufs[idx].busy) idx = 1 - idx;
    if (s->bufs[idx].busy) return NULL;
    s->cur_buf = idx;
    return s->bufs[idx].pixels;
}

void wl_ov_present(WlOverlayCtx* ctx, int surface_id, int margin_x, int margin_y, uint8_t alpha_mul) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return;
    OverlaySurf* s = &ctx->surfs[surface_id];
    if (!s->configured) return;
    ShmBuf* b = &s->bufs[s->cur_buf];
    if (!b->buf || !b->pixels) return;

    if (alpha_mul < 255) {
        uint32_t scale = alpha_mul;
        size_t total = (size_t)s->width * (size_t)s->height;
        for (size_t i = 0; i < total; ++i) {
            uint32_t px = b->pixels[i];
            if (px == 0) continue;
            uint32_t a = (((px >> 24) & 0xFFu) * scale + 127u) / 255u;
            uint32_t r = (((px >> 16) & 0xFFu) * scale + 127u) / 255u;
            uint32_t g = (((px >> 8) & 0xFFu) * scale + 127u) / 255u;
            uint32_t bl = ((px & 0xFFu) * scale + 127u) / 255u;
            b->pixels[i] = (a << 24) | (r << 16) | (g << 8) | bl;
        }
    }

    if (margin_x != s->last_mx || margin_y != s->last_my) {
        zwlr_layer_surface_v1_set_margin(s->layer_surf, margin_y, 0, 0, margin_x);
        s->last_mx = margin_x;
        s->last_my = margin_y;
    }
    b->busy = 1;
    wl_surface_attach(s->surface, b->buf, 0, 0);
    wl_surface_damage_buffer(s->surface, 0, 0, s->width, s->height);
    wl_surface_commit(s->surface);
    s->mapped = 1;
    s->cur_buf = 1 - s->cur_buf;
}

void wl_ov_hide(WlOverlayCtx* ctx, int surface_id) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return;
    OverlaySurf* s = &ctx->surfs[surface_id];
    if (!s->mapped || !s->configured) return;
    /* Keep layerSurface configured by committing one transparent buffer instead of nullptr */
    int idx = s->cur_buf;
    if (s->bufs[idx].busy) idx = 1 - idx;
    if (!s->bufs[idx].busy && s->bufs[idx].pixels) {
        memset(s->bufs[idx].pixels, 0, s->bufs[idx].byte_size);
        s->bufs[idx].busy = 1;
        wl_surface_attach(s->surface, s->bufs[idx].buf, 0, 0);
        wl_surface_damage_buffer(s->surface, 0, 0, s->width, s->height);
        wl_surface_commit(s->surface);
        s->cur_buf = 1 - idx;
    }
    s->mapped = 0;
}
