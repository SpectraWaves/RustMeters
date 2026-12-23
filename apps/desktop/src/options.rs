use app_config::{DpiMode, SourceAccessMode};
use audio_capture::{DEFAULT_DAW_BRIDGE_PORT, Source};
use std::time::Duration;

pub const USAGE: &str = "MiniMeters Open Source
    desktop [--output | --input | --daw-bridge | --demo | --silence | --no-audio]
            [--access all|output|input|daw] [--floating | --studio]
            [--no-update-check]
            [--dpi auto|native|tv|<scale|percent%>]
            [--reserve-top | --reserve-bottom] [--extended] [--fft N] [--hop H] [--fps 30|60|120]
            [--history SECONDS] [--seconds N] [--warmup N] [--smoke]
    desktop --list-devices
    desktop --help

By default, desktop opens as a frameless bar and syncs to OS Default Output audio.
Use --dpi to force a scale mode (e.g. --dpi auto, --dpi tv, --dpi 200%, --dpi 3.0).
Use --access to restrict sources (e.g. --access input or --access daw).
Timed runs use factory defaults and never overwrite your settings.
Set WGPU_BACKEND=dx12 or vulkan to force a graphics backend.";

#[derive(Default)]
pub struct Options {
    pub source: Option<Source>,
    pub no_audio: bool,
    pub access: Option<SourceAccessMode>,
    pub dpi_mode: Option<DpiMode>,
    pub ui_scale: Option<f32>,
    pub seconds: Option<Duration>,
    pub warmup: Duration,
    pub smoke: bool,
    pub extended: bool,
    pub no_update_check: bool,
    pub floating: Option<bool>,
    pub reserve_bottom: Option<bool>,
    pub fft: Option<usize>,
    pub hop: Option<usize>,
    pub fps: Option<u32>,
    pub history: Option<f32>,
    pub list: bool,
    pub help: bool,
}

impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(key) = args.next() {
            let mut number = || {
                args.next()
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|n| *n <= 86400)
                    .ok_or_else(|| format!("Invalid or missing number for {key}"))
            };
            match key.as_str() {
                "--reserve-top" => options.reserve_bottom = Some(false),
                "--reserve-bottom" => options.reserve_bottom = Some(true),
                "--demo" => options.source = Some(Source::Demo),
                "--silence" => options.source = Some(Source::Silence),
                "--output" | "--loopback" => options.source = Some(Source::default_os_audio()),
                "--input" => options.source = Some(Source::Input(None)),
                "--daw-bridge" => {
                    options.source = Some(Source::DawBridge {
                        port: DEFAULT_DAW_BRIDGE_PORT,
                    })
                }
                "--no-audio" => options.no_audio = true,
                "--no-update-check" => options.no_update_check = true,
                "--access" => {
                    let val = args.next().ok_or_else(|| {
                        "Missing mode for --access (all|output|input|daw)".to_owned()
                    })?;
                    options.access = Some(match val.to_ascii_lowercase().as_str() {
                        "all" => SourceAccessMode::All,
                        "output" | "os" | "loopback" => SourceAccessMode::SystemOutputOnly,
                        "input" | "mic" => SourceAccessMode::InputOnly,
                        "daw" | "app" => SourceAccessMode::AppAndDawOnly,
                        _ => return Err(format!("Unknown --access mode '{val}'\n{USAGE}")),
                    });
                }
                "--dpi" => {
                    let val = args.next().ok_or_else(|| {
                        "Missing value for --dpi (auto|native|tv|<scale>)".to_owned()
                    })?;
                    match val.to_ascii_lowercase().as_str() {
                        "auto" => options.dpi_mode = Some(DpiMode::Auto),
                        "native" | "os" => options.dpi_mode = Some(DpiMode::OsNative),
                        "tv" | "large" => options.dpi_mode = Some(DpiMode::Tv),
                        raw => {
                            let parsed = if let Some(pct) = raw.strip_suffix('%') {
                                pct.parse::<f32>().ok().map(|p| p / 100.0)
                            } else {
                                raw.parse::<f32>().ok()
                            };
                            let Some(scale) =
                                parsed.filter(|s| s.is_finite() && (0.5..=4.0).contains(s))
                            else {
                                return Err(format!(
                                    "Invalid --dpi value '{val}' (use auto|native|tv|0.5..4.0|50%..400%)\n{USAGE}"
                                ));
                            };
                            options.dpi_mode = Some(DpiMode::Custom);
                            options.ui_scale = Some(scale);
                        }
                    }
                }
                "--list-devices" => options.list = true,
                "--smoke" => options.smoke = true,
                "--extended" => options.extended = true,
                "--floating" => options.floating = Some(true),
                "--studio" => options.floating = Some(false),
                "--seconds" => options.seconds = Some(Duration::from_secs(number()?.max(1).into())),
                "--warmup" => options.warmup = Duration::from_secs(number()?.into()),
                "--fft" => options.fft = Some(number()? as usize),
                "--hop" => options.hop = Some(number()? as usize),
                "--history" => options.history = Some(number()? as f32),
                "--fps" => options.fps = Some(number()?),
                "--help" | "-h" => options.help = true,
                _ => return Err(format!("Unknown option {key}\n{USAGE}")),
            }
        }
        if options.smoke {
            options.source = Some(Source::Demo);
            options.seconds = Some(Duration::from_secs(5));
            options.extended = true;
            options.history = Some(1.);
        }
        Ok(options)
    }
}
