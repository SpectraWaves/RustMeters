use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scale {
    Log,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Palette {
    Default,
    DefaultBlurFriendly,
    Crest,
    Cubehelix,
    Flare,
    Fruity,
    Grey,
    Inferno,
    Magma,
    Mako,
    Plasma,
    Rainbow,
    Rocket,
    Untwinxer,
    Viridis,
    Aurora,
    Ember,
    Ice,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum SpectrumMode {
    Fft = 0,
    ColorBars = 1,
    #[default]
    Both = 2,
}

impl SpectrumMode {
    pub const ALL: [Self; 3] = [Self::Fft, Self::ColorBars, Self::Both];
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaveformColorMode {
    Static,
    #[default]
    MultiBand,
    ColorMap,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum StereoStyle {
    #[default]
    Dots = 0,
    Trace = 1,
    Glow = 2,
}

impl StereoStyle {
    pub const ALL: [Self; 3] = [Self::Dots, Self::Trace, Self::Glow];
}

impl Palette {
    pub const ALL_COLOR_MAPS: [Self; 15] = [
        Self::Crest,
        Self::Cubehelix,
        Self::DefaultBlurFriendly,
        Self::Default,
        Self::Flare,
        Self::Fruity,
        Self::Grey,
        Self::Inferno,
        Self::Magma,
        Self::Mako,
        Self::Plasma,
        Self::Rainbow,
        Self::Rocket,
        Self::Untwinxer,
        Self::Viridis,
    ];

    /// Interpolate the same sRGB stops used by the GPU for CPU-painted meters.
    pub fn sample(self, position: f32) -> [u8; 3] {
        let stops = self.lut([0.; 3], [0.; 3]);
        let t = position.clamp(0., 1.) * 5.;
        let i = (t as usize).min(4);
        std::array::from_fn(|c| {
            let a = stops[i][c];
            ((a + (stops[i + 1][c] - a) * (t - i as f32)) * 255.).round() as u8
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::DefaultBlurFriendly => "Default (Blur Friendly)",
            Self::Crest => "Crest",
            Self::Cubehelix => "Cubehelix",
            Self::Flare => "Flare",
            Self::Fruity => "Fruity",
            Self::Grey => "Grey",
            Self::Inferno => "Inferno",
            Self::Magma => "Magma",
            Self::Mako => "Mako",
            Self::Plasma => "Plasma",
            Self::Rainbow => "Rainbow",
            Self::Rocket => "Rocket",
            Self::Untwinxer => "Untwinxer",
            Self::Viridis => "Viridis",
            Self::Aurora => "Aurora",
            Self::Ember => "Ember",
            Self::Ice => "Ice",
        }
    }

    /// Display-referred sRGB color ramps. The palette is independent of history
    /// data so the entire waterfall and waveform can be recolored on the fly.
    pub(crate) fn lut(self, accent: [f32; 3], meter_bg: [f32; 3]) -> [[f32; 4]; 6] {
        let ramp = match self {
            Self::Default => [0x04070e, 0x1e387a, 0x3b8cff, 0xc74fff, 0xff3b6b, 0xfff3f8],
            Self::DefaultBlurFriendly => {
                [0x050810, 0x204088, 0x4598ff, 0x9970ff, 0xff6085, 0xf2f6ff]
            }
            Self::Crest => [0x091620, 0x1c4569, 0x28718e, 0x469d89, 0x8cc98c, 0xdff2b8],
            Self::Cubehelix => [0x08070f, 0x1b3328, 0x624326, 0xa84b6b, 0xb88cd8, 0xf3e8fa],
            Self::Flare => [0x1c0d24, 0x5c1d4c, 0xa82e58, 0xe0584d, 0xf09250, 0xf8d493],
            Self::Fruity => [0x080d14, 0x1d4d57, 0x47a078, 0xd8c94b, 0xff6f3c, 0xffeef2],
            Self::Grey => [0x050506, 0x2a2d33, 0x595e68, 0x8d93a0, 0xc4cad6, 0xf7f9fc],
            Self::Inferno => [0x060412, 0x3b0f6f, 0x8c2981, 0xde4968, 0xfe9f6d, 0xfcfdbf],
            Self::Magma => [0x060412, 0x36106b, 0x822581, 0xd4426e, 0xfe9f6d, 0xfcfdbf],
            Self::Mako => [0x0b050f, 0x271b4a, 0x364d84, 0x3582a2, 0x5bc2ad, 0xdef5e5],
            Self::Plasma => [0x0d0887, 0x5b02a3, 0x9a179b, 0xcb4679, 0xed7953, 0xf0f921],
            Self::Rainbow => [0x1a0b3b, 0x2060e8, 0x18c4a8, 0x8ce63c, 0xffa028, 0xff3050],
            Self::Rocket => [0x080614, 0x43184b, 0x8e245c, 0xd93c54, 0xf4845e, 0xfaebdd],
            Self::Untwinxer => [0x060914, 0x1d2b64, 0x4a55a8, 0x9b6bff, 0xff62b0, 0xf2f4ff],
            Self::Viridis => [0x0a071b, 0x3b528b, 0x21918c, 0x5ec962, 0xbade28, 0xfde725],
            Self::Aurora => [0x09111c, 0x1b2548, 0x3d4ca8, 0x178db1, 0x62e9c0, 0xf5ffb1],
            Self::Ember => [0x110f1a, 0x352046, 0x872b64, 0xdd4955, 0xff9749, 0xfff0ba],
            Self::Ice => [0x051020, 0x0f2342, 0x134d8f, 0x2089d0, 0x6dd7fc, 0xf2ffff],
        };
        let extra = [
            accent[0],
            accent[1],
            accent[2],
            meter_bg[0],
            meter_bg[1],
            meter_bg[2],
        ];
        std::array::from_fn(|i| {
            let rgb = ramp[i];
            [
                ((rgb >> 16) & 255) as f32 / 255.0,
                ((rgb >> 8) & 255) as f32 / 255.0,
                (rgb & 255) as f32 / 255.0,
                extra[i],
            ]
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct View {
    pub scale: Scale,
    pub palette: Palette,
    pub color_mode: WaveformColorMode,
    pub floor_db: f32,
    pub ceiling_db: f32,
    pub gain_db: f32,
    pub history_secs: f32,
    pub stereo_style: StereoStyle,
    pub stereo_width: f32,
    pub multiband: bool,
    pub peak_hold: bool,
    pub spectrum_mode: SpectrumMode,
    /// Opacity of the Spectrum Color Bars overlay (0.0..=1.0).
    pub color_bars_opacity: f32,
    /// A single full-band envelope, colored by the relative band levels.
    pub ribbon: bool,
    /// Accent color for Static waveform & spectrum line (sRGB 0..1).
    pub accent_rgb: [f32; 3],
    /// Meter canvas background color (sRGB 0..1).
    pub meter_bg_rgb: [f32; 3],
    /// Effective display scale (physical pixels per logical point, 0.5..=6.0).
    pub dpi_scale: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            scale: Scale::Log,
            palette: Palette::Aurora,
            color_mode: WaveformColorMode::MultiBand,
            floor_db: -96.0,
            ceiling_db: 0.0,
            gain_db: 0.0,
            history_secs: 10.0,
            stereo_style: StereoStyle::Dots,
            stereo_width: 1.,
            multiband: false,
            peak_hold: true,
            spectrum_mode: SpectrumMode::Both,
            color_bars_opacity: 0.85,
            ribbon: false,
            accent_rgb: [0.66, 0.75, 0.87],
            meter_bg_rgb: [0.0, 0.0, 0.0],
            dpi_scale: 1.0,
        }
    }
}

impl View {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(0.5..=2.0).contains(&self.stereo_width) {
            return Err("Invalid stereo display width");
        }
        if !(-160.0..=-20.0).contains(&self.floor_db) {
            return Err("Display floor must be between -160 and -20 dB");
        }
        if !(-12.0..=24.0).contains(&self.ceiling_db) {
            return Err("Display ceiling must be between -12 and 24 dB");
        }
        if !(-48.0..=48.0).contains(&self.gain_db) {
            return Err("Display gain must be between -48 and 48 dB");
        }
        if !(1.0..=30.0).contains(&self.history_secs) {
            return Err("History length must be between 1 and 30 seconds");
        }
        if !self.dpi_scale.is_finite() || !(0.5..=6.0).contains(&self.dpi_scale) {
            return Err("DPI scale must be between 0.5 and 6.0");
        }
        if !self.color_bars_opacity.is_finite() || !(0.0..=1.0).contains(&self.color_bars_opacity) {
            return Err("Color bars opacity must be between 0.0 and 1.0");
        }
        Ok(())
    }

    pub fn frequency_range(&self, sample_rate: u32) -> [f32; 2] {
        let nyquist = sample_rate as f32 * 0.5;
        match self.scale {
            Scale::Linear => [0.0, nyquist],
            Scale::Log => [20.0, nyquist.min(20_000.0)],
        }
    }

    /// Normalized axis coordinate. Out-of-range frequencies lie outside 0..1.
    pub fn frequency_x(&self, hz: f32, sample_rate: u32) -> f32 {
        let [lo, hi] = self.frequency_range(sample_rate);
        if hi <= lo {
            return 0.0;
        }
        match self.scale {
            Scale::Log => (hz.max(f32::MIN_POSITIVE) / lo).ln() / (hi / lo).ln(),
            Scale::Linear => hz / hi,
        }
    }

    pub fn frequency_hz(&self, x: f32, sample_rate: u32) -> f32 {
        let [lo, hi] = self.frequency_range(sample_rate);
        match self.scale {
            Scale::Log => lo * (hi / lo).powf(x),
            Scale::Linear => x * hi,
        }
    }
}

/// Physical viewport in pixels with its origin at the top left.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub(crate) fn visible(self) -> bool {
        self.width >= 1.0
            && self.height >= 1.0
            && self.x >= 0.0
            && self.y >= 0.0
            && (self.x + self.y + self.width + self.height).is_finite()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Layout {
    pub spectrum: Rect,
    pub spectrogram: Rect,
    pub waveform: Rect,
    pub stereo: Rect,
    pub scope: Rect,
    pub levels: Rect,
}

impl Layout {
    pub(crate) fn rects(self) -> [Rect; 6] {
        [
            self.spectrum,
            self.spectrogram,
            self.waveform,
            self.stereo,
            self.scope,
            self.levels,
        ]
    }
}
