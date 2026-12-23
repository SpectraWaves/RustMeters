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
    state: State,
}
struct State {
    outputs: Vec<(wl_output::WlOutput, String)>,
    surface: Option<wl_surface::WlSurface>,
    layer: Option<layer::ZwlrLayerSurfaceV1>,
    shm: Option<wl_shm::WlShm>,
    buffer: Option<wl_buffer::WlBuffer>,
    error: Option<String>,
    configured: bool,
}
impl Reservation {
    pub fn new(name: &str, bottom: bool, height: u32) -> Result<Self, String> {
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
            shm: Some(shm),
            buffer: None,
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
        let output = state
            .outputs
            .iter()
            .find(|(_, n)| n == name)
            .map(|(o, _)| o)
            .ok_or_else(|| format!("Wayland output {name} not found"))?;
        let surface = compositor.create_surface(&qh, ());
        let region = compositor.create_region(&qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let layer = shell.get_layer_surface(
            &surface,
            Some(output),
            shell::Layer::Top,
            "minimeters-craft-reservation".into(),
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
        state.layer = Some(layer);
        state.surface = Some(surface);
        state.surface.as_ref().unwrap().commit();
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        if let Some(e) = state.error.take() {
            return Err(e);
        }
        if !state.configured {
            return Err("Layer-shell did not configure the reservation".into());
        }
        conn.flush().map_err(|e| e.to_string())?;
        // Ensure the reservation has reached the compositor before reading its geometry.
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        Ok(Self { conn, queue, state })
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
        if let Some(layer) = self.state.layer.take() {
            layer.destroy();
        }
        if let Some(surface) = self.state.surface.take() {
            surface.destroy();
        }
        let _ = self.conn.flush();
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
        if let wl_output::Event::Name { name } = event {
            if let Some((_, n)) = state.outputs.iter_mut().find(|(o, _)| o == output) {
                *n = name;
            }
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
                let build = || -> Result<wl_buffer::WlBuffer, String> {
                    let bytes = width
                        .checked_mul(height)
                        .and_then(|v| v.checked_mul(4))
                        .filter(|v| *v > 0 && *v <= 64 * 1024 * 1024)
                        .ok_or("Invalid reservation dimensions")?;
                    let file = tempfile::tempfile().map_err(|e| e.to_string())?;
                    file.set_len(bytes as u64).map_err(|e| e.to_string())?;
                    let pool =
                        state
                            .shm
                            .as_ref()
                            .unwrap()
                            .create_pool(file.as_fd(), bytes as i32, qh, ());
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
                        let surface = state.surface.as_ref().unwrap();
                        surface.attach(Some(&buffer), 0, 0);
                        surface.damage_buffer(0, 0, width as i32, height as i32);
                        surface.commit();
                        if let Some(old) = state.buffer.replace(buffer) {
                            old.destroy();
                        }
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
delegate_noop!(State:ignore wl_buffer::WlBuffer);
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
    let name = std::env::var("MINIMETERS_TEST_OUTPUT").expect("test output required");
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
