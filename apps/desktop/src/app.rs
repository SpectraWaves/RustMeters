use crate::{diagnostics::Diagnostics, gpu::Gpu, options::Options};
use analysis_engine::{Snapshot, Worker};
use app_config::{
    ChannelRoutingConfig, MonitorInfo, ResolvedDpi, Settings, SourceAccessMode, Store,
};
use audio_capture::{
    Capture, ChannelRouting, DEFAULT_DAW_BRIDGE_PORT, Source, SourceAccessPolicy, SourceRegistry,
    State,
};
use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use ui_framework::{
    Action, Controls, Dashboard, MonitorChoice, RepositionTarget, ResizeEdge, UpdateStatus,
};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::InnerSizeWriter,
    monitor::MonitorHandle,
    window::{ResizeDirection, Window, WindowLevel},
};

pub struct FrameOutcome {
    pub delay: Duration,
    pub quit: bool,
}

#[derive(Clone, Copy)]
struct ResizeState {
    edge: Option<ResizeEdge>,
    started_at: Instant,
    last_event_at: Instant,
    start_width: u32,
    last_width: u32,
    last_height: u32,
    resizes: u32,
}

pub struct Session {
    dock: window_dock::Dock,
    pub settings: Settings,
    pub display: ResolvedDpi,
    pub diagnostics: Diagnostics,
    pub capture: Capture,
    pub worker: Worker,
    pub active: bool,
    controls: Controls,
    store: Option<Store>,
    presets: Vec<String>,
    frozen: Option<Snapshot>,
    epoch: Option<u64>,
    notice: String,
    notice_until: Option<Instant>,
    error_report: String,
    fps_live: bool,
    was_expanded: bool,
    was_floating: bool,
    saved_dock_y: Option<i32>,
    awaiting_bar_size: Option<(u32, Instant)>,
    pending_move_monitor: Option<String>,
    move_seq: u64,
    last_known_size: Option<(u32, u32)>,
    drawer_height_override: Option<u32>,
    resizing: Option<ResizeState>,
    last_monitor: Option<MonitorInfo>,
    last_zoom: f32,
    dragging: bool,
    drag_moved: bool,
    drag_started_at: Option<Instant>,
    applied_decorations: Option<bool>,
    applied_level: Option<WindowLevel>,
    applied_min_size: Option<PhysicalSize<u32>>,
    update_state: Option<app_update::UpdateState>,
    update_store: Option<app_update::StateStore>,
    update_rx: Option<Receiver<app_update::UpdateEvent>>,
    download_rx: Option<Receiver<app_update::UpdateEvent>>,
    available: Option<app_update::Manifest>,
    downloaded: Option<(std::path::PathBuf, app_update::AssetKind)>,
    update_status: UpdateStatus,
    update_received: u64,
    update_total: u64,
    update_error: String,
    manual_check: bool,
    inno_child: Option<std::process::Child>,
    started_at: Instant,
    rechecked_24h: bool,
    healthy_pending: bool,
    updates_suppressed: bool,
}

fn window_level(settings: Settings) -> WindowLevel {
    if settings.is_pinned() {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}

fn to_resize_direction(edge: ResizeEdge) -> ResizeDirection {
    match edge {
        ResizeEdge::North => ResizeDirection::North,
        ResizeEdge::South => ResizeDirection::South,
        ResizeEdge::East => ResizeDirection::East,
        ResizeEdge::West => ResizeDirection::West,
        ResizeEdge::NorthEast => ResizeDirection::NorthEast,
        ResizeEdge::NorthWest => ResizeDirection::NorthWest,
        ResizeEdge::SouthEast => ResizeDirection::SouthEast,
        ResizeEdge::SouthWest => ResizeDirection::SouthWest,
    }
}

fn to_capture_routing(cfg: ChannelRoutingConfig) -> ChannelRouting {
    ChannelRouting {
        left: cfg.left,
        right: cfg.right,
        mono: cfg.mono,
    }
}

fn to_access_policy(mode: SourceAccessMode) -> SourceAccessPolicy {
    match mode {
        SourceAccessMode::All => SourceAccessPolicy::All,
        SourceAccessMode::SystemOutputOnly => SourceAccessPolicy::SystemOutputOnly,
        SourceAccessMode::InputOnly => SourceAccessPolicy::InputOnly,
        SourceAccessMode::AppAndDawOnly => SourceAccessPolicy::AppAndDawOnly,
    }
}

pub fn default_source_for_mode(mode: SourceAccessMode) -> Source {
    match mode {
        SourceAccessMode::All | SourceAccessMode::SystemOutputOnly => Source::default_os_audio(),
        SourceAccessMode::InputOnly => Source::Input(None),
        SourceAccessMode::AppAndDawOnly => Source::DawBridge {
            port: DEFAULT_DAW_BRIDGE_PORT,
        },
    }
}

fn startup_check_delay() -> Duration {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    Duration::from_secs(10 + u64::from(nanos % 20))
}

pub fn monitor_info_from_handle(
    handle: Option<MonitorHandle>,
    scale_override: Option<f64>,
) -> MonitorInfo {
    if let Some(m) = handle {
        let size = m.size();
        let pos = m.position();
        let scale = scale_override.unwrap_or_else(|| m.scale_factor()) as f32;
        MonitorInfo {
            phys_width: size.width,
            phys_height: size.height,
            os_scale: scale,
            origin_x: pos.x,
            origin_y: pos.y,
        }
    } else {
        MonitorInfo {
            os_scale: scale_override.unwrap_or(1.0) as f32,
            ..MonitorInfo::default()
        }
    }
}

pub fn monitor_info_for_window(window: &Window) -> MonitorInfo {
    let handle = window
        .current_monitor()
        .or_else(|| window.primary_monitor());
    monitor_info_from_handle(handle, Some(window.scale_factor()))
}

impl Session {
    pub fn new(options: &Options) -> Result<Self, String> {
        let mut error_report = String::new();
        let mut store = None;
        let mut settings = Settings::default();
        if options.seconds.is_none() {
            match Store::user().and_then(|s| s.load().map(|cfg| (s, cfg))) {
                Ok((profile, cfg)) => {
                    settings = cfg;
                    store = Some(profile);
                }
                Err(e) => {
                    error_report = format!("{e}. Using defaults without overwriting the file.")
                }
            }
        }
        if let Some(floating) = options.floating {
            settings.floating = floating;
        } else if options.smoke {
            settings.floating = false;
        }
        if let Some(access) = options.access {
            settings.access_mode = access;
        }
        if let Some(dpi_mode) = options.dpi_mode {
            settings.dpi_mode = dpi_mode;
        }
        if let Some(ui_scale) = options.ui_scale {
            settings.ui_scale = ui_scale;
        }
        if let Some(n) = options.fft {
            settings.analysis.fft_size = n;
            settings.analysis.hop_size = n / 4;
        }
        if let Some(h) = options.hop {
            settings.analysis.hop_size = h;
        }
        if let Some(fps) = options.fps {
            settings.fps = fps;
        }
        if let Some(time) = options.history {
            settings.view.history_secs = time;
        }
        if options.extended {
            settings.analysis.extended = true;
        }
        if options.smoke {
            settings.view.multiband = true;
        }
        if !settings.dock_configured && options.seconds.is_none() {
            settings.reserve_screen = cfg!(windows)
                || (cfg!(target_os = "linux")
                    && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some());
            settings.dock_bottom = false;
        }
        if let Some(bottom) = options.reserve_bottom {
            settings.floating = true;
            settings.reserve_screen = true;
            settings.dock_bottom = bottom;
        }
        settings.validate()?;
        let presets = store
            .as_ref()
            .and_then(|s| s.presets().ok())
            .unwrap_or_default();
        // Timed/smoke runs and --no-update-check never touch update state.
        let updates_suppressed =
            options.seconds.is_some() || options.smoke || options.no_update_check;
        let mut notice = String::new();
        let mut update_state: Option<app_update::UpdateState> = None;
        let mut update_store: Option<app_update::StateStore> = None;
        let mut update_rx: Option<Receiver<app_update::UpdateEvent>> = None;
        let mut healthy_pending = false;
        let mut updating_at_boot = false;
        if !updates_suppressed && let Some(profile) = &store {
            let ustore = app_update::StateStore::new(profile.root());
            let mut state = ustore.load().unwrap_or_default();
            if app_update::install::should_rollback(&state) {
                if let Ok(exe) = std::env::current_exe()
                    && let Some(dir) = exe.parent()
                    && app_update::install::detect_install_kind(dir)
                        == app_update::install::InstallKind::Portable
                {
                    let _ = app_update::install::rollback_portable(&exe);
                }
                notice = match settings.language {
                    app_config::Language::En => {
                        "Previous update failed to start and was rolled back.".into()
                    }
                    app_config::Language::Id => {
                        "Pembaruan sebelumnya gagal dimulai dan dikembalikan.".into()
                    }
                };
                state.pending_attempts = 0;
                let _ = ustore.save(&state);
            } else if state.pending_attempts > 0 {
                healthy_pending = true;
            }
            if state.enabled
                && app_update::should_check(&state, app_update::worker::now_epoch(), false)
            {
                update_rx = Some(app_update::spawn_check(
                    env!("CARGO_PKG_VERSION").into(),
                    state.clone(),
                    profile.root().to_path_buf(),
                    startup_check_delay(),
                ));
            }
            updating_at_boot = update_rx.is_some();
            update_state = Some(state);
            update_store = Some(ustore);
        }
        let policy = to_access_policy(settings.access_mode);
        let (capture, input) = Capture::with_registry(SourceRegistry::standard(), policy)
            .map_err(|e| e.to_string())?;
        capture.set_routing(to_capture_routing(settings.routing));
        let mut worker =
            Worker::spawn(input, settings.analysis_config()).map_err(|e| e.to_string())?;
        let mut controls = Controls::default();
        controls.source = default_source_for_mode(settings.access_mode);
        worker.set_low_latency(settings.floating);
        worker.set_visible(false);
        let was_floating = settings.floating;
        Ok(Self {
            dock: Default::default(),
            settings,
            display: ResolvedDpi::default(),
            diagnostics: Diagnostics::default(),
            capture,
            worker,
            controls,
            store,
            presets,
            active: false,
            frozen: None,
            epoch: None,
            notice,
            notice_until: None,
            error_report,
            fps_live: false,
            was_expanded: false,
            was_floating,
            saved_dock_y: None,
            awaiting_bar_size: None,
            pending_move_monitor: None,
            move_seq: 0,
            last_known_size: None,
            drawer_height_override: None,
            resizing: None,
            last_monitor: None,
            last_zoom: 1.0,
            dragging: false,
            drag_moved: false,
            drag_started_at: None,
            applied_decorations: None,
            applied_level: None,
            applied_min_size: None,
            update_state,
            update_store,
            update_rx,
            download_rx: None,
            available: None,
            downloaded: None,
            update_status: if updating_at_boot {
                UpdateStatus::Checking
            } else {
                UpdateStatus::Idle
            },
            update_received: 0,
            update_total: 0,
            update_error: String::new(),
            manual_check: false,
            inno_child: None,
            started_at: Instant::now(),
            rechecked_24h: false,
            healthy_pending,
            updates_suppressed,
        })
    }

    pub fn is_expanded(&self) -> bool {
        self.controls.expanded(&self.settings)
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn expect_initial_resize(&mut self, phys_h: u32) {
        if self.settings.floating {
            self.expect_bar_height(phys_h, Duration::from_secs(2));
        }
    }

    fn begin_resize(&mut self, window: &Window, edge: Option<ResizeEdge>) {
        let size = window.inner_size();
        let now = Instant::now();
        self.awaiting_bar_size = None;
        self.resizing = Some(ResizeState {
            edge,
            started_at: now,
            last_event_at: now,
            start_width: size.width,
            last_width: size.width,
            last_height: size.height,
            resizes: 0,
        });
        self.dock.set_paused(true);
    }

    pub fn note_resize_event(&mut self, window: &Window, size: PhysicalSize<u32>) -> bool {
        let now = Instant::now();
        if let Some(state) = &mut self.resizing {
            state.last_event_at = now;
            state.last_width = size.width;
            state.last_height = size.height;
            state.resizes = state.resizes.saturating_add(1);
            if self.is_expanded() {
                self.drawer_height_override = Some(size.height);
            }
            return true;
        }
        // Compositor-driven interactive resize (e.g. Hyprland Super + Right-Click)
        // does not fire Action::Resize; pause dock IPC so it does not fight the drag.
        if self.settings.floating && self.settings.reserve_screen && !self.is_awaiting_resize() {
            let start_width = self.last_known_size.map_or(size.width, |(w, _)| w);
            self.resizing = Some(ResizeState {
                edge: None,
                started_at: now,
                last_event_at: now,
                start_width,
                last_width: size.width,
                last_height: size.height,
                resizes: 1,
            });
            self.dock.set_paused(true);
            if self.is_expanded() {
                self.drawer_height_override = Some(size.height);
            }
            return true;
        }
        self.last_known_size = Some((size.width, size.height));
        self.should_record_strip_resize(window, size)
    }

    pub fn on_resize_finished(&mut self, force: bool) {
        let Some(state) = self.resizing else {
            return;
        };
        if !force && state.resizes == 0 && state.started_at.elapsed() < Duration::from_millis(120) {
            return;
        }
        self.finish_resize(state);
    }

    fn poll_resize_timeout(&mut self) {
        let Some(state) = self.resizing else {
            return;
        };
        if state.last_event_at.elapsed() >= Duration::from_millis(350) {
            self.finish_resize(state);
        }
    }

    fn finish_resize(&mut self, state: ResizeState) {
        self.resizing = None;
        self.last_known_size = Some((state.last_width, state.last_height));
        self.dock.set_paused(false);
        if self.settings.floating && self.settings.reserve_screen {
            let (ui_w, ui_h) = self
                .display
                .to_ui_points(state.last_width, state.last_height);
            let narrowed_explicit = matches!(
                state.edge,
                Some(
                    ResizeEdge::West
                        | ResizeEdge::East
                        | ResizeEdge::NorthWest
                        | ResizeEdge::NorthEast
                        | ResizeEdge::SouthWest
                        | ResizeEdge::SouthEast
                )
            ) && {
                let tol = ((24.0 * self.display.effective_scale).round() as u32).max(24);
                state.last_width.saturating_add(tol) < state.start_width
            };
            let narrowed_external = state.edge.is_none() && state.resizes >= 2 && {
                let tol = ((64.0 * self.display.effective_scale).round() as u32).max(64);
                state.last_width.saturating_add(tol) < state.start_width
            };
            if narrowed_explicit || narrowed_external {
                self.settings.dock_configured = true;
                self.settings.reserve_screen = false;
                self.settings.strip_width = ui_w.clamp(app_config::ResolvedDpi::MIN_BAR_W, 16384);
                if !self.is_expanded() {
                    self.settings.strip_height =
                        ui_h.clamp(app_config::ResolvedDpi::MIN_BAR_H, 8192);
                }
                self.pending_move_monitor = None;
                self.dock.release_keep_floating(self.settings.strip_pin);
            }
        }
    }

    fn expect_bar_height(&mut self, phys_h: u32, window: Duration) {
        self.awaiting_bar_size = Some((phys_h, Instant::now() + window));
    }

    pub fn is_awaiting_resize(&mut self) -> bool {
        if let Some((_, until)) = self.awaiting_bar_size
            && Instant::now() >= until
        {
            self.awaiting_bar_size = None;
        }
        self.awaiting_bar_size.is_some()
    }

    pub fn should_record_strip_resize(&mut self, window: &Window, size: PhysicalSize<u32>) -> bool {
        if self.is_expanded() || self.is_dragging() {
            return false;
        }
        if let Some((target_ph, until)) = self.awaiting_bar_size {
            let tol = ((2.0 * window.scale_factor()).ceil() as u32).max(2);
            if size.height.abs_diff(target_ph) <= tol {
                self.awaiting_bar_size = None;
                return false;
            }
            if Instant::now() < until {
                return false;
            }
            self.awaiting_bar_size = None;
        }
        true
    }

    /// Resolve display DPI before window creation so frame 0 already has the
    /// right size across 800x600..8K (internal or external). A first-run bar
    /// defaults to the full monitor width; a previously resized width is kept.
    pub fn prepare_initial_display(
        &mut self,
        monitor: MonitorInfo,
    ) -> (PhysicalSize<u32>, PhysicalSize<u32>) {
        self.last_monitor = Some(monitor);
        self.display = monitor.resolve(self.settings.dpi_mode, self.settings.ui_scale);
        let (pw, ph) = if self.settings.floating {
            let (fw, fh) = self
                .display
                .fit_compact_bar(self.settings.strip_width, self.settings.strip_height);
            self.settings.strip_width = fw;
            self.settings.strip_height = fh;
            self.display.to_physical(fw, fh, 16384)
        } else {
            let (fw, fh) = self
                .display
                .fit_studio_window(self.settings.width, self.settings.height);
            self.settings.width = fw;
            self.settings.height = fh;
            self.display.to_physical(fw, fh, 16384)
        };
        let (min_ui_w, min_ui_h) = if self.settings.floating {
            (ResolvedDpi::MIN_BAR_W, ResolvedDpi::MIN_BAR_H)
        } else {
            (ResolvedDpi::MIN_STUDIO_W, ResolvedDpi::MIN_STUDIO_H)
        };
        let (min_pw, min_ph) = self.display.to_physical(min_ui_w, min_ui_h, 16384);
        (
            PhysicalSize::new(pw, ph),
            PhysicalSize::new(min_pw.min(pw), min_ph.min(ph)),
        )
    }

    pub fn apply_window(&mut self, w: &Window, max_tex: u32) {
        let want_decorations = !self.settings.floating;
        if self.applied_decorations != Some(want_decorations) {
            w.set_decorations(want_decorations);
            self.applied_decorations = Some(want_decorations);
        }
        let want_level = window_level(self.settings);
        if self.applied_level != Some(want_level) {
            w.set_window_level(want_level);
            self.applied_level = Some(want_level);
        }
        let (min_ui_w, min_ui_h) = if self.settings.floating {
            (ResolvedDpi::MIN_BAR_W, ResolvedDpi::MIN_BAR_H)
        } else {
            (ResolvedDpi::MIN_STUDIO_W, ResolvedDpi::MIN_STUDIO_H)
        };
        let (min_pw, min_ph) = self.display.to_physical(min_ui_w, min_ui_h, max_tex);
        let want_min = PhysicalSize::new(min_pw, min_ph);
        if self.applied_min_size != Some(want_min) {
            w.set_min_inner_size(Some(want_min));
            self.applied_min_size = Some(want_min);
        }
    }

    pub fn sync_display(&mut self, window: &Window, gpu: &mut Gpu, resize_window: bool) {
        let mon = monitor_info_for_window(window);
        let next = mon.resolve(self.settings.dpi_mode, self.settings.ui_scale);
        let zoom_changed = (next.egui_zoom - self.last_zoom).abs() > 1e-3;
        let display_changed = self.last_monitor != Some(mon)
            || (next.effective_scale - self.display.effective_scale).abs() > 1e-3;

        self.last_monitor = Some(mon);
        self.display = next;

        if zoom_changed || resize_window {
            gpu.gui.egui_ctx().set_zoom_factor(next.egui_zoom);
            self.last_zoom = next.egui_zoom;
        }
        if display_changed || resize_window {
            self.apply_window(window, gpu.max_texture_dim);
            if resize_window || zoom_changed {
                gpu.mark_reconfigure();
                self.request_fitted_window_size(window, gpu.max_texture_dim);
            }
        }
    }

    /// Handle `WindowEvent::ScaleFactorChanged` safely WITHOUT re-entrant
    /// `request_inner_size` / `set_outer_position` calls inside Windows `WM_DPICHANGED`.
    /// Writes the exact destination size into `inner_size_writer` to prevent
    /// recursive `/ scale` shrinking loops across mixed-DPI internal/external monitors.
    pub fn on_scale_factor_changed(
        &mut self,
        window: &Window,
        gpu: &mut Gpu,
        new_scale_factor: f64,
        mut inner_size_writer: InnerSizeWriter,
    ) {
        // Prefer current_monitor, or if straddling a border find the monitor matching the new scale.
        let handle = window
            .current_monitor()
            .filter(|m| (m.scale_factor() - new_scale_factor).abs() < 0.02)
            .or_else(|| {
                window
                    .available_monitors()
                    .find(|m| (m.scale_factor() - new_scale_factor).abs() < 0.02)
            })
            .or_else(|| window.current_monitor())
            .or_else(|| window.primary_monitor());
        let mon = monitor_info_from_handle(handle, Some(new_scale_factor));
        let next = mon.resolve(self.settings.dpi_mode, self.settings.ui_scale);
        self.last_monitor = Some(mon);
        self.display = next;

        if (next.egui_zoom - self.last_zoom).abs() > 1e-3 {
            gpu.gui.egui_ctx().set_zoom_factor(next.egui_zoom);
            self.last_zoom = next.egui_zoom;
        }
        gpu.mark_reconfigure();

        // Keep the user's current logical size (only re-clamped to the new
        // monitor); the OS keeps the window where the user put it.
        let (pw, ph) = if self.settings.floating {
            if self.is_expanded() {
                let (ew, eh) =
                    next.fit_expanded_drawer(self.settings.strip_width, self.settings.strip_height);
                self.settings.strip_width = ew;
                next.to_physical(ew, eh, gpu.max_texture_dim)
            } else {
                let (fw, fh) =
                    next.fit_compact_bar(self.settings.strip_width, self.settings.strip_height);
                self.settings.strip_width = fw;
                self.settings.strip_height = fh;
                next.to_physical(fw, fh, gpu.max_texture_dim)
            }
        } else {
            let (fw, fh) = next.fit_studio_window(self.settings.width, self.settings.height);
            next.to_physical(fw, fh, gpu.max_texture_dim)
        };
        if self.settings.floating && !self.is_expanded() {
            self.expect_bar_height(ph, Duration::from_millis(1500));
        }
        let _ = inner_size_writer.request_inner_size(PhysicalSize::new(pw, ph));
    }

    /// Called on `WindowEvent::Moved`. Never mutates window size/position mid-drag.
    pub fn on_window_moved(&mut self, window: &Window, gpu: &mut Gpu) {
        if self.dragging {
            self.drag_moved = true;
        }
        let mon = monitor_info_for_window(window);
        let monitor_changed = self.last_monitor != Some(mon);
        if monitor_changed {
            let next = mon.resolve(self.settings.dpi_mode, self.settings.ui_scale);
            self.last_monitor = Some(mon);
            self.display = next;
            if (next.egui_zoom - self.last_zoom).abs() > 1e-3 {
                gpu.gui.egui_ctx().set_zoom_factor(next.egui_zoom);
                self.last_zoom = next.egui_zoom;
            }
            gpu.mark_reconfigure();
        }
        // Moving (even across monitors) never resizes or repositions the
        // window: the user's size and position are kept as-is.
    }

    /// Called once OS drag finishes (pointer released/moved after `drag_window()`).
    pub fn on_drag_finished(&mut self, _window: &Window, _gpu: &mut Gpu, force: bool) {
        if !self.dragging {
            return;
        }
        // Ignore stale pre-drag CursorMoved events queued before WM_NCLBUTTONDOWN starts.
        if !force
            && !self.drag_moved
            && self
                .drag_started_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(120))
        {
            return;
        }
        self.dragging = false;
        self.drag_moved = false;
        self.drag_started_at = None;
        // Deliberately no resize/reposition here: ending a move-drag must not
        // snap the window back to full monitor width. The size the user
        // dragged to was already recorded from the Resized events.
    }

    fn request_fitted_window_size(&mut self, window: &Window, max_tex: u32) {
        if self.settings.floating {
            let (pw, ph) = if self.is_expanded() {
                let (ew, eh) = self
                    .display
                    .fit_expanded_drawer(self.settings.strip_width, self.settings.strip_height);
                self.settings.strip_width = ew;
                self.display.to_physical(ew, eh, max_tex)
            } else {
                let (fw, fh) = self
                    .display
                    .fit_compact_bar(self.settings.strip_width, self.settings.strip_height);
                self.settings.strip_width = fw;
                self.settings.strip_height = fh;
                self.display.to_physical(fw, fh, max_tex)
            };
            if !self.is_expanded() {
                self.expect_bar_height(ph, Duration::from_millis(1500));
            }
            if !(cfg!(target_os = "linux") && self.settings.reserve_screen) {
                let _ = window.request_inner_size(PhysicalSize::new(pw, ph));
                // Keep the user's position; only nudge the window back inside the
                // monitor if the fitted size would otherwise leave it off-screen.
                self.clamp_window_to_monitor(window, pw as i32, ph as i32);
            }
        } else {
            let (fw, fh) = self
                .display
                .fit_studio_window(self.settings.width, self.settings.height);
            self.settings.width = fw;
            self.settings.height = fh;
            let (pw, ph) = self.display.to_physical(fw, fh, max_tex);
            let _ = window.request_inner_size(PhysicalSize::new(pw, ph));
            self.clamp_window_to_monitor(window, pw as i32, ph as i32);
        }
    }

    /// Clamp the window position so it stays inside the active monitor's work
    /// area. Position is otherwise left exactly where the user put it.
    fn clamp_window_to_monitor(&self, window: &Window, win_w: i32, win_h: i32) {
        let Ok(outer) = window.outer_position() else {
            return;
        };
        let d = self.display;
        let max_x = (d.origin_x + d.phys_width as i32 - win_w).max(d.origin_x);
        let max_y = (d.origin_y + d.phys_height as i32 - d.taskbar_px() - win_h).max(d.origin_y);
        let nx = outer.x.clamp(d.origin_x, max_x);
        let ny = outer.y.clamp(d.origin_y, max_y);
        if (nx, ny) != (outer.x, outer.y) {
            window.set_outer_position(PhysicalPosition::new(nx, ny));
        }
    }

    pub fn position_initial(&self, w: &Window, _max_tex: u32) {
        if !self.settings.floating {
            return;
        }
        let d = self.display;
        // Initial placement only (top-left of the active monitor). After
        // this the user can move/resize freely; nothing snaps it back.
        w.set_outer_position(PhysicalPosition::new(d.origin_x, d.origin_y));
    }

    pub fn message(&mut self, text: impl Into<String>) {
        self.notice = text.into();
        self.notice_until = Some(Instant::now() + Duration::from_secs(5));
    }

    fn localized(&self, en: &str, id: &str) -> String {
        match self.settings.language {
            app_config::Language::En => en.to_string(),
            app_config::Language::Id => id.to_string(),
        }
    }

    fn save_update_state(&self) {
        if let (Some(store), Some(state)) = (&self.update_store, &self.update_state) {
            let _ = store.save(state);
        }
    }

    fn reload_update_state(&mut self) {
        if let (Some(store), Some(state)) = (&self.update_store, &mut self.update_state)
            && let Ok(fresh) = store.load()
        {
            *state = fresh;
        }
    }

    fn spawn_update_check(&mut self, manual: bool) {
        if self.updates_suppressed {
            if manual {
                let text = self.localized(
                    "Update checks are off in this run.",
                    "Pengecekan pembaruan mati di sesi ini.",
                );
                self.message(text);
            }
            return;
        }
        let cloned = match (&self.update_state, &self.update_store) {
            (Some(state), Some(store)) => store
                .path()
                .parent()
                .map(|root| (state.clone(), root.to_path_buf())),
            _ => None,
        };
        let Some((state, root)) = cloned else {
            if manual {
                let text = self.localized(
                    "Update checks are off in this run.",
                    "Pengecekan pembaruan mati di sesi ini.",
                );
                self.message(text);
            }
            return;
        };
        self.manual_check = manual;
        self.update_rx = Some(app_update::spawn_check(
            env!("CARGO_PKG_VERSION").into(),
            state,
            root,
            if manual {
                Duration::ZERO
            } else {
                startup_check_delay()
            },
        ));
        self.update_status = UpdateStatus::Checking;
        self.update_error.clear();
    }

    fn begin_download(&mut self) {
        let Some(manifest) = self.available.clone() else {
            return;
        };
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let Some(dir) = exe.parent() else {
            return;
        };
        let kind = match app_update::install::detect_install_kind(dir) {
            app_update::install::InstallKind::Inno => app_update::AssetKind::InnoSetup,
            app_update::install::InstallKind::Portable => app_update::AssetKind::PortableZip,
        };
        let Some(asset) = manifest.asset_for(kind) else {
            let text = self.localized(
                "No update asset for this installation type.",
                "Tidak ada aset pembaruan untuk jenis instalasi ini.",
            );
            self.message(text);
            return;
        };
        let dest = std::env::temp_dir().join(format!("rustmeters-update-{}", manifest.version));
        self.update_total = asset.size;
        self.update_received = 0;
        self.download_rx = Some(app_update::spawn_download(asset.clone(), dest));
        self.update_status = UpdateStatus::Downloading;
        self.update_error.clear();
    }

    fn begin_install(&mut self) -> Result<(), String> {
        let Some((path, kind)) = self.downloaded.take() else {
            return Err(self.localized("Nothing downloaded yet.", "Belum ada yang diunduh."));
        };
        self.save()?;
        if let Some(state) = &mut self.update_state {
            app_update::install::note_update_started(state);
        }
        self.save_update_state();
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        match kind {
            app_update::AssetKind::PortableZip => {
                let new_exe = std::env::temp_dir().join("rustmeters-update-new.exe");
                app_update::install::extract_portable_exe(&path, &new_exe)
                    .map_err(|e| e.to_string())?;
                app_update::install::install_portable(&new_exe, &exe).map_err(|e| e.to_string())?;
                self.relaunch_and_exit();
            }
            app_update::AssetKind::InnoSetup => {
                self.inno_child =
                    Some(app_update::install::spawn_inno_setup(&path).map_err(|e| e.to_string())?);
                self.update_status = UpdateStatus::Installing;
            }
        }
        Ok(())
    }

    fn relaunch_and_exit(&mut self) -> ! {
        self.shutdown();
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .args(std::env::args().skip(1))
                .spawn();
        }
        std::process::exit(0);
    }

    fn poll_updates(&mut self) {
        if !self.rechecked_24h && self.started_at.elapsed() >= Duration::from_secs(24 * 60 * 60) {
            self.rechecked_24h = true;
            let due = self.update_state.as_ref().is_some_and(|s| {
                s.enabled && app_update::should_check(s, app_update::worker::now_epoch(), false)
            });
            if due {
                self.spawn_update_check(false);
            }
        }
        if let Some(child) = &mut self.inno_child {
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.inno_child = None;
                    if status.success() {
                        self.relaunch_and_exit();
                    }
                    self.update_status = UpdateStatus::Failed;
                    self.update_error = "installer exited with an error".into();
                    let text =
                        self.localized("Update installer failed.", "Pemasang pembaruan gagal.");
                    self.message(text);
                }
                Ok(None) => {}
                Err(_) => {
                    self.inno_child = None;
                    self.update_status = UpdateStatus::Failed;
                }
            }
        }

        let mut check_events = Vec::new();
        let check_closed = match &self.update_rx {
            Some(rx) => loop {
                match rx.try_recv() {
                    Ok(event) => check_events.push(event),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break false,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break true,
                }
            },
            None => false,
        };
        if check_closed {
            self.update_rx = None;
        }
        for event in check_events {
            match event {
                app_update::UpdateEvent::CheckStarted => {
                    self.update_status = UpdateStatus::Checking;
                }
                app_update::UpdateEvent::UpToDate => {
                    self.update_status = UpdateStatus::UpToDate;
                    self.reload_update_state();
                    if self.manual_check {
                        let text = self.localized(
                            "You are on the latest version.",
                            "Kamu sudah di versi terbaru.",
                        );
                        self.message(text);
                    }
                    self.manual_check = false;
                }
                app_update::UpdateEvent::UpdateAvailable(manifest) => {
                    self.update_status = UpdateStatus::Available;
                    let version = manifest.version.clone();
                    self.available = Some(*manifest);
                    if self.settings.floating {
                        self.controls.reveal_updates();
                    }
                    self.reload_update_state();
                    let text = match self.settings.language {
                        app_config::Language::En => {
                            format!("Update available: v{version} — open Settings to download")
                        }
                        app_config::Language::Id => {
                            format!(
                                "Pembaruan tersedia: v{version} — buka Pengaturan untuk mengunduh"
                            )
                        }
                    };
                    self.message(text);
                    self.manual_check = false;
                }
                app_update::UpdateEvent::Failed { reason } => {
                    self.update_status = UpdateStatus::Failed;
                    let shown = reason.clone();
                    self.update_error = reason;
                    if self.manual_check {
                        self.message(shown);
                    }
                    self.manual_check = false;
                }
                _ => {}
            }
        }

        let mut download_events = Vec::new();
        let download_closed = match &self.download_rx {
            Some(rx) => loop {
                match rx.try_recv() {
                    Ok(event) => download_events.push(event),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break false,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break true,
                }
            },
            None => false,
        };
        if download_closed {
            self.download_rx = None;
        }
        for event in download_events {
            match event {
                app_update::UpdateEvent::DownloadProgress { received, total } => {
                    self.update_received = received;
                    self.update_total = total;
                }
                app_update::UpdateEvent::Downloaded { path, kind } => {
                    self.downloaded = Some((path, kind));
                    self.update_status = UpdateStatus::Downloaded;
                    let text = self.localized(
                        "Update downloaded — restart to finish.",
                        "Pembaruan diunduh — restart untuk menyelesaikan.",
                    );
                    self.message(text);
                }
                app_update::UpdateEvent::Failed { reason } => {
                    self.update_status = UpdateStatus::Failed;
                    self.update_error = reason.clone();
                    self.message(reason);
                }
                _ => {}
            }
        }
    }

    fn sync_update_view(&mut self) {
        let view = &mut self.controls.update;
        view.current_version = env!("CARGO_PKG_VERSION").into();
        view.status = self.update_status;
        view.received = self.update_received;
        view.total = self.update_total;
        view.error = self.update_error.clone();
        match &self.available {
            Some(manifest) => {
                view.latest_version = manifest.version.clone();
                view.mandatory = manifest.mandatory;
                view.notes = manifest.notes.clone();
                view.notes_url = manifest.notes_url.clone();
            }
            None => {
                view.latest_version.clear();
                view.mandatory = false;
                view.notes.clear();
                view.notes_url.clear();
            }
        }
        if let Some(state) = &self.update_state {
            view.enabled = state.enabled;
            view.include_prereleases = state.include_prereleases;
        }
    }

    pub fn live(&self) -> bool {
        self.fps_live
    }

    pub fn visibility(&mut self, visible: bool) {
        self.worker.set_visible(visible && self.active);
        self.frozen = None;
    }

    fn reset(&mut self, gpu: &mut Gpu) {
        self.worker.reset();
        self.frozen = None;
        gpu.meters.clear();
        self.controls.histories.clear_all();
    }

    pub fn start(&mut self, source: Source, gpu: &mut Gpu) {
        self.worker.reset();
        self.frozen = None;
        gpu.meters.clear();
        self.controls.histories.select(&source);
        self.active = true;
        self.controls.source = source.clone();
        self.capture.start(source);
        self.worker.set_visible(true);
        self.fps_live = true;
    }

    fn sync_window_geometry(&mut self, window: &Window, max_tex: u32) {
        let floating = self.settings.floating;
        let expanded = self.controls.expanded(&self.settings);

        if floating != self.was_floating {
            self.was_floating = floating;
            self.was_expanded = expanded;
            self.saved_dock_y = None;
            self.drawer_height_override = None;
            self.resizing = None;
            self.dock.set_paused(false);
            if !floating {
                self.dock.release_restore();
            }
            self.apply_window(window, max_tex);
            self.request_fitted_window_size(window, max_tex);
            return;
        }

        if floating && expanded != self.was_expanded {
            self.was_expanded = expanded;
            self.drawer_height_override = None;
            let d = self.display;
            if expanded {
                let (ew, eh) =
                    d.fit_expanded_drawer(self.settings.strip_width, self.settings.strip_height);
                self.settings.strip_width = ew;
                let (pw, ph) = d.to_physical(ew, eh, max_tex);
                if cfg!(target_os = "linux") && self.settings.reserve_screen {
                    self.expect_bar_height(ph, Duration::from_millis(1500));
                } else {
                    if let Ok(outer) = window.outer_position() {
                        let mon_bottom = d.origin_y + d.phys_height as i32 - d.taskbar_px();
                        if outer.y + ph as i32 > mon_bottom {
                            self.saved_dock_y = Some(outer.y);
                            let new_y = (mon_bottom - ph as i32).max(d.origin_y);
                            // Only the Y moves (to keep the taller drawer on
                            // screen); X stays where the user put the window.
                            window.set_outer_position(PhysicalPosition::new(outer.x, new_y));
                        }
                    }
                    let _ = window.request_inner_size(PhysicalSize::new(pw, ph));
                }
            } else {
                let (fw, fh) =
                    d.fit_compact_bar(self.settings.strip_width, self.settings.strip_height);
                self.settings.strip_width = fw;
                self.settings.strip_height = fh;
                let (pw, ph) = d.to_physical(fw, fh, max_tex);
                self.expect_bar_height(ph, Duration::from_millis(1500));
                if !(cfg!(target_os = "linux") && self.settings.reserve_screen) {
                    let _ = window.request_inner_size(PhysicalSize::new(pw, ph));
                    if let Some(saved_y) = self.saved_dock_y.take()
                        && let Ok(outer) = window.outer_position()
                    {
                        window.set_outer_position(PhysicalPosition::new(outer.x, saved_y));
                    }
                }
            }
        }
    }

    fn move_to_monitor(&mut self, window: &Window, gpu: &mut Gpu, index: usize) {
        let Some(target) = window.available_monitors().nth(index) else {
            return;
        };
        let target_name = target.name();
        let mon = monitor_info_from_handle(Some(target), None);
        self.last_monitor = Some(mon);
        self.display = mon.resolve(self.settings.dpi_mode, self.settings.ui_scale);
        gpu.gui.egui_ctx().set_zoom_factor(self.display.egui_zoom);
        self.last_zoom = self.display.egui_zoom;
        self.apply_window(window, gpu.max_texture_dim);
        // Keep the user's resized size on the new monitor (only re-clamped
        // to fit it); this explicit action only changes which monitor the
        // window is placed on, docking it at that monitor's top-left (or its
        // reserved edge when Auto Split is active).
        let (fit_w, fit_h) = if self.is_expanded() {
            self.display
                .fit_expanded_drawer(self.settings.strip_width, self.settings.strip_height)
        } else {
            let fitted = self
                .display
                .fit_compact_bar(self.settings.strip_width, self.settings.strip_height);
            self.settings.strip_height = fitted.1;
            fitted
        };
        self.settings.strip_width = fit_w;
        let (pw, ph) = self.display.to_physical(fit_w, fit_h, gpu.max_texture_dim);
        if !self.is_expanded() {
            self.expect_bar_height(ph, Duration::from_millis(1500));
        }
        self.dragging = false;
        self.drag_moved = false;
        self.drag_started_at = None;
        gpu.mark_reconfigure();
        if self.settings.reserve_screen && self.settings.floating {
            if let Some(name) = target_name {
                self.pending_move_monitor = Some(name);
                self.move_seq = self.move_seq.wrapping_add(1);
            }
            #[cfg(not(target_os = "linux"))]
            {
                window.set_outer_position(PhysicalPosition::new(
                    self.display.origin_x,
                    self.display.origin_y,
                ));
                let _ = window.request_inner_size(PhysicalSize::new(pw, ph));
            }
            return;
        }
        match self
            .dock
            .move_to_monitor(target_name.as_deref(), pw, ph, self.settings.strip_pin)
        {
            Ok(true) => {}
            Ok(false) => {
                window.set_outer_position(PhysicalPosition::new(
                    self.display.origin_x,
                    self.display.origin_y,
                ));
                let _ = window.request_inner_size(PhysicalSize::new(pw, ph));
            }
            Err(e) => self.message(e),
        }
    }

    fn reposition(&mut self, window: &Window, max_tex: u32, target: RepositionTarget) {
        let d = self.display;
        let taskbar = d.taskbar_px();
        let expanded = self.controls.expanded(&self.settings);

        // Docking presets (Top/Bottom/Center/...) only move the window and
        // keep the user's freely resized size. Only the explicit size
        // presets below reset the size: FitMonitor/CompactDefault go back
        // to the recommended full-width default, FullWidth stretches the
        // current height across the full monitor width.
        let (pw, ph) = match target {
            RepositionTarget::CompactDefault | RepositionTarget::FitMonitor => {
                let (rec_w, rec_h) = d.recommended_bar_size();
                self.settings.strip_width = rec_w;
                self.settings.strip_height = rec_h;
                let ui_h = if expanded {
                    d.fit_expanded_drawer(rec_w, rec_h).1
                } else {
                    rec_h
                };
                d.full_width_bar_physical(ui_h, max_tex)
            }
            RepositionTarget::FullWidth => {
                let full_w = d.full_bar_width();
                self.settings.strip_width = full_w;
                let ui_h = if expanded {
                    d.fit_expanded_drawer(full_w, self.settings.strip_height).1
                } else {
                    self.settings.strip_height
                };
                d.full_width_bar_physical(ui_h, max_tex)
            }
            _ => {
                let (fit_w, fit_h) = if expanded {
                    d.fit_expanded_drawer(self.settings.strip_width, self.settings.strip_height)
                } else {
                    let fitted =
                        d.fit_compact_bar(self.settings.strip_width, self.settings.strip_height);
                    self.settings.strip_height = fitted.1;
                    fitted
                };
                self.settings.strip_width = fit_w;
                d.to_physical(fit_w, fit_h, max_tex)
            }
        };
        if !expanded {
            self.expect_bar_height(ph, Duration::from_millis(1500));
        }

        // Preserve active screen reservation for sizing presets (e.g. Auto Fit
        // inside Settings -> Appearance -> Monitor).
        if self.settings.reserve_screen
            && matches!(
                target,
                RepositionTarget::CompactDefault
                    | RepositionTarget::FitMonitor
                    | RepositionTarget::FullWidth
            )
        {
            #[cfg(not(target_os = "linux"))]
            let _ = window.request_inner_size(PhysicalSize::new(pw, ph));
            return;
        }

        self.settings.dock_configured = true;
        self.settings.reserve_screen = false;
        self.dock.release_keep_floating(self.settings.strip_pin);

        let anchor = match target {
            RepositionTarget::Top
            | RepositionTarget::CompactDefault
            | RepositionTarget::FitMonitor => window_dock::Anchor::Top,
            RepositionTarget::TopLeft => window_dock::Anchor::TopLeft,
            RepositionTarget::TopRight => window_dock::Anchor::TopRight,
            RepositionTarget::Bottom => window_dock::Anchor::Bottom,
            RepositionTarget::BottomLeft => window_dock::Anchor::BottomLeft,
            RepositionTarget::BottomRight => window_dock::Anchor::BottomRight,
            RepositionTarget::Center => window_dock::Anchor::Center,
            RepositionTarget::FullWidth => window_dock::Anchor::FullWidth,
        };
        match self
            .dock
            .reposition_floating(anchor, pw, ph, self.settings.strip_pin)
        {
            Ok(true) => return,
            Ok(false) => {}
            Err(e) => {
                self.message(e);
                return;
            }
        }

        let _ = window.request_inner_size(PhysicalSize::new(pw, ph));

        let cur = window.outer_position().ok();
        let cur_x = cur.map_or(d.origin_x, |p| p.x);
        let cur_y = cur.map_or(d.origin_y, |p| p.y);
        let work_bottom = d.origin_y + d.phys_height as i32 - taskbar;
        let max_x = (d.origin_x + d.phys_width as i32 - pw as i32).max(d.origin_x);
        let max_y = (work_bottom - ph as i32).max(d.origin_y);
        let clamp_x = |x: i32| x.clamp(d.origin_x, max_x);
        let clamp_y = |y: i32| y.clamp(d.origin_y, max_y);

        let (nx, ny) = match target {
            RepositionTarget::Top
            | RepositionTarget::CompactDefault
            | RepositionTarget::FitMonitor => (clamp_x(cur_x), d.origin_y),
            RepositionTarget::TopLeft => (d.origin_x, d.origin_y),
            RepositionTarget::TopRight => (max_x, d.origin_y),
            RepositionTarget::Bottom => (clamp_x(cur_x), max_y),
            RepositionTarget::BottomLeft => (d.origin_x, max_y),
            RepositionTarget::BottomRight => (max_x, max_y),
            RepositionTarget::Center => (
                clamp_x(d.origin_x + ((d.phys_width as i32 - pw as i32) / 2).max(0)),
                clamp_y(d.origin_y + ((work_bottom - d.origin_y - ph as i32) / 2).max(0)),
            ),
            RepositionTarget::FullWidth => (d.origin_x, clamp_y(cur_y)),
        };
        window.set_outer_position(PhysicalPosition::new(nx, ny));
    }

    fn action(&mut self, action: Action, window: &Window, gpu: &mut Gpu) -> Result<bool, String> {
        match action {
            Action::Start(source) => self.start(source, gpu),
            Action::Stop => {
                self.active = false;
                self.capture.stop();
                self.worker.set_visible(false);
                self.reset(gpu);
            }
            Action::Reset => self.reset(gpu),
            Action::Refresh => {
                self.capture.refresh();
                self.message("Refreshing audio sources");
            }
            Action::Freeze => {
                if self.frozen.take().is_none() {
                    self.frozen = self.worker.latest().cloned();
                }
            }
            Action::Save(name) => {
                let store = self.store.as_ref().ok_or("Preset storage unavailable")?;
                store
                    .save_preset(&name, &self.settings)
                    .map_err(|e| e.to_string())?;
                self.presets = store.presets().map_err(|e| e.to_string())?;
                self.message(format!("Saved {name}"));
            }
            Action::Load(name) => {
                let store = self.store.as_ref().ok_or("Preset storage unavailable")?;
                let preset = store.load_preset(&name).map_err(|e| e.to_string())?;
                self.settings = Settings {
                    width: self.settings.width,
                    height: self.settings.height,
                    strip_width: self.settings.strip_width,
                    strip_height: self.settings.strip_height,
                    ..preset
                };
                self.message(format!("Loaded {name}"));
            }
            Action::Defaults => {
                let (rec_w, rec_h) = self.display.recommended_bar_size();
                self.settings = Settings {
                    width: self.settings.width,
                    height: self.settings.height,
                    strip_width: rec_w,
                    strip_height: rec_h,
                    ..Settings::default()
                };
            }
            Action::Drag => {
                self.settings.dock_configured = true;
                self.settings.reserve_screen = false;
                self.dock.release_keep_floating(self.settings.strip_pin);
                let _ = self.dock.ensure_floating(self.settings.strip_pin);
                self.dragging = true;
                self.drag_moved = false;
                self.drag_started_at = Some(Instant::now());
                let _ = window.drag_window();
            }
            Action::Resize(edge) => {
                if self.settings.floating
                    && self.settings.reserve_screen
                    && matches!(edge, ResizeEdge::West | ResizeEdge::East)
                {
                    self.settings.dock_configured = true;
                    self.settings.reserve_screen = false;
                    self.pending_move_monitor = None;
                    self.dock.release_keep_floating(self.settings.strip_pin);
                }
                if self.settings.floating
                    && !self.settings.reserve_screen
                    && let Err(e) = self.dock.ensure_floating(self.settings.strip_pin)
                {
                    self.message(e);
                }
                self.begin_resize(window, Some(edge));
                if let Err(e) = window.drag_resize_window(to_resize_direction(edge)) {
                    if let Some(state) = self.resizing {
                        self.finish_resize(state);
                    }
                    self.message(e.to_string());
                }
            }
            Action::Minimize => {
                self.dock.release_keep_floating(self.settings.strip_pin);
                window.set_minimized(true);
            }
            Action::Quit => return Ok(true),
            Action::Reposition(target) => {
                self.reposition(window, gpu.max_texture_dim, target);
            }
            Action::CheckForUpdates => self.spawn_update_check(true),
            Action::DownloadUpdate => self.begin_download(),
            Action::RestartUpdate => {
                if let Err(e) = self.begin_install() {
                    self.message(e);
                }
            }
            Action::SkipUpdate => {
                let skipped = self.available.as_ref().map(|m| m.version.clone());
                if let Some(version) = skipped
                    && let Some(state) = &mut self.update_state
                {
                    state.skipped_version = Some(version);
                }
                self.save_update_state();
                self.available = None;
                if self.update_status == UpdateStatus::Available {
                    self.update_status = UpdateStatus::Idle;
                }
            }
            Action::RemindLater => {
                self.available = None;
                if self.update_status == UpdateStatus::Available {
                    self.update_status = UpdateStatus::Idle;
                }
            }
            Action::MoveToMonitor(idx) => {
                self.move_to_monitor(window, gpu, idx);
            }
        }
        Ok(false)
    }

    pub fn report(&self, gpu: &Gpu) -> String {
        self.diagnostics.report(
            &gpu.name,
            self.capture.metrics(),
            self.worker.metrics(),
            gpu.meters.stats(),
        )
    }

    pub fn render(
        &mut self,
        window: &Window,
        gpu: &mut Gpu,
        frame: wgpu::SurfaceTexture,
    ) -> FrameOutcome {
        let start = Instant::now();
        self.poll_updates();
        if self.healthy_pending {
            self.healthy_pending = false;
            if let Some(state) = &mut self.update_state {
                app_update::install::note_update_succeeded(state);
            }
            self.save_update_state();
        }
        let status = self.capture.status();
        if self.epoch != Some(status.epoch) || status.state != State::Running {
            self.frozen = None;
            gpu.meters.clear();
            self.epoch = Some(status.epoch);
        }
        let live = self.active && status.state == State::Running;
        let audio = self.capture.metrics();
        let dsp = self.worker.metrics();
        let prev = self.settings;
        let prev_view = prev.display_for_dpi(self.display.effective_scale);
        self.controls.histories.select(&self.controls.source);
        self.worker.drain_columns(|column| {
            if live
                && self.frozen.is_none()
                && column.header.epoch == status.epoch
                && self.controls.histories.record_column(column)
            {
                gpu.meters
                    .push_column(&gpu.device, &gpu.queue, &prev_view, column);
            }
        });
        let devices = self.capture.device_snapshot();
        let diagnostics = if self.settings.diagnostics {
            self.report(gpu)
        } else {
            String::new()
        };
        if self.notice_until.is_some_and(|t| t <= start) {
            self.notice_until = None;
            self.notice.clear();
        }
        self.sync_update_view();
        let current = self
            .worker
            .latest()
            .filter(|f| live && f.header.epoch == status.epoch && !audio.stale);
        let snapshot = self.frozen.as_ref().or(current);
        self.controls.histories.ingest(snapshot);
        let monitors: Vec<MonitorChoice> = window
            .available_monitors()
            .enumerate()
            .map(|(i, m)| {
                let pos = m.position();
                let sz = m.size();
                let is_current = pos.x == self.display.origin_x
                    && pos.y == self.display.origin_y
                    && sz.width == self.display.phys_width;
                let primary_tag = window
                    .primary_monitor()
                    .is_some_and(|p| p.position() == pos && p.size() == sz);
                let label = format!(
                    "Monitor {}{} ({}x{})",
                    i + 1,
                    if primary_tag { " · Primary" } else { "" },
                    sz.width,
                    sz.height
                );
                MonitorChoice { label, is_current }
            })
            .collect();
        let data = Dashboard {
            devices: &devices,
            presets: &self.presets,
            status: &status,
            audio,
            dsp,
            active: self.active,
            frozen: self.frozen.is_some(),
            snapshot,
            fps: if self.active {
                self.diagnostics.fps
            } else {
                0.
            },
            notice: if self.notice.is_empty() {
                &self.error_report
            } else {
                &self.notice
            },
            diagnostics: &diagnostics,
            history_seconds: gpu.meters.stats().history_secs,
            display: self.display,
            monitors: &monitors,
        };
        let input = gpu.gui.take_egui_input(window);
        let mut plots = render_engine::Layout::default();
        let mut action = None;
        let output = gpu.gui.egui_ctx().run_ui(input, |ui| {
            let ui_output = self.controls.show(ui, &mut self.settings, &data);
            plots = ui_output.plots;
            action = ui_output.action.or(action.take());
        });
        let view_enabled = self.controls.update.enabled;
        let view_prereleases = self.controls.update.include_prereleases;
        if let Some(state) = &mut self.update_state
            && (state.enabled != view_enabled || state.include_prereleases != view_prereleases)
        {
            state.enabled = view_enabled;
            state.include_prereleases = view_prereleases;
            if let Some(store) = &self.update_store {
                let _ = store.save(state);
            }
        }
        let mut delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |out| out.repaint_delay);
        let surf_w = window.inner_size().width.min(gpu.max_texture_dim) as f32;
        let surf_h = window.inner_size().height.min(gpu.max_texture_dim) as f32;
        let clamp_vp = |r: &mut render_engine::Rect| {
            if r.width > 0.0 && r.height > 0.0 {
                r.x = r.x.clamp(0.0, surf_w);
                r.y = r.y.clamp(0.0, surf_h);
                r.width = r.width.min((surf_w - r.x).max(0.0));
                r.height = r.height.min((surf_h - r.y).max(0.0));
            }
        };
        clamp_vp(&mut plots.spectrum);
        clamp_vp(&mut plots.spectrogram);
        clamp_vp(&mut plots.waveform);
        clamp_vp(&mut plots.stereo);
        clamp_vp(&mut plots.scope);
        clamp_vp(&mut plots.levels);
        let display_view = self.settings.display_for_dpi(self.display.effective_scale);
        if let Some(columns) = self.controls.histories.replay() {
            gpu.meters.clear_spectrogram();
            for column in columns {
                gpu.meters
                    .push_column(&gpu.device, &gpu.queue, &display_view, &column);
            }
        }
        use app_config::ModuleKind as M;
        let module_snapshots = [
            M::Spectrum,
            M::Spectrogram,
            M::Waveform,
            M::Stereometer,
            M::Oscilloscope,
            M::Loudness,
        ]
        .map(|m| self.controls.histories.frame(m, snapshot));
        gpu.meters.prepare_modules(
            &gpu.device,
            &gpu.queue,
            &display_view,
            &plots,
            module_snapshots,
        );
        let clear_rgb = if self.settings.floating {
            self.settings.theme.meter_colors().1
        } else {
            [0.035, 0.055, 0.085]
        };
        let timing = gpu.paint(window, frame, output, clear_rgb);
        self.diagnostics.frame(start.elapsed(), timing);
        let mut quit = false;
        if let Some(command) = action {
            match self.action(command, window, gpu) {
                Ok(should_quit) => quit = should_quit,
                Err(e) => self.message(e),
            }
            delay = Duration::ZERO;
        }
        if self.settings != prev {
            let prev_analysis = prev.analysis_config();
            let next_analysis = self.settings.analysis_config();
            if let Err(e) = self
                .settings
                .validate()
                .and_then(|()| self.worker.configure(next_analysis))
            {
                self.settings = prev;
                self.message(e);
            } else {
                if prev_analysis != next_analysis {
                    self.frozen = None;
                    gpu.meters.clear();
                }
                if prev.floating != self.settings.floating {
                    self.worker.set_low_latency(self.settings.floating);
                }
                if prev.routing != self.settings.routing {
                    self.capture
                        .set_routing(to_capture_routing(self.settings.routing));
                }
                if prev.access_mode != self.settings.access_mode {
                    let policy = to_access_policy(self.settings.access_mode);
                    self.capture.set_access_policy(policy);
                    if self.active && !policy.allows_source(&self.controls.source) {
                        let next = default_source_for_mode(self.settings.access_mode);
                        self.start(next, gpu);
                    }
                }
                if prev.dpi_mode != self.settings.dpi_mode
                    || (prev.ui_scale - self.settings.ui_scale).abs() > 1e-4
                {
                    self.sync_display(window, gpu, true);
                } else if prev.is_pinned() != self.settings.is_pinned() {
                    self.apply_window(window, gpu.max_texture_dim);
                }
                if prev.vsync != self.settings.vsync {
                    gpu.set_vsync(self.settings.vsync);
                }
            }
            delay = Duration::ZERO;
        }
        self.sync_window_geometry(window, gpu.max_texture_dim);
        self.poll_resize_timeout();
        let reserve = self.settings.reserve_screen
            && self.settings.floating
            && !window.is_minimized().unwrap_or(false);
        if reserve {
            let height =
                (self.settings.strip_height as f32 * self.display.effective_scale).round() as u32;
            let visible = if self.is_expanded() {
                if let Some(override_h) = self.drawer_height_override {
                    override_h.max(height)
                } else {
                    let (ew, eh) = self
                        .display
                        .fit_expanded_drawer(self.settings.strip_width, self.settings.strip_height);
                    self.display
                        .to_physical(ew, eh, gpu.max_texture_dim)
                        .1
                        .max(height)
                }
            } else {
                height
            };
            if let Err(e) = self.dock.sync(
                window,
                true,
                self.settings.dock_bottom,
                height,
                visible,
                self.pending_move_monitor.as_deref(),
                self.move_seq,
            ) {
                self.settings.reserve_screen = false;
                self.pending_move_monitor = None;
                self.message(e);
            } else {
                delay = delay.min(if self.resizing.is_some() {
                    Duration::from_millis(100)
                } else {
                    Duration::from_millis(500)
                });
            }
        } else if self.settings.floating {
            self.pending_move_monitor = None;
            self.dock.release_keep_floating(self.settings.strip_pin);
        } else {
            self.pending_move_monitor = None;
            self.dock.release_restore();
        }
        self.fps_live =
            status.state != State::Error && (self.active || status.state != State::Stopped);
        if let Some(t) = self.notice_until {
            delay = delay.min(t.saturating_duration_since(start));
        }
        FrameOutcome { delay, quit }
    }

    pub fn shutdown(&mut self) {
        self.dock.release();
        self.capture.shutdown();
        self.worker.shutdown();
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(store) = &self.store {
            store.save(&self.settings).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
