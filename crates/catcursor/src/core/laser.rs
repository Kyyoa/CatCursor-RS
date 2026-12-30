use crate::core::canvas2d::{Canvas2D, DEG, Rgba, TAU};

pub const ANCHOR_X: f64 = 10.5;
pub const ANCHOR_Y: f64 = 6.0;
pub const HOT_X: f64 = ANCHOR_X - 1.4; // 9.1
pub const HOT_Y: f64 = ANCHOR_Y - 1.3; // 4.7

/// Renders the green wire cat teaser wand with 2D bend `(bx, by)` in `[-1, +1] x [-1, +1]`.
pub fn draw_catnip_wand(c: &mut Canvas2D, ox: f64, oy: f64, unit_scale: f64, bx: f64, by: f64) {
    let bx = bx.clamp(-1.0, 1.0);
    let by = by.clamp(-1.0, 1.0);

    c.save();
    c.translate(ox, oy);
    c.scale(unit_scale, unit_scale);

    const P0X: f64 = ANCHOR_X;
    const P0Y: f64 = ANCHOR_Y;
    const WIRE_LEN: f64 = 9.6;
    const HANDLE_LEN: f64 = 4.35;
    const NSEG: usize = 24;

    let base_theta = 64.0 * DEG;
    let sway = (bx * 0.85 - by * 0.35).clamp(-1.1, 1.1);
    let tilt = (by * 0.28 + bx * 0.12).clamp(-0.45, 0.45);
    let theta_start = base_theta - sway * 0.56 + tilt * 0.35;
    let total_bend = 0.14 + sway * 0.88 + tilt * 0.25;

    let mut pts_x = [0.0f64; NSEG + 1];
    let mut pts_y = [0.0f64; NSEG + 1];
    pts_x[0] = P0X;
    pts_y[0] = P0Y;
    let ds = WIRE_LEN / NSEG as f64;
    for i in 0..NSEG {
        let u_mid = (i as f64 + 0.5) / NSEG as f64;
        let th = theta_start + total_bend * u_mid.powf(1.15);
        pts_x[i + 1] = pts_x[i] + th.cos() * ds;
        pts_y[i + 1] = pts_y[i] + th.sin() * ds;
    }

    let end_theta = theta_start + total_bend;
    let (uy, ux) = end_theta.sin_cos();
    let nx = -uy;
    let ny = ux;
    let h0x = pts_x[NSEG];
    let h0y = pts_y[NSEG];
    let h1x = h0x + ux * HANDLE_LEN;
    let h1y = h0y + uy * HANDLE_LEN;

    let trace_range = |c: &mut Canvas2D, i0: usize, i1: usize| {
        c.begin_path();
        for i in i0..=i1 {
            if i == i0 {
                c.move_to(pts_x[i], pts_y[i]);
            } else {
                c.line_to(pts_x[i], pts_y[i]);
            }
        }
    };
    let trace_sleeve = |c: &mut Canvas2D| trace_range(c, 3, 8);
    let trace_wire = |c: &mut Canvas2D| trace_range(c, 7, NSEG);
    let trace_handle = |c: &mut Canvas2D| {
        c.begin_path();
        c.move_to(h0x, h0y);
        c.line_to(h1x, h1y);
    };

    const PUFFS: [(f64, f64, f64); 8] = [
        (0.00, 0.00, 1.48),
        (-1.12, -1.02, 0.72),
        (-0.18, -1.32, 0.74),
        (0.88, -0.96, 0.72),
        (1.18, 0.02, 0.66),
        (-1.25, 0.08, 0.72),
        (-0.76, 0.98, 0.68),
        (0.35, 0.96, 0.62),
    ];

    let fill_fluff = |c: &mut Canvas2D, expand: f64| {
        c.begin_path();
        for &(dx, dy, r0) in &PUFFS {
            let r = r0 + expand;
            c.move_to(P0X + dx + r, P0Y + dy);
            c.arc(P0X + dx, P0Y + dy, r, 0.0, TAU);
        }
        c.fill();
    };

    // 1. Soft drop shadow
    c.save();
    c.translate(0.45, 0.65);
    c.set_fill_style(Rgba::new(0, 0, 0, 36));
    c.set_stroke_style(Rgba::new(0, 0, 0, 36));
    fill_fluff(c, 0.95);
    c.set_line_width(2.65);
    trace_sleeve(c);
    c.stroke();
    c.set_line_width(1.90);
    trace_wire(c);
    c.stroke();
    c.set_line_width(3.55);
    trace_handle(c);
    c.stroke();
    c.restore();

    // 2. Warm off-white sticker outline
    let sticker = Rgba::from_hex(0xF6F6F3, 255);
    c.set_fill_style(sticker);
    c.set_stroke_style(sticker);
    fill_fluff(c, 0.88);
    c.set_line_width(2.55);
    trace_sleeve(c);
    c.stroke();
    c.set_line_width(1.80);
    trace_wire(c);
    c.stroke();
    c.set_line_width(3.40);
    trace_handle(c);
    c.stroke();

    // 3. Flexible green steel wire
    c.set_stroke_style(Rgba::from_hex(0x1AA245, 255));
    c.set_line_width(0.72);
    trace_wire(c);
    c.stroke();

    // 4. Short upper green sleeve
    c.set_stroke_style(Rgba::from_hex(0x169A40, 255));
    c.set_line_width(1.38);
    trace_sleeve(c);
    c.stroke();

    c.set_stroke_style(Rgba::from_hex(0x47CE6D, 185));
    c.set_line_width(0.36);
    c.begin_path();
    for i in 3..=8 {
        let x = pts_x[i] + 0.22;
        let y = pts_y[i] - 0.18;
        if i == 3 {
            c.move_to(x, y);
        } else {
            c.line_to(x, y);
        }
    }
    c.stroke();

    // 5. Plush pale-green fluffy pom tip
    c.set_fill_style(Rgba::from_hex(0x6CC744, 255));
    fill_fluff(c, 0.0);

    c.set_fill_style(Rgba::from_hex(0xA4E660, 255));
    c.begin_path();
    for &(dx, dy, r0) in &PUFFS {
        let r = r0 * 0.86;
        let px = P0X + dx - 0.16;
        let py = P0Y + dy - 0.18;
        c.move_to(px + r, py);
        c.arc(px, py, r, 0.0, TAU);
    }
    c.fill();

    c.set_fill_style(Rgba::from_hex(0xD8FA9E, 255));
    c.begin_path();
    c.arc(P0X - 0.52, P0Y - 0.58, 0.72, 0.0, TAU);
    c.move_to(P0X + 0.45 + 0.42, P0Y - 0.52);
    c.arc(P0X + 0.45, P0Y - 0.52, 0.42, 0.0, TAU);
    c.fill();

    c.set_stroke_style(Rgba::from_hex(0x4EA634, 190));
    c.set_line_width(0.34);
    c.begin_path();
    c.move_to(P0X + 0.35, P0Y + 0.95);
    c.line_to(P0X + 0.85, P0Y + 0.55);
    c.move_to(P0X - 0.45, P0Y + 0.55);
    c.line_to(P0X - 0.15, P0Y + 0.15);
    c.move_to(P0X + 0.20, P0Y - 0.15);
    c.line_to(P0X + 0.65, P0Y - 0.45);
    c.stroke();

    // 6. Ribbed green cylindrical handle
    c.set_stroke_style(Rgba::from_hex(0x189E43, 255));
    c.set_line_width(2.15);
    trace_handle(c);
    c.stroke();

    c.set_stroke_style(Rgba::from_hex(0x0E6F2D, 195));
    c.set_line_width(0.46);
    c.begin_path();
    c.move_to(h0x - nx * 0.72 + ux * 0.12, h0y - ny * 0.72 + uy * 0.12);
    c.line_to(h1x - nx * 0.72 - ux * 0.12, h1y - ny * 0.72 - uy * 0.12);
    c.stroke();

    c.set_stroke_style(Rgba::from_hex(0x4AD16F, 195));
    c.set_line_width(0.42);
    c.begin_path();
    c.move_to(h0x + nx * 0.46 + ux * 0.18, h0y + ny * 0.46 + uy * 0.18);
    c.line_to(h1x + nx * 0.46 - ux * 0.18, h1y + ny * 0.46 - uy * 0.18);
    c.stroke();

    c.set_stroke_style(Rgba::from_hex(0x0C6228, 210));
    c.set_line_width(0.32);
    const RIB_TS: [f64; 6] = [0.07, 0.18, 0.29, 0.73, 0.84, 0.95];
    c.begin_path();
    for rt in RIB_TS {
        let rx = h0x + ux * (HANDLE_LEN * rt);
        let ry = h0y + uy * (HANDLE_LEN * rt);
        c.move_to(rx - nx * 0.88, ry - ny * 0.88);
        c.line_to(rx + nx * 0.88, ry + ny * 0.88);
    }
    c.stroke();

    c.restore();
}

/// Compact glowing red laser dot (center hotspot at 16,16).
pub fn draw_laser_dot(c: &mut Canvas2D, ox: f64, oy: f64, unit_scale: f64) {
    c.save();
    c.translate(ox, oy);
    c.scale(unit_scale, unit_scale);
    const CX: f64 = 16.0;
    const CY: f64 = 16.0;

    c.set_fill_style(Rgba::new(255, 36, 36, 42));
    c.begin_path();
    c.arc(CX, CY, 6.2, 0.0, TAU);
    c.fill();

    c.set_fill_style(Rgba::new(255, 28, 28, 92));
    c.begin_path();
    c.arc(CX, CY, 4.4, 0.0, TAU);
    c.fill();

    c.set_fill_style(Rgba::from_hex(0xFFF5F5, 220));
    c.begin_path();
    c.arc(CX, CY, 3.25, 0.0, TAU);
    c.fill();

    c.set_fill_style(Rgba::from_hex(0xFF1F2A, 255));
    c.begin_path();
    c.arc(CX, CY, 2.55, 0.0, TAU);
    c.fill();

    c.set_fill_style(Rgba::from_hex(0xFFD9DB, 255));
    c.begin_path();
    c.arc(CX - 0.65, CY - 0.65, 0.92, 0.0, TAU);
    c.fill();

    c.restore();
}

/// Compact black sticker dot with warm-white outline and soft shadow (hotspot 16,16).
pub fn draw_dot(c: &mut Canvas2D, ox: f64, oy: f64, unit_scale: f64) {
    c.save();
    c.translate(ox, oy);
    c.scale(unit_scale, unit_scale);
    const CX: f64 = 16.0;
    const CY: f64 = 16.0;

    c.set_fill_style(Rgba::new(0, 0, 0, 40));
    c.begin_path();
    c.arc(CX + 0.35, CY + 0.50, 4.20, 0.0, TAU);
    c.fill();

    c.set_fill_style(Rgba::from_hex(0xF6F6F3, 255));
    c.begin_path();
    c.arc(CX, CY, 3.85, 0.0, TAU);
    c.fill();

    c.set_fill_style(Rgba::from_hex(0x141414, 255));
    c.begin_path();
    c.arc(CX, CY, 2.55, 0.0, TAU);
    c.fill();

    c.restore();
}
