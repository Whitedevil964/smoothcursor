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
}

impl CursorShape {
    pub const ALL: [CursorShape; 8] = [
        Self::Classic,
        Self::Soft,
        Self::Jet,
        Self::Hollow,
        Self::Drop,
        Self::Ring,
        Self::Cross,
        Self::Pixel,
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
            Self::Pixel => Self::Classic,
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
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub fill: Rgba,
    pub stroke: Rgba,
    pub accent: Rgba,
    pub accent2: Rgba,
}

pub const THEMES: [Theme; 4] = [
    Theme {
        name: "Studio Crisp",
        fill: Rgba::new(17, 24, 39, 255),
        stroke: Rgba::new(255, 255, 255, 255),
        accent: Rgba::new(56, 189, 248, 255),
        accent2: Rgba::new(129, 140, 248, 255),
    },
    Theme {
        name: "Neon Pulse",
        fill: Rgba::new(15, 23, 42, 255),
        stroke: Rgba::new(34, 211, 238, 255),
        accent: Rgba::new(34, 211, 238, 255),
        accent2: Rgba::new(244, 114, 182, 255),
    },
    Theme {
        name: "Obsidian Pro",
        fill: Rgba::new(248, 250, 252, 255),
        stroke: Rgba::new(15, 23, 42, 255),
        accent: Rgba::new(168, 85, 247, 255),
        accent2: Rgba::new(56, 189, 248, 255),
    },
    Theme {
        name: "Zen Amber",
        fill: Rgba::new(28, 25, 23, 255),
        stroke: Rgba::new(251, 191, 36, 255),
        accent: Rgba::new(251, 191, 36, 255),
        accent2: Rgba::new(249, 115, 22, 255),
    },
];

#[derive(Clone, Copy, Debug)]
pub struct AppSettings {
    pub enabled: bool,
    pub shape: CursorShape,
    pub theme_idx: usize,
    pub hide_native: bool,
    pub motion_blur: bool,
    pub ripples: bool,
    pub sparks: bool,
    pub lean: bool,
    pub glider_rotate: bool,
    pub idle_breath: bool,
    pub size_scale: f32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            shape: CursorShape::Classic,
            theme_idx: 0,
            hide_native: true,
            motion_blur: true,
            ripples: true,
            sparks: true,
            lean: true,
            glider_rotate: false,
            idle_breath: true,
            size_scale: 1.15,
        }
    }
}
