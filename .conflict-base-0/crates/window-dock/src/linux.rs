//! Hyprland positioning plus an input-transparent layer-shell reservation.
//! IPC and Wayland I/O run off the render/audio threads.
use serde_json::Value;
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use winit::window::Window;
mod layer;

#[derive(Clone, Copy, PartialEq)]
struct Request {
    bottom: bool,
    height: u32,
    visible: u32,
}
struct Worker {
    tx: Sender<Option<Request>>,
    error: Receiver<String>,
    thread: JoinHandle<()>,
}
#[derive(Default)]
pub struct Dock {
    worker: Option<Worker>,
    last: Option<Request>,
}
impl Dock {
    pub fn release(&mut self) {
        if let Some(w) = self.worker.take() {
            let _ = w.tx.send(None);
            let _ = w.thread.join();
        }
        self.last = None;
    }
    pub fn sync(
        &mut self,
        window: &Window,
        enabled: bool,
        bottom: bool,
        height: u32,
    ) -> Result<(), String> {
        if !enabled {
            self.release();
            return Ok(());
        }
        if let Some(w) = &self.worker {
            if let Ok(e) = w.error.try_recv() {
                self.release();
                return Err(e);
            }
        }
        let request = Request {
            bottom,
            height,
            visible: window.inner_size().height.max(height),
        };
        if self.worker.is_none() {
            let socket = socket_path()?;
            let (tx, rx) = mpsc::channel();
            let (err_tx, error) = mpsc::channel();
            let thread = thread::Builder::new()
                .name("hyprland-dock".into())
                .spawn(move || {
                    if let Err(e) = run(socket, rx) {
                        let _ = err_tx.send(format!("Hyprland dock: {e}"));
                    }
                })
                .map_err(|e| e.to_string())?;
            self.worker = Some(Worker { tx, error, thread });
        }
        if self.last != Some(request) {
            self.worker
                .as_ref()
                .unwrap()
                .tx
                .send(Some(request))
                .map_err(|e| e.to_string())?;
            self.last = Some(request);
        }
        Ok(())
    }
}
impl Drop for Dock {
    fn drop(&mut self) {
        self.release();
    }
}
fn socket_path() -> Result<PathBuf, String> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .map_err(|_| "Auto split requires a Hyprland session")?;
    if sig.contains('/') || sig.is_empty() {
        return Err("Invalid Hyprland instance".into());
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or("Missing XDG_RUNTIME_DIR")?;
    Ok(PathBuf::from(runtime)
        .join("hypr")
        .join(sig)
        .join(".socket.sock"))
}
fn ipc(socket: &PathBuf, command: &str) -> Result<String, String> {
    let mut stream = UnixStream::connect(socket).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(500)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_millis(500)))
        .map_err(|e| e.to_string())?;
    stream
        .write_all(command.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut text = String::new();
    stream
        .take(2 * 1024 * 1024)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok(text)
}
fn json(socket: &PathBuf, what: &str) -> Result<Value, String> {
    serde_json::from_str(&ipc(socket, &format!("j/{what}"))?).map_err(|e| e.to_string())
}
fn dispatch(socket: &PathBuf, what: &str) -> Result<(), String> {
    let reply = ipc(socket, &format!("/dispatch {what}"))?;
    if reply.trim() == "ok" {
        return Ok(());
    }
    // Current Hyprland also accepts Lua dispatchers. Keep legacy sessions working.
    if let Some(lua) = lua_dispatch(what) {
        let answer = ipc(socket, &format!("/eval hl.dispatch({lua})"))?;
        if answer.trim() == "ok" {
            return Ok(());
        }
        return Err(format!("{what}: {answer}"));
    }
    Err(format!("{what}: {reply}"))
}
fn lua_dispatch(what: &str) -> Option<String> {
    let (command, args) = what.split_once(' ')?;
    let (coords, selector) = if let Some((a, b)) = args.split_once(',') {
        (Some(a), b)
    } else {
        (None, args)
    };
    let addr = selector.strip_prefix("address:")?;
    if !addr.starts_with("0x") || !addr[2..].chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let window = format!("window=\"address:{addr}\"");
    let expr = match command {
        "setfloating" => format!("float({{{window},action=\"enable\"}})"),
        "settiled" => format!("float({{{window},action=\"disable\"}})"),
        "pin" => format!("pin({{{window},action=\"toggle\"}})"),
        "movewindowpixel" | "resizewindowpixel" => {
            let mut numbers = coords?.strip_prefix("exact ")?.split_whitespace();
            let x = numbers.next()?.parse::<i32>().ok()?;
            let y = numbers.next()?.parse::<i32>().ok()?;
            let method = if command == "movewindowpixel" {
                "move"
            } else {
                "resize"
            };
            format!("{method}({{{window},x={x},y={y},relative=false}})")
        }
        _ => return None,
    };
    Some(format!("hl.dsp.window.{expr}"))
}
fn address(client: &Value) -> Result<&str, String> {
    let s = client["address"].as_str().ok_or("Missing window address")?;
    if s.starts_with("0x") && s[2..].chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(s)
    } else {
        Err("Invalid window address".into())
    }
}
struct Restore {
    socket: PathBuf,
    client: Value,
    armed: bool,
    pinned: bool,
}
impl Drop for Restore {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if let Ok(addr) = address(&self.client) {
            if self.pinned {
                let _ = dispatch(&self.socket, &format!("pin address:{addr}"));
            }
            if self.client["floating"].as_bool() == Some(true) {
                if let (Some(x), Some(y), Some(w), Some(h)) = (
                    self.client["at"][0].as_i64(),
                    self.client["at"][1].as_i64(),
                    self.client["size"][0].as_i64(),
                    self.client["size"][1].as_i64(),
                ) {
                    let _ = dispatch(
                        &self.socket,
                        &format!("resizewindowpixel exact {w} {h},address:{addr}"),
                    );
                    let _ = dispatch(
                        &self.socket,
                        &format!("movewindowpixel exact {x} {y},address:{addr}"),
                    );
                }
            } else {
                let _ = dispatch(&self.socket, &format!("settiled address:{addr}"));
            }
        }
    }
}
fn run(socket: PathBuf, rx: Receiver<Option<Request>>) -> Result<(), String> {
    let Some(mut request) = rx.recv().map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let deadline = Instant::now() + Duration::from_secs(4);
    let client = loop {
        let clients = json(&socket, "clients")?;
        if let Some(c) = clients.as_array().and_then(|a| {
            a.iter()
                .find(|v| v["pid"].as_u64() == Some(std::process::id() as u64))
        }) {
            break c.clone();
        }
        if Instant::now() > deadline {
            return Err("Meter window was not found in Hyprland".into());
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(Some(r)) => request = r,
            _ => {}
        }
    };
    let addr = address(&client)?.to_owned();
    let mut restore = Restore {
        socket: socket.clone(),
        client,
        armed: false,
        pinned: false,
    };
    dispatch(&socket, &format!("setfloating address:{addr}"))?;
    restore.armed = true;
    // A pinned floating bar stays visible when the user changes workspace.
    if restore.client["pinned"].as_bool() != Some(true) {
        dispatch(&socket, &format!("pin address:{addr}"))?;
        restore.pinned = true;
    }
    let mut layer: Option<layer::Reservation> = None;
    let mut old = None;
    loop {
        let clients = json(&socket, "clients")?;
        let Some(current) = clients
            .as_array()
            .and_then(|a| a.iter().find(|v| v["address"].as_str() == Some(&addr)))
        else {
            return Ok(());
        };
        let monitors = json(&socket, "monitors")?;
        let monitor = monitors
            .as_array()
            .and_then(|a| a.iter().find(|m| m["id"] == current["monitor"]))
            .ok_or("Dock monitor disconnected")?;
        let scale = monitor["scale"].as_f64().unwrap_or(1.).max(0.25);
        let name = monitor["name"].as_str().ok_or("Missing monitor name")?;
        let (mw, mh) = logical_size(monitor, scale);
        let height = ((request.height as f64 / scale).round() as u32).clamp(24, (mh / 2).max(24));
        let key = (name.to_owned(), request.bottom, height);
        if old.as_ref() != Some(&key) {
            drop(layer.take());
            layer = Some(layer::Reservation::new(name, request.bottom, height)?);
            old = Some(key);
        }
        layer.as_mut().unwrap().pump()?;
        // Query after mapping so other panels' reservations remain respected.
        let monitors = json(&socket, "monitors")?;
        let monitor = monitors
            .as_array()
            .and_then(|a| a.iter().find(|m| m["name"].as_str() == Some(name)))
            .ok_or("Dock monitor disconnected")?;
        let reserved = |i: usize| monitor["reserved"][i].as_i64().unwrap_or(0) as i32;
        let x = monitor["x"].as_i64().unwrap_or(0) as i32 + reserved(0);
        let visible = ((request.visible as f64 / scale).round() as u32)
            .max(height)
            .min(mh);
        let y = monitor["y"].as_i64().unwrap_or(0) as i32
            + if request.bottom {
                mh as i32 - reserved(3) - (visible - height) as i32
            } else {
                reserved(1) - height as i32
            };
        let width = (mw as i32 - reserved(0) - reserved(2)).max(1);
        if current["size"][0].as_i64() != Some(width as i64)
            || current["size"][1].as_i64() != Some(visible as i64)
        {
            dispatch(
                &socket,
                &format!("resizewindowpixel exact {width} {visible},address:{addr}"),
            )?;
        }
        if current["at"][0].as_i64() != Some(x as i64)
            || current["at"][1].as_i64() != Some(y as i64)
        {
            dispatch(
                &socket,
                &format!("movewindowpixel exact {x} {y},address:{addr}"),
            )?;
        }
        match rx.recv_timeout(Duration::from_millis(350)) {
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(Some(next)) => request = next,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}
fn logical_size(m: &Value, scale: f64) -> (u32, u32) {
    let w = m["width"].as_u64().unwrap_or(1920) as f64;
    let h = m["height"].as_u64().unwrap_or(1080) as f64;
    if m["transform"].as_u64().unwrap_or(0) % 2 == 1 {
        ((h / scale).round() as u32, (w / scale).round() as u32)
    } else {
        ((w / scale).round() as u32, (h / scale).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_coordinates_cover_scaled_rotated_outputs() {
        let mut m = serde_json::json!({"width":3840,"height":2160,"transform":0});
        assert_eq!(logical_size(&m, 2.), (1920, 1080));
        m["transform"] = serde_json::json!(1);
        assert_eq!(logical_size(&m, 2.), (1080, 1920));
    }
    #[test]
    fn ipc_roundtrip_and_lua_fallback() {
        use std::os::unix::net::UnixListener;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ipc");
        let listener = UnixListener::bind(&path).unwrap();
        let task = std::thread::spawn(move || {
            for (expected, reply) in [
                ("/dispatch setfloating address:0xabc", "unknown dispatcher"),
                (
                    "/eval hl.dispatch(hl.dsp.window.float({window=\"address:0xabc\",action=\"enable\"}))",
                    "ok",
                ),
            ] {
                let (mut socket, _) = listener.accept().unwrap();
                let mut data = [0; 1024];
                let n = socket.read(&mut data).unwrap();
                assert_eq!(std::str::from_utf8(&data[..n]).unwrap(), expected);
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        dispatch(&path, "setfloating address:0xabc").unwrap();
        task.join().unwrap();
        assert_eq!(
            lua_dispatch("movewindowpixel exact -1920 108,address:0xabc").unwrap(),
            "hl.dsp.window.move({window=\"address:0xabc\",x=-1920,y=108,relative=false})"
        );
    }
}
