use crate::display::DpiMode;
use analysis_engine::AnalysisConfig;
use render_engine::{Palette, View, WaveformColorMode};
use serde::{Deserialize, Serialize};

/// No device ID, capture state or samples are persisted.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub analysis: AnalysisConfig,
    pub view: View,
    pub layout: Layout,
    pub fps: u32,
    pub vsync: bool,
    pub always_on_top: bool,
    pub diagnostics: bool,
    pub width: u32,
    pub height: u32,
    pub floating: bool,
    pub strip_width: u32,
    pub strip_height: u32,
    pub strip_ms: u32,
    pub strip_gain_db: f32,
    pub strip_pin: bool,
    // Accept profiles saved by the earlier position-lock toolbar.
    #[serde(skip_serializing)]
    pub strip_position_locked: bool,
    pub dock_configured: bool,
    pub reserve_screen: bool,
    pub dock_bottom: bool,
    #[serde(rename = "keep_toolbar_visible", alias = "toolbar_pinned")]
    pub toolbar_pinned: bool,
    pub loudness: Loudness,
    pub theme: ThemeName,
    pub modules: ModulesConfig,
    pub waveform: WaveformOptions,
    pub terrain: TerrainOptions,
    pub cymatics: CymaticsOptions,
    pub routing: ChannelRoutingConfig,
    pub access_mode: SourceAccessMode,
    pub dpi_mode: DpiMode,
    pub ui_scale: f32,
    pub language: Language,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Id,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loudness {
    #[default]
    Momentary,
    ShortTerm,
    Integrated,
    TruePeak,
}

impl Loudness {
    pub fn label(self) -> &'static str {
        match self {
            Self::Momentary => "Momentary (400ms)",
            Self::ShortTerm => "Short-Term (3s)",
            Self::Integrated => "Integrated",
            Self::TruePeak => "True Peak (dBTP)",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Momentary => Self::ShortTerm,
            Self::ShortTerm => Self::Integrated,
            Self::Integrated => Self::TruePeak,
            Self::TruePeak => Self::Momentary,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Studio,
    Stack,
    Spectrum,
    History,
    Waveform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModuleKind {
    Oscilloscope,
    Stereometer,
    Spectrogram,
    Vu,
    Waveform,
    Spectrum,
    Loudness,
    WaveTerrain,
    DigitalCymatics,
}

impl ModuleKind {
    pub const ALL: [Self; 9] = [
        Self::Oscilloscope,
        Self::Stereometer,
        Self::Spectrogram,
        Self::Vu,
        Self::Waveform,
        Self::Spectrum,
        Self::Loudness,
        Self::WaveTerrain,
        Self::DigitalCymatics,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Oscilloscope => 0,
            Self::Stereometer => 1,
            Self::Spectrogram => 2,
            Self::Vu => 3,
            Self::Waveform => 4,
            Self::Spectrum => 5,
            Self::Loudness => 6,
            Self::WaveTerrain => 7,
            Self::DigitalCymatics => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Oscilloscope => "Oscilloscope",
            Self::Stereometer => "Stereometer",
            Self::Spectrogram => "Spectrogram",
            Self::Vu => "VU",
            Self::Waveform => "Waveform",
            Self::Spectrum => "Spectrum",
            Self::Loudness => "Loudness",
            Self::WaveTerrain => "Wave Terrain",
            Self::DigitalCymatics => "Digital Cymatics",
        }
    }

    pub fn default_weight(self) -> f32 {
        match self {
            Self::Waveform | Self::WaveTerrain => 4.2,
            Self::DigitalCymatics => 2.6,
            Self::Spectrum => 2.6,
            Self::Spectrogram => 2.6,
            Self::Oscilloscope => 1.5,
            Self::Stereometer => 1.2,
            Self::Vu => 1.2,
            Self::Loudness => 0.72,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModulesConfig {
    #[serde(deserialize_with = "read_order")]
    pub order: [ModuleKind; 9],
    #[serde(deserialize_with = "read_enabled")]
    pub enabled: [bool; 9],
    #[serde(deserialize_with = "read_scale")]
    pub scale: [f32; 9],
}

impl Default for ModulesConfig {
    fn default() -> Self {
        let mut enabled = [false; 9];
        enabled[ModuleKind::Waveform.index()] = true;
        enabled[ModuleKind::Loudness.index()] = true;
        Self {
            order: [
                ModuleKind::Waveform,
                ModuleKind::WaveTerrain,
                ModuleKind::DigitalCymatics,
                ModuleKind::Spectrum,
                ModuleKind::Spectrogram,
                ModuleKind::Oscilloscope,
                ModuleKind::Stereometer,
                ModuleKind::Vu,
                ModuleKind::Loudness,
            ],
            enabled,
            scale: [1.0; 9],
        }
    }
}

impl ModulesConfig {
    pub fn is_enabled(&self, kind: ModuleKind) -> bool {
        self.enabled[kind.index()]
    }

    pub fn set_enabled(&mut self, kind: ModuleKind, on: bool) {
        self.enabled[kind.index()] = on;
    }

    pub fn toggle(&mut self, kind: ModuleKind) {
        let idx = kind.index();
        self.enabled[idx] = !self.enabled[idx];
    }

    pub fn active(&self) -> Vec<ModuleKind> {
        self.order
            .iter()
            .copied()
            .filter(|m| self.is_enabled(*m))
            .collect()
    }

    pub fn weight(&self, kind: ModuleKind) -> f32 {
        kind.default_weight() * self.scale[kind.index()].clamp(0.5, 2.5)
    }

    pub fn cycle_scale(&mut self, kind: ModuleKind) {
        let s = &mut self.scale[kind.index()];
        *s = if *s < 0.9 {
            1.0
        } else if *s < 1.35 {
            1.5
        } else if *s < 1.85 {
            2.0
        } else {
            0.7
        };
    }

    pub fn move_left(&mut self, kind: ModuleKind) {
        let Some(pos) = self.order.iter().position(|&m| m == kind) else {
            return;
        };
        if let Some(prev) = self.order[..pos].iter().rposition(|m| self.is_enabled(*m)) {
            self.order.swap(prev, pos);
        }
    }

    pub fn move_right(&mut self, kind: ModuleKind) {
        let Some(pos) = self.order.iter().position(|&m| m == kind) else {
            return;
        };
        if let Some(rel) = self.order[pos + 1..]
            .iter()
            .position(|m| self.is_enabled(*m))
        {
            self.order.swap(pos, pos + 1 + rel);
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self
            .scale
            .iter()
            .any(|s| !s.is_finite() || !(0.5..=2.5).contains(s))
        {
            return Err("invalid module width scale");
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeName {
    Ak,
    CloudNone,
    CoolEdit,
    Corporate,
    #[default]
    Direct,
    Dsg,
    Foam,
    GrowCold,
    Gunk,
    LightShard,
    Lockshawty,
    LowContrast,
    MidnightKids,
    Ocular,
    RedSky,
    Redza,
    ShadesOfPurple,
    Solar,
    SoundForge,
    Untwinxer,
}

impl ThemeName {
    pub const ALL: [Self; 20] = [
        Self::Ak,
        Self::CloudNone,
        Self::CoolEdit,
        Self::Corporate,
        Self::Direct,
        Self::Dsg,
        Self::Foam,
        Self::GrowCold,
        Self::Gunk,
        Self::LightShard,
        Self::Lockshawty,
        Self::LowContrast,
        Self::MidnightKids,
        Self::Ocular,
        Self::RedSky,
        Self::Redza,
        Self::ShadesOfPurple,
        Self::Solar,
        Self::SoundForge,
        Self::Untwinxer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ak => "AK",
            Self::CloudNone => "CloudNone",
            Self::CoolEdit => "Cool Edit",
            Self::Corporate => "Corperate",
            Self::Direct => "Direct",
            Self::Dsg => "dsg",
            Self::Foam => "Foam",
            Self::GrowCold => "Grow Cold",
            Self::Gunk => "Gunk",
            Self::LightShard => "Light Shard",
            Self::Lockshawty => "Lockshawty",
            Self::LowContrast => "Low Contrast",
            Self::MidnightKids => "Midnight Kids",
            Self::Ocular => "Ocular",
            Self::RedSky => "Red Sky",
            Self::Redza => "Redza",
            Self::ShadesOfPurple => "Shades of Purple",
            Self::Solar => "Solar",
            Self::SoundForge => "Sound Forge",
            Self::Untwinxer => "Untwinxer",
        }
    }

    /// Returns `(accent_rgb, meter_bg_rgb)` in 0..1 sRGB for GPU shaders.
    pub fn meter_colors(self) -> ([f32; 3], [f32; 3]) {
        let (acc, bg) = match self {
            Self::Direct => (0xa8bbd9, 0x000000),
            Self::Ak => (0xf25f5c, 0x050507),
            Self::CloudNone => (0x7cc6fe, 0x04070e),
            Self::CoolEdit => (0x3df58b, 0x020c06),
            Self::Corporate => (0x9fb3cc, 0x0a0d12),
            Self::Dsg => (0xd9f99d, 0x050705),
            Self::Foam => (0x7ae5d3, 0x050c0c),
            Self::GrowCold => (0x8ab4f8, 0x03070f),
            Self::Gunk => (0xb5d94b, 0x070a04),
            Self::LightShard => (0x38bdf8, 0x0c1118),
            Self::Lockshawty => (0xf472b6, 0x09040a),
            Self::LowContrast => (0x9ca3af, 0x0d0f12),
            Self::MidnightKids => (0xc084fc, 0x06040f),
            Self::Ocular => (0x34d399, 0x040908),
            Self::RedSky => (0xfb7185, 0x0b0507),
            Self::Redza => (0xef4444, 0x080304),
            Self::ShadesOfPurple => (0xb362ff, 0x0d081d),
            Self::Solar => (0xfbbf24, 0x0b0803),
            Self::SoundForge => (0x60a5fa, 0x04070d),
            Self::Untwinxer => (0xe879f9, 0x07040c),
        };
        let to_rgb = |hex: u32| {
            [
                ((hex >> 16) & 255) as f32 / 255.0,
                ((hex >> 8) & 255) as f32 / 255.0,
                (hex & 255) as f32 / 255.0,
            ]
        };
        (to_rgb(acc), to_rgb(bg))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaveformHistory {
    #[default]
    Off,
    Fast,
    Slow,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel2 {
    #[default]
    Off,
    Left,
    Right,
    Mid,
    Side,
    Pan,
}

impl Channel2 {
    pub fn channel(self) -> Option<analysis_engine::Channel> {
        use analysis_engine::Channel;
        Some(match self {
            Self::Off => return None,
            Self::Left => Channel::Left,
            Self::Right => Channel::Right,
            Self::Mid => Channel::Mid,
            Self::Side => Channel::Side,
            Self::Pan => Channel::Pan,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WaveformOptions {
    pub channel_2: Channel2,
    pub history: WaveformHistory,
    pub speed: f32,
    pub sync_speed: bool,
    pub loop_mode: bool,
    pub timecode_overlay: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerrainOptions {
    pub channel: analysis_engine::Channel,
    pub color_mode: WaveformColorMode,
    pub options: WaveformOptions,
    pub ms: u32,
    pub gain_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CymaticsOptions {
    pub channel: analysis_engine::Channel,
    pub gain_db: f32,
    pub complexity: u32,
    pub response_ms: f32,
    pub node_width: f32,
}

impl Default for CymaticsOptions {
    fn default() -> Self {
        Self {
            channel: analysis_engine::Channel::Mid,
            gain_db: 12.,
            complexity: 8,
            response_ms: 180.,
            node_width: 0.12,
        }
    }
}

impl Default for TerrainOptions {
    fn default() -> Self {
        Self {
            channel: analysis_engine::Channel::Mid,
            color_mode: WaveformColorMode::MultiBand,
            options: WaveformOptions::default(),
            ms: 4000,
            gain_db: 3.,
        }
    }
}

impl Default for WaveformOptions {
    fn default() -> Self {
        Self {
            channel_2: Channel2::Off,
            history: WaveformHistory::Off,
            speed: 1.0,
            sync_speed: false,
            loop_mode: false,
            timecode_overlay: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChannelRoutingConfig {
    pub left: u8,
    pub right: u8,
    pub mono: bool,
}

impl Default for ChannelRoutingConfig {
    fn default() -> Self {
        Self {
            left: 0,
            right: 1,
            mono: false,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceAccessMode {
    #[default]
    All,
    SystemOutputOnly,
    InputOnly,
    AppAndDawOnly,
}

impl SourceAccessMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::SystemOutputOnly => "OS Output",
            Self::InputOnly => "Input Only",
            Self::AppAndDawOnly => "App / DAW",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            analysis: AnalysisConfig::default(),
            view: View {
                palette: Palette::Default,
                color_mode: WaveformColorMode::MultiBand,
                ..View::default()
            },
            layout: Layout::Studio,
            fps: 60,
            vsync: true,
            always_on_top: false,
            diagnostics: false,
            width: 1280,
            height: 720,
            floating: true,
            // 0 = unset: resolved to the full monitor width on first run
            // (see ResolvedDpi::fit_compact_bar). Once the user resizes the
            // bar, its own width is stored here and preserved.
            strip_width: 0,
            strip_height: 136,
            strip_ms: 4000,
            strip_gain_db: 3.0,
            strip_pin: true,
            strip_position_locked: false,
            dock_configured: false,
            reserve_screen: false,
            dock_bottom: false,
            toolbar_pinned: false,
            loudness: Loudness::Momentary,
            theme: ThemeName::Direct,
            modules: ModulesConfig::default(),
            waveform: WaveformOptions::default(),
            terrain: TerrainOptions::default(),
            cymatics: CymaticsOptions::default(),
            routing: ChannelRoutingConfig::default(),
            access_mode: SourceAccessMode::All,
            dpi_mode: DpiMode::Auto,
            ui_scale: 1.0,
            language: Language::En,
        }
    }
}

#[test]
fn terrain_is_independent_after_reload() {
    let mut s = Settings::default();
    s.terrain.channel = analysis_engine::Channel::Side;
    s.terrain.options.speed = 2.;
    s.terrain.gain_db = -6.;
    let terrain = s.terrain_settings();
    s.analysis.channel = analysis_engine::Channel::Left;
    s.strip_gain_db = 8.;
    s.waveform.speed = 0.5;
    let saved: Settings = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
    assert_eq!(saved.effective_strip_ms(), 8000);
    assert_eq!(saved.strip_gain_db, 8.);
    assert_eq!(saved.terrain_settings(), terrain);
    assert_eq!(terrain.effective_strip_ms(), 2000);
}

impl Settings {
    pub fn terrain_settings(mut self) -> Self {
        self.analysis.channel = self.terrain.channel;
        self.view.color_mode = self.terrain.color_mode;
        self.waveform = self.terrain.options;
        self.strip_ms = self.terrain.ms;
        self.strip_gain_db = self.terrain.gain_db;
        self
    }

    pub fn effective_strip_ms(self) -> u32 {
        let base = self.strip_ms as f32 / self.waveform.speed.clamp(0.1, 4.0);
        (base.round() as u32).clamp(50, 10_000)
    }

    pub fn analysis_config(self) -> AnalysisConfig {
        if self.floating {
            AnalysisConfig {
                extended: true,
                secondary: self.waveform.channel_2.channel(),
                waveform_ms: self.effective_strip_ms(),
                ..self.analysis
            }
        } else {
            self.analysis
        }
    }

    pub fn display(self) -> View {
        self.display_for_dpi(1.0)
    }

    pub fn display_for_dpi(self, dpi_scale: f32) -> View {
        let (accent_rgb, meter_bg_rgb) = self.theme.meter_colors();
        View {
            ribbon: self.floating,
            // Legacy studio ramps must not override the floating theme.
            palette: if self.floating
                && self.view.color_mode == WaveformColorMode::MultiBand
                && !Palette::ALL_COLOR_MAPS.contains(&self.view.palette)
            {
                Palette::Default
            } else {
                self.view.palette
            },
            gain_db: if self.floating {
                self.strip_gain_db
            } else {
                self.view.gain_db
            },
            accent_rgb,
            meter_bg_rgb,
            dpi_scale: dpi_scale.clamp(0.5, 6.0),
            ..self.view
        }
    }

    pub fn pinned(&mut self) -> &mut bool {
        if self.floating {
            &mut self.strip_pin
        } else {
            &mut self.always_on_top
        }
    }

    pub fn is_pinned(self) -> bool {
        if self.floating {
            self.strip_pin
        } else {
            self.always_on_top
        }
    }

    pub fn window_size(&self) -> (u32, u32) {
        if self.floating {
            (self.strip_width, self.strip_height)
        } else {
            (self.width, self.height)
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.version != 1 {
            return Err("unsupported settings version");
        }
        if !(480..=16384).contains(&self.width) || !(360..=16384).contains(&self.height) {
            return Err("invalid window dimensions");
        }
        if !matches!(self.fps, 30 | 60 | 120) {
            return Err("invalid frame rate");
        }
        // strip_width may be 0 only as the unset/default sentinel; the
        // display layer resolves it to a real width before the window opens.
        if !(self.strip_width == 0 || (320..=16384).contains(&self.strip_width))
            || !(48..=8192).contains(&self.strip_height)
            || !(50..=10000).contains(&self.strip_ms)
            || !(-48.0..=48.0).contains(&self.strip_gain_db)
        {
            return Err("invalid floating meter dimensions or range");
        }
        if !self.ui_scale.is_finite() || !(0.5..=4.0).contains(&self.ui_scale) {
            return Err("UI scale must be between 0.5 and 4.0");
        }
        if !(50..=10000).contains(&self.terrain.ms)
            || !(-48.0..=48.0).contains(&self.terrain.gain_db)
            || !(0.1..=4.0).contains(&self.terrain.options.speed)
        {
            return Err("invalid terrain settings");
        }
        if !self.waveform.speed.is_finite() || !(0.1..=4.0).contains(&self.waveform.speed) {
            return Err("invalid waveform speed");
        }
        if self.routing.left >= 32 || self.routing.right >= 32 {
            return Err("invalid channel routing index");
        }
        if !(-24.0..=36.0).contains(&self.cymatics.gain_db)
            || !(2..=16).contains(&self.cymatics.complexity)
            || !(20.0..=1000.0).contains(&self.cymatics.response_ms)
            || !(0.03..=0.4).contains(&self.cymatics.node_width)
        {
            return Err("invalid cymatics settings");
        }
        self.modules.validate()?;
        self.analysis.validate()?;
        self.view.validate()?;
        if self.view.multiband && !self.analysis.extended {
            return Err("multiband waveform requires extended meters");
        }
        Ok(())
    }
}

#[test]
fn cymatics_presets_round_trip_and_old_module_lists_migrate() {
    let mut s = Settings::default();
    s.modules.set_enabled(ModuleKind::DigitalCymatics, true);
    s.cymatics.channel = analysis_engine::Channel::Side;
    s.cymatics.complexity = 12;
    let text = toml::to_string(&s).unwrap();
    assert_eq!(toml::from_str::<Settings>(&text).unwrap(), s);
    for count in [7, 8] {
        let mut old = toml::Value::try_from(Settings::default()).unwrap();
        let modules = old.get_mut("modules").unwrap();
        for key in ["order", "scale", "enabled"] {
            let list = modules.get_mut(key).unwrap().as_array_mut().unwrap();
            if key == "order" {
                list.retain(|v| {
                    v.as_str() != Some("DigitalCymatics")
                        && (count == 8 || v.as_str() != Some("WaveTerrain"))
                });
            } else {
                list.truncate(count);
            }
        }
        let loaded: Settings = old.try_into().unwrap();
        assert_eq!(loaded.modules.order.len(), 9);
        assert!(!loaded.modules.is_enabled(ModuleKind::DigitalCymatics));
        loaded.validate().unwrap();
    }
    s.cymatics.gain_db = f32::NAN;
    assert!(s.validate().is_err());
}

fn read_order<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[ModuleKind; 9], D::Error> {
    let mut values = Vec::<ModuleKind>::deserialize(d)?;
    if values.len() == 7 {
        values.push(ModuleKind::WaveTerrain);
    }
    if values.len() == 8 {
        values.push(ModuleKind::DigitalCymatics);
    }
    values
        .try_into()
        .map_err(|_| serde::de::Error::custom("expected 7, 8 or 9 modules"))
}

fn read_scale<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f32; 9], D::Error> {
    let mut values = Vec::<f32>::deserialize(d)?;
    if values.len() == 7 {
        values.push(1.0);
    }
    if values.len() == 8 {
        values.push(1.0);
    }
    values
        .try_into()
        .map_err(|_| serde::de::Error::custom("expected 7, 8 or 9 modules"))
}

fn read_enabled<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[bool; 9], D::Error> {
    let mut values = Vec::<bool>::deserialize(d)?;
    if values.len() == 7 {
        values.push(false);
    }
    if values.len() == 8 {
        values.push(false);
    }
    values
        .try_into()
        .map_err(|_| serde::de::Error::custom("expected 7, 8 or 9 modules"))
}
