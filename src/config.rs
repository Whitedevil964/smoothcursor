#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Classic,
    Soft,
    Jet,
    Hollow,
    Drop,
    Ring,
    Cross,
    Pixel,
    PixelMorph,
    Custom, // User-supplied PNG from cursors/ folder!
}

impl CursorShape {
    pub const ALL: [CursorShape; 9] = [
        Self::Classic,
        Self::Soft,
        Self::Jet,
        Self::Hollow,
        Self::Drop,
        Self::Ring,
        Self::Cross,
        Self::Pixel,
        Self::PixelMorph,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::Classic => Self::Soft,
            Self::Soft => Self::Jet,
            Self::Jet => Self::Hollow,
            Self::Hollow => Self::Drop,
            Self::Drop => Self::Ring,
            Self::Ring => Self::Cross,
            Self::Cross => Self::Pixel,
            Self::Pixel => Self::PixelMorph,
            Self::PixelMorph => Self::Classic,
            Self::Custom => Self::Classic,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Soft => "soft",
            Self::Jet => "jet",
            Self::Hollow => "hollow",
            Self::Drop => "drop",
            Self::Ring => "ring",
            Self::Cross => "cross",
            Self::Pixel => "pixel",
            Self::PixelMorph => "pixel_morph",
            Self::Custom => "custom",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "soft" | "rounded" => Self::Soft,
            "jet" | "stealth" => Self::Jet,
            "hollow" => Self::Hollow,
            "drop" => Self::Drop,
            "ring" => Self::Ring,
            "cross" | "crosshair" => Self::Cross,
            "pixel" => Self::Pixel,
            "pixel_morph" | "pixelmorph" | "morph" => Self::PixelMorph,
            "custom" => Self::Custom,
            _ => Self::Classic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic Crisp",
            Self::Soft => "Soft Rounded",
            Self::Jet => "Stealth Jet",
            Self::Hollow => "Hollow Glow",
            Self::Drop => "Fluid Drop",
            Self::Ring => "Zen Ring",
            Self::Cross => "Crosshair Pro",
            Self::Pixel => "Retro Pixel",
            Self::PixelMorph => "Pixel Morph",
            Self::Custom => "Custom PNG",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailStyle {
    Contrail,
    Ribbon,
    Dots,
    Ghosts,
}

impl TrailStyle {
    pub const ALL: [TrailStyle; 4] = [Self::Contrail, Self::Ribbon, Self::Dots, Self::Ghosts];
    pub fn id(self) -> &'static str {
        match self {
            Self::Contrail => "contrail",
            Self::Ribbon => "ribbon",
            Self::Dots => "dots",
            Self::Ghosts => "ghosts",
        }
    }
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "ribbon" => Self::Ribbon,
            "dots" => Self::Dots,
            "ghosts" => Self::Ghosts,
            _ => Self::Contrail,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Contrail => "Contrail",
            Self::Ribbon => "Ribbon",
            Self::Dots => "Dots",
            Self::Ghosts => "Ghosts",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleStyle {
    Sparks,
    Stars,
    Confetti,
    Rings,
}

impl ParticleStyle {
    pub const ALL: [ParticleStyle; 4] = [Self::Sparks, Self::Stars, Self::Confetti, Self::Rings];
    pub fn id(self) -> &'static str {
        match self {
            Self::Sparks => "sparks",
            Self::Stars => "stars",
            Self::Confetti => "confetti",
            Self::Rings => "rings",
        }
    }
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "stars" => Self::Stars,
            "confetti" => Self::Confetti,
            "rings" => Self::Rings,
            _ => Self::Sparks,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Sparks => "Sparks",
            Self::Stars => "Stars",
            Self::Confetti => "Confetti",
            Self::Rings => "Rings",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapMode {
    Halo,
    FocusLens,
}

impl SnapMode {
    pub fn id(self) -> &'static str {
        match self {
            Self::Halo => "halo",
            Self::FocusLens => "lens",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "lens" | "focus" | "focus_lens" => Self::FocusLens,
            _ => Self::Halo,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorState {
    Arrow,
    Hand,
    IBeam,
    Wait,
    ResizeH,
    ResizeV,
    ResizeNWSE,
    ResizeNESW,
}

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, alpha: f32) -> Self {
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a: (alpha.clamp(0.0, 1.0) * 255.0) as u8,
        }
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let hex = s.trim().trim_start_matches('#');
        if hex.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self::new(r, g, b, 255))
    }
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub fill: Rgba,
    pub stroke: Rgba,
    pub accent: Rgba,
    pub accent2: Rgba,
}

pub fn builtin_themes() -> Vec<Theme> {
    vec![
        Theme {
            name: "Studio Crisp".into(),
            fill: Rgba::new(17, 24, 39, 255),
            stroke: Rgba::new(255, 255, 255, 255),
            accent: Rgba::new(56, 189, 248, 255),
            accent2: Rgba::new(129, 140, 248, 255),
        },
        Theme {
            name: "Neon Pulse".into(),
            fill: Rgba::new(15, 23, 42, 255),
            stroke: Rgba::new(34, 211, 238, 255),
            accent: Rgba::new(34, 211, 238, 255),
            accent2: Rgba::new(244, 114, 182, 255),
        },
        Theme {
            name: "Obsidian Pro".into(),
            fill: Rgba::new(248, 250, 252, 255),
            stroke: Rgba::new(15, 23, 42, 255),
            accent: Rgba::new(168, 85, 247, 255),
            accent2: Rgba::new(56, 189, 248, 255),
        },
        Theme {
            name: "Zen Amber".into(),
            fill: Rgba::new(28, 25, 23, 255),
            stroke: Rgba::new(251, 191, 36, 255),
            accent: Rgba::new(251, 191, 36, 255),
            accent2: Rgba::new(249, 115, 22, 255),
        },
    ]
}

#[derive(Clone, Debug)]
pub struct AppSettings {
    pub enabled: bool,
    pub shape: CursorShape,
    pub custom_cursor_idx: usize,
    pub theme_idx: usize,
    pub hide_native: bool,
    pub motion_blur: bool,
    pub trail_style: TrailStyle,
    pub trail_length: f32, // 0.2..1.0 -> 8..44 trail points
    pub ripples: bool,
    pub sparks: bool,
    pub particle_style: ParticleStyle,
    pub lean: bool,
    pub glider_rotate: bool,
    pub idle_breath: bool,
    pub size_scale: f32,
    // v0.3 Full Physics Tuning
    pub response_speed: f32,  // 0.3..2.0 (smoothing responsiveness)
    pub glider_gravity: f32,  // 0.0..2.0 (0 = Zero-G float, 1 = natural, 2 = heavy pull)
    pub glider_momentum: f32, // 0.2..2.0 (swing / spin freedom)
    pub click_bounce: f32,    // 0.2..2.0 (press squash / spring bounce)
    // v0.2 features
    pub smart_snap: bool,
    pub snap_mode: SnapMode,
    pub snap_opacity: f32,
    pub ui_accent: usize, // 0 = Emerald Green, 1 = Warm Gold, 2 = Coral Red
    pub ui_dark: bool,
    pub game_auto_pause: bool,
    pub find_on_shake: bool,
    pub auto_start: bool,
    pub excluded_apps: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            shape: CursorShape::Classic,
            custom_cursor_idx: 0,
            theme_idx: 0,
            hide_native: true,
            motion_blur: true,
            trail_style: TrailStyle::Contrail,
            trail_length: 0.60,
            ripples: true,
            sparks: true,
            particle_style: ParticleStyle::Sparks,
            lean: true,
            glider_rotate: false,
            idle_breath: true,
            size_scale: 1.15,
            response_speed: 1.0,
            glider_gravity: 1.0,
            glider_momentum: 1.0,
            click_bounce: 1.0,
            smart_snap: false,
            snap_mode: SnapMode::Halo,
            snap_opacity: 0.70,
            ui_accent: 0,
            ui_dark: false,
            game_auto_pause: true,
            find_on_shake: true,
            auto_start: false,
            excluded_apps: vec![
                "valorant-win64-shipping.exe".into(),
                "cs2.exe".into(),
                "r5apex.exe".into(),
                "fortniteclient-win64-shipping.exe".into(),
                "eldenring.exe".into(),
                "blender.exe".into(),
                "photoshop.exe".into(),
                "mstsc.exe".into(),
            ],
        }
    }
}
