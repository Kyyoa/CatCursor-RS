#include "bridge.h"
#include "canvas2d.h"
#include "cat_pose.h"
#include "cat_clips.h"
#include "cat_rig.h"
#include "cat_controller.h"
#include "yarn.h"
#include "laser.h"

#include <algorithm>
#include <cmath>
#include <cstring>
#include <fstream>
#include <vector>

struct CatEngineHandle {
    cat::CatRig rig;
    cat::YarnBall yarn;
    cat::CatController ctrl;
    cat::Canvas2D cat_canvas;
    cat::Canvas2D yarn_canvas;
    cat::CatController::FrameOut last{};
    int has_last = 0;

    CatEngineHandle(double init_x, double init_y, double scale)
        : ctrl(init_x, init_y, scale, false) {}
};

extern "C" {

CatEngineHandle* cat_engine_create(double init_x, double init_y, double scale) {
    return new CatEngineHandle(init_x, init_y, scale);
}

void cat_engine_destroy(CatEngineHandle* h) {
    delete h;
}

void cat_engine_set_bounds(CatEngineHandle* h, double w, double h_px) {
    if (h) h->ctrl.setBounds(w, h_px);
}

void cat_engine_set_scale(CatEngineHandle* h, double scale) {
    if (h) h->ctrl.setScale(scale);
}

void cat_engine_set_speed(CatEngineHandle* h, int speed) {
    if (h) h->ctrl.setFollowSpeed(speed);
}

void cat_engine_set_fun_anims(CatEngineHandle* h, int enabled) {
    if (h) h->ctrl.setFunAnimations(enabled != 0);
}

void cat_engine_set_edge_perch(CatEngineHandle* h, int on_edge) {
    if (h) h->ctrl.setEdgePerch(on_edge != 0);
}

void cat_engine_set_wall_edge(CatEngineHandle* h, int side) {
    if (h) h->ctrl.setWallEdge(side);
}

void cat_engine_pointer_move(CatEngineHandle* h, double x, double y, double now_ms) {
    if (h) h->ctrl.pointerMove(x, y, now_ms);
}

void cat_engine_press(CatEngineHandle* h, int side, double x, double y, double now_ms) {
    if (!h) return;
    cat::PawSide ps = (side == 1) ? cat::PawSide::Right
                    : (side == 2) ? cat::PawSide::Both
                                  : cat::PawSide::Left;
    h->ctrl.press(ps, x, y, now_ms);
}

void cat_engine_scroll(CatEngineHandle* h, double dy, double now_ms) {
    if (h) h->ctrl.scroll(0.0, dy, now_ms);
}

void cat_engine_meow(CatEngineHandle* h, double loud) {
    if (h) h->ctrl.meow(loud);
}

void cat_engine_trigger(CatEngineHandle* h, int action) {
    if (!h) return;
    switch (action) {
        case 0:
            h->ctrl.trigger(cat::ClipId::Meow);
            break;
        case 1:
            // Clear any in-flight click/dash state so double-paw swat plays immediately
            h->ctrl.trigger(cat::ClipId::Idle);
            h->ctrl.trigger(cat::ClipId::PawBoth);
            break;
        case 2:
            h->ctrl.trigger(cat::ClipId::Roll);
            break;
        case 3:
            h->ctrl.trigger(cat::ClipId::Stretch);
            break;
        default:
            break;
    }
}

const char* cat_engine_last_state(CatEngineHandle* h) {
    return (h && h->has_last && h->last.state) ? h->last.state : "idle";
}

int cat_engine_grab(CatEngineHandle* h, double height, double dy) {
    return (h && h->ctrl.grab(height, dy)) ? 1 : 0;
}

void cat_engine_drop(CatEngineHandle* h) {
    if (h) h->ctrl.drop();
}

void cat_engine_yarn_begin(CatEngineHandle* h, double px, double py, double view_w, double view_h, double scale) {
    if (h) h->yarn.beginAt(px, py, view_w, view_h, scale);
}

void cat_engine_yarn_carry(CatEngineHandle* h, double nx, double nz, double dt) {
    if (h) h->yarn.carry(nx, nz, dt);
}

void cat_engine_yarn_release(CatEngineHandle* h) {
    if (h) h->yarn.releaseVelocity();
}

void cat_engine_yarn_step(CatEngineHandle* h, double dt, int held) {
    if (h) h->yarn.step(dt, held != 0);
}

CatFrameOut cat_engine_step(CatEngineHandle* h, double dt, double now_ms) {
    CatFrameOut out{};
    if (!h) return out;
    h->last = h->ctrl.update(dt, now_ms);
    h->has_last = 1;
    out.x = h->last.x;
    out.y = h->last.y;
    out.hot_x = h->last.hotX;
    out.hot_y = h->last.hotY;
    out.scale = h->last.scale;
    out.grip_x = h->last.grip.x;
    out.grip_y = h->last.grip.y;
    out.grip_g = h->last.grip.g;
    out.grip_valid = h->last.grip.valid ? 1 : 0;
    out.yaw = h->last.pose.root.yaw;
    out.motion_tier = h->ctrl.motionTier();
    out.yarn_x = h->yarn.x;
    out.yarn_z = h->yarn.z;
    out.yarn_r = h->yarn.r;
    out.yarn_ground_y = h->yarn.z * cat::YarnBall::SE;
    return out;
}

void cat_engine_render_cat(
    CatEngineHandle* h,
    uint32_t* pixels, int w, int h_px,
    double ideal_x, double ideal_y,
    double view_w, double view_h,
    int coat, int show_paw_pads
) {
    if (!h || !pixels || !h->has_last) return;
    h->cat_canvas.resize(w, h_px, pixels);
    h->cat_canvas.resetState();
    h->cat_canvas.clear();
    h->cat_canvas.save();
    h->cat_canvas.translate(-ideal_x, -ideal_y);

    cat::CatRig::DrawOpts opts;
    opts.x = h->last.x;
    opts.y = h->last.y;
    opts.scale = h->last.scale;
    opts.coat = static_cast<cat::CatCoat>(std::clamp(coat, 0, 3));
    opts.hasView = true;
    opts.view[0] = 0.0;
    opts.view[1] = 0.0;
    opts.view[2] = view_w;
    opts.view[3] = view_h;
    opts.showPawPads = (show_paw_pads != 0);
    opts.clipNoteAlpha = h->last.clipNoteAlpha;
    opts.clipNoteToss = h->last.clipNoteToss;

    h->rig.draw(h->cat_canvas, h->last.pose, opts);
    h->cat_canvas.restore();
}

void cat_engine_render_yarn(
    CatEngineHandle* h,
    uint32_t* pixels, int w, int h_px,
    double ideal_x, double ideal_y
) {
    if (!h || !pixels) return;
    h->yarn_canvas.resize(w, h_px, pixels);
    h->yarn_canvas.resetState();
    h->yarn_canvas.clear();
    h->yarn_canvas.save();
    h->yarn_canvas.translate(-ideal_x, -ideal_y);
    h->yarn.draw(h->yarn_canvas);
    h->yarn_canvas.restore();
}

void cat_cursor_render(
    uint32_t* pixels, int w, int h_px,
    int style, double unit_scale, double bx, double by
) {
    if (!pixels) return;
    cat::Canvas2D c;
    c.resize(w, h_px, pixels);
    c.resetState();
    c.clear();
    if (style == 0) {
        cat::LaserCursor::drawCatnipWand(c, 0.0, 0.0, unit_scale, bx, by);
    } else if (style == 3) {
        cat::LaserCursor::drawLaserDot(c, 0.0, 0.0, unit_scale);
    } else if (style == 4) {
        cat::LaserCursor::drawDot(c, 0.0, 0.0, unit_scale);
    }
}

double cat_cursor_hot_x(void) { return cat::LaserCursor::HOT_X; }
double cat_cursor_hot_y(void) { return cat::LaserCursor::HOT_Y; }
double cat_yarn_se(void) { return cat::YarnBall::SE; }
double cat_yarn_ce(void) { return cat::YarnBall::CE; }

int cat_render_preview_ppm(
    const char* kind, const char* val,
    int coat, int pads, int opacity_pct, uint32_t bg_rgb,
    const char* out_path
) {
    if (!kind || !val || !out_path) return 1;
    bool is_cursor = (std::strcmp(kind, "cursor") == 0);
    bool is_yarn = (std::strcmp(kind, "yarn") == 0);
    int w = is_cursor ? 96 : (is_yarn ? 120 : 180);
    int h = w;
    std::vector<uint32_t> buf(static_cast<size_t>(w) * h, 0u);
    cat::Canvas2D c;
    c.resize(w, h, buf.data());
    c.resetState();
    c.clear();

    if (std::strcmp(kind, "cat") == 0) {
        cat::CatCoat cc = cat::CatCoat::Calico;
        if (std::strcmp(val, "black") == 0) cc = cat::CatCoat::Black;
        else if (std::strcmp(val, "orange") == 0) cc = cat::CatCoat::Orange;
        else if (std::strcmp(val, "jianzhou") == 0) cc = cat::CatCoat::Jianzhou;
        else if (std::strcmp(val, "calico") != 0) cc = static_cast<cat::CatCoat>(std::clamp(coat, 0, 3));

        cat::CatRig rig;
        cat::CatController ctrl(w * 0.5, h * 0.62, 1.05, false);
        ctrl.setBounds(w, h);
        double t = 0.0;
        for (int i = 0; i < 6; ++i) {
            t += 16.0;
            ctrl.update(0.016, t);
        }
        const auto& p = ctrl.update(0.016, t + 16.0);
        cat::CatRig::DrawOpts opts;
        opts.x = w * 0.5;
        opts.y = h * 0.66;
        opts.scale = 1.08;
        opts.coat = cc;
        opts.hasView = false;
        opts.showPawPads = (pads != 0);
        rig.draw(c, p.pose, opts);
    } else if (is_cursor) {
        if (std::strcmp(val, "wand") == 0) {
            cat::LaserCursor::drawCatnipWand(c, 16.0, 14.0, 2.8, -0.3, 0.1);
        } else if (std::strcmp(val, "laser") == 0) {
            cat::LaserCursor::drawLaserDot(c, 12.0, 12.0, 3.0);
        } else if (std::strcmp(val, "dot") == 0) {
            cat::LaserCursor::drawDot(c, 12.0, 12.0, 3.0);
        }
    } else if (is_yarn) {
        cat::YarnBall yb;
        yb.beginAt(w * 0.34, h * 0.64, w, h, 1.05);
        yb.draw(c);
    }

    uint8_t br = static_cast<uint8_t>((bg_rgb >> 16) & 0xFF);
    uint8_t bg = static_cast<uint8_t>((bg_rgb >> 8) & 0xFF);
    uint8_t bb = static_cast<uint8_t>(bg_rgb & 0xFF);
    double op_scale = std::clamp(opacity_pct, 20, 100) / 100.0;

    std::ofstream out(out_path, std::ios::binary);
    if (!out.is_open()) return 1;
    out << "P6\n" << w << " " << h << "\n255\n";
    std::vector<uint8_t> rgb(static_cast<size_t>(w) * h * 3);
    for (size_t i = 0; i < buf.size(); ++i) {
        uint32_t px = buf[i];
        uint32_t sa = static_cast<uint32_t>(std::lround(((px >> 24) & 0xFF) * op_scale));
        uint32_t sr = static_cast<uint32_t>(std::lround(((px >> 16) & 0xFF) * op_scale));
        uint32_t sg = static_cast<uint32_t>(std::lround(((px >> 8) & 0xFF) * op_scale));
        uint32_t sb = static_cast<uint32_t>(std::lround((px & 0xFF) * op_scale));
        uint32_t inv = 255u - std::min(255u, sa);
        rgb[i * 3 + 0] = static_cast<uint8_t>(std::min(255u, sr + ((br * inv + 127) / 255)));
        rgb[i * 3 + 1] = static_cast<uint8_t>(std::min(255u, sg + ((bg * inv + 127) / 255)));
        rgb[i * 3 + 2] = static_cast<uint8_t>(std::min(255u, sb + ((bb * inv + 127) / 255)));
    }
    out.write(reinterpret_cast<const char*>(rgb.data()), static_cast<std::streamsize>(rgb.size()));
    return out.good() ? 0 : 1;
}

} // extern "C"
