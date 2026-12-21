use crate::Bridge;
use audio_core::{Format, Frame};
use audio_ipc::{
    MAX_FRAMES, StreamWriter,
    discovery::{Instance, Registration},
};
use std::{
    io,
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

static SERIAL: AtomicU64 = AtomicU64::new(0);

impl Bridge<()> {
    /// Every processor owns its endpoint and bounded queue. No samples from
    /// different tracks share a stream. Only call on the host control thread.
    pub fn discoverable(format: Format) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let id = format!(
            "{}-{:x}-{}",
            std::process::id(),
            epoch,
            SERIAL.fetch_add(1, Ordering::Relaxed)
        );
        let instance = Instance {
            id,
            port: listener.local_addr()?.port(),
            sample_rate: format.sample_rate(),
        };
        let registration = Registration::new(&instance)?;
        Self::spawn(format, epoch, false, move |mut rx| {
            let mut heartbeat = std::time::Instant::now();
            let mut client: Option<StreamWriter<TcpStream>> = None;
            let mut batch = [Frame::default(); MAX_FRAMES];
            let mut first = true;
            loop {
                if rx.is_abandoned() {
                    break;
                }
                if heartbeat.elapsed() >= Duration::from_secs(2) {
                    let _ = registration.heartbeat();
                    heartbeat = std::time::Instant::now();
                }
                if client.is_none()
                    && let Ok((socket, _)) = listener.accept()
                {
                    socket.set_write_timeout(Some(Duration::from_millis(50)))?;
                    socket.set_nodelay(true)?;
                    // Identity handshake prevents stale discovery entries
                    // from silently selecting a recycled TCP port.
                    use std::io::Write;
                    let mut socket = socket;
                    if socket
                        .write_all(format!("MMVST3 {}\n", instance.id).as_bytes())
                        .is_err()
                    {
                        continue;
                    }
                    client = Some(StreamWriter::new(socket));
                    first = true;
                }
                let count = rx.slots().min(MAX_FRAMES);
                if count == 0 {
                    thread::park_timeout(Duration::from_millis(2));
                    continue;
                }
                for f in &mut batch[..count] {
                    *f = rx.pop().unwrap();
                }
                if let Some(writer) = client.as_mut() {
                    batch[0].gap |= first;
                    first = false;
                    if writer.send(&batch[..count]).is_err() {
                        client = None;
                    }
                }
            }
            Ok(())
        })
    }
}
