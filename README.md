<p align="center">
  <img src="./assets/hero.svg" alt="Smooth Cursor — animated cursor for Windows, written in Rust" width="100%" />
</p>

<p align="center">
  <code>v0.5.0</code> · Windows 10 / 11 · <code>1.12 MB</code> · MIT
</p>

Smooth Cursor replaces the default Windows pointer with a Rust overlay that adds tilt, trails, click ripples, and pixel morphing without moving the click target.

<p align="center">
  <a href="https://github.com/Whitedevil964/smoothcursor/releases/download/v0.5.0/smooth-cursor.exe">Download smooth-cursor.exe (v0.5.0)</a> ·
  <a href="https://github.com/Whitedevil964/smoothcursor/releases">All releases</a> ·
  <a href="#quick-start">Build from source</a>
</p>

<!-- TODO: Replace this comment with the real demo recording once assets/demo.gif exists.
<p align="center">
  <img src="./assets/demo.gif" alt="Smooth Cursor running on Windows" width="100%" />
</p>
-->

## Highlights

- **Exact click position.** The pointer tip stays locked to `GetCursorPos`. Only the body tilts, stretches, and trails behind it.
- **Built-in movement modes.** Switch between Natural (no tilt), Gentle lean (velocity tilt), and Glider (gravity pendulum).
- **Cursor restoration on exit.** Default Windows cursors are restored on close, pause, quit, or shutdown. A sibling `--watchdog` process also restores them if the app is killed.
- **One small binary.** Compiled with `tiny-skia` and `windows-rs` into a single 1.12 MB executable with no external runtime.

## Shapes and themes

<p align="center">
  <img src="./assets/shapes-and-themes.svg" alt="Smooth Cursor 9 built-in shapes and 4 built-in themes" width="100%" />
</p>

## Performance

Only values measured on this project are listed below.

| Metric | Measured value | Notes |
| :--- | :---: | :--- |
| Executable size (`v0.5.0` release) | 1.12 MB | 1,174,528 bytes locally; 1,144 KB on GitHub Releases |
| Private RAM (earlier build) | 6.9 MB | TODO: re-measure on `v0.5.0` |
| CPU (earlier build) | 0.6% | TODO: re-measure at idle and during movement on `v0.5.0` |

- **TODO — test machine:** CPU model, RAM, GPU, monitor refresh rate, Windows build.
- **TODO — measurement method:** tool used (e.g. Task Manager Details tab), duration, active shape/theme/trail settings.

## Quick start

Download `smooth-cursor.exe` from the [v0.5.0 release](https://github.com/Whitedevil964/smoothcursor/releases/download/v0.5.0/smooth-cursor.exe) and run it. No installer is needed.

Optional launch flags:

- `--minimized` (or `--autostart`) starts with the control panel hidden in the system tray.
- `--show-native` keeps the default Windows cursor visible alongside Smooth Cursor.

### Build from source

Requires Rust (2021 edition) on Windows 10 or 11:

```powershell
git clone https://github.com/Whitedevil964/smoothcursor.git
cd smoothcursor
cargo build --release --locked
.\target\release\smooth-cursor.exe
```

### Hotkeys

These work while the control panel is hidden:

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Alt+O` | Show or hide the control panel |
| `Ctrl+Alt+F` | Trigger find-my-cursor rings |
| `Ctrl+Alt+P` | Pause or resume (restores the default cursor when paused) |
| `Ctrl+Alt+S` | Cycle cursor shapes |
| `Ctrl+Alt+T` | Cycle themes |
| `Ctrl+Alt+Q` | Quit and restore the default cursor |

Closing the window (`×` or `Alt+F4`) quits and restores the default Windows cursor. Clicking the tray button hides the panel while leaving the cursor active.

<details>
<summary>Full feature list and roadmap</summary>

See also [FEATURES.md](./FEATURES.md) for the original design checklist.

### Control panel (`960 × 640`)
- Two-zone layout with a dark preview stage and a light or dark deck, plus three accent colors (Mint, Gold, Coral).
- Live stage preview driven by the same `CursorPhysics` struct used on the desktop; hides the desktop overlay cursor while hovering inside the stage.
- Compare toggle (raw stepped path beside smoothed curve) and three presets (`Subtle`, `Cinematic`, `Playful`).
- **Look:** 9 built-in shapes, up to 5 theme swatches, pointer size ruler (`0.80x`–`1.90x`), and custom PNG links.
- **Feel:** movement mode, trail style (`Contrail`, `Ribbon`, `Dots`, `Ghosts`), particle style (`Sparks`, `Stars`, `Confetti`, `Rings`), Smart Snap (`Off`, `Halo`, `Focus lens`), and 6 effect toggles.
- **Tune:** 6 vertical sliders for response speed, trail length, glider gravity, glider momentum, click bounce, and snap opacity.
- **System:** clickable shortcut keycaps, hide default cursor, pause in fullscreen games, start with Windows, update check, open config folder, reset defaults, and quit.

### Engine and system integration
- Detects `Arrow`, `Hand`, `IBeam`, `Wait`, `ResizeH`, `ResizeV`, `ResizeNWSE`, and `ResizeNESW`.
- `Pixel Morph` shape animates pixel-by-pixel between states on a square grid.
- Custom `.png` cursors from `cursors/` (`32×32` to `128×128` recommended, tip at top-left).
- Custom `.toml` themes from `themes/` (creates sample `arctic-sage.toml` on first launch).
- Settings persist to `config.toml` next to the executable.
- Optional background UI Automation highlight (`Smart Snap`, off by default).
- Fullscreen game auto-pause and default `excluded_apps` list (`valorant-win64-shipping.exe`, `cs2.exe`, `r5apex.exe`, `fortniteclient-win64-shipping.exe`, `eldenring.exe`, `blender.exe`, `photoshop.exe`, `mstsc.exe`).
- Shake-to-find detector triggers find-my-cursor rings after rapid horizontal reversals.
- Start with Windows writes `"<exe>" --minimized` to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\SmoothCursor` and checks `StartupApproved\Run`.
- Re-adds the system tray icon on `TaskbarCreated` and retries if Explorer starts late.
- Checks GitHub Releases API (`Whitedevil964/smoothcursor`) via PowerShell and replaces the executable using a temporary batch script.

### Roadmap
- [x] `v0.1.0` — Overlay, 8 shapes, 4 themes, trail, system tray, updater
- [x] `v0.2.0` — Watchdog, `config.toml`, fullscreen/app auto-pause, TOML themes, Smart Snap, auto-start
- [x] `v0.3.x` — Custom PNG cursors, trail and particle styles, physics sliders, light/dark UI, reset defaults, Smart Snap off option, `--minimized` auto-start
- [x] `v0.4.x` — Stage and deck UI, real-physics live preview, Compare mode, presets, vertical sliders, clickable keycaps
- [x] `v0.5.0` — `Pixel Morph` shape and all four resize directions
- [ ] In-app editor for `excluded_apps`
- [ ] Signed builds (`uiAccess`) for elevated windows and OS notifications

</details>

## License

[MIT](./LICENSE)
