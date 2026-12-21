use std::{
    io,
    net::{Ipv4Addr, SocketAddrV4, TcpListener},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};

use audio_core::Format;
use audio_ipc::StreamReader;

use crate::{
    backend::{Ready, Result, Session},
    clock,
    provider::StreamInfo,
};

/// A dedicated connection to one VST3 processor. Read is cancellation-aware:
/// timeouts never discard partial framing bytes or desynchronize the stream.
pub(crate) fn connect_instance(
    port: u16,
    id: &str,
    rate: u32,
    session: Session,
    ready: Ready,
    stop: &AtomicBool,
) -> Result<()> {
    use std::{io::Read, net::TcpStream};
    struct Cancellable<'a> {
        socket: TcpStream,
        stop: &'a AtomicBool,
    }
    impl Read for Cancellable<'_> {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            loop {
                if self.stop.load(Relaxed) {
                    return Ok(0);
                }
                match self.socket.read(bytes) {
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
                    result => return result,
                }
            }
        }
    }
    let socket = TcpStream::connect_timeout(
        &SocketAddrV4::new(Ipv4Addr::LOCALHOST, port).into(),
        Duration::from_millis(500),
    )?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut socket = socket;
    let expected = format!("MMVST3 {id}\n");
    let mut identity = vec![0; expected.len()];
    socket.read_exact(&mut identity)?;
    if identity != expected.as_bytes() {
        return Err("VST3 instance changed; refresh Audio Source".into());
    }
    socket.set_read_timeout(Some(Duration::from_millis(50)))?;
    let format = Format::new(rate, 2)?;
    let routing = session.routing.clone();
    let mut sink = session.bind(format)?;
    ready.send(StreamInfo {
        format,
        source_channels: 2,
    })?;
    let mut reader = StreamReader::new(Cancellable { socket, stop });
    while !stop.load(Relaxed) {
        match reader.receive()? {
            Some(frames) => {
                if frames.iter().any(|f| f.sample_rate != rate) {
                    return Err("VST3 sample rate changed; refresh Audio Source".into());
                }
                sink.push_bridge_frames(frames, routing.load());
            }
            None => break,
        }
    }
    Ok(())
}

/// Local DAW / Plugin Bridge listener using `audio-ipc` framing over loopback TCP
/// (`127.0.0.1:<port>`). Any VST3/CLAP/AU plugin or external host using
/// `plugin_bridge::Bridge::stream(TcpStream::connect(...))` can connect and stream
/// audio independently of OS audio endpoints.
pub(crate) fn run(port: u16, session: Session, ready: Ready, stop: &AtomicBool) -> Result<()> {
    const DEFAULT_RATE: u32 = 48_000;
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let listener = TcpListener::bind(addr)?;
    listener.set_nonblocking(true)?;

    let format = Format::new(DEFAULT_RATE, 2)?;
    let routing = session.routing.clone();
    let mut sink = session.bind(format)?;
    ready.send(StreamInfo {
        format,
        source_channels: 2,
    })?;

    let mut last_tick = Instant::now();
    while !stop.load(Relaxed) {
        match listener.accept() {
            Ok((stream, _peer)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
                let mut reader = StreamReader::new(stream);
                let mut peer_activity = Instant::now();
                while !stop.load(Relaxed) {
                    match reader.receive() {
                        Ok(Some(frames)) => {
                            let route = routing.load();
                            sink.push_bridge_frames(frames, route);
                            peer_activity = Instant::now();
                        }
                        Ok(None) => {
                            // Peer disconnected cleanly; wait for next DAW connection.
                            sink.discontinuity(0);
                            break;
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                            ) =>
                        {
                            let now = Instant::now();
                            let elapsed = now.duration_since(peer_activity);
                            if elapsed >= Duration::from_millis(20) {
                                let frames = ((DEFAULT_RATE as f64 * elapsed.as_secs_f64()).round()
                                    as usize)
                                    .clamp(1, DEFAULT_RATE as usize / 20);
                                sink.push_silent(frames, clock::now_ns());
                                peer_activity = now;
                            }
                        }
                        Err(_) => {
                            sink.discontinuity(0);
                            break;
                        }
                    }
                }
                last_tick = Instant::now();
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                let now = Instant::now();
                let elapsed = now.duration_since(last_tick);
                if elapsed >= Duration::from_millis(20) {
                    let frames = ((DEFAULT_RATE as f64 * elapsed.as_secs_f64()).round() as usize)
                        .clamp(1, DEFAULT_RATE as usize / 20);
                    sink.push_silent(frames, clock::now_ns());
                    last_tick = now;
                }
                thread::park_timeout(Duration::from_millis(15));
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
