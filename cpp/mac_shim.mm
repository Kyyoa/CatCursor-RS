#ifdef __APPLE__
#import <Cocoa/Cocoa.h>
#import <CoreGraphics/CoreGraphics.h>
#import <QuartzCore/QuartzCore.h>
#include "mac_shim.h"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

struct MacSurf {
    NSPanel* panel = nil;
    CALayer* layer = nil;
    CGContextRef bitmap = nullptr;
    uint32_t* pixels = nullptr;
    int width = 0;
    int height = 0;
    int mapped = 0;
};

struct MacOverlayCtx {
    CGColorSpaceRef color_space = nullptr;
    MacSurf surfs[3]{};
    int quit_req = 0;
    NSUInteger prev_btns = 0;
    uint8_t ev_q[32]{};
    int ev_head = 0;
    int ev_tail = 0;
    NSStatusItem* status_item = nil;
    id menu_target = nil;
};

static void mac_push_ev(MacOverlayCtx* ctx, uint8_t code) {
    int next = (ctx->ev_tail + 1) % 32;
    if (next != ctx->ev_head) {
        ctx->ev_q[ctx->ev_tail] = code;
        ctx->ev_tail = next;
    }
}

@interface CatMenuTarget : NSObject
@property (nonatomic, assign) MacOverlayCtx* ctx;
- (void)onMeow:(id)sender;
- (void)onPaw:(id)sender;
- (void)onRoll:(id)sender;
- (void)onStretch:(id)sender;
- (void)onCoat:(id)sender;
- (void)onPause:(id)sender;
- (void)onQuit:(id)sender;
@end

@implementation CatMenuTarget
- (void)onMeow:(id)sender { (void)sender; if (self.ctx) mac_push_ev(self.ctx, 'm'); }
- (void)onPaw:(id)sender { (void)sender; if (self.ctx) mac_push_ev(self.ctx, 'p'); }
- (void)onRoll:(id)sender { (void)sender; if (self.ctx) mac_push_ev(self.ctx, 'r'); }
- (void)onStretch:(id)sender { (void)sender; if (self.ctx) mac_push_ev(self.ctx, 's'); }
- (void)onCoat:(id)sender { (void)sender; if (self.ctx) mac_push_ev(self.ctx, 'c'); }
- (void)onPause:(id)sender { (void)sender; if (self.ctx) mac_push_ev(self.ctx, 'P'); }
- (void)onQuit:(id)sender { (void)sender; if (self.ctx) self.ctx->quit_req = 1; }
@end

static double mac_primary_height(void) {
    NSArray<NSScreen*>* screens = [NSScreen screens];
    if (!screens || screens.count == 0) return 1080.0;
    return screens[0].frame.size.height;
}

static void mac_free_bitmap(MacSurf* s) {
    if (s->layer) {
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        s->layer.contents = nil;
        [CATransaction commit];
    }
    if (s->bitmap) {
        CGContextRelease(s->bitmap);
        s->bitmap = nullptr;
    }
    s->pixels = nullptr;
}

static int mac_alloc_bitmap(MacOverlayCtx* ctx, MacSurf* s, int w, int h) {
    mac_free_bitmap(s);
    s->width = w;
    s->height = h;
    CGBitmapInfo info = static_cast<CGBitmapInfo>(kCGBitmapByteOrder32Little) |
                        static_cast<CGBitmapInfo>(kCGImageAlphaPremultipliedFirst);
    s->bitmap = CGBitmapContextCreate(nullptr, (size_t)w, (size_t)h, 8, (size_t)w * 4, ctx->color_space, info);
    if (!s->bitmap) return -1;
    s->pixels = static_cast<uint32_t*>(CGBitmapContextGetData(s->bitmap));
    if (!s->pixels) return -1;
    memset(s->pixels, 0, (size_t)w * (size_t)h * 4);
    return 0;
}

extern "C" {

MacOverlayCtx* mac_ov_create(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        [NSApp finishLaunching];

        auto* ctx = new MacOverlayCtx();
        ctx->color_space = CGColorSpaceCreateDeviceRGB();

        CatMenuTarget* target = [[CatMenuTarget alloc] init];
        target.ctx = ctx;
        ctx->menu_target = target;

        NSStatusItem* item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
        item.button.title = @"Cat";
        NSMenu* menu = [[NSMenu alloc] initWithTitle:@"CatCursor-RS"];
        [menu addItemWithTitle:@"CatCursor-RS by Kyyoa" action:nil keyEquivalent:@""];
        [menu addItem:[NSMenuItem separatorItem]];
        NSMenuItem* m1 = [menu addItemWithTitle:@"Meow" action:@selector(onMeow:) keyEquivalent:@""]; m1.target = target;
        NSMenuItem* m2 = [menu addItemWithTitle:@"Paw" action:@selector(onPaw:) keyEquivalent:@""]; m2.target = target;
        NSMenuItem* m3 = [menu addItemWithTitle:@"Roll" action:@selector(onRoll:) keyEquivalent:@""]; m3.target = target;
        NSMenuItem* m4 = [menu addItemWithTitle:@"Stretch" action:@selector(onStretch:) keyEquivalent:@""]; m4.target = target;
        [menu addItem:[NSMenuItem separatorItem]];
        NSMenuItem* mc = [menu addItemWithTitle:@"Next Coat" action:@selector(onCoat:) keyEquivalent:@""]; mc.target = target;
        NSMenuItem* mp = [menu addItemWithTitle:@"Pause / Resume" action:@selector(onPause:) keyEquivalent:@""]; mp.target = target;
        [menu addItem:[NSMenuItem separatorItem]];
        NSMenuItem* mq = [menu addItemWithTitle:@"Quit" action:@selector(onQuit:) keyEquivalent:@""]; mq.target = target;
        item.menu = menu;
        ctx->status_item = item;
        return ctx;
    }
}

void mac_ov_destroy(MacOverlayCtx* ctx) {
    if (!ctx) return;
    @autoreleasepool {
        if (ctx->status_item) {
            [[NSStatusBar systemStatusBar] removeStatusItem:ctx->status_item];
            ctx->status_item = nil;
        }
        ctx->menu_target = nil;
        for (int i = 0; i < 3; ++i) {
            mac_free_bitmap(&ctx->surfs[i]);
            if (ctx->surfs[i].panel) {
                [ctx->surfs[i].panel orderOut:nil];
                [ctx->surfs[i].panel close];
                ctx->surfs[i].panel = nil;
            }
        }
        if (ctx->color_space) {
            CGColorSpaceRelease(ctx->color_space);
            ctx->color_space = nullptr;
        }
    }
    delete ctx;
}

int mac_ov_poll_dispatch(MacOverlayCtx* ctx) {
    if (!ctx) return -1;
    @autoreleasepool {
        NSEvent* ev = nil;
        while ((ev = [NSApp nextEventMatchingMask:NSEventMaskAny
                                        untilDate:nil
                                           inMode:NSDefaultRunLoopMode
                                          dequeue:YES]) != nil) {
            [NSApp sendEvent:ev];
        }
    }
    return ctx->quit_req ? -1 : 0;
}

int mac_ov_init_surface(MacOverlayCtx* ctx, int surface_id, int w, int h, const char* /*name*/) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return -1;
    @autoreleasepool {
        MacSurf* s = &ctx->surfs[surface_id];
        NSPanel* panel = [[NSPanel alloc]
            initWithContentRect:NSMakeRect(0, 0, w, h)
                      styleMask:(NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel)
                        backing:NSBackingStoreBuffered
                          defer:NO];
        panel.opaque = NO;
        panel.backgroundColor = [NSColor clearColor];
        panel.hasShadow = NO;
        panel.ignoresMouseEvents = YES;
        panel.hidesOnDeactivate = NO;
        panel.level = NSFloatingWindowLevel;
        panel.collectionBehavior = (NSWindowCollectionBehaviorCanJoinAllSpaces |
                                    NSWindowCollectionBehaviorStationary |
                                    NSWindowCollectionBehaviorFullScreenAuxiliary |
                                    NSWindowCollectionBehaviorIgnoresCycle);
        NSView* view = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, w, h)];
        view.wantsLayer = YES;
        CALayer* layer = view.layer;
        layer.opaque = NO;
        layer.backgroundColor = nullptr;
        layer.contentsGravity = kCAGravityResize;
        panel.contentView = view;
        s->panel = panel;
        s->layer = layer;
        return mac_alloc_bitmap(ctx, s, w, h);
    }
}

int mac_ov_resize_surface(MacOverlayCtx* ctx, int surface_id, int w, int h) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return -1;
    MacSurf* s = &ctx->surfs[surface_id];
    if (s->width == w && s->height == h) return 0;
    return mac_alloc_bitmap(ctx, s, w, h);
}

uint32_t* mac_ov_begin_frame(MacOverlayCtx* ctx, int surface_id) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return nullptr;
    return ctx->surfs[surface_id].pixels;
}

void mac_ov_present(MacOverlayCtx* ctx, int surface_id, int x, int y, uint8_t alpha_mul) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return;
    MacSurf* s = &ctx->surfs[surface_id];
    if (!s->panel || !s->bitmap || !s->layer) return;
    @autoreleasepool {
        CGImageRef img = CGBitmapContextCreateImage(s->bitmap);
        if (!img) return;
        double ph = mac_primary_height();
        NSRect frame = NSMakeRect(x, ph - (y + s->height), s->width, s->height);
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        s->layer.contents = (__bridge id)img;
        s->layer.opacity = alpha_mul / 255.0f;
        [CATransaction commit];
        CGImageRelease(img);
        [s->panel setFrame:frame display:NO];
        if (!s->mapped) {
            [s->panel orderFrontRegardless];
            s->mapped = 1;
        }
    }
}

void mac_ov_hide(MacOverlayCtx* ctx, int surface_id) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return;
    MacSurf* s = &ctx->surfs[surface_id];
    if (s->panel && s->mapped) {
        [s->panel orderOut:nil];
        s->mapped = 0;
    }
}

void mac_ov_monitor_info(MacOverlayCtx* /*ctx*/, int* out_w, int* out_h, int* out_reserved_bottom) {
    @autoreleasepool {
        NSScreen* scr = [NSScreen mainScreen];
        if (!scr) {
            if (out_w) *out_w = 1440;
            if (out_h) *out_h = 900;
            if (out_reserved_bottom) *out_reserved_bottom = 0;
            return;
        }
        if (out_w) *out_w = (int)scr.frame.size.width;
        if (out_h) *out_h = (int)scr.frame.size.height;
        int dock_h = (int)(scr.visibleFrame.origin.y - scr.frame.origin.y);
        if (out_reserved_bottom) *out_reserved_bottom = dock_h > 0 ? dock_h : 0;
    }
}

int mac_ov_cursor_pos(MacOverlayCtx* /*ctx*/, double* out_x, double* out_y) {
    @autoreleasepool {
        NSPoint loc = [NSEvent mouseLocation];
        double ph = mac_primary_height();
        if (out_x) *out_x = loc.x;
        if (out_y) *out_y = ph - loc.y;
        return 0;
    }
}

int mac_ov_is_fullscreen(MacOverlayCtx* /*ctx*/) {
    return 0;
}

int mac_ov_poll_events(MacOverlayCtx* ctx, uint8_t* out_buf, int max_len) {
    if (!ctx || !out_buf || max_len <= 0) return 0;
    NSUInteger btns = [NSEvent pressedMouseButtons];
    int l = (btns & 1) != 0, pl = (ctx->prev_btns & 1) != 0;
    int r = (btns & 2) != 0, pr = (ctx->prev_btns & 2) != 0;
    int m = (btns & 4) != 0, pm = (ctx->prev_btns & 4) != 0;
    if (l && !pl) mac_push_ev(ctx, 'L');
    if (!l && pl) mac_push_ev(ctx, 'l');
    if (r && !pr) mac_push_ev(ctx, 'R');
    if (m && !pm) mac_push_ev(ctx, 'M');
    ctx->prev_btns = btns;

    int count = 0;
    while (count < max_len && ctx->ev_head != ctx->ev_tail) {
        out_buf[count++] = ctx->ev_q[ctx->ev_head];
        ctx->ev_head = (ctx->ev_head + 1) % 32;
    }
    return count;
}

} // extern "C"
#endif // __APPLE__
