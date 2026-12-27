<p align="center">
  <img src="./assets/banner-v3.svg" alt="Smooth Cursor — Animated Hero Banner" width="100%" />
</p>

<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-v0.4.3-3dffa8?style=flat-square&labelColor=0c0d10" />
  <img alt="Rust" src="https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square&labelColor=0c0d10&logo=rust&logoColor=white" />
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4?style=flat-square&labelColor=0c0d10&logo=windows&logoColor=white" />
  <img alt="Size" src="https://img.shields.io/badge/binary-~1.02%20MB-3dffa8?style=flat-square&labelColor=0c0d10" />
  <img alt="RAM" src="https://img.shields.io/badge/private%20RAM-~7%20MB-3dffa8?style=flat-square&labelColor=0c0d10" />
  <img alt="License" src="https://img.shields.io/badge/license-MIT-9aa3b2?style=flat-square&labelColor=0c0d10" />
</p>

<p align="center">
  <a href="https://github.com/Whitedevil964/smoothcursor/releases"><strong>Download v0.4.3</strong></a> ·
  <a href="#features-v043">Features</a> ·
  <a href="#quick-start">Build from Source</a> ·
  <a href="#global-hotkeys">Hotkeys</a> ·
  <a href="#roadmap">Roadmap</a>
</p>

---

<h2 align="center">Two-Zone Stage &amp; Deck Motion Studio</h2>

<p align="center">
  <img src="./assets/studio-showcase-v4.svg" alt="Smooth Cursor v0.4.3 — Two-Zone Stage & Deck Studio with Compare Mode" width="100%" />
</p>

<p align="center">
  <img src="./assets/studio-tabs-v4.svg" alt="Feel, Tune Mixing Console Faders & System 3D Shortcut Keycaps" width="100%" />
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
- **Liquid Motion Physics** — **Natural** (upright zero-tilt), **Gentle Lean** (velocity banking), and **Glider** (true rigid-body gravity pendulum with free mouse flicks + air drag — zero fake timers!).
- **Side-by-Side Compare Stage** — toggle **Compare** right on the preview canvas to see jagged raw Windows motion beside your smooth Bezier curve and ghost trail.
- **No Overlap, No Stuck Cursor** — hides default Windows cursors while active and **instantly restores them** on `Close (×)`, `Alt+F4`, `Pause`, `Quit`, or even hard-kill via a `0%`-CPU sibling watchdog (`SPIF_SENDCHANGE`).
- **Always On Top** — tight Z-order enforcement keeps your cursor cleanly above custom shells (like [`fursonek/smooth`](https://github.com/fursonek/smooth)), taskbars, `Alt+Tab` switchers, and tab previews.

---

## Animated States & Themes

| Animated Cursor States | Color Themes |
| :---: | :---: |
| ![Cursor States](./assets/cursor-states.svg) | ![Themes Showcase](./assets/themes-showcase.svg) |

---

## Performance at a Glance

| Metric | Smooth Cursor (Rust) | Typical Web / Electron Overlay | Default Windows Cursor |
| :--- | :---: | :---: | :---: |
| **Executable Size** | **~1.02 MB** | 120–250 MB | Built-in |
| **Private RAM (Measured)** | **~6.9 MB** *(21.5 MB Working Set)* | 150–350 MB | OS |
| **Average CPU (Measured)** | **~0.6%** *(~0% deep idle)* | 3–12% | <0.1% |
| **Tip Hover Latency** | **0 ms** (exact OS sync) | 30–120 ms lag | 0 ms |
| **Frame Pacing** | **Up to ~240 Hz** (60 fps live Stage) | 60 fps | Hardware |
| **Runtime Dependencies** | **None** (zero WebView2 / .NET) | Chromium / Node / .NET | None |
| **Telemetry / Accounts** | **Zero** | Often required | OS |

---

## Features (v0.4.3)

### Motion Studio UI (`960 × 640`, 0%-Flicker Double Buffered)
- **Two-Zone Stage & Deck Layout** — obsidian preview **Stage** (`#0C0D10`) paired with a crisp minimal **Deck** (`#F4F5F2` light or `#14161B` dark) and 3 accent themes (**Mint `#3DFFA8`**, **Gold `#F5C451`**, **Coral `#FF6B6B`**).
- **Live Interactive Stage ("Move here to try it")** — powered directly by the real `CursorPhysics` engine! Matches **Natural**, **Gentle Lean**, **Glider**, active trail style, particle style, and sliders — and automatically hides the desktop cursor overlay inside the Stage so there is zero double-cursor overlap.
- **Compare Mode** — side-by-side raw jagged **Windows** path vs. smooth **Smooth Cursor** Bezier path & ghost trail right on the Stage.
- **One-Click Motion Presets** — instant **`Subtle`**, **`Cinematic`**, and **`Playful`** capsule pills right above the live status bar.
- **`Look` Deck** — 8 large 44 px silhouettes on a shared baseline, 5 overlapping two-tone diagonal theme swatches, a tick-marked **Pointer Size Ruler (`0.80x`–`1.90x`)**, and `Custom PNG` / `Open folder` / `Reload`.
- **`Feel` Deck** — clean pill rows for **Movement**, **Trail**, **Particles**, and **Snap (`Off | Halo | Focus lens`)** alongside 6 compact toggle switches.
- **`Tune` Mixing Console** — 6 vertical hardware-style faders with tick scales and LED caps for **Response**, **Trail length**, **Gravity (`0.0x` Zero-G → `2.0x`)**, **Momentum**, **Click bounce**, and **Snap glow**.
- **`System` Deck** — 6 interactive **3D physical shortcut keycaps** on the Stage (`Ctrl+Alt+O`, `F`, `P`, `S`, `T`, `Q`) that trigger real actions on click, plus switches, **Check for updates**, **Open config**, **Reset defaults**, and **Quit and restore**.

### Engine & System Integration
- **Custom PNG Cursors (`cursors/` folder)** — drop any transparent `.png`, click **Reload**, and get full rotation, trail, glow & click bounce.
- **4 Trail Styles** (`Contrail`, `Ribbon`, `Dots`, `Ghosts`) & **4 Click Particle Styles** (`Sparks`, `Stars`, `Confetti`, `Rings`).
- **Smart Snap (`Off | Halo | Focus lens`)** — optional non-blocking UI Automation highlight around hovered buttons, links, tabs, and File Explorer rows.
- **Hardened Windows Auto-Start** — registers `"<exe>" --minimized` in `HKCU\...\Run` with `StartupApproved\Run` check, boot-time path sync, `TaskbarCreated` tray icon retry, and honest UI error feedback.
- **Crash-Safe Watchdog**, **`config.toml` Persistence**, **Custom `themes/*.toml`**, **Fullscreen Game & Per-App Auto-Pause**, **Shake-to-Find (`Ctrl+Alt+F`)**, **True Idle Sleep**, and **GitHub Releases Auto-Updater**.

---

## Quick Start

### Option 1 — Run the Executable
1. Download **`smooth-cursor.exe`** from [**Releases**](https://github.com/Whitedevil964/smoothcursor/releases).
2. Double-click to open the **Motion Studio** (use `--minimized` to start quietly in the System Tray, or `--show-native` to compare alongside the native Windows cursor).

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

Work system-wide even when the Studio window is hidden (and as clickable 3D keycaps in the **System** tab):

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + Alt + O` | Show or hide the Motion Studio (re-centers on active screen) |
| `Ctrl + Alt + F` | **Find My Cursor** radar pulse (or quickly shake mouse left-right) |
| `Ctrl + Alt + P` | Pause / Resume (restores native Windows cursor immediately) |
| `Ctrl + Alt + S` | Cycle through all 8 cursor shapes |
| `Ctrl + Alt + T` | Cycle through built-in + custom `themes/*.toml` palettes |
| `Ctrl + Alt + Q` | Quit cleanly and restore Windows cursor |

> **Close vs Hide:** Clicking **`×`** (or pressing `Alt+F4`) **exits the app and restores your default Windows cursor immediately**. Clicking the **tray icon** button hides the window to the System Tray while keeping Smooth Cursor active.

---

## Roadmap

- [x] **v0.1.0** — Zero-latency animated pointer, 8 shapes, 4 themes, contrail trail, Magic UI Glider mode, System Tray, GitHub auto-updater
- [x] **v0.2.0** — Crash-safe Watchdog, `config.toml`, Game auto-pause, `themes/*.toml`, True Idle Sleep, Shake-to-Find, **Smart Snap**
- [x] **v0.3.x** — Custom PNG cursors, 4 trail & particle styles, Tune sliders, Light/Dark × Mint/Gold/Coral, Reset Defaults, Smart Snap `Off`, hardened `--minimized` Auto-Start
- [x] **v0.4.x** — **Two-Zone Stage & Deck Motion Studio**, real-physics live Stage preview (desktop cursor auto-hide), **Compare Mode**, **`Subtle / Cinematic / Playful` Presets**, Mixing-Console vertical faders, 3D clickable shortcut keycaps
- [ ] **v0.5.0** — In-app Exclusion List editor, Community Theme Browser, color-shifting trail gradients
- [ ] **v1.0.0** — Signed release (`uiAccess` support for elevated Task Manager & OS toast overlays)

---

## Built With

- **[Rust](https://www.rust-lang.org/)** — memory-safe, zero-GC native performance
- **[`tiny-skia`](https://crates.io/crates/tiny-skia)** — fast anti-aliased 2D vector rendering (premultiplied ARGB → BGRA)
- **[`windows-rs`](https://github.com/microsoft/windows-rs)** — direct Win32 layered overlay, cursor hooks, registry sync, hotkeys, and per-monitor DPI

---

## Contributing & License

Issues, ideas, and PRs are welcome! Open an issue if you want to suggest a new cursor shape, motion preset, or theme.

Released under the **[MIT License](./LICENSE)**.
