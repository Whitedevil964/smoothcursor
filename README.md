<p align="center">
  <img src="./assets/banner-v3.svg" alt="Smooth Cursor — Animated Hero Banner" width="100%" />
</p>

<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-v0.3.0-1e9e6b?style=flat-square" />
  <img alt="Rust" src="https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square&logo=rust&logoColor=white" />
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4?style=flat-square&logo=windows&logoColor=white" />
  <img alt="Size" src="https://img.shields.io/badge/binary-~1.02%20MB-1e9e6b?style=flat-square" />
  <img alt="RAM" src="https://img.shields.io/badge/private%20RAM-~7%20MB-1e9e6b?style=flat-square" />
  <img alt="License" src="https://img.shields.io/badge/license-MIT-9aa3b2?style=flat-square" />
</p>

<p align="center">
  <a href="https://github.com/Whitedevil964/smoothcursor/releases"><strong>Download v0.3.0</strong></a> ·
  <a href="#features">Features</a> ·
  <a href="#build-from-source">Build from Source</a> ·
  <a href="#global-hotkeys">Hotkeys</a> ·
  <a href="#roadmap">Roadmap</a>
</p>

---

<p align="center">
  <img src="./assets/hero-showcase.svg" alt="Smooth Cursor Studio Control Panel" width="100%" />
</p>

<h2 align="center">Live Motion Demos</h2>

<p align="center">
  <img src="./assets/live-demo-v4.svg" alt="Classic Crisp — Studio Crisp Live Demo" width="100%" />
</p>

| Stealth Jet · Neon Pulse (Glider Rotate) | Soft Rounded · Zen Amber |
| :---: | :---: |
| <img src="./assets/demo-stealth-glider.svg" alt="Stealth Jet Neon Pulse Live Demo" width="100%" /> | <img src="./assets/demo-soft-amber.svg" alt="Soft Rounded Zen Amber Live Demo" width="100%" /> |

<p align="center">
  <img src="./assets/demo-pixel-ring.svg" alt="Zen Ring and Retro Pixel Live Demo" width="88%" />
</p>

---

## Why I Built This

Windows cursors have looked and felt the same since the 1990s. Most modern "animated cursor" tools are heavy Electron/WebView overlays that eat hundreds of megabytes of RAM, lag behind File Explorer hover highlights, or break when you close them.

**Smooth Cursor** takes the opposite route — pure native **Rust** (`tiny-skia` + Win32 `UpdateLayeredWindow`):

- **Zero-Latency Tip Tracking** — the pointer tip locks directly to Windows' real `GetCursorPos` so File Explorer rows, buttons, and links highlight at **0 ms delay**.
- **Liquid Motion Physics** — all animation lives smoothly on the pointer body: **Gentle Lean** (Screen Studio style), **Glider Rotate** (full `atan2` Magic UI heading rotation), elastic squash & stretch, and subtle breathing.
- **Airplane-Contrail Line Trail** — crisp tapered vapor ribbon fading smoothly into the desktop behind every fast move.
- **No Overlap, No Stuck Cursor** — safely hides default Windows cursors while active and **instantly restores them** on `Close (×)`, `Alt+F4`, `Pause`, `Quit`, or unexpected shutdown (`SPIF_SENDCHANGE`).
- **Always On Top** — tight Z-order enforcement keeps your cursor cleanly above custom shells (like [`fursonek/smooth`](https://github.com/fursonek/smooth)), taskbars, `Alt+Tab` switchers, and toast notifications.

---

## Animated States & Themes

| Animated Cursor States | Color Themes |
| :---: | :---: |
| ![Cursor States](./assets/cursor-states.svg) | ![Themes Showcase](./assets/themes-showcase.svg) |

---

## Performance at a Glance

| Metric | Smooth Cursor (Rust) | Typical Web / Electron Overlay | Default Windows Cursor |
| :--- | :---: | :---: | :---: |
| **Executable Size** | **~0.49 MB (`506 KB`)** | 120–250 MB | Built-in |
| **Private RAM (Measured)** | **~7.45 MB** *(21.5 MB Working Set)* | 150–350 MB | OS |
| **Average CPU (Measured)** | **~0.65%** | 3–12% | <0.1% |
| **Tip Hover Latency** | **0 ms** (exact OS sync) | 30–120 ms lag | 0 ms |
| **Frame Pacing** | **Up to ~240 Hz** (30 fps idle) | 60 fps | Hardware |
| **Runtime Dependencies** | **None** (zero WebView2 / .NET) | Chromium / Node / .NET | None |
| **Telemetry / Accounts** | **Zero** | Often required | OS |

---

## Features (v0.3.0)

- **Custom PNG Cursors (`cursors/` folder)** — drop any transparent `.png` cursor image, click **Reload Assets**, and enjoy full rotation, trail, glow & bounce on your own custom pointer!
- **Full Physics Tuning Lab (`Tune` tab)** — live sliders for **Hover / Response Speed**, **Trail Length**, **Glider Gravity (`0.0x` Zero-G → `2.0x` Heavy)**, **Glider Swing / Momentum**, **Click Bounce**, and **Smart Snap Glow**
- **4 Trail Styles** — `Contrail` (vapor cloud), `Ribbon`, `Dots`, and `Ghosts`
- **4 Click Particle Effects** — `Sparks`, `Stars`, `Confetti`, and concentric `Rings`
- **Real Pendulum Physics (`Glider`)** — weighted rigid-body pin simulation: free mouse flicks + continuous downward gravity (zero fake timers!)
- **Light & Dark Studio UI + Slide-Out Drawer** — animated collapsible left sidebar (`≡`), **0%-flicker `BitBlt` double buffering**, and **6 instant color combos** (`Light / Dark` × `Emerald Green / Warm Gold / Coral Red`)
- **Smart Snap (`Snap Halo` & `Focus Lens`)** — non-blocking background Windows UI Automation highlights hovered buttons, links, tabs, and File Explorer rows
- **Crash-Safe Watchdog** — tiny `0%`-CPU sibling process guarantees your default Windows cursor **always restores immediately**, even on Task Manager End Task or crash
- **8 Built-in Vector Shapes** + real-time state morphing (`Arrow`, `Hand`, `IBeam`, `Wait` spinner, `Resize`)
- **Custom TOML Themes + Auto-Save** — settings persist to `config.toml`; drop shareable `.toml` palettes in `themes/`
- **Fullscreen Game & Per-App Auto-Pause**, **System Tray**, **Auto-Start**, **Shake-to-Find (`Ctrl+Alt+F`)**, **True Idle Sleep**, and **GitHub Auto-Updater**

---

## Quick Start

### Option 1 — Run the Executable
1. Grab **`smooth-cursor.exe`** from [**Releases**](https://github.com/Whitedevil964/smoothcursor/releases).
2. Double-click to open the clean translucent Studio panel.
3. Pass `--show-native` if you want to compare side-by-side with the default Windows cursor.

### Option 2 — Build from Source
Requires **Rust** (`1.80+`) on Windows 10/11:

```powershell
git clone https://github.com/Whitedevil964/smoothcursor.git
cd smoothcursor
cargo build --release
.\target\release\smooth-cursor.exe
```

---

## Global Hotkeys

Work system-wide even when the Studio window is hidden:

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + Alt + O` | Show or hide the Control Panel (re-centers on active screen) |
| `Ctrl + Alt + F` | **Find My Cursor** radar pulse (or quickly shake mouse left-right) |
| `Ctrl + Alt + P` | Pause / Resume (restores native Windows cursor immediately) |
| `Ctrl + Alt + S` | Cycle through all 8 cursor shapes |
| `Ctrl + Alt + T` | Cycle through built-in + custom `themes/*.toml` palettes |
| `Ctrl + Alt + Q` | Quit cleanly and restore Windows cursor |

> **Close vs Hide:** Clicking **`×`** (or pressing `Alt+F4`) **exits the app and restores your default Windows cursor immediately**. Clicking **`Hide`** minimizes the window while keeping Smooth Cursor active in the background.

---

## Roadmap

- [x] **v0.1.0** — Zero-latency animated pointer, 8 shapes, 4 themes, contrail line trail, Magic UI Glider mode, clean translucent Control Panel, custom `.ico` icon, System Tray, GitHub auto-updater
- [x] **v0.2.0** — Crash-safe Watchdog, `config.toml` persistence, Fullscreen game & per-app auto-pause, `themes/*.toml` custom themes, True Idle Sleep, Shake-to-Find radar pulse, Auto-Start toggle, **Smart Snap (`Snap Halo` & `Focus Lens`)**
- [ ] **v0.3.0** — In-app Exclusion List editor, Community Theme Browser, Smooth color-shifting trail gradients
- [ ] **v1.0.0** — Signed release (`uiAccess` support for protected Windows system modals)

---

## Built With

- **[Rust](https://www.rust-lang.org/)** — memory-safe, zero-GC native performance
- **[`tiny-skia`](https://crates.io/crates/tiny-skia)** — fast anti-aliased 2D vector rendering (premultiplied ARGB → BGRA)
- **[`windows-rs`](https://github.com/microsoft/windows-rs)** — direct Win32 layered overlay, cursor hooks, hotkeys, and per-monitor DPI

---

## Contributing & License

Issues, ideas, and PRs are welcome! Open an issue if you want to suggest a new cursor shape, animation preset, or theme.

Released under the **[MIT License](./LICENSE)**.
