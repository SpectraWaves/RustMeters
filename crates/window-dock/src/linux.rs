//! Hyprland positioning plus an input-transparent layer-shell reservation.
//! IPC and Wayland I/O run off the render/audio threads.
use super::Anchor;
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

const LAYER_NAMESPACE: &str = "rustmeters-reservation";
const PENDING_RETRY_DELAY: Duration = Duration::from_millis(20);
const MAX_PENDING_RETRIES: u8 = 20;
const IDLE_POLL_DELAY: Duration = Duration::from_millis(350);

#[derive(Clone, PartialEq)]
struct Request {
    bottom: bool,
    height: u32,
    visible: u32,
    target_monitor: Option<String>,
    move_seq: u64,
}
enum Command {
    Sync(Request),
    Pause(bool),
    Stop {
        restore_original: bool,
        keep_pinned: bool,
    },
}
struct Worker {
    tx: Sender<Command>,
    error: Receiver<String>,
    thread: JoinHandle<()>,
}
#[derive(Default)]
pub struct Dock {
    worker: Option<Worker>,
    last: Option<(bool, u32, u32, u64)>,
    paused: bool,
}
impl Dock {
    fn stop_worker(&mut self, restore_original: bool, keep_pinned: bool) {
        if let Some(w) = self.worker.take() {
            let _ = w.tx.send(Command::Stop {
                restore_original,
                keep_pinned,
            });
            let _ = w.thread.join();
        }
        self.last = None;
        self.paused = false;
    }
    pub fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        if let Some(w) = &self.worker {
            let _ = w.tx.send(Command::Pause(paused));
        }
    }
    pub fn ensure_floating(&mut self, keep_pinned: bool) -> Result<bool, String> {
        let Ok(socket) = socket_path() else {
            return Ok(false);
        };
        let clients = json(&socket, "clients")?;
        let Some(current) = find_client(&clients, std::process::id() as u64) else {
            return Ok(false);
        };
        let addr = address(current)?.to_owned();
        if current["floating"].as_bool() != Some(true) {
            ensure_floating_and_pin(&socket, &addr, current, keep_pinned)?;
        }
        Ok(true)
    }
    pub fn release(&mut self) {
        self.stop_worker(false, true);
    }
    pub fn release_keep_floating(&mut self, keep_pinned: bool) {
        self.stop_worker(false, keep_pinned);
    }
    pub fn release_restore(&mut self) {
        self.stop_worker(true, false);
    }
    pub fn reposition_floating(
        &mut self,
        anchor: Anchor,
        width_px: u32,
        height_px: u32,
        keep_pinned: bool,
    ) -> Result<bool, String> {
        let Ok(socket) = socket_path() else {
            return Ok(false);
        };
        if self.worker.is_some() {
            self.release_keep_floating(keep_pinned);
        }
        let clients = json(&socket, "clients")?;
        let Some(current) = find_client(&clients, std::process::id() as u64) else {
            return Ok(false);
        };
        let addr = address(current)?.to_owned();
        let monitors = json(&socket, "monitors")?;
        let Some(monitor) = monitors
            .as_array()
            .and_then(|a| a.iter().find(|m| m["id"] == current["monitor"]))
            .and_then(parse_monitor)
        else {
            return Ok(false);
        };
        ensure_floating_and_pin(&socket, &addr, current, keep_pinned)?;
        let cur_x = current["at"][0].as_i64().unwrap_or(monitor.x as i64) as i32;
        let cur_y = current["at"][1].as_i64().unwrap_or(monitor.y as i64) as i32;
        let req_w = (width_px as f64 / monitor.scale).round().max(1.0) as u32;
        let req_h = (height_px as f64 / monitor.scale).round().max(1.0) as u32;
        let (x, y, w, h) = floating_window_rect(&monitor, anchor, cur_x, cur_y, req_w, req_h);
        apply_window_geom(&socket, &addr, current, x, y, w, h)?;
        Ok(true)
    }
    pub fn move_to_monitor(
        &mut self,
        monitor_name: Option<&str>,
        width_px: u32,
        height_px: u32,
        keep_pinned: bool,
    ) -> Result<bool, String> {
        let Some(name) = monitor_name else {
            return Ok(false);
        };
        let Ok(socket) = socket_path() else {
            return Ok(false);
        };
        if self.worker.is_some() {
            self.release_keep_floating(keep_pinned);
        }
        let clients = json(&socket, "clients")?;
        let Some(current) = find_client(&clients, std::process::id() as u64) else {
            return Ok(false);
        };
        let addr = address(current)?.to_owned();
        let monitors = json(&socket, "monitors")?;
        let Some(monitor) = monitors
            .as_array()
            .and_then(|a| a.iter().find(|m| m["name"].as_str() == Some(name)))
            .and_then(parse_monitor)
        else {
            return Ok(false);
        };
        ensure_floating_and_pin(&socket, &addr, current, keep_pinned)?;
        let req_w = (width_px as f64 / monitor.scale).round().max(1.0) as u32;
        let req_h = (height_px as f64 / monitor.scale).round().max(1.0) as u32;
        let (x, y, w, h) = floating_window_rect(
            &monitor,
            Anchor::TopLeft,
            monitor.x,
            monitor.y,
            req_w,
            req_h,
        );
        apply_window_geom(&socket, &addr, current, x, y, w, h)?;
        Ok(true)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &mut self,
        _window: &Window,
        enabled: bool,
        bottom: bool,
        height: u32,
        visible: u32,
        target_monitor: Option<&str>,
        move_seq: u64,
    ) -> Result<(), String> {
        if !enabled {
            self.release();
            return Ok(());
        }
        if let Some(w) = &self.worker
            && let Ok(e) = w.error.try_recv()
        {
            self.release_keep_floating(true);
            return Err(e);
        }
        let key = (bottom, height, visible.max(height), move_seq);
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
            if self.paused {
                let _ = tx.send(Command::Pause(true));
            }
            self.worker = Some(Worker { tx, error, thread });
        }
        if self.last != Some(key) {
            let request = Request {
                bottom,
                height,
                visible: key.2,
                target_monitor: target_monitor.map(str::to_owned),
                move_seq,
            };
            self.worker
                .as_ref()
                .unwrap()
                .tx
                .send(Command::Sync(request))
                .map_err(|e| e.to_string())?;
            self.last = Some(key);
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
fn find_client(clients: &Value, pid: u64) -> Option<&Value> {
    let arr = clients.as_array()?;
    arr.iter()
        .find(|v| v["pid"].as_u64() == Some(pid) && v["title"].as_str() == Some("RustMeters"))
        .or_else(|| arr.iter().find(|v| v["pid"].as_u64() == Some(pid)))
}
fn ensure_floating_and_pin(
    socket: &PathBuf,
    addr: &str,
    current: &Value,
    want_pinned: bool,
) -> Result<bool, String> {
    if current["floating"].as_bool() != Some(true) {
        dispatch(socket, &format!("setfloating address:{addr}"))?;
    }
    let is_pinned = current["pinned"].as_bool() == Some(true);
    if is_pinned != want_pinned {
        dispatch(socket, &format!("pin address:{addr}"))?;
        return Ok(want_pinned);
    }
    Ok(false)
}
#[derive(Debug, Clone, PartialEq)]
struct MonitorGeom {
    id: i64,
    name: String,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    scale: f64,
    reserved: [i32; 4],
}
fn parse_monitor(m: &Value) -> Option<MonitorGeom> {
    let scale = m["scale"].as_f64().unwrap_or(1.).max(0.25);
    let (w, h) = logical_size(m, scale);
    let name = m["name"].as_str()?.to_owned();
    let r = |i: usize| m["reserved"][i].as_i64().unwrap_or(0) as i32;
    Some(MonitorGeom {
        id: m["id"].as_i64().unwrap_or(-1),
        name,
        x: m["x"].as_i64().unwrap_or(0) as i32,
        y: m["y"].as_i64().unwrap_or(0) as i32,
        w,
        h,
        scale,
        reserved: [r(0), r(1), r(2), r(3)],
    })
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StripRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayerLookup {
    Found(StripRect),
    Pending,
    Unavailable,
}
fn find_reservation_layer(
    layers: &Value,
    monitor: &MonitorGeom,
    bottom: bool,
    height: u32,
    pid: u64,
) -> LayerLookup {
    let Some(levels) = layers
        .get(&monitor.name)
        .and_then(|m| m.get("levels"))
        .and_then(Value::as_object)
    else {
        return LayerLookup::Unavailable;
    };
    let mut best: Option<StripRect> = None;
    for arr in levels.values().filter_map(Value::as_array) {
        for entry in arr {
            if entry["namespace"].as_str() != Some(LAYER_NAMESPACE) {
                continue;
            }
            if let Some(entry_pid) = entry["pid"].as_u64()
                && entry_pid != pid
            {
                continue;
            }
            let (Some(x), Some(y), Some(w), Some(h)) = (
                entry["x"].as_i64(),
                entry["y"].as_i64(),
                entry["w"].as_i64(),
                entry["h"].as_i64(),
            ) else {
                continue;
            };
            if w <= 0 || h <= 0 {
                continue;
            }
            let rect = StripRect {
                x: x as i32,
                y: y as i32,
                w: w as i32,
                h: h as i32,
            };
            let top_dist = (rect.y - monitor.y).max(0);
            let bottom_dist = ((monitor.y + monitor.h as i32) - (rect.y + rect.h)).max(0);
            let right_edge = if bottom {
                bottom_dist <= top_dist
            } else {
                top_dist <= bottom_dist
            };
            if !right_edge || (rect.h - height as i32).abs() > 2 {
                continue;
            }
            best = Some(match best {
                None => rect,
                Some(prev) => {
                    if bottom {
                        if rect.y + rect.h >= prev.y + prev.h {
                            rect
                        } else {
                            prev
                        }
                    } else if rect.y <= prev.y {
                        rect
                    } else {
                        prev
                    }
                }
            });
        }
    }
    best.map_or(LayerLookup::Pending, LayerLookup::Found)
}
fn fallback_strip_rect(monitor: &MonitorGeom, bottom: bool, height: u32) -> Option<StripRect> {
    let h = height as i32;
    let edge_reserved = if bottom {
        monitor.reserved[3]
    } else {
        monitor.reserved[1]
    };
    // Never place the window off-screen if Hyprland has not counted our
    // exclusive zone in monitor["reserved"] yet.
    if edge_reserved < h {
        return None;
    }
    let x = monitor.x + monitor.reserved[0];
    let w = (monitor.w as i32 - monitor.reserved[0] - monitor.reserved[2]).max(1);
    let y = monitor.y
        + if bottom {
            monitor.h as i32 - monitor.reserved[3]
        } else {
            monitor.reserved[1] - h
        };
    Some(StripRect { x, y, w, h })
}
fn dock_window_rect(
    monitor: &MonitorGeom,
    strip: StripRect,
    bottom: bool,
    visible_logical: u32,
) -> (i32, i32, u32, u32) {
    let lh = strip.h.max(1);
    let max_visible = if bottom {
        (strip.y + lh - monitor.y).max(lh)
    } else {
        (monitor.y + monitor.h as i32 - strip.y).max(lh)
    } as u32;
    let visible = visible_logical.clamp(lh as u32, max_visible);
    let y = if bottom {
        strip.y + lh - visible as i32
    } else {
        strip.y
    };
    (strip.x, y, strip.w.max(1) as u32, visible)
}
fn floating_window_rect(
    monitor: &MonitorGeom,
    anchor: Anchor,
    cur_x: i32,
    cur_y: i32,
    req_w: u32,
    req_h: u32,
) -> (i32, i32, u32, u32) {
    let wx = monitor.x + monitor.reserved[0];
    let wy = monitor.y + monitor.reserved[1];
    let ww = (monitor.w as i32 - monitor.reserved[0] - monitor.reserved[2]).max(1) as u32;
    let wh = (monitor.h as i32 - monitor.reserved[1] - monitor.reserved[3]).max(1) as u32;
    let w = if anchor == Anchor::FullWidth {
        ww
    } else {
        req_w.clamp(1, ww)
    };
    let h = req_h.clamp(1, wh);
    let max_x = (wx + ww as i32 - w as i32).max(wx);
    let max_y = (wy + wh as i32 - h as i32).max(wy);
    let clamp_x = |x: i32| x.clamp(wx, max_x);
    let clamp_y = |y: i32| y.clamp(wy, max_y);
    let (x, y) = match anchor {
        Anchor::Top => (clamp_x(cur_x), wy),
        Anchor::TopLeft => (wx, wy),
        Anchor::TopRight => (max_x, wy),
        Anchor::Bottom => (clamp_x(cur_x), max_y),
        Anchor::BottomLeft => (wx, max_y),
        Anchor::BottomRight => (max_x, max_y),
        Anchor::Center => (
            clamp_x(wx + ((ww as i32 - w as i32) / 2).max(0)),
            clamp_y(wy + ((wh as i32 - h as i32) / 2).max(0)),
        ),
        Anchor::FullWidth => (wx, clamp_y(cur_y)),
    };
    (x, y, w, h)
}
fn plan_geom_order(current: &Value, x: i32, y: i32, w: u32, h: u32) -> (bool, bool, bool) {
    let cur_x = current["at"][0].as_i64().unwrap_or(i64::MIN);
    let cur_y = current["at"][1].as_i64().unwrap_or(i64::MIN);
    let cur_w = current["size"][0].as_i64().unwrap_or(-1);
    let cur_h = current["size"][1].as_i64().unwrap_or(-1);
    let need_resize = cur_w != w as i64 || cur_h != h as i64;
    let need_move = cur_x != x as i64 || cur_y != y as i64;
    // Move first when expanding upward or leftward so the window never
    // protrudes past the opposite monitor edge before being repositioned.
    let move_first =
        (y as i64) < cur_y && (h as i64) > cur_h || (x as i64) < cur_x && (w as i64) > cur_w;
    (need_move, need_resize, move_first)
}
fn apply_window_geom(
    socket: &PathBuf,
    addr: &str,
    current: &Value,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
) -> Result<(), String> {
    let (need_move, need_resize, move_first) = plan_geom_order(current, x, y, w, h);
    if !need_move && !need_resize {
        return Ok(());
    }
    if move_first {
        if need_move {
            dispatch(
                socket,
                &format!("movewindowpixel exact {x} {y},address:{addr}"),
            )?;
        }
        if need_resize {
            dispatch(
                socket,
                &format!("resizewindowpixel exact {w} {h},address:{addr}"),
            )?;
        }
    } else {
        if need_resize {
            dispatch(
                socket,
                &format!("resizewindowpixel exact {w} {h},address:{addr}"),
            )?;
        }
        if need_move {
            dispatch(
                socket,
                &format!("movewindowpixel exact {x} {y},address:{addr}"),
            )?;
        }
    }
    Ok(())
}
#[derive(Clone, Copy)]
enum RestoreMode {
    KeepFloating { keep_pinned: bool },
    RestoreOriginal,
}
struct Restore {
    socket: PathBuf,
    client: Value,
    armed: bool,
    pinned: bool,
    mode: RestoreMode,
}
impl Drop for Restore {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let Ok(addr) = address(&self.client) else {
            return;
        };
        let clients = json(&self.socket, "clients").ok();
        let current = clients
            .as_ref()
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|v| v["address"].as_str() == Some(addr)));
        let is_pinned = current.and_then(|c| c["pinned"].as_bool());
        match self.mode {
            RestoreMode::KeepFloating { keep_pinned } => {
                if self.pinned && !keep_pinned && is_pinned == Some(true) {
                    let _ = dispatch(&self.socket, &format!("pin address:{addr}"));
                }
            }
            RestoreMode::RestoreOriginal => {
                if self.pinned && is_pinned != Some(false) {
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
}
fn apply_incoming(
    cmd: Command,
    request: &mut Request,
    paused: &mut bool,
    last_move_seq: &mut u64,
    sticky_monitor: &mut Option<(String, u8)>,
) -> Option<(bool, bool)> {
    match cmd {
        Command::Stop {
            restore_original,
            keep_pinned,
        } => Some((restore_original, keep_pinned)),
        Command::Pause(next) => {
            *paused = next;
            None
        }
        Command::Sync(next) => {
            if next.move_seq != *last_move_seq {
                *last_move_seq = next.move_seq;
                *sticky_monitor = next.target_monitor.clone().map(|name| (name, 0));
            }
            *request = next;
            None
        }
    }
}
fn drain_latest(
    rx: &Receiver<Command>,
    request: &mut Request,
    paused: &mut bool,
    last_move_seq: &mut u64,
    sticky_monitor: &mut Option<(String, u8)>,
) -> Option<(bool, bool)> {
    while let Ok(cmd) = rx.try_recv() {
        if let Some(stop) = apply_incoming(cmd, request, paused, last_move_seq, sticky_monitor) {
            return Some(stop);
        }
    }
    None
}
fn run(socket: PathBuf, rx: Receiver<Command>) -> Result<(), String> {
    let mut paused = false;
    let mut request = loop {
        match rx.recv().map_err(|e| e.to_string())? {
            Command::Stop { .. } => return Ok(()),
            Command::Pause(next) => paused = next,
            Command::Sync(r) => break r,
        }
    };
    let mut last_move_seq = request.move_seq;
    let mut sticky_monitor: Option<(String, u8)> =
        request.target_monitor.clone().map(|name| (name, 0));
    if drain_latest(
        &rx,
        &mut request,
        &mut paused,
        &mut last_move_seq,
        &mut sticky_monitor,
    )
    .is_some()
    {
        return Ok(());
    }
    let pid = std::process::id() as u64;
    let deadline = Instant::now() + Duration::from_secs(4);
    let client = loop {
        let clients = json(&socket, "clients")?;
        if let Some(c) = find_client(&clients, pid) {
            break c.clone();
        }
        if Instant::now() > deadline {
            return Err("Meter window was not found in Hyprland".into());
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(cmd) => {
                if apply_incoming(
                    cmd,
                    &mut request,
                    &mut paused,
                    &mut last_move_seq,
                    &mut sticky_monitor,
                )
                .is_some()
                {
                    return Ok(());
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    };
    let addr = address(&client)?.to_owned();
    let mut restore = Restore {
        socket: socket.clone(),
        client,
        armed: false,
        pinned: false,
        mode: RestoreMode::KeepFloating { keep_pinned: true },
    };
    restore.armed = true;
    if ensure_floating_and_pin(&socket, &addr, &restore.client, true)? {
        restore.pinned = true;
    }
    let mut layer = layer::Reservation::connect()?;
    let mut pending_retries: u8 = 0;
    loop {
        if let Some((restore_original, keep_pinned)) = drain_latest(
            &rx,
            &mut request,
            &mut paused,
            &mut last_move_seq,
            &mut sticky_monitor,
        ) {
            restore.mode = if restore_original {
                RestoreMode::RestoreOriginal
            } else {
                RestoreMode::KeepFloating { keep_pinned }
            };
            drop(layer);
            return Ok(());
        }
        if paused {
            match rx.recv_timeout(IDLE_POLL_DELAY) {
                Ok(cmd) => {
                    if let Some((restore_original, keep_pinned)) = apply_incoming(
                        cmd,
                        &mut request,
                        &mut paused,
                        &mut last_move_seq,
                        &mut sticky_monitor,
                    ) {
                        restore.mode = if restore_original {
                            RestoreMode::RestoreOriginal
                        } else {
                            RestoreMode::KeepFloating { keep_pinned }
                        };
                        drop(layer);
                        return Ok(());
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    drop(layer);
                    return Ok(());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            continue;
        }
        let clients = json(&socket, "clients")?;
        let Some(current) = clients
            .as_array()
            .and_then(|a| a.iter().find(|v| v["address"].as_str() == Some(&addr)))
        else {
            drop(layer);
            return Ok(());
        };
        if ensure_floating_and_pin(&socket, &addr, current, true)? {
            restore.pinned = true;
        }
        let monitors = json(&socket, "monitors")?;
        let monitor_val = if let Some((target_name, _)) = &sticky_monitor {
            monitors
                .as_array()
                .and_then(|a| a.iter().find(|m| m["name"].as_str() == Some(target_name)))
                .or_else(|| {
                    monitors
                        .as_array()
                        .and_then(|a| a.iter().find(|m| m["id"] == current["monitor"]))
                })
        } else {
            monitors
                .as_array()
                .and_then(|a| a.iter().find(|m| m["id"] == current["monitor"]))
        };
        let monitor = monitor_val
            .and_then(parse_monitor)
            .ok_or("Dock monitor disconnected")?;
        if let Some((target_name, tries)) = &mut sticky_monitor {
            if (monitor.name == *target_name && current["monitor"].as_i64() == Some(monitor.id))
                || *tries >= MAX_PENDING_RETRIES
            {
                sticky_monitor = None;
            } else {
                *tries += 1;
            }
        }
        let height = ((request.height as f64 / monitor.scale).round() as u32)
            .clamp(24, (monitor.h / 2).max(24));
        layer.update(&monitor.name, request.bottom, height)?;
        layer.pump()?;

        // Prefer our layer surface's compositor-assigned geometry so other
        // panels on the same edge (or stale monitor["reserved"]) cannot leave a
        // gap or push the window off-screen.
        let strip = match json(&socket, "layers") {
            Ok(layers) => {
                match find_reservation_layer(&layers, &monitor, request.bottom, height, pid) {
                    LayerLookup::Found(rect) => {
                        pending_retries = 0;
                        Some(rect)
                    }
                    LayerLookup::Pending if pending_retries < MAX_PENDING_RETRIES => {
                        pending_retries += 1;
                        None
                    }
                    LayerLookup::Pending | LayerLookup::Unavailable => {
                        pending_retries = 0;
                        let monitors = json(&socket, "monitors")?;
                        let fresh = monitors
                            .as_array()
                            .and_then(|a| {
                                a.iter().find(|m| m["name"].as_str() == Some(&monitor.name))
                            })
                            .and_then(parse_monitor)
                            .ok_or("Dock monitor disconnected")?;
                        fallback_strip_rect(&fresh, request.bottom, height)
                    }
                }
            }
            Err(_) => {
                let monitors = json(&socket, "monitors")?;
                let fresh = monitors
                    .as_array()
                    .and_then(|a| a.iter().find(|m| m["name"].as_str() == Some(&monitor.name)))
                    .and_then(parse_monitor)
                    .ok_or("Dock monitor disconnected")?;
                fallback_strip_rect(&fresh, request.bottom, height)
            }
        };

        let wait = if let Some(strip) = strip {
            if let Some((restore_original, keep_pinned)) = drain_latest(
                &rx,
                &mut request,
                &mut paused,
                &mut last_move_seq,
                &mut sticky_monitor,
            ) {
                restore.mode = if restore_original {
                    RestoreMode::RestoreOriginal
                } else {
                    RestoreMode::KeepFloating { keep_pinned }
                };
                drop(layer);
                return Ok(());
            }
            if paused {
                continue;
            }
            let visible_logical = (request.visible as f64 / monitor.scale).round() as u32;
            let (x, y, w, h) = dock_window_rect(&monitor, strip, request.bottom, visible_logical);
            apply_window_geom(&socket, &addr, current, x, y, w, h)?;
            if sticky_monitor.is_some() {
                PENDING_RETRY_DELAY
            } else {
                IDLE_POLL_DELAY
            }
        } else {
            PENDING_RETRY_DELAY
        };

        match rx.recv_timeout(wait) {
            Ok(cmd) => {
                if let Some((restore_original, keep_pinned)) = apply_incoming(
                    cmd,
                    &mut request,
                    &mut paused,
                    &mut last_move_seq,
                    &mut sticky_monitor,
                ) {
                    restore.mode = if restore_original {
                        RestoreMode::RestoreOriginal
                    } else {
                        RestoreMode::KeepFloating { keep_pinned }
                    };
                    drop(layer);
                    return Ok(());
                }
                pending_retries = 0;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                drop(layer);
                return Ok(());
            }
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
    fn layer_lookup_matches_exact_edge_with_multiple_bars_and_rejects_stale() {
        let mon = MonitorGeom {
            id: 0,
            name: "DP-1".into(),
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
            scale: 1.0,
            reserved: [48, 176, 0, 40],
        };
        let pid = 4242;
        let layers = serde_json::json!({
            "DP-1": {
                "levels": {
                    "2": [
                        {"x": -1872, "y": 0, "w": 1872, "h": 136, "namespace": "rustmeters-reservation", "pid": pid},
                        {"x": -1872, "y": 136, "w": 1872, "h": 40, "namespace": "waybar", "pid": 111},
                        {"x": -1872, "y": 904, "w": 1872, "h": 136, "namespace": "rustmeters-reservation", "pid": 9999}
                    ]
                }
            }
        });
        assert_eq!(
            find_reservation_layer(&layers, &mon, false, 136, pid),
            LayerLookup::Found(StripRect {
                x: -1872,
                y: 0,
                w: 1872,
                h: 136
            })
        );
        // Switching to bottom while the old top surface is still present must stay Pending.
        assert_eq!(
            find_reservation_layer(&layers, &mon, true, 136, pid),
            LayerLookup::Pending
        );
        // Wrong height on the right edge stays Pending.
        assert_eq!(
            find_reservation_layer(&layers, &mon, false, 180, pid),
            LayerLookup::Pending
        );
        // Missing monitor falls back cleanly.
        assert_eq!(
            find_reservation_layer(&serde_json::json!({}), &mon, true, 136, pid),
            LayerLookup::Unavailable
        );
    }
    #[test]
    fn fallback_rejects_stale_reserved_and_dock_rect_clamps_to_monitor() {
        let stale = MonitorGeom {
            id: 0,
            name: "DP-1".into(),
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
            scale: 1.0,
            reserved: [0, 30, 0, 0],
        };
        assert_eq!(fallback_strip_rect(&stale, false, 136), None);
        assert_eq!(fallback_strip_rect(&stale, true, 136), None);

        let with_dock = MonitorGeom {
            reserved: [0, 0, 0, 176],
            ..stale
        };
        let strip = StripRect {
            x: 0,
            y: 904,
            w: 1920,
            h: 136,
        };
        assert_eq!(
            dock_window_rect(&with_dock, strip, true, 136),
            (0, 904, 1920, 136)
        );
        assert_eq!(
            dock_window_rect(&with_dock, strip, true, 501),
            (0, 539, 1920, 501)
        );
        // Expanded drawer must not protrude above the top edge when a bottom dock exists.
        assert_eq!(
            dock_window_rect(&with_dock, strip, true, 1080),
            (0, 0, 1920, 1040)
        );
    }
    #[test]
    fn floating_reposition_respects_reserved_edges_and_ordering() {
        let mon = MonitorGeom {
            id: 0,
            name: "DP-1".into(),
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
            scale: 1.0,
            reserved: [48, 32, 0, 40],
        };
        assert_eq!(
            floating_window_rect(&mon, Anchor::Top, 100, 200, 800, 136),
            (100, 32, 800, 136)
        );
        assert_eq!(
            floating_window_rect(&mon, Anchor::Bottom, 0, 0, 800, 136),
            (48, 904, 800, 136)
        );
        assert_eq!(
            floating_window_rect(&mon, Anchor::FullWidth, 100, 0, 800, 136),
            (48, 32, 1872, 136)
        );
        let cur = serde_json::json!({"at": [0, 944], "size": [1920, 136]});
        // Expanding upward at bottom must move before resizing.
        assert_eq!(plan_geom_order(&cur, 0, 579, 1920, 501), (true, true, true));
        let expanded = serde_json::json!({"at": [0, 579], "size": [1920, 501]});
        // Shrinking downward at bottom must resize before moving.
        assert_eq!(
            plan_geom_order(&expanded, 0, 944, 1920, 136),
            (true, true, false)
        );
    }
    #[test]
    fn drain_latest_coalesces_requests_and_tracks_move_seq() {
        let (tx, rx) = mpsc::channel();
        let mut req = Request {
            bottom: false,
            height: 136,
            visible: 136,
            target_monitor: None,
            move_seq: 0,
        };
        let mut last_seq = 0;
        let mut paused = false;
        let mut sticky = None;
        tx.send(Command::Sync(Request {
            bottom: true,
            height: 136,
            visible: 501,
            target_monitor: Some("DP-2".into()),
            move_seq: 1,
        }))
        .unwrap();
        tx.send(Command::Pause(true)).unwrap();
        tx.send(Command::Sync(Request {
            bottom: false,
            height: 144,
            visible: 144,
            target_monitor: Some("DP-2".into()),
            move_seq: 1,
        }))
        .unwrap();
        assert_eq!(
            drain_latest(&rx, &mut req, &mut paused, &mut last_seq, &mut sticky),
            None
        );
        assert!(paused);
        assert!(!req.bottom);
        assert_eq!(req.height, 144);
        assert_eq!(sticky, Some(("DP-2".into(), 0)));
        tx.send(Command::Pause(false)).unwrap();
        assert_eq!(
            drain_latest(&rx, &mut req, &mut paused, &mut last_seq, &mut sticky),
            None
        );
        assert!(!paused);
    }
    #[test]
    fn restore_keep_floating_never_tiles_or_jumps_back() {
        use std::os::unix::net::UnixListener;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ipc");
        let listener = UnixListener::bind(&path).unwrap();
        let received = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let rec_clone = received.clone();
        let task = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut data = [0; 1024];
                let n = socket.read(&mut data).unwrap();
                let msg = std::str::from_utf8(&data[..n]).unwrap().to_owned();
                let reply = if msg == "j/clients" {
                    r#"[{"address":"0xabc","pinned":true,"floating":true}]"#
                } else {
                    "ok"
                };
                rec_clone.lock().unwrap().push(msg);
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        let restore = Restore {
            socket: path,
            client: serde_json::json!({"address":"0xabc","floating":false,"at":[0,0],"size":[900,900]}),
            armed: true,
            pinned: true,
            mode: RestoreMode::KeepFloating { keep_pinned: false },
        };
        drop(restore);
        task.join().unwrap();
        let cmds = received.lock().unwrap().clone();
        assert_eq!(cmds, vec!["j/clients", "/dispatch pin address:0xabc"]);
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
