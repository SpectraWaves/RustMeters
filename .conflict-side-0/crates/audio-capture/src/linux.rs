//! Local PulseAudio protocol via pulseaudio-utils, including PipeWire's
//! pipewire-pulse server. Never fall back to the default recording source.
use crate::{
    AudioSourceProvider, Backend, Device, Session, Source, SourceCategory, StreamInfo,
    backend::{Ready, Result},
};
use audio_core::{Format, PacketTime};
use std::{
    io::{self, Read},
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub struct Monitor;

fn query(args: &[&str]) -> Result<String> {
    command_output("pactl", args)
}

fn command_output(tool: &str, args: &[&str]) -> Result<String> {
    let output = Command::new("timeout")
        .args(["2", tool])
        .env("LC_ALL", "C")
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "Cannot query audio server via {tool}. {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn pipewire_sinks(text: &str) -> Vec<String> {
    text.split("type PipeWire:Interface:Node/")
        .filter_map(|node| {
            let field = |key: &str| {
                node.lines()
                    .find_map(|line| line.trim().strip_prefix(key))
                    .map(|s| s.trim_matches('"'))
            };
            if field("media.class = ")? != "Audio/Sink" {
                return None;
            }
            field("node.name = ").map(str::to_owned)
        })
        .collect()
}

fn native_outputs() -> Vec<String> {
    pipewire_sinks(&command_output("pw-cli", &["ls", "Node"]).unwrap_or_default())
}

fn native_default() -> Option<String> {
    let sinks = native_outputs();
    if sinks.len() == 1 {
        return sinks.into_iter().next();
    }
    if sinks.is_empty() {
        return None;
    }
    let info = command_output("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"]).ok()?;
    let name = info
        .lines()
        .find_map(|line| line.trim().strip_prefix("node.name = "))?
        .trim_matches('"');
    sinks.into_iter().find(|s| s == name)
}

pub(crate) fn default_sink() -> Result<String> {
    if let Some(name) = native_default()
        && Command::new("pw-record")
            .arg("--version")
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    {
        return Ok(format!("pw:{name}"));
    }
    let name = query(&["get-default-sink"])?;
    let name = name.trim();
    if name.is_empty() {
        return Err("No default output".into());
    }
    Ok(name.to_owned())
}

impl AudioSourceProvider for Monitor {
    fn id(&self) -> &'static str {
        "linux-pulse-monitor"
    }
    fn category(&self) -> SourceCategory {
        SourceCategory::SystemOutput
    }
    fn supports(&self, s: &Source) -> bool {
        matches!(s, Source::Loopback(_))
    }
    fn enumerate(&self) -> Vec<Device> {
        let mut list = vec![Device::new(
            "Default Output (All OS Audio)",
            Source::Loopback(None),
        )];
        for name in native_outputs() {
            list.push(
                Device::new(
                    format!("PipeWire · {name}"),
                    Source::Loopback(Some(format!("pw:{name}"))),
                )
                .with_channels(2),
            );
        }
        if let Ok(sinks) = query(&["list", "short", "sinks"]) {
            for name in sinks.lines().filter_map(|l| l.split_whitespace().nth(1)) {
                list.push(Device::new(
                    format!("Output · {name}"),
                    Source::Loopback(Some(name.into())),
                ));
            }
        }
        list
    }
    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)> {
        let Source::Loopback(id) = source else {
            return Err("Expected a monitor source".into());
        };
        let follow = id.is_none();
        let name = match id {
            Some(name) => name,
            None => default_sink()?,
        };
        let endpoint = name.clone();
        let (stream, info) = Backend::worker("pulse-monitor", move |ready, stop| {
            capture(endpoint, None, session, ready, stop)
        })?;
        if follow {
            Ok((
                Backend::DefaultMonitor {
                    stream: Box::new(stream),
                    name,
                    checked: Instant::now(),
                },
                info,
            ))
        } else {
            Ok((stream, info))
        }
    }
}

struct Recorder(Child);
impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn capture(
    name: String,
    stream: Option<u32>,
    session: Session,
    ready: Ready,
    stop: &AtomicBool,
) -> Result<()> {
    let format = Format::new(48000, 2)?;
    let routing = session.routing.clone();
    let mut sink = session.bind(format)?;
    let (mut reader, writer) = UnixStream::pair()?;
    reader.set_read_timeout(Some(Duration::from_millis(25)))?;
    let mut command = if let Some(target) = name.strip_prefix("pw:") {
        if !native_outputs().iter().any(|n| n == target) {
            return Err("PipeWire output unavailable".into());
        }
        let mut cmd = Command::new("pw-record");
        // New pw-cat versions support containers on stdout. Older versions
        // always stream raw PCM to "-" and have no --raw switch.
        if command_output("pw-record", &["--help"])?.contains("--raw") {
            cmd.arg("--raw");
        }
        cmd.args([
            "--target",
            target,
            "--properties",
            "{ stream.capture.sink = true node.dont-fallback = true node.dont-reconnect = true }",
            "--format",
            "f32",
            "--rate",
            "48000",
            "--channels",
            "2",
            "--latency",
            "256",
            "-",
        ]);
        cmd
    } else {
        let mut cmd = Command::new("parec");
        cmd.arg(format!("--device={name}.monitor"))
            .args(stream.map(|index| format!("--monitor-stream={index}")))
            .args([
                "--raw",
                "--format=float32le",
                "--rate=48000",
                "--channels=2",
                "--latency-msec=10",
                "--process-time-msec=5",
            ]);
        cmd
    };
    let mut recorder = Recorder(
        command
            .stdin(Stdio::null())
            .stdout(OwnedFd::from(writer))
            .spawn()
            .map_err(|e| format!("Cannot start output capture for {name}: {e}"))?,
    );
    ready.send(StreamInfo {
        format,
        source_channels: 2,
    })?;
    let mut bytes = [0u8; 3840];
    let mut samples = [0f32; 960];
    let mut pending = 0;
    let mut last = None;
    while !stop.load(Ordering::Relaxed) {
        match reader.read(&mut bytes[pending..]) {
            Ok(0) => {
                return Err(format!(
                    "Monitor disconnected: {name} ({:?})",
                    recorder.0.try_wait()?
                )
                .into());
            }
            Ok(n) => pending += n,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e.into()),
        }
        let count = decode(&mut bytes, &mut pending, &mut samples);
        if count > 0 {
            let gap = last
                .replace(Instant::now())
                .is_some_and(|t| t.elapsed() > Duration::from_millis(100));
            sink.try_push_routed(
                &samples[..count],
                2,
                routing.load(),
                PacketTime {
                    gap,
                    ..Default::default()
                },
            )?;
        }
    }
    Ok(())
}

fn decode(bytes: &mut [u8], pending: &mut usize, out: &mut [f32]) -> usize {
    let complete = *pending / 8 * 8;
    for (sample, chunk) in out.iter_mut().zip(bytes[..complete].chunks_exact(4)) {
        *sample = f32::from_le_bytes(chunk.try_into().unwrap());
    }
    bytes.copy_within(complete..*pending, 0);
    *pending -= complete;
    complete / 4
}

#[test]
fn split_stereo_frames_survive_pipe_boundaries() {
    let raw = [0.5f32, -0.25, 1.5, -1.].map(f32::to_le_bytes).concat();
    for split in 1..16 {
        let mut buf = [0; 16];
        let mut out = [0.; 4];
        let mut n = split;
        buf[..n].copy_from_slice(&raw[..split]);
        let a = decode(&mut buf, &mut n, &mut out);
        buf[n..n + 16 - split].copy_from_slice(&raw[split..]);
        n += 16 - split;
        assert_eq!(a + decode(&mut buf, &mut n, &mut out[a..]), 4);
        assert_eq!(out, [0.5, -0.25, 1.5, -1.]);
        assert_eq!(n, 0);
    }
}

pub struct Applications;

fn streams(text: &str) -> impl Iterator<Item = (u32, u32, String)> + '_ {
    text.split("Sink Input #").skip(1).filter_map(|block| {
        let mut lines = block.lines();
        let index = lines.next()?.trim().parse().ok()?;
        let sink = lines
            .find_map(|l| l.trim().strip_prefix("Sink: "))?
            .parse()
            .ok()?;
        let property = |prefix: &str| {
            block
                .lines()
                .find_map(|l| l.trim().strip_prefix(prefix))
                .map(|v| v.trim_matches('"'))
        };
        let name = property("application.name = ")
            .or_else(|| property("media.name = "))
            .unwrap_or("Playback");
        Some((index, sink, name.to_owned()))
    })
}

impl AudioSourceProvider for Applications {
    fn id(&self) -> &'static str {
        "linux-pulse-stream"
    }
    fn category(&self) -> SourceCategory {
        SourceCategory::Application
    }
    fn supports(&self, s: &Source) -> bool {
        matches!(s, Source::ApplicationStream { .. })
    }
    fn enumerate(&self) -> Vec<Device> {
        streams(&query(&["list", "sink-inputs"]).unwrap_or_default())
            .map(|(index, _, name)| {
                Device::new(
                    format!("App · {name} (stream {index})"),
                    Source::ApplicationStream { index, name },
                )
            })
            .collect()
    }
    fn open(&self, source: Source, session: Session) -> Result<(Backend, StreamInfo)> {
        let Source::ApplicationStream { index, name } = source else {
            return Err("Expected playback stream".into());
        };
        let (_, sink, _) = streams(&query(&["list", "sink-inputs"])?)
            .find(|(i, _, label)| *i == index && *label == name)
            .ok_or("Playback stream ended. Refresh sources.")?;
        let sinks = query(&["list", "short", "sinks"])?;
        let endpoint = sinks
            .lines()
            .find_map(|line| {
                let mut fields = line.split_whitespace();
                if fields.next()?.parse::<u32>().ok()? == sink {
                    fields.next().map(str::to_owned)
                } else {
                    None
                }
            })
            .ok_or("Output no longer available")?;
        Backend::worker("pulse-stream", move |ready, stop| {
            capture(endpoint, Some(index), session, ready, stop)
        })
    }
}

#[test]
fn playback_streams_keep_distinct_indices() {
    let items=streams("Sink Input #5\n Sink: 2\n application.name = \"Mix\"\nSink Input #7\n Sink: 3\n media.name = \"Mix\"\n").collect::<Vec<_>>();
    assert_eq!(items, [(5, 2, "Mix".into()), (7, 3, "Mix".into())]);
}

#[test]
fn pipewire_lists_only_outputs() {
    let nodes = "type PipeWire:Interface:Node/3\n node.name = \"Mic\"\n media.class = \"Audio/Source\"\ntype PipeWire:Interface:Node/3\n node.name = \"Speakers\"\n media.class = \"Audio/Sink\"";
    assert_eq!(pipewire_sinks(nodes), ["Speakers"]);
}
