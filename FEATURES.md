# Smooth Cursor 

> **Ultra-lightweight, buttery-smooth, context-aware Animated Cursor Engine for Windows** — built in **Rust** (`windows-rs` + **Direct2D / DirectComposition**).
> Target: **~5–12 MB RAM**, **~0% CPU on idle**, **120/144 FPS** smooth animations.

---

## Visual Concept Previews

### 1. Animated Cursor States
![Smooth Cursor Animated States](./assets/cursor-states.svg)

### 2. Theme Presets & Tray Quick Controls
![Smooth Cursor Themes](./assets/themes-showcase.svg)

> **Interactive Demo:** Open [preview.html](./preview.html) in your browser — buttons, text box, loading aur resize zones pe mouse le jaake **live feel** check karo, themes switch karo aur checkboxes tick karo!

---

## Feature Checklist (Tick karke decide karo kya banana hai!)

### Core Engine (v0.1 MVP — Must Have)
- [x] **Click-through GPU Overlay** (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE`) — neeche wali app pe 100% normal clicks
- [x] **Event-driven Sleep Loop** — mouse idle ho to CPU ~0% (laptop battery friendly)
- [x] **Hybrid Low-Latency Mode** — zero input lag (native hardware cursor + smooth overlay FX/morph)
- [x] **Real-time Vector Pointer (Screen Studio / Motion-Graphics Style)** — asli arrow/hand/I-beam pointer jo move hone pe lean/tilt, motion-blur ghosting, dynamic shadow aur idle breathing ke saath **live** feel de!
- [x] **Real-time Cursor State Detection** (`GetCursorInfo`):
  - [x] `Arrow` (normal idle + subtle velocity tilt)
  - [x] `Hand` (clickable buttons / links pe alag morph)
  - [x] `IBeam` (text boxes mein slim breathing caret)
  - [x] `Wait / AppStarting` (fluid loading spinner)
  - [x] `Resize` (`NS`/`WE`/`NESW`/`NWSE` animated directional arrows)
- [x] **Click Physics & Ripples**:
  - [x] Left click: subtle squash/bounce + expanding ripple
  - [x] Right click: alag color / double-ring pulse
- [x] **System Tray Icon** — Enable/Disable toggle, Theme switch, Settings, Quit
- [x] **Safe `--try` Mode** — Windows default cursor permanently modify kiye bina test karo

### Next-Level Visuals (Selected by You!)
- [x] **Button Magnet / Halo (iPadOS / VisionOS vibe)** — `IUIAutomation` se hovered button ka exact box detect karke glowing ring/outline snap karna
- [x] **Micro Click Sparks / Particles** — click pe halka sa particle burst
- [x] **Velocity Motion Trail** — fast mouse move pe smooth fading ribbon/glow trail
- [x] **Double-Click / Drag Elastic Stretch** — drag karte waqt rubbery spring physics
- [x] **Keyboard-triggered "Find My Cursor" Pulse** — hotkey ya shake pe bada radar pulse
- [x] **Custom Focus Ring on Active Input** — text box select karte hi subtle glow pulse

### Themes & Customization
- [x] **Glass Ring** (minimal frosted Windows 11)
- [x] **Neon Pulse** (cyan + magenta cyberpunk glow)
- [x] **Fluid Blob** (organic spring droplet)
- [x] **Zen Dot** (ultra-calm amber dot)
- [x] **Pixel Retro** (crisp pixel-art animated cursor)
- [x] **Custom TOML/JSON Theme Loader** — users apni theme file drop karein & share karein

### Safety, Gaming & Performance
- [x] **Auto-Pause in Fullscreen Games / Anti-Cheat Apps** — zero FPS drop, zero ban risk
- [x] **Per-App Exclusion List** (e.g. Blender, Photoshop, Valorant, Remote Desktop)
- [x] **Multi-Monitor + Per-Monitor DPI Scaling** (100% / 125% / 150% / 200% sharp)
- [x] **Auto-Start with Windows** (optional toggle)

---

## Architecture Overview

```mermaid
flowchart LR
    A["Windows Input + GetCursorInfo"] --> B["State & Physics Engine (Rust)"]
    C["UI Automation (Button Rects)"] -.optional.-> B
    D["Fullscreen / Game Detector"] -.auto-pause.-> B
    B --> E["Direct2D / DirectComposition Overlay"]
    F["TOML Theme Config"] --> B
    G["System Tray Controls"] --> B
```

## Environment Status
- **Folder:** `d:\Codes\Project\Something new\smooth cursor`
- **Rust Compiler:** `rustc 1.100.1`
- **Cargo:** `cargo 1.100.1`

## Planned Milestones
1. **v0.1 — Barebones Overlay + Click Ripples** (transparent window + tray + ripple FX)
2. **v0.2 — State Morphing** (`Arrow`, `Hand`, `IBeam`, `Wait`, `Resize`)
3. **v0.3 — Physics & Themes** (spring tilt, trail, TOML themes, `--try` flag)
4. **v0.4 — Button Magnet (UI Automation) & Game Auto-Pause**
5. **v1.0 — Settings UI + Community Themes + Release `.exe`**
