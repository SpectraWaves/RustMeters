use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::os::fd::AsFd;
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer, wl_compositor, wl_output, wl_region, wl_registry, wl_shm, wl_shm_pool,
        wl_surface,
    },
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1 as shell, zwlr_layer_surface_v1 as layer,
};

pub(super) struct Reservation {
    conn: Connection,
    queue: EventQueue<State>,
    compositor: wl_compositor::WlCompositor,
    shell: shell::ZwlrLayerShellV1,
    state: State,
    current: Option<(String, bool, u32)>,
}
struct State {
    outputs: Vec<(wl_output::WlOutput, String)>,
    surface: Option<wl_surface::WlSurface>,
    layer: Option<layer::ZwlrLayerSurfaceV1>,
    shm: wl_shm::WlShm,
    buffer: Option<wl_buffer::WlBuffer>,
    buffer_size: Option<(u32, u32)>,
    retired: Vec<wl_buffer::WlBuffer>,
    error: Option<String>,
    configured: bool,
}
impl Reservation {
    pub fn connect() -> Result<Self, String> {
        let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globals, mut queue) =
            registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let compositor: wl_compositor::WlCompositor =
            globals.bind(&qh, 4..=4, ()).map_err(|e| e.to_string())?;
        let shm = globals
            .bind::<wl_shm::WlShm, _, _>(&qh, 1..=1, ())
            .map_err(|e| e.to_string())?;
        let shell = globals
            .bind::<shell::ZwlrLayerShellV1, _, _>(&qh, 1..=4, ())
            .map_err(|e| format!("Compositor does not support layer-shell: {e}"))?;
        let mut state = State {
            outputs: vec![],
            surface: None,
            layer: None,
            shm,
            buffer: None,
            buffer_size: None,
            retired: vec![],
            error: None,
            configured: false,
        };
        for global in globals.contents().clone_list() {
            if global.interface == "wl_output" && global.version >= 4 {
                let output =
                    globals
                        .registry()
                        .bind::<wl_output::WlOutput, _, _>(global.name, 4, &qh, ());
                state.outputs.push((output, String::new()));
            }
        }
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        Ok(Self {
            conn,
            queue,
            compositor,
            shell,
            state,
            current: None,
        })
    }
    #[cfg(test)]
    pub fn new(name: &str, bottom: bool, height: u32) -> Result<Self, String> {
        let mut reservation = Self::connect()?;
        reservation.update(name, bottom, height)?;
        Ok(reservation)
    }
    pub fn update(&mut self, name: &str, bottom: bool, height: u32) -> Result<(), String> {
        if self
            .current
            .as_ref()
            .is_some_and(|(n, b, h)| n == name && *b == bottom && *h == height)
            && self.state.layer.is_some()
        {
            return Ok(());
        }
        // Resize in place when edge and output are unchanged to avoid flicker.
        if self
            .current
            .as_ref()
            .is_some_and(|(n, b, _)| n == name && *b == bottom)
            && let (Some(layer), Some(surface)) =
                (self.state.layer.as_ref(), self.state.surface.as_ref())
        {
            layer.set_size(0, height);
            layer.set_exclusive_zone(height as i32);
            surface.commit();
            self.conn.flush().map_err(|e| e.to_string())?;
            self.queue
                .roundtrip(&mut self.state)
                .map_err(|e| e.to_string())?;
            if let Some(e) = self.state.error.take() {
                return Err(e);
            }
            self.current = Some((name.to_owned(), bottom, height));
            return Ok(());
        }
        self.clear()?;
        if !self.state.outputs.iter().any(|(_, n)| n == name) {
            // Re-scan Wayland globals in case an output was hotplugged.
            *self = Self::connect()?;
        }
        let output = self
            .state
            .outputs
            .iter()
            .find(|(_, n)| n == name)
            .map(|(o, _)| o)
            .ok_or_else(|| format!("Wayland output {name} not found"))?;
        let qh = self.queue.handle();
        let surface = self.compositor.create_surface(&qh, ());
        let region = self.compositor.create_region(&qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let layer = self.shell.get_layer_surface(
            &surface,
            Some(output),
            shell::Layer::Top,
            "rustmeters-reservation".into(),
            &qh,
            (),
        );
        layer.set_anchor(
            layer::Anchor::Left
                | layer::Anchor::Right
                | if bottom {
                    layer::Anchor::Bottom
                } else {
                    layer::Anchor::Top
                },
        );
        layer.set_size(0, height);
        layer.set_exclusive_zone(height as i32);
        layer.set_keyboard_interactivity(layer::KeyboardInteractivity::None);
        self.state.configured = false;
        self.state.layer = Some(layer);
        self.state.surface = Some(surface);
        self.state.surface.as_ref().unwrap().commit();
        self.queue
            .roundtrip(&mut self.state)
            .map_err(|e| e.to_string())?;
        if let Some(e) = self.state.error.take() {
            return Err(e);
        }
        if !self.state.configured {
            return Err("Layer-shell did not configure the reservation".into());
        }
        self.conn.flush().map_err(|e| e.to_string())?;
        // Ensure the reservation has reached the compositor before reading its geometry.
        self.queue
            .roundtrip(&mut self.state)
            .map_err(|e| e.to_string())?;
        if let Some(e) = self.state.error.take() {
            return Err(e);
        }
        self.current = Some((name.to_owned(), bottom, height));
        Ok(())
    }
    fn destroy_objects(&mut self) {
        if let Some(layer) = self.state.layer.take() {
            layer.destroy();
        }
        if let Some(surface) = self.state.surface.take() {
            surface.destroy();
        }
        if let Some(buffer) = self.state.buffer.take() {
            buffer.destroy();
        }
        for buffer in self.state.retired.drain(..) {
            buffer.destroy();
        }
        self.state.buffer_size = None;
        self.state.configured = false;
        self.current = None;
    }
    fn clear(&mut self) -> Result<(), String> {
        let had_objects = self.state.layer.is_some() || self.state.surface.is_some();
        self.destroy_objects();
        if had_objects {
            self.conn.flush().map_err(|e| e.to_string())?;
            // Wait for the compositor to drop the old exclusive zone before
            // creating a replacement on the same connection.
            self.queue
                .roundtrip(&mut self.state)
                .map_err(|e| e.to_string())?;
            if let Some(e) = self.state.error.take() {
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn pump(&mut self) -> Result<(), String> {
        self.queue
            .dispatch_pending(&mut self.state)
            .map_err(|e| e.to_string())?;
        self.conn.flush().map_err(|e| e.to_string())?;
        if let Some(guard) = self.queue.prepare_read() {
            let mut fds = [PollFd::new(&self.conn, PollFlags::IN)];
            if poll(
                &mut fds,
                Some(&Timespec {
                    tv_sec: 0,
                    tv_nsec: 0,
                }),
            )
            .map_err(|e| e.to_string())?
                > 0
            {
                guard.read().map_err(|e| e.to_string())?;
            }
        }
        self.queue
            .dispatch_pending(&mut self.state)
            .map_err(|e| e.to_string())?;
        if let Some(e) = self.state.error.take() {
            return Err(e);
        }
        Ok(())
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        let had_objects = self.state.layer.is_some() || self.state.surface.is_some();
        self.destroy_objects();
        let _ = self.conn.flush();
        if had_objects && self.state.error.is_none() {
            let _ = self.queue.roundtrip(&mut self.state);
        }
    }
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(
        state: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event
            && let Some((_, n)) = state.outputs.iter_mut().find(|(o, _)| o == output)
        {
            *n = name;
        }
    }
}
impl Dispatch<wl_buffer::WlBuffer, ()> for State {
    fn event(
        state: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, wl_buffer::Event::Release)
            && let Some(idx) = state.retired.iter().position(|b| b == buffer)
        {
            state.retired.swap_remove(idx).destroy();
        }
    }
}
impl Dispatch<layer::ZwlrLayerSurfaceV1, ()> for State {
    fn event(
        state: &mut Self,
        layer: &layer::ZwlrLayerSurfaceV1,
        event: layer::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            layer::Event::Configure {
                serial,
                width,
                height,
            } => {
                layer.ack_configure(serial);
                let Some(surface) = state.surface.as_ref() else {
                    return;
                };
                if state.buffer_size == Some((width, height))
                    && let Some(buffer) = state.buffer.as_ref()
                {
                    surface.attach(Some(buffer), 0, 0);
                    surface.damage_buffer(0, 0, width as i32, height as i32);
                    surface.commit();
                    state.configured = true;
                    return;
                }
                let build = || -> Result<wl_buffer::WlBuffer, String> {
                    let bytes = width
                        .checked_mul(height)
                        .and_then(|v| v.checked_mul(4))
                        .filter(|v| *v > 0 && *v <= 64 * 1024 * 1024)
                        .ok_or("Invalid reservation dimensions")?;
                    let file = tempfile::tempfile().map_err(|e| e.to_string())?;
                    file.set_len(bytes as u64).map_err(|e| e.to_string())?;
                    let pool = state.shm.create_pool(file.as_fd(), bytes as i32, qh, ());
                    let buffer = pool.create_buffer(
                        0,
                        width as i32,
                        height as i32,
                        (width * 4) as i32,
                        wl_shm::Format::Argb8888,
                        qh,
                        (),
                    );
                    pool.destroy();
                    Ok(buffer)
                };
                match build() {
                    Ok(buffer) => {
                        surface.attach(Some(&buffer), 0, 0);
                        surface.damage_buffer(0, 0, width as i32, height as i32);
                        surface.commit();
                        if let Some(old) = state.buffer.replace(buffer) {
                            state.retired.push(old);
                        }
                        state.buffer_size = Some((width, height));
                        state.configured = true;
                    }
                    Err(e) => state.error = Some(e),
                }
            }
            layer::Event::Closed => {
                state.error = Some("Dock output was closed by the compositor".into())
            }
            _ => {}
        }
    }
}
delegate_noop!(State:ignore wl_compositor::WlCompositor);
delegate_noop!(State:ignore wl_surface::WlSurface);
delegate_noop!(State:ignore wl_region::WlRegion);
delegate_noop!(State:ignore wl_shm::WlShm);
delegate_noop!(State:ignore wl_shm_pool::WlShmPool);
delegate_noop!(State:ignore shell::ZwlrLayerShellV1);

#[test]
#[ignore = "requires an isolated headless Sway session"]
fn exclusive_zone_reserves_and_restores_top_and_bottom() {
    fn workspace() -> serde_json::Value {
        let out = std::process::Command::new("swaymsg")
            .args(["-t", "get_workspaces", "-r"])
            .output()
            .unwrap();
        let all: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        all[0]["rect"].clone()
    }
    let name = std::env::var("RUSTMETERS_TEST_OUTPUT").expect("test output required");
    let baseline = workspace();
    for bottom in [false, true] {
        let mut r = Reservation::new(&name, bottom, 100).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        r.pump().unwrap();
        let active = workspace();
        assert_eq!(
            active["height"].as_i64(),
            baseline["height"].as_i64().map(|h| h - 100)
        );
        assert_eq!(
            active["y"].as_i64(),
            baseline["y"]
                .as_i64()
                .map(|y| y + if bottom { 0 } else { 100 })
        );
        drop(r);
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(workspace(), baseline);
    }
}
