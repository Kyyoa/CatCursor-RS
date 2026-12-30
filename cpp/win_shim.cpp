#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#include <shellapi.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "win_shim.h"

static const wchar_t* kSurfClass = L"CatCursorRS_LayerWnd";
static const wchar_t* kTrayClass = L"CatCursorRS_TrayWnd";
static const UINT WM_TRAY_ICON = WM_APP + 101;
static const UINT ID_MENU_MEOW = 1001;
static const UINT ID_MENU_PAW = 1002;
static const UINT ID_MENU_ROLL = 1003;
static const UINT ID_MENU_STRETCH = 1004;
static const UINT ID_MENU_PAUSE = 1005;
static const UINT ID_MENU_COAT = 1006;
static const UINT ID_MENU_EXIT = 1007;

struct WinSurf {
    HWND hwnd = nullptr;
    HDC mem_dc = nullptr;
    HBITMAP dib = nullptr;
    HGDIOBJ old_bmp = nullptr;
    uint32_t* pixels = nullptr;
    int width = 0;
    int height = 0;
    int mapped = 0;
};

struct WinOverlayCtx {
    HINSTANCE hinst = nullptr;
    WinSurf surfs[3]{};
    HWND tray_hwnd = nullptr;
    NOTIFYICONDATAW nid{};
    int quit_req = 0;
    int prev_l = 0;
    int prev_r = 0;
    int prev_m = 0;
    uint8_t ev_q[32]{};
    int ev_head = 0;
    int ev_tail = 0;
};

static void push_ev(WinOverlayCtx* ctx, uint8_t code) {
    int next = (ctx->ev_tail + 1) % 32;
    if (next != ctx->ev_head) {
        ctx->ev_q[ctx->ev_tail] = code;
        ctx->ev_tail = next;
    }
}

static void show_tray_menu(WinOverlayCtx* ctx, HWND hwnd) {
    HMENU menu = CreatePopupMenu();
    if (!menu) return;
    AppendMenuW(menu, MF_STRING | MF_DISABLED, 0, L"CatCursor-RS by Kyyoa");
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, ID_MENU_MEOW, L"Meow");
    AppendMenuW(menu, MF_STRING, ID_MENU_PAW, L"Paw");
    AppendMenuW(menu, MF_STRING, ID_MENU_ROLL, L"Roll");
    AppendMenuW(menu, MF_STRING, ID_MENU_STRETCH, L"Stretch");
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, ID_MENU_COAT, L"Next Coat");
    AppendMenuW(menu, MF_STRING, ID_MENU_PAUSE, L"Pause / Resume");
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, ID_MENU_EXIT, L"Exit");

    POINT pt{};
    GetCursorPos(&pt);
    SetForegroundWindow(hwnd);
    UINT cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, nullptr);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);

    if (cmd == ID_MENU_MEOW) push_ev(ctx, 'm');
    else if (cmd == ID_MENU_PAW) push_ev(ctx, 'p');
    else if (cmd == ID_MENU_ROLL) push_ev(ctx, 'r');
    else if (cmd == ID_MENU_STRETCH) push_ev(ctx, 's');
    else if (cmd == ID_MENU_COAT) push_ev(ctx, 'c');
    else if (cmd == ID_MENU_PAUSE) push_ev(ctx, 'P');
    else if (cmd == ID_MENU_EXIT) ctx->quit_req = 1;
}

static LRESULT CALLBACK tray_wnd_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    auto* ctx = reinterpret_cast<WinOverlayCtx*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    if (msg == WM_NCCREATE) {
        auto* cs = reinterpret_cast<CREATESTRUCTW*>(lp);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
        return TRUE;
    }
    if (ctx && msg == WM_TRAY_ICON) {
        if (lp == WM_RBUTTONUP || lp == WM_CONTEXTMENU) {
            show_tray_menu(ctx, hwnd);
            return 0;
        }
        if (lp == WM_LBUTTONDBLCLK) {
            push_ev(ctx, 'P');
            return 0;
        }
    }
    if (msg == WM_DESTROY) {
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static void free_surf_dib(WinSurf* s) {
    if (s->mem_dc && s->old_bmp) {
        SelectObject(s->mem_dc, s->old_bmp);
        s->old_bmp = nullptr;
    }
    if (s->dib) {
        DeleteObject(s->dib);
        s->dib = nullptr;
    }
    if (s->mem_dc) {
        DeleteDC(s->mem_dc);
        s->mem_dc = nullptr;
    }
    s->pixels = nullptr;
}

static int alloc_surf_dib(WinSurf* s, int w, int h) {
    free_surf_dib(s);
    s->width = w;
    s->height = h;
    HDC screen = GetDC(nullptr);
    s->mem_dc = CreateCompatibleDC(screen);
    ReleaseDC(nullptr, screen);
    if (!s->mem_dc) return -1;

    BITMAPINFO bmi{};
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // top-down premultiplied BGRA32 matches Canvas2D natively
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    void* bits = nullptr;
    s->dib = CreateDIBSection(s->mem_dc, &bmi, DIB_RGB_COLORS, &bits, nullptr, 0);
    if (!s->dib || !bits) {
        free_surf_dib(s);
        return -1;
    }
    s->old_bmp = SelectObject(s->mem_dc, s->dib);
    s->pixels = static_cast<uint32_t*>(bits);
    memset(s->pixels, 0, static_cast<size_t>(w) * static_cast<size_t>(h) * 4);
    return 0;
}

extern "C" {

WinOverlayCtx* win_ov_create(void) {
    auto* ctx = new WinOverlayCtx();
    ctx->hinst = GetModuleHandleW(nullptr);

    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = DefWindowProcW;
    wc.hInstance = ctx->hinst;
    wc.lpszClassName = kSurfClass;
    RegisterClassExW(&wc);

    WNDCLASSEXW tc{};
    tc.cbSize = sizeof(tc);
    tc.lpfnWndProc = tray_wnd_proc;
    tc.hInstance = ctx->hinst;
    tc.lpszClassName = kTrayClass;
    RegisterClassExW(&tc);

    ctx->tray_hwnd = CreateWindowExW(
        0, kTrayClass, L"CatCursor-RS", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, ctx->hinst, ctx
    );
    if (ctx->tray_hwnd) {
        ctx->nid.cbSize = sizeof(ctx->nid);
        ctx->nid.hWnd = ctx->tray_hwnd;
        ctx->nid.uID = 1;
        ctx->nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        ctx->nid.uCallbackMessage = WM_TRAY_ICON;
        ctx->nid.hIcon = LoadIconW(nullptr, IDI_APPLICATION);
        wcsncpy_s(ctx->nid.szTip, L"CatCursor-RS by Kyyoa", _TRUNCATE);
        Shell_NotifyIconW(NIM_ADD, &ctx->nid);
    }
    return ctx;
}

void win_ov_destroy(WinOverlayCtx* ctx) {
    if (!ctx) return;
    if (ctx->tray_hwnd) {
        Shell_NotifyIconW(NIM_DELETE, &ctx->nid);
        DestroyWindow(ctx->tray_hwnd);
        ctx->tray_hwnd = nullptr;
    }
    for (int i = 0; i < 3; ++i) {
        free_surf_dib(&ctx->surfs[i]);
        if (ctx->surfs[i].hwnd) {
            DestroyWindow(ctx->surfs[i].hwnd);
            ctx->surfs[i].hwnd = nullptr;
        }
    }
    delete ctx;
}

int win_ov_poll_dispatch(WinOverlayCtx* ctx) {
    if (!ctx) return -1;
    MSG msg{};
    while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
        if (msg.message == WM_QUIT) {
            ctx->quit_req = 1;
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return ctx->quit_req ? -1 : 0;
}

int win_ov_init_surface(WinOverlayCtx* ctx, int surface_id, int w, int h, const char* /*name*/) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return -1;
    WinSurf* s = &ctx->surfs[surface_id];
    DWORD ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    s->hwnd = CreateWindowExW(ex, kSurfClass, L"", WS_POPUP, 0, 0, w, h, nullptr, nullptr, ctx->hinst, nullptr);
    if (!s->hwnd) return -1;
    return alloc_surf_dib(s, w, h);
}

int win_ov_resize_surface(WinOverlayCtx* ctx, int surface_id, int w, int h) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return -1;
    WinSurf* s = &ctx->surfs[surface_id];
    if (s->width == w && s->height == h) return 0;
    return alloc_surf_dib(s, w, h);
}

uint32_t* win_ov_begin_frame(WinOverlayCtx* ctx, int surface_id) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return nullptr;
    return ctx->surfs[surface_id].pixels;
}

void win_ov_present(WinOverlayCtx* ctx, int surface_id, int x, int y, uint8_t alpha_mul) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return;
    WinSurf* s = &ctx->surfs[surface_id];
    if (!s->hwnd || !s->mem_dc) return;
    POINT dst{ x, y };
    SIZE sz{ s->width, s->height };
    POINT src{ 0, 0 };
    BLENDFUNCTION bf{ AC_SRC_OVER, 0, alpha_mul, AC_SRC_ALPHA };
    if (!s->mapped) {
        ShowWindow(s->hwnd, SW_SHOWNOACTIVATE);
        s->mapped = 1;
    }
    UpdateLayeredWindow(s->hwnd, nullptr, &dst, &sz, s->mem_dc, &src, 0, &bf, ULW_ALPHA);
}

void win_ov_hide(WinOverlayCtx* ctx, int surface_id) {
    if (!ctx || surface_id < 0 || surface_id >= 3) return;
    WinSurf* s = &ctx->surfs[surface_id];
    if (s->hwnd && s->mapped) {
        ShowWindow(s->hwnd, SW_HIDE);
        s->mapped = 0;
    }
}

void win_ov_monitor_info(WinOverlayCtx* /*ctx*/, int* out_w, int* out_h, int* out_reserved_bottom) {
    int sw = GetSystemMetrics(SM_CXSCREEN);
    int sh = GetSystemMetrics(SM_CYSCREEN);
    RECT wa{ 0, 0, sw, sh };
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &wa, 0);
    if (out_w) *out_w = sw > 0 ? sw : 1920;
    if (out_h) *out_h = sh > 0 ? sh : 1080;
    if (out_reserved_bottom) *out_reserved_bottom = (sh > wa.bottom) ? (sh - wa.bottom) : 0;
}

int win_ov_cursor_pos(WinOverlayCtx* /*ctx*/, double* out_x, double* out_y) {
    POINT pt{};
    if (!GetCursorPos(&pt)) return -1;
    if (out_x) *out_x = static_cast<double>(pt.x);
    if (out_y) *out_y = static_cast<double>(pt.y);
    return 0;
}

int win_ov_is_fullscreen(WinOverlayCtx* /*ctx*/) {
    QUERY_USER_NOTIFICATION_STATE state{};
    if (SUCCEEDED(SHQueryUserNotificationState(&state))) {
        if (state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_BUSY) {
            return 1;
        }
    }
    return 0;
}

int win_ov_poll_events(WinOverlayCtx* ctx, uint8_t* out_buf, int max_len) {
    if (!ctx || !out_buf || max_len <= 0) return 0;
    int l = (GetAsyncKeyState(VK_LBUTTON) & 0x8000) != 0;
    int r = (GetAsyncKeyState(VK_RBUTTON) & 0x8000) != 0;
    int m = (GetAsyncKeyState(VK_MBUTTON) & 0x8000) != 0;
    if (l && !ctx->prev_l) push_ev(ctx, 'L');
    if (!l && ctx->prev_l) push_ev(ctx, 'l');
    if (r && !ctx->prev_r) push_ev(ctx, 'R');
    if (m && !ctx->prev_m) push_ev(ctx, 'M');
    ctx->prev_l = l;
    ctx->prev_r = r;
    ctx->prev_m = m;

    int count = 0;
    while (count < max_len && ctx->ev_head != ctx->ev_tail) {
        out_buf[count++] = ctx->ev_q[ctx->ev_head];
        ctx->ev_head = (ctx->ev_head + 1) % 32;
    }
    return count;
}

} // extern "C"
#endif // _WIN32
