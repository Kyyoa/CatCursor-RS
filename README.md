# CatCursor-RS · by Kyyoa

<p align="center">
  <img src="assets/catcursor.svg" width="96" alt="CatCursor-RS icon">
</p>

<p align="center">
  <b>Ultra-lightweight Rust-hosted desktop cat companion for Linux, Windows &amp; macOS.</b><br>
  Zero Electron. Zero WebView2. Zero GPU VRAM. Zero crates.io runtime deps. Built by <b>Kyyoa</b>.
</p>

| OS | Unified Rust Host + Thin OS Shim | RAM Footprint | VRAM | Build Command |
|---|---|---|---|---|
| **Linux (Wayland/Hyprland)** | **Rust** (`catcursor` + `catcursor-ev`) + `cpp/wl_shim.c` (`wl_shm`) + GTK3 dashboard (`0 MB` closed) | **~6.7-7.4 MB** | `0 MiB` | `cargo build --release` |
| **Windows (`x64`)** | **Rust** (`catcursor.exe`) + `cpp/win_shim.cpp` (`UpdateLayeredWindow` + Tray) | **~4 MB target** | `0 MiB` | `cargo build --release -p catcursor` |
| **macOS (`Universal2`)** | **Rust** (`CatCursor-RS.app`) + `cpp/mac_shim.mm` (`NSPanel` + Menu bar) | **~10 MB target** | `0 MiB` | `cargo build --release -p catcursor` |

<p align="center">
  <img src="docs/screenshots/coats-preview.png" alt="Rendered cat coat previews: Calico, Orange, Black, Jianzhou, Yarn Ball, Catnip Wand" width="760">
</p>

<p align="center">
  <img src="docs/screenshots/dashboard-dark.png" alt="CatCursor Linux GTK3 Settings Dashboard" width="760">
</p>

---

Linux port of **[Nemo-TuTu/CatCursor-Native](https://github.com/Nemo-TuTu/CatCursor-Native)** (upstream **[SpaceX-Vision/CatCursor](https://github.com/SpaceX-Vision/CatCursor)**, MIT). The pure C++20 analytic 2D vector cat engine runs inside a safe **Rust workspace** (`crates/catcursor` + `crates/catcursor-ev`) driving Wayland `wlr-layer-shell` overlay surfaces and Hyprland IPC, paired with a native GTK3 settings dashboard (`catcursor-settings`).

## Features

- **Ultra-lightweight Rust daemon**: ~`7 MB` RSS RAM, `0 MiB` VRAM (pure CPU software rasterizer via `wl_shm` double-buffering), adaptive FPS (`45` active, `30` transition, `15` idle/sleeping).
- **100% click-through overlay**: empty `wl_region` input mask so the cat never blocks clicks or steals keyboard focus.
- **Full mouse interaction parity** (Hyprland non-consuming passive binds via `catcursor-ev`):
  - **Left click**: paw swat (rapid triple-click triggers meow)
  - **Left drag (`> 14px`)**: spawns the 3D rotating golden yarn ball; releasing lets it roll & fade smoothly
  - **Right / middle click**: right paw / double-paw swat
  - **Scroll up / down**: playful roll animation
- **Fullscreen auto-silence**: listens to Hyprland `.socket2.sock` and hides with zero redraws during fullscreen games/videos.
- **Native GTK3 Settings Dashboard (`catcursor-settings`)**:
  - Live preview rendered straight from the real `CatRig` engine (`--preview`)
  - 4 coat patterns (`Calico`, `Orange`, `Black`, `Jianzhou`), 3 sizes, global opacity (`20%-100%`), cursor overlays (`System`, `Catnip Wand`, `Laser Dot`, `Black Dot`)
  - Follow speed (`0.5x-3.0x` + `Classic`), yarn ball toggle, pink paw pads, fun animations, FPS cap, fullscreen auto-silence, XDG autostart toggle
  - Live `Meow` / `Paw` / `Roll` / `Stretch` test buttons (120ms release guard + direct `CatController::trigger()`), Dark/Light theme toggle, English / Bahasa Indonesia UI switcher
  - `0 MB` RAM when closed (only runs when customizing; applies instantly via `SIGHUP`)
- **Zero supply-chain bloat**: zero external crates.io dependencies in `Cargo.toml`.

## Architecture

| Component | Language | Purpose |
|---|---|---|
| `crates/catcursor` | Rust (2024) | Unified host for **Linux, Windows & macOS**: CLI, config, signals, event loop, preview mode |
| `crates/catcursor-ev` | Rust (2024) | Tiny non-blocking `AF_UNIX SOCK_DGRAM` click/drag/scroll relay (Linux) |
| `cpp/wl_shim.c` | C | Thin Wayland `wlr-layer-shell` + `wl_shm` shim (Linux) |
| `cpp/win_shim.cpp` | C++20 | Thin Win32 `UpdateLayeredWindow` + tray menu shim (Windows) |
| `cpp/mac_shim.mm` | ObjC++ | Thin Cocoa `NSPanel` + `NSStatusBar` shim (macOS) |
| `cpp/bridge.cpp` | C++20 | Minimal C ABI wrapping upstream `CatRig` / `CatController` / `YarnBall` / `LaserCursor` |
| `dashboard/catcursor-settings` | Python + GTK3 | Live Linux settings dashboard using real `CatRig` renders (`0 MB` when closed) |

## Requirements

- **Fedora**: `sudo dnf install rust cargo gcc-c++ wayland-devel gtk3 python3-gobject`
- **Arch Linux**: `sudo pacman -S rust base-devel wayland gtk3 python-gobject`
- **Ubuntu / Debian**: `sudo apt install cargo rustc g++ libwayland-dev libwayland-bin python3-gi gir1.2-gtk-3.0`
- Compositor with **`wlr-layer-shell`** and **Hyprland IPC** (`HYPRLAND_INSTANCE_SIGNATURE`).

## Quick Install

```bash
git clone https://github.com/Kyyoa/CatCursor-RS.git
cd CatCursor-RS
chmod +x install.sh uninstall.sh scripts/catcursor-toggle dashboard/catcursor-settings
./install.sh
```

After installing:
- Search **CatCursor** in your app launcher (Rofi/Wofi/Fuzzel) to **toggle On/Off**.
- Search **CatCursor Settings** (or run `catcursor-settings`) to open the customization dashboard.

## Enable Click / Drag / Scroll (Hyprland, Optional)

These binds use `non_consuming = true` (`bindn`) so every click, drag, and scroll still passes straight through to your apps, and modifier combos like `SUPER + drag` remain untouched.

- **Hyprland >= 0.55 (Lua config):** append [`docs/hyprland-mouse.lua`](docs/hyprland-mouse.lua) to `~/.config/hypr/custom.lua` and run `hyprctl reload`.
- **Hyprland < 0.55 (classic config):** append [`docs/hyprland-mouse.conf`](docs/hyprland-mouse.conf) to `~/.config/hypr/hyprland.conf`.

## CLI Usage

```bash
catcursor --coat orange --size medium --cursor wand --save
catcursor --cycle-coat     # Switch fur pattern on running instance
catcursor --toggle         # Pause / resume
catcursor --reload         # Reload ~/.config/catcursor/config.ini
catcursor --settings       # Open GTK3 dashboard
catcursor --status         # Print running PID (exit 1 if stopped)
catcursor --stop           # Stop cleanly
```

## Uninstall

```bash
./uninstall.sh
```

## Credits & License

MIT License. See [`LICENSE`](LICENSE) and [`LICENSE-upstream.txt`](LICENSE-upstream.txt).
- Upstream vector engine, animations, yarn ball & cursor art: **[Nemo-TuTu/CatCursor-Native](https://github.com/Nemo-TuTu/CatCursor-Native)** and **[SpaceX-Vision/CatCursor](https://github.com/SpaceX-Vision/CatCursor)**.
- Linux Rust/Wayland/Hyprland port, GTK3 dashboard, and 3-OS packaging: **[Kyyoa](https://github.com/Kyyoa)** (**[CatCursor-RS](https://github.com/Kyyoa/CatCursor-RS)**).
