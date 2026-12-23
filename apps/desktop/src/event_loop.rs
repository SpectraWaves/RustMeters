use crate::{
    app::Session,
    frame_scheduler::Scheduler,
    gpu::{Acquire, Fault, Gpu},
    options::Options,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

pub fn run(options: Options) -> Result<(), String> {
    let session = Session::new(&options)?;
    let event_loop = EventLoop::<Fault>::with_user_event()
        .build()
        .map_err(|e| e.to_string())?;
    let mut app = App {
        window: None,
        gpu: None,
        proxy: event_loop.create_proxy(),
        session,
        options,
        schedule: Scheduler::default(),
        error: None,
        recoveries: 0,
        exit: None,
        warmup: None,
        smoke_step: 0,
        started: None,
        occluded: false,
    };
    let result = event_loop.run_app(&mut app);
    app.session.shutdown();
    app.gpu = None;
    app.window = None;
    if let Some(e) = app.error {
        return Err(e);
    }
    result.map_err(|e| e.to_string())?;
    app.session.save()
}

struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    proxy: EventLoopProxy<Fault>,
    session: Session,
    options: Options,
    schedule: Scheduler,
    error: Option<String>,
    recoveries: u8,
    exit: Option<Instant>,
    warmup: Option<Instant>,
    started: Option<Instant>,
    smoke_step: u8,
    occluded: bool,
}

impl App {
    fn fail(&mut self, el: &ActiveEventLoop, message: String) {
        tracing::error!(%message,"meter stopped");
        self.error = Some(message);
        el.exit();
    }

    fn initialize(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let initial_mon = crate::app::monitor_info_from_handle(el.primary_monitor(), None);
        let (init_size, min_size) = self.session.prepare_initial_display(initial_mon);
        let floating = self.session.settings.floating;
        let mut attrs = Window::default_attributes()
            .with_title("RustMeters")
            .with_decorations(!floating)
            .with_resizable(true)
            .with_theme(Some(winit::window::Theme::Dark))
            .with_inner_size(init_size)
            .with_min_inner_size(min_size)
            .with_visible(!self.options.smoke);
        #[cfg(windows)]
        {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            use winit::window::Icon;
            if let Ok(icon) = Icon::from_resource(1, None) {
                attrs = attrs
                    .with_window_icon(Some(icon.clone()))
                    .with_taskbar_icon(Some(icon));
            }
        }
        #[cfg(target_os = "linux")]
        {
            use winit::platform::{
                wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11,
            };
            if let Some(icon) = crate::linux_icon::window_icon() {
                attrs = attrs.with_window_icon(Some(icon));
            }
            // Wayland resolves the icon by app_id from the icon theme (the
            // .desktop file's `Icon=rustmeters`); X11 uses WM_CLASS. Both
            // traits set the same `platform_specific.name` field, so one
            // call covers both backends.
            attrs = attrs.with_name("rustmeters", "rustmeters");
        }
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        self.session.expect_initial_resize(init_size.height);
        let mut gpu = Gpu::new(&window, self.proxy.clone(), self.session.settings.vsync)?;
        self.session.sync_display(&window, &mut gpu, false);
        if !self.options.smoke {
            self.session.position_initial(&window, gpu.max_texture_dim);
        }
        if let Some(source) = self.options.source.clone() {
            self.session.start(source, &mut gpu);
        } else if !self.options.no_audio && self.options.seconds.is_none() {
            let auto_source =
                crate::app::default_source_for_mode(self.session.settings.access_mode);
            self.session.start(auto_source, &mut gpu);
        }
        self.window = Some(window);
        self.gpu = Some(gpu);
        let now = Instant::now();
        self.started = Some(now);
        self.schedule.next = Some(now);
        if let Some(seconds) = self.options.seconds {
            self.exit = Some(now + self.options.warmup + seconds);
            if !self.options.warmup.is_zero() {
                self.warmup = Some(now + self.options.warmup);
            }
        }
        Ok(())
    }

    fn recover(&mut self, el: &ActiveEventLoop, reason: String) {
        if self.recoveries >= 3 {
            self.fail(el, format!("GPU recovery limit reached. {reason}"));
            return;
        }
        self.recoveries += 1;
        self.session.visibility(false);
        self.gpu = None;
        if let Some(window) = &self.window {
            match Gpu::new(window, self.proxy.clone(), self.session.settings.vsync) {
                Ok(mut gpu) => {
                    self.session.sync_display(window, &mut gpu, false);
                    self.gpu = Some(gpu);
                    self.session.visibility(!self.schedule.hidden);
                    self.session.message(format!("Graphics restored. {reason}"));
                    self.schedule.next = Some(Instant::now());
                }
                Err(e) => self.fail(el, e),
            }
        }
    }

    fn visibility(&mut self) {
        let Some(window) = &self.window else { return };
        let size = window.inner_size();
        let hidden = size.width == 0
            || size.height == 0
            || (!self.options.smoke && (self.occluded || window.is_minimized() == Some(true)));
        if self.schedule.hidden != hidden {
            self.schedule.hidden = hidden;
            self.session.visibility(!hidden);
            if let Some(gpu) = &mut self.gpu {
                gpu.meters.clear();
            }
        }
        if !hidden {
            self.schedule.next = Some(Instant::now());
        }
    }

    fn redraw(&mut self, el: &ActiveEventLoop) {
        if self.schedule.hidden {
            return;
        }
        let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu) else {
            return;
        };
        let now = Instant::now();
        match gpu.acquire(window.inner_size()) {
            Acquire::Ready(frame) => {
                let outcome = self.session.render(window, gpu, frame);
                if outcome.quit {
                    el.exit();
                    return;
                }
                self.schedule.after_draw(
                    now,
                    self.session.settings.fps,
                    self.session.live(),
                    outcome.delay,
                );
            }
            Acquire::Retry(delay) => self.schedule.next = Some(now + delay),
            Acquire::Recreate => self.recover(el, "Surface unavailable".into()),
        }
    }

    fn smoke(&mut self, el: &ActiveEventLoop) {
        let elapsed = self.started.map_or(Duration::ZERO, |t| t.elapsed());
        if elapsed < Duration::from_millis(850 * (1 + u64::from(self.smoke_step))) {
            return;
        }
        let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu) else {
            return;
        };
        match self.smoke_step {
            0 => {
                let _ = window.request_inner_size(LogicalSize::new(820, 560));
                self.session.settings.view.palette = render_engine::Palette::Ember;
            }
            1 => self.session.start(audio_capture::Source::Silence, gpu),
            2 => {
                self.session.start(audio_capture::Source::Demo, gpu);
                self.session.settings.view.scale = render_engine::Scale::Linear;
                self.session.settings.layout = app_config::Layout::Stack;
            }
            3 => self.recover(el, "Recovery test".into()),
            _ => return,
        }
        self.smoke_step += 1;
    }

    fn finish(&mut self, el: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            println!("{}", self.session.report(gpu));
            let metrics = self.session.worker.metrics();
            if self.options.source.is_some()
                && (metrics.hops == 0
                    || metrics.errors != 0
                    || self.session.capture.metrics().errors != 0
                    || gpu.meters.stats().uploaded_bytes == 0
                    || self.options.smoke && self.smoke_step != 4)
            {
                self.fail(
                    el,
                    "Timed run did not complete the audio and GPU pipeline".into(),
                );
                return;
            }
        }
        el.exit();
    }
}

impl ApplicationHandler<Fault> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Err(e) = self.initialize(el) {
                self.fail(el, e);
            }
        } else {
            self.occluded = false;
            self.visibility();
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.occluded = true;
        self.visibility();
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: Fault) {
        match event {
            Fault::Lost(reason) => self.recover(el, reason),
            Fault::Fatal(reason) => self.fail(el, reason),
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu) else {
            return;
        };
        if window.id() != id {
            return;
        }
        let response = gpu.gui.on_window_event(window, &event);
        if response.repaint
            && !self.session.live()
            && !matches!(event, WindowEvent::RedrawRequested)
        {
            self.schedule.next = Some(Instant::now());
        }
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Occluded(hidden) => {
                self.occluded = hidden;
                self.visibility();
            }
            WindowEvent::Resized(size) => {
                if !window.is_maximized() && size.width > 0 && size.height > 0 {
                    let (ui_w, ui_h) = self.session.display.to_ui_points(size.width, size.height);
                    if self.session.settings.floating {
                        // Dynamic resize: store the size the user actually
                        // dragged to (width when unreserved; height only while
                        // the compact bar is showing and no programmatic
                        // resize/tiling transition is in flight, so drawer or
                        // compositor-tiled heights are never saved as the bar height).
                        let record = self.session.note_resize_event(window, size);
                        if record {
                            let record_w = !self.session.settings.reserve_screen;
                            if self.session.is_expanded() {
                                if record_w {
                                    self.session.settings.strip_width =
                                        ui_w.clamp(app_config::ResolvedDpi::MIN_BAR_W, 16384);
                                }
                            } else {
                                if record_w {
                                    self.session.settings.strip_width =
                                        ui_w.clamp(app_config::ResolvedDpi::MIN_BAR_W, 16384);
                                }
                                self.session.settings.strip_height =
                                    ui_h.clamp(app_config::ResolvedDpi::MIN_BAR_H, 8192);
                            }
                        }
                    } else {
                        self.session.settings.width =
                            ui_w.clamp(app_config::ResolvedDpi::MIN_STUDIO_W, 16384);
                        self.session.settings.height =
                            ui_h.clamp(app_config::ResolvedDpi::MIN_STUDIO_H, 16384);
                    }
                }
                self.visibility();
            }
            WindowEvent::Moved(_) => {
                self.session.on_window_moved(window, gpu);
                self.visibility();
            }
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                inner_size_writer,
            } => {
                self.session
                    .on_scale_factor_changed(window, gpu, scale_factor, inner_size_writer);
                self.visibility();
            }
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } => {
                self.session.on_drag_finished(window, gpu, false);
                self.session.on_resize_finished(false);
            }
            WindowEvent::MouseInput {
                state: winit::event::ElementState::Released,
                ..
            } => {
                self.session.on_drag_finished(window, gpu, true);
                self.session.on_resize_finished(true);
            }
            WindowEvent::Focused(false) => {
                self.session.on_drag_finished(window, gpu, true);
                self.session.on_resize_finished(true);
                if self.session.settings.floating && self.session.settings.is_pinned() {
                    window.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
                }
            }
            WindowEvent::Focused(true) => self.visibility(),
            WindowEvent::RedrawRequested => self.redraw(el),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if el.exiting() {
            return;
        }
        let now = Instant::now();
        if self.exit.is_some_and(|t| now >= t) {
            self.finish(el);
            return;
        }
        if self.warmup.is_some_and(|t| now >= t) {
            self.warmup = None;
            self.session.diagnostics = Default::default();
        }
        if self.options.smoke {
            self.smoke(el);
        }
        if !self.schedule.hidden && self.schedule.next.is_some_and(|t| t <= now) {
            self.schedule.next = None;
            if self.options.smoke {
                self.redraw(el);
            } else if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        let extra_deadline = [self.warmup, self.exit].into_iter().flatten().min();
        el.set_control_flow(self.schedule.wait(extra_deadline));
    }
}
