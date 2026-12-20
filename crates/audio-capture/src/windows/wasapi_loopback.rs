use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use audio_core::{Format, PacketTime};
use wasapi::{
    BufferInfo, DeviceEnumerator, DeviceEventCallbacks, Direction, Role, SampleType, StreamMode,
    WasapiError, WaveFormat,
};

use super::Apartment;
use crate::{
    backend::{Ready, Result, Session},
    clock,
    conversion::decode,
    provider::StreamInfo,
};

const MAX_CHANNELS: u16 = 32;

struct Mix {
    format: Format,
    source_channels: u16,
    width: usize,
    float: bool,
}

#[derive(Default)]
struct PacketClock {
    next_position: Option<u64>,
    received: Option<Instant>,
}

impl PacketClock {
    fn observe(&mut self, info: BufferInfo, count: u32, now: Instant) -> (PacketTime, u64) {
        let valid = !info.flags.timestamp_error;
        let jump = valid && self.next_position.is_some_and(|next| next != info.index);
        let missing = if jump {
            info.index
                .saturating_sub(self.next_position.unwrap_or(info.index))
        } else {
            0
        };
        // The first packet has no predecessor. Some drivers set the discontinuity
        // flag on Start. Also break history when playback resumes after no events.
        let gap = self.received.is_some_and(|last| {
            info.flags.data_discontinuity
                || jump
                || now.duration_since(last) >= Duration::from_millis(crate::metrics::STALE_MS)
        });
        self.next_position = valid.then_some(info.index.wrapping_add(count.into()));
        self.received = Some(now);
        (
            PacketTime {
                timestamp_ns: if valid {
                    info.timestamp.checked_mul(100)
                } else {
                    None
                },
                gap,
                silent: info.flags.silent,
            },
            missing,
        )
    }
}

impl Mix {
    fn parse(wave: &WaveFormat) -> Result<Self> {
        let source_channels = wave.get_nchannels();
        if !(1..=MAX_CHANNELS).contains(&source_channels) {
            return Err(format!("Unsupported WASAPI channel count {source_channels}").into());
        }
        let meter_channels = source_channels.min(2);
        let format = Format::new(wave.get_samplespersec(), meter_channels)?;
        let bits = wave.get_bitspersample();
        let float = wave.get_subformat()? == SampleType::Float;
        if !matches!((float, bits), (true, 32 | 64) | (false, 8 | 16 | 24 | 32))
            || wave.get_validbitspersample() > bits
            || wave.get_blockalign() != u32::from(bits / 8) * u32::from(source_channels)
        {
            return Err(format!("Unsupported WASAPI mix format {wave:?}").into());
        }
        Ok(Self {
            format,
            source_channels,
            width: (bits / 8) as usize,
            float,
        })
    }
}

pub(crate) fn capture(
    id: Option<String>,
    session: Session,
    ready: Ready,
    stop: &AtomicBool,
) -> Result<()> {
    let _apartment = Apartment::new()?;
    let enumerator = DeviceEnumerator::new()?;
    let changed = Arc::new(AtomicBool::new(false));
    let _registration = if id.is_none() {
        let signal = changed.clone();
        let mut callbacks = DeviceEventCallbacks::new();
        callbacks.set_default_device_callback(move |direction, role, _| {
            if direction == Direction::Render
                && matches!(role, Role::Console | Role::Multimedia)
            {
                signal.store(true, Relaxed);
            }
        });
        Some(enumerator.register_notification_callback(callbacks)?)
    } else {
        None
    };
    let device = match id {
        Some(id) => enumerator.get_device(&id)?,
        None => enumerator.get_default_device(Direction::Render)?,
    };
    if device.get_direction() != Direction::Render {
        return Err("Loopback requires an output endpoint".into());
    }

    let mut client = device.get_iaudioclient()?;
    let wave = client.get_mixformat()?;
    let mix = Mix::parse(&wave)?;
    let (period, _) = client.get_device_period()?;
    client.initialize_client(
        &wave,
        Direction::Capture,
        StreamMode::EventsShared {
            autoconvert: false,
            buffer_duration_hns: (period * 3).max(200_000),
        },
        None,
    )?;
    let event = client.set_get_eventhandle()?;
    let capture = client.get_audiocaptureclient()?;
    let mut bytes = vec![0; client.get_buffer_size()? as usize * wave.get_blockalign() as usize];
    let routing = session.routing.clone();
    let mut sink = session.bind(mix.format)?;
    let mut clock = PacketClock::default();
    let rate = mix.format.sample_rate();
    let src_ch = usize::from(mix.source_channels);
    client.start_stream()?;
    ready.send(StreamInfo {
        format: mix.format,
        source_channels: mix.source_channels,
    })?;

    let mut last_activity = Instant::now();
    while !stop.load(Relaxed) {
        match event.wait_for_event(20) {
            Ok(()) | Err(WasapiError::EventTimeout) => (),
            Err(error) => return Err(error.into()),
        }
        if changed.load(Relaxed) {
            client.stop_stream()?;
            return Err("System output changed".into());
        }
        // On no playback Windows can withhold events, even though the endpoint
        // is still healthy. A packet query also detects invalidation on timeout.
        let mut received_any = false;
        while !stop.load(Relaxed) && capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            let (count, info) = capture.read_from_device(&mut bytes)?;
            if count == 0 {
                break;
            }
            received_any = true;
            let now = Instant::now();
            last_activity = now;
            let (time, missing) = clock.observe(info, count, now);
            if missing > 0 {
                sink.discontinuity(missing);
            }
            let route = routing.load();
            sink.push_routed(count as usize, src_ch, route, time, |i| {
                let offset = i * mix.width;
                decode(&bytes[offset..offset + mix.width], mix.float)
            });
        }

        // Smooth real-time silence keepalive when no app is outputting audio so
        // the scrolling waveform keeps advancing flat zero and meters decay cleanly.
        if !received_any {
            let now = Instant::now();
            let elapsed = now.duration_since(last_activity);
            if elapsed >= Duration::from_millis(16) {
                let frames = ((rate as f64 * elapsed.as_secs_f64()).round() as usize)
                    .clamp(1, (rate as usize / 20).max(1));
                sink.push_silent(frames, clock::now_ns());
                last_activity = now;
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discontinuity_requires_prior_audio_and_resuming_marks_gap() {
        let mut clock = PacketClock::default();
        let at = Instant::now();
        let mut info = BufferInfo::default();
        info.flags.data_discontinuity = true;
        assert!(!clock.observe(info, 480, at).0.gap);
        info.flags.data_discontinuity = false;
        info.index = 960;
        info.timestamp = 345;
        let (packet, missing) = clock.observe(info, 480, at);
        assert!(packet.gap);
        assert_eq!(missing, 480);
        assert_eq!(packet.timestamp_ns, Some(34_500));
        info.index = 1440;
        info.flags.silent = true;
        let (resumed, missing) = clock.observe(info, 480, at + Duration::from_secs(1));
        assert!(resumed.gap && resumed.silent);
        assert_eq!(missing, 0);
        info.flags.timestamp_error = true;
        let (invalid, missing) = clock.observe(info, 480, at + Duration::from_secs(1));
        assert_eq!(invalid.timestamp_ns, None);
        assert_eq!(missing, 0);
    }

    #[test]
    fn validate_mix_formats_before_capture() {
        for fs in [44_100, 48_000, 96_000] {
            for channels in [1, 2, 4, 6, 8] {
                let wave = WaveFormat::new(32, 32, SampleType::Float, fs, channels, None);
                let mix = Mix::parse(&wave).unwrap();
                assert!(mix.float);
                assert_eq!(mix.format.sample_rate(), fs as u32);
                assert_eq!(mix.format.channels(), (channels as u8).min(2));
                assert_eq!(mix.source_channels, channels as u16);
            }
        }
        let too_many = WaveFormat::new(32, 32, SampleType::Float, 48_000, 40, None);
        assert!(Mix::parse(&too_many).is_err());
    }
}
