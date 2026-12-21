use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};

use audio_core::{Format, PacketTime};
use cpal::{
    ErrorKind, FromSample, SampleFormat, SizedSample, SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::{
    AudioSink, Device, Source,
    backend::{Backend, Result, Session},
    provider::StreamInfo,
    routing::AtomicRouting,
};

const MAX_CHANNELS: u16 = 32;

pub(crate) fn enumerate(devices: &mut Vec<Device>) -> Result<()> {
    for device in cpal::default_host().input_devices()? {
        if let (Ok(id), Ok(info)) = (device.id(), device.description()) {
            let mut dev = Device::new(
                format!("Input · {}", info.name()),
                Source::Input(Some(id.to_string())),
            );
            if let Ok(cfg) = device.default_input_config() {
                dev = dev.with_channels(cfg.channels());
            }
            devices.push(dev);
        }
    }
    Ok(())
}

fn negotiate(device: &cpal::Device) -> Result<SupportedStreamConfig> {
    let default = device.default_input_config();
    if let Ok(config) = &default
        && !config.sample_format().is_dsd()
        && (1..=MAX_CHANNELS).contains(&config.channels())
        && Format::new(config.sample_rate(), config.channels().min(2)).is_ok()
    {
        return Ok(*config);
    }
    let ranges = device.supported_input_configs()?;
    // Consider only rates explicitly reported by this endpoint.
    let mut configs = ranges
        .filter(|range| {
            (1..=MAX_CHANNELS).contains(&range.channels()) && !range.sample_format().is_dsd()
        })
        .collect::<Vec<_>>();
    configs.sort_by(|a, b| b.cmp_default_heuristics(a));
    for range in configs {
        for rate in [48_000, 44_100, 96_000, 192_000, range.max_sample_rate()] {
            if let Some(config) = range.try_with_sample_rate(rate)
                && Format::new(rate, config.channels().min(2)).is_ok()
            {
                return Ok(config);
            }
        }
    }
    let config = default?;
    Format::new(config.sample_rate(), config.channels().min(2))?;
    Err("No supported PCM input format".into())
}

pub(crate) fn open(id: Option<String>, session: Session) -> Result<(Backend, StreamInfo)> {
    let host = cpal::default_host();
    let device = match id {
        Some(id) => host.device_by_id(&id.parse()?),
        None => host.default_input_device(),
    }
    .ok_or("Audio input unavailable")?;
    if !device.supports_input() {
        return Err("Selected endpoint is not an audio input".into());
    }
    let config = negotiate(&device)?;
    let source_channels = config.channels();
    let format = Format::new(config.sample_rate(), source_channels.min(2))?;
    let routing = session.routing.clone();
    let sink = session.bind(format)?;
    let failed = Arc::new(AtomicBool::new(false));
    macro_rules! input {
        ($sample:ty) => {
            build::<$sample>(
                &device,
                config,
                usize::from(source_channels),
                routing.clone(),
                sink,
                failed.clone(),
            )
        };
    }
    let stream = match config.sample_format() {
        SampleFormat::I8 => input!(i8),
        SampleFormat::I16 => input!(i16),
        SampleFormat::I24 => input!(cpal::I24),
        SampleFormat::I32 => input!(i32),
        SampleFormat::I64 => input!(i64),
        SampleFormat::U8 => input!(u8),
        SampleFormat::U16 => input!(u16),
        SampleFormat::U24 => input!(cpal::U24),
        SampleFormat::U32 => input!(u32),
        SampleFormat::U64 => input!(u64),
        SampleFormat::F32 => input!(f32),
        SampleFormat::F64 => input!(f64),
        other => return Err(format!("Unsupported sample type {other}").into()),
    }?;
    stream.play()?;
    Ok((
        Backend::Input {
            _stream: stream,
            failed,
        },
        StreamInfo {
            format,
            source_channels,
        },
    ))
}

fn build<T>(
    device: &cpal::Device,
    config: SupportedStreamConfig,
    source_channels: usize,
    routing: Arc<AtomicRouting>,
    mut sink: AudioSink,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream>
where
    T: SizedSample + 'static,
    f32: FromSample<T>,
{
    let xrun = Arc::new(AtomicBool::new(false));
    let gap = xrun.clone();
    let invalid = failed.clone();
    Ok(device.build_input_stream(
        config.into(),
        move |data: &[T], info| {
            if invalid.load(Relaxed) {
                return;
            }
            let time = PacketTime {
                timestamp_ns: info.timestamp().capture.as_nanos().try_into().ok(),
                gap: gap.swap(false, Relaxed),
                silent: false,
            };
            let route = routing.load();
            if sink
                .try_push_routed(data, source_channels, route, time)
                .is_err()
            {
                invalid.store(true, Relaxed);
            }
        },
        move |error| match error.kind() {
            ErrorKind::Xrun => xrun.store(true, Relaxed),
            ErrorKind::RealtimeDenied => (),
            // Reopen even on transparent rerouting so the new clock gets a new epoch.
            _ => failed.store(true, Relaxed),
        },
        Some(Duration::from_secs(2)),
    )?)
}
