mod config;
mod engine;
mod ev_sock;
mod hypr;
mod proc_util;
mod wayland;

use config::{Coat, Config, CursorStyle};
use engine::CatEngine;
use ev_sock::EventSocket;
use hypr::HyprIpc;
use std::env;
use std::process::{self, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use wayland::{SURF_CAT, SURF_CURSOR, SURF_YARN, WaylandOverlay};

const VERSION: &str = "1.0.0";

unsafe extern "C" {
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
}

static RUNNING: AtomicBool = AtomicBool::new(true);
static TOGGLE_PAUSE: AtomicBool = AtomicBool::new(false);
static CYCLE_COAT: AtomicBool = AtomicBool::new(false);
static RELOAD_CFG: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_signal(sig: i32) {
    match sig {
        proc_util::SIGINT | proc_util::SIGTERM => RUNNING.store(false, Ordering::Relaxed),
        proc_util::SIGUSR1 => TOGGLE_PAUSE.store(true, Ordering::Relaxed),
        proc_util::SIGUSR2 => CYCLE_COAT.store(true, Ordering::Relaxed),
        proc_util::SIGHUP => RELOAD_CFG.store(true, Ordering::Relaxed),
        _ => {}
    }
}

fn print_help() {
    println!(
        "CatCursor-RS v{VERSION} by Kyyoa (Rust + Wayland/Hyprland · Linux / Windows / macOS)\n\
\n\
Usage: catcursor [options]\n\
  --coat <calico|orange|black|jianzhou>   Cat fur pattern (default: calico)\n\
  --size <small|medium|large>             Cat size (default: medium)\n\
  --cursor <system|wand|laser|dot>        Overlay cursor style (default: system)\n\
  --speed <50..300|classic>               Follow speed % or classic (default: 100)\n\
  --opacity <20..100>                     Global opacity % (default: 100)\n\
  --no-pads / --pads                      Disable/enable pink paw pads\n\
  --no-yarn / --yarn                      Disable/enable yarn ball on drag\n\
  --fps <15..144>                         Max refresh rate (default: 45)\n\
  --no-auto-silence                       Keep showing on fullscreen windows\n\
  --save                                  Save current CLI options to config.ini\n\
  --settings                              Open graphical dashboard (catcursor-settings)\n\
  --reload                                Reload config.ini on running instance\n\
  --toggle                                Toggle pause/resume on running instance\n\
  --cycle-coat                            Cycle coat on running instance\n\
  --status                                Print running PID (exit 1 if stopped)\n\
  --stop                                  Stop running instance\n\
  --preview <cat|cursor|yarn> <val> <bgHEX> <out.ppm>  Render sprite preview\n\
  --version                               Show version\n\
  --help                                  Show this help"
    );
}

fn main() {
    let mut cfg = Config::load();
    let mut save = false;
    let args: Vec<String> = env::args().skip(1).collect();
    let mut i = 0;

    while i < args.len() {
        let a = args[i].as_str();
        let next = |idx: &mut usize| -> String {
            *idx += 1;
            args.get(*idx).cloned().unwrap_or_default()
        };
        match a {
            "--help" | "-h" => {
                print_help();
                return;
            }
            "--version" | "-v" => {
                println!("catcursor-rs {VERSION} by Kyyoa");
                return;
            }
            "--settings" => {
                let status = Command::new("catcursor-settings").status();
                match status {
                    Ok(s) => process::exit(s.code().unwrap_or(0)),
                    Err(_) => {
                        eprintln!("catcursor: catcursor-settings not found on PATH.");
                        process::exit(1);
                    }
                }
            }
            "--preview" => {
                let kind = next(&mut i);
                let val = next(&mut i);
                let bg_hex = next(&mut i);
                let out_path = next(&mut i);
                let bg = u32::from_str_radix(bg_hex.trim_start_matches('#'), 16).unwrap_or(0x1B1D21);
                let ok = engine::render_preview_ppm(
                    &kind, &val, cfg.coat as i32, cfg.paw_pads, cfg.opacity_pct, bg, &out_path,
                );
                process::exit(if ok { 0 } else { 1 });
            }
            "--coat" => cfg.coat = Coat::parse(&next(&mut i)),
            "--size" => cfg.size_val = Config::parse_size(&next(&mut i)),
            "--cursor" => cfg.cursor = CursorStyle::parse(&next(&mut i)),
            "--speed" => cfg.speed = Config::parse_speed(&next(&mut i)),
            "--opacity" => {
                if let Ok(v) = next(&mut i).parse::<i32>() {
                    cfg.opacity_pct = v.clamp(20, 100);
                }
            }
            "--no-pads" => cfg.paw_pads = false,
            "--pads" => cfg.paw_pads = true,
            "--no-yarn" => cfg.yarn_ball = false,
            "--yarn" => cfg.yarn_ball = true,
            "--fps" => {
                if let Ok(v) = next(&mut i).parse::<i32>() {
                    cfg.max_fps = v.clamp(15, 144);
                }
            }
            "--no-auto-silence" => cfg.auto_silence = false,
            "--save" => save = true,
            "--stop" => process::exit(if proc_util::signal_others(proc_util::SIGTERM) { 0 } else { 1 }),
            "--toggle" => process::exit(if proc_util::signal_others(proc_util::SIGUSR1) { 0 } else { 1 }),
            "--reload" => process::exit(if proc_util::signal_others(proc_util::SIGHUP) { 0 } else { 1 }),
            "--cycle-coat" => process::exit(if proc_util::signal_others(proc_util::SIGUSR2) { 0 } else { 1 }),
            "--status" => {
                if let Some(pid) = proc_util::find_other_pids().first() {
                    println!("{pid}");
                    return;
                }
                process::exit(1);
            }
            _ => {}
        }
        i += 1;
    }

    if save {
        cfg.save();
    }

    // SAFETY: handle_signal only sets Relaxed AtomicBool flags.
    unsafe {
        signal(proc_util::SIGINT, handle_signal);
        signal(proc_util::SIGTERM, handle_signal);
        signal(proc_util::SIGUSR1, handle_signal);
        signal(proc_util::SIGUSR2, handle_signal);
        signal(proc_util::SIGHUP, handle_signal);
    }

    let Some(mut hypr) = HyprIpc::connect() else {
        eprintln!("catcursor: Hyprland IPC not found (HYPRLAND_INSTANCE_SIGNATURE / XDG_RUNTIME_DIR missing).");
        process::exit(1);
    };

    let (mut mon_w, mut mon_h, mut reserved_bottom) = hypr.query_monitor();
    let (mut cur_x, mut cur_y) = hypr.cursor_pos().unwrap_or((mon_w as f64 * 0.5, mon_h as f64 * 0.5));
    let mut is_fullscreen = hypr.query_fullscreen();

    let Some(mut wl) = WaylandOverlay::connect() else {
        eprintln!("catcursor: failed to connect to Wayland wlr-layer-shell overlay.");
        process::exit(1);
    };

    let mut sbox = cfg.sprite_box();
    if !wl.init_surface(SURF_CAT, sbox.size, sbox.size, "catcursor-cat")
        || !wl.init_surface(SURF_CURSOR, 64, 64, "catcursor-wand")
        || !wl.init_surface(SURF_YARN, sbox.yarn_size, sbox.yarn_size, "catcursor-yarn")
    {
        eprintln!("catcursor: failed to initialize Wayland layer-shell surfaces.");
        process::exit(1);
    }
    wl.roundtrip();

    let ev_sock = EventSocket::bind();
    let Some(mut eng) = CatEngine::new(cur_x, cur_y, cfg.size_val as f64 / 100.0) else {
        eprintln!("catcursor: failed to initialize cat engine.");
        process::exit(1);
    };
    eng.set_bounds(mon_w as f64, mon_h as f64);
    eng.set_speed(cfg.speed);
    eng.set_fun_anims(cfg.fun_anims);

    let (hot_x_cur, hot_y_cur) = engine::cursor_hot();
    let yarn_se = engine::yarn_se();
    let yarn_ce = engine::yarn_ce();

    let mut paused = false;
    let mut left_down = false;
    let mut yarn_active = false;
    let mut yarn_held = false;
    let mut yarn_grabbed = false;
    let mut down_x = 0.0f64;
    let mut down_y = 0.0f64;
    let mut yarn_grip_time = 0.0f64;
    let mut yarn_released_ms = 0.0f64;
    let mut prev_cur_x = cur_x;
    let mut prev_cur_y = cur_y;
    let mut wand_bx = 0.0f64;
    let mut wand_by = 0.0f64;
    let mut last_size = cfg.size_val;
    let mut ev_buf = [0u8; 64];

    let t_start = Instant::now();
    let mut t_prev = t_start;

    while RUNNING.load(Ordering::Relaxed) {
        if TOGGLE_PAUSE.swap(false, Ordering::Relaxed) {
            paused = !paused;
        }
        if CYCLE_COAT.swap(false, Ordering::Relaxed) {
            cfg.coat = cfg.coat.next();
            cfg.save();
            eng.meow(0.8);
        }
        if RELOAD_CFG.swap(false, Ordering::Relaxed) {
            cfg = Config::load();
            eng.set_scale(cfg.size_val as f64 / 100.0);
            eng.set_speed(cfg.speed);
            eng.set_fun_anims(cfg.fun_anims);
            if cfg.size_val != last_size {
                sbox = cfg.sprite_box();
                let _ = wl.resize_surface(SURF_CAT, sbox.size, sbox.size);
                let _ = wl.resize_surface(SURF_YARN, sbox.yarn_size, sbox.yarn_size);
                last_size = cfg.size_val;
            }
        }

        if wl.has_error() || !wl.poll_dispatch() {
            break;
        }

        let mut mon_changed = false;
        hypr.poll_events(&mut is_fullscreen, &mut mon_changed);
        if mon_changed {
            let (nw, nh, nr) = hypr.query_monitor();
            mon_w = nw;
            mon_h = nh;
            reserved_bottom = nr;
            eng.set_bounds(mon_w as f64, mon_h as f64);
        }

        let t_now = Instant::now();
        let dt = (t_now - t_prev).as_secs_f64();
        let now_ms = (t_now - t_start).as_secs_f64() * 1000.0;
        t_prev = t_now;

        if paused || (cfg.auto_silence && is_fullscreen) {
            wl.hide(SURF_CAT);
            wl.hide(SURF_CURSOR);
            wl.hide(SURF_YARN);
            yarn_active = false;
            yarn_held = false;
            yarn_grabbed = false;
            left_down = false;
            wl.flush();
            thread::sleep(Duration::from_millis(180));
            t_prev = Instant::now();
            continue;
        }

        if let Some((nx, ny)) = hypr.cursor_pos() {
            let dx = nx - prev_cur_x;
            let dy = ny - prev_cur_y;
            if dx.hypot(dy) > 0.25 {
                eng.pointer_move(nx, ny, now_ms);
            }
            let target_bx = (-dx * 0.04).clamp(-1.0, 1.0);
            let target_by = (-dy * 0.04).clamp(-1.0, 1.0);
            let decay = 1.0 - (-(dt.clamp(0.001, 0.05)) / 0.06).exp();
            wand_bx += (target_bx - wand_bx) * decay;
            wand_by += (target_by - wand_by) * decay;
            prev_cur_x = cur_x;
            prev_cur_y = cur_y;
            cur_x = nx;
            cur_y = ny;
        }

        if let Some(ref sock) = ev_sock {
            let n = sock.drain(&mut ev_buf);
            for &code in &ev_buf[..n] {
                match code {
                    b'L' => {
                        left_down = true;
                        down_x = cur_x;
                        down_y = cur_y;
                        eng.press(0, cur_x, cur_y, now_ms);
                    }
                    b'l' => {
                        left_down = false;
                        if yarn_held {
                            yarn_held = false;
                            yarn_grabbed = false;
                            yarn_released_ms = now_ms;
                            eng.yarn_release();
                            eng.drop_grab();
                        }
                    }
                    b'R' => eng.press(1, cur_x, cur_y, now_ms),
                    b'M' => eng.press(2, cur_x, cur_y, now_ms),
                    b'U' => eng.scroll(120.0, now_ms),
                    b'D' => eng.scroll(-120.0, now_ms),
                    b'm' => eng.trigger(0),
                    b'p' => eng.trigger(1),
                    b'r' => eng.trigger(2),
                    b's' => eng.trigger(3),
                    _ => {}
                }
            }
        }

        if left_down && cfg.yarn_ball && !yarn_held && (cur_x - down_x).hypot(cur_y - down_y) > 14.0 {
            yarn_held = true;
            yarn_active = true;
            yarn_grabbed = false;
            yarn_grip_time = 0.0;
            eng.yarn_begin(cur_x, cur_y, mon_w as f64, mon_h as f64, cfg.size_val as f64 / 100.0);
        }

        let near_bottom = cur_y >= (mon_h - reserved_bottom - 24) as f64;
        let wall_side = if cur_x <= 8.0 {
            -1
        } else if cur_x >= (mon_w - 8) as f64 {
            1
        } else {
            0
        };
        eng.set_edge_perch(near_bottom);
        eng.set_wall_edge(wall_side);

        let p = eng.step(dt, now_ms);
        let max_alpha = (255.0 * cfg.opacity_pct as f64 / 100.0).round().clamp(24.0, 255.0) as u8;

        if let Some(pixels) = wl.begin_frame(SURF_CAT) {
            let ideal_x = p.x.round() - sbox.anchor_x;
            let ideal_y = p.y.round() - sbox.anchor_y;
            eng.render_cat(
                pixels, sbox.size, sbox.size, ideal_x, ideal_y,
                mon_w as f64, mon_h as f64, cfg.coat as i32, cfg.paw_pads,
            );
            wl.present(SURF_CAT, ideal_x as i32, ideal_y as i32, max_alpha);
        }

        if yarn_active {
            if yarn_held {
                if !yarn_grabbed {
                    yarn_grabbed = eng.grab(p.yarn_r * 1.45 / p.scale, p.yarn_r * yarn_ce);
                }
                yarn_grip_time += dt;
                let g = if p.grip_valid != 0 { p.grip_g } else { 0.0 };
                let hx = p.hot_x;
                let hy = p.hot_y + p.yarn_r * yarn_ce;
                let gx = if p.grip_valid != 0 { p.grip_x } else { 0.0 };
                let gy = if p.grip_valid != 0 { p.grip_y } else { 0.0 };
                let tx = hx + g * (gx + p.yaw.sin() * p.yarn_r * 0.85 - hx);
                let ty = hy + g * (gy + p.yaw.cos() * p.yarn_r * 0.85 * yarn_se - hy);
                let blend = (1.0 - (-dt / 0.035).exp()).max((yarn_grip_time / 0.3).min(1.0));
                eng.yarn_carry(
                    p.yarn_x + (tx - p.yarn_x) * blend,
                    p.yarn_z + (ty / yarn_se - p.yarn_z) * blend,
                    dt,
                );
            } else if now_ms - yarn_released_ms >= 900.0 {
                yarn_active = false;
                wl.hide(SURF_YARN);
            }
            if yarn_active {
                eng.yarn_step(dt, yarn_held);
                if let Some(pixels) = wl.begin_frame(SURF_YARN) {
                    let half_y = sbox.yarn_size as f64 * 0.5;
                    let y_ideal_x = p.yarn_x.round() - half_y;
                    let y_ideal_y = p.yarn_ground_y.round() - half_y;
                    eng.render_yarn(pixels, sbox.yarn_size, sbox.yarn_size, y_ideal_x, y_ideal_y);
                    let op = if yarn_held {
                        1.0
                    } else {
                        ((900.0 - (now_ms - yarn_released_ms)) / 500.0).clamp(0.0, 1.0)
                    };
                    let yarn_alpha = (op * max_alpha as f64).round().clamp(0.0, 255.0) as u8;
                    wl.present(SURF_YARN, y_ideal_x as i32, y_ideal_y as i32, yarn_alpha);
                }
            }
        }

        if cfg.cursor != CursorStyle::SystemNative {
            if let Some(pixels) = wl.begin_frame(SURF_CURSOR) {
                let unit_scale = 1.6;
                let mx = (cur_x - hot_x_cur * unit_scale).round() as i32;
                let my = (cur_y - hot_y_cur * unit_scale).round() as i32;
                engine::render_cursor(pixels, 64, 64, cfg.cursor as i32, unit_scale, wand_bx, wand_by);
                wl.present(SURF_CURSOR, mx, my, 255);
            }
        } else {
            wl.hide(SURF_CURSOR);
        }

        wl.flush();

        let target_fps = if yarn_active || p.motion_tier == 0 {
            cfg.max_fps
        } else if p.motion_tier == 1 {
            cfg.max_fps.min(30)
        } else {
            cfg.max_fps.min(15)
        };
        let frame_dur = Duration::from_micros(1_000_000 / target_fps.max(10) as u64);
        let elapsed = t_now.elapsed();
        if elapsed < frame_dur {
            thread::sleep(frame_dur - elapsed);
        }
    }
}
