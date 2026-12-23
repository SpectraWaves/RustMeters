use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    time::{Duration, Instant},
};

use audio_core::{Format, PacketTime};
use wasapi::{
    AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WasapiError, WaveFormat,
};

use super::Apartment;
use crate::{
    Device, Source,
    backend::{Ready, Result, Session},
    clock,
    conversion::decode,
    provider::StreamInfo,
};

fn parse_exe_name(session_id: &str) -> Option<String> {
    // Windows session identifiers look like:
    // `{0.0.0.00000000}.{guid}|\Device\HarddiskVolume3\...\FL64.exe%b{...}`
    let path = session_id.split('|').nth(1)?;
    let path = path.split("%b").next().unwrap_or(path);
    let file = path.rsplit(['\\', '/']).next()?;
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file)
        .trim();
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_owned())
    }
}

/// Enumerate active Windows audio sessions on the default render device so the
/// user can isolate a specific DAW or application (e.g. FL Studio, Ableton, Spotify).
pub(crate) fn enumerate_sessions(devices: &mut Vec<Device>) -> Result<()> {
    let enumerator = DeviceEnumerator::new()?;
    let device = enumerator.get_default_device(Direction::Render)?;
    let manager = device.get_iaudiosessionmanager()?;
    let sessions = manager.get_audiosessionenumerator()?;
    let count = sessions.get_count()?;
    let my_pid = std::process::id();
    let mut seen = HashSet::new();

    for i in 0..count {
        let Ok(session) = sessions.get_session(i) else {
            continue;
        };
        let Ok(pid) = session.get_process_id() else {
            continue;
        };
        if pid == 0 || pid == my_pid || !seen.insert(pid) {
            continue;
        }
        let display = session.get_display_name().unwrap_or_default();
        let clean_display = display.trim();
        let app_name = if !clean_display.is_empty() && !clean_display.starts_with('@') {
            clean_display.to_owned()
        } else if let Ok(id) = session.get_session_identifier()
            && let Some(exe) = parse_exe_name(&id)
        {
            exe
        } else {
            format!("Process {pid}")
        };
        devices.push(
            Device::new(
                format!("App · {app_name} (PID {pid})"),
                Source::Process {
                    pid,
                    name: app_name,
                },
            )
            .with_channels(2),
        );
    }
    Ok(())
}

/// Capture audio exclusively from one target process tree (e.g. a DAW or music
/// player) using Windows 10 (20348+) / Windows 11 WASAPI Process Loopback.
pub(crate) fn capture_process(
    pid: u32,
    session: Session,
    ready: Ready,
    stop: &AtomicBool,
) -> Result<()> {
    const RATE: usize = 48_000;
    const CHANNELS: usize = 2;
    const BYTES_PER_SAMPLE: usize = 4;
    const BLOCK_ALIGN: usize = CHANNELS * BYTES_PER_SAMPLE;
    // Note: in process loopback mode, `get_buffer_size()` returns bogus huge values.
    // Always allocate a bounded read buffer (up to 500 ms of 48kHz stereo f32).
    const MAX_FRAMES_BUF: usize = RATE / 2;

    let _apartment = Apartment::new()?;
    let desired = WaveFormat::new(32, 32, SampleType::Float, RATE, CHANNELS, None);
    let mut client = AudioClient::new_application_loopback_client(pid, true)?;
    client.initialize_client(
        &desired,
        Direction::Capture,
        StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 200_000,
        },
        None,
    )?;
    let event = client.set_get_eventhandle()?;
    let capture = client.get_audiocaptureclient()?;
    let format = Format::new(RATE as u32, CHANNELS as u16)?;
    let routing = session.routing.clone();
    let mut sink = session.bind(format)?;
    let mut bytes = vec![0u8; MAX_FRAMES_BUF * BLOCK_ALIGN];

    client.start_stream()?;
    ready.send(StreamInfo {
        format,
        source_channels: CHANNELS as u16,
    })?;

    let mut last_activity = Instant::now();
    while !stop.load(Relaxed) {
        match event.wait_for_event(20) {
            Ok(()) | Err(WasapiError::EventTimeout) => (),
            Err(error) => return Err(error.into()),
        }
        let mut received_any = false;
        while !stop.load(Relaxed) {
            let next = capture.get_next_packet_size()?.unwrap_or(0);
            if next == 0 {
                break;
            }
            let needed = (next as usize).min(MAX_FRAMES_BUF) * BLOCK_ALIGN;
            if bytes.len() < needed {
                bytes.resize(needed, 0);
            }
            let (count, info) = capture.read_from_device(&mut bytes[..needed])?;
            if count == 0 {
                break;
            }
            received_any = true;
            last_activity = Instant::now();
            let time = PacketTime {
                timestamp_ns: (!info.flags.timestamp_error)
                    .then(|| info.timestamp.checked_mul(100))
                    .flatten(),
                gap: info.flags.data_discontinuity,
                silent: info.flags.silent,
            };
            let route = routing.load();
            sink.push_routed(count as usize, CHANNELS, route, time, |i| {
                let offset = i * BYTES_PER_SAMPLE;
                decode(&bytes[offset..offset + BYTES_PER_SAMPLE], true)
            });
        }

        if !received_any {
            let now = Instant::now();
            let elapsed = now.duration_since(last_activity);
            if elapsed >= Duration::from_millis(16) {
                let frames =
                    ((RATE as f64 * elapsed.as_secs_f64()).round() as usize).clamp(1, RATE / 20);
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
    fn parses_windows_session_exe_name() {
        let id = r"{0.0.0.00000000}.{abc}|\Device\HarddiskVolume3\Program Files\Image-Line\FL Studio 21\FL64.exe%b{0000}";
        assert_eq!(parse_exe_name(id).as_deref(), Some("FL64"));
        let chrome =
            r"{0.0.0.00000000}.{abc}|\Device\HarddiskVolume3\Google\Chrome\chrome.EXE%b{0000}";
        assert_eq!(parse_exe_name(chrome).as_deref(), Some("chrome"));
    }
}
