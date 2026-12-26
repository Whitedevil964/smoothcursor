<p align="center">
  <img src="./assets/app-icon.png" width="112" height="112" alt="Smooth Cursor Icon" />
</p>

<h1 align="center">Smooth Cursor</h1>

<p align="center">
  <strong>A buttery-smooth, live animated cursor engine for Windows 11 — written in pure Rust.</strong><br/>
  Single native executable · <strong>~0.5 MB</strong> · Zero Electron / WebView2 · <strong>0 ms tip latency</strong> · Auto-restores your default Windows cursor safely.
</p>

![Smooth Cursor Animated States](./assets/cursor-states.svg)

---

## Why Smooth Cursor?

Default Windows cursors feel static and lifeless, while web-based cursor toys waste hundreds of megabytes of RAM and lag behind real hover highlights.

**Smooth Cursor** pairs **zero-latency OS tip tracking** with **silky critically-damped spring physics** and an **anti-aliased vector overlay** rendered in pure Rust (`tiny-skia` + Win32 `UpdateLayeredWindow`).

- **Instant Hover Sync:** The cursor tip locks directly to Windows' real position (`GetCursorPos`) — File Explorer rows, buttons, and links highlight at **0 ms delay**.
- **Alive Motion Feel:** Smooth directional lean (Screen Studio style) or full `atan2` heading rotation (**Magic UI Glider mode**), elastic squash & stretch, gentle breathing, and a fading airplane-contrail vapor line trail.
- **Click Feedback:** Tactile press/release spring bounce with expanding click ripples and subtle spark bursts.
- **Stays On Top:** Enforces topmost Z-order so it stays cleanly above custom shells (like `fursonek/smooth`), taskbars, `Alt+Tab` switchers, and toast notifications.
- **Safe By Design:** Automatically restores your default Windows cursor on **Close (`×`)**, **`Alt+F4`**, **Pause (`Ctrl+Alt+P`)**, **Quit (`Ctrl+Alt+Q`)**, and console shutdown.

---

## Features (v0.1)

| Category | What's Included |
|---|---|
| **Cursor Shapes (8)** | Classic Crisp · Soft Rounded · Stealth Jet · Hollow Glow · Fluid Drop · Zen Ring · Crosshair Pro · Retro Pixel |
| **State Morphing** | Real-time detection for `Arrow`, `Hand` (links/buttons), `IBeam` (text), `Wait` (fluid spinner), and `Resize` arrows |
| **Movement Styles** | **Natural (No Tilt)** · **Gentle Lean** · **Glider (Magic UI Direction Rotate)** |
| **Visual Effects** | Airplane contrail **Motion Trail**, Motion-Blur Ghosts, Click Ripples, Micro Click Sparks, Idle Breathing |
| **Color Themes (4)** | Studio Crisp · Neon Pulse · Obsidian Pro · Zen Amber |
| **Control Panel UI** | Clean, translucent frosted-slate `920 × 620` window centered on your active monitor with live preview stage |
| **Auto-Updater** | Built-in GitHub Releases checker (`System` tab) with one-click download & safe self-update |
| **Footprint** | **~490–510 KB** single `.exe`, no runtime, no telemetry, no background services |

![Smooth Cursor Themes](./assets/themes-showcase.svg)

---

## Quick Start

### Option 1 — Run the Release Binary
1. Download `smooth-cursor.exe` from **Releases**.
2. Double-click to open the clean Control Panel (or pass `--show-native` to compare side-by-side with the default Windows cursor).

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

Work globally even when the Control Panel is hidden:

| Shortcut | Action |
|---|---|
| `Ctrl + Alt + O` | Show or hide the Control Panel |
| `Ctrl + Alt + P` | Pause / Resume (restores native Windows cursor) |
| `Ctrl + Alt + S` | Cycle through all 8 cursor shapes |
| `Ctrl + Alt + T` | Cycle through all 4 color themes |
| `Ctrl + Alt + Q` | Quit cleanly and restore Windows cursor |

---

## How Close & Hide Work
- **`Close (×)`** or **`Alt + F4`** exits Smooth Cursor completely and **immediately restores your default Windows cursor**.
- **`Hide`** minimizes the Control Panel while keeping Smooth Cursor active in the background (`Ctrl + Alt + O` brings it back).

---

## Roadmap
- [x] **v0.1** — Zero-latency animated pointer, 8 shapes, 4 themes, contrail line trail, Magic UI Glider mode, clean translucent Control Panel, GitHub auto-updater
- [ ] **v0.2** — Custom embedded `.ico` icon, System Tray icon, Fullscreen game / anti-cheat auto-pause, Per-app exclusion list
- [ ] **v0.3** — Custom TOML/JSON shareable theme packs, UI Automation **Button Magnet Halo**
- [ ] **v1.0** — Signed release (`uiAccess` support for protected Windows system modals)

---

## Tech Stack
- **Language:** Rust
- **Rendering:** [`tiny-skia`](https://crates.io/crates/tiny-skia) anti-aliased vector canvas + Win32 `UpdateLayeredWindow` (premultiplied 32-bit BGRA)
- **OS Integration:** [`windows-rs`](https://github.com/microsoft/windows-rs) (`SetSystemCursor`, `SystemParametersInfoW`, `GetCursorInfo`, `RegisterHotKey`, per-monitor DPI awareness)

## License
MIT License — see [LICENSE](./LICENSE).
