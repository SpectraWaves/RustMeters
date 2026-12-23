use crate::timestamps::Timestamps;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use wgpu::{Backends, CurrentSurfaceTexture as SurfaceFrame, SurfaceTexture, TextureFormat};
use winit::{dpi::PhysicalSize, event_loop::EventLoopProxy, window::Window};

#[derive(Debug)]
pub enum Fault {
    Lost(String),
    Fatal(String),
}

pub enum Acquire {
    Ready(SurfaceTexture),
    Retry(Duration),
    Recreate,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub meters: render_engine::Meters,
    pub gui: egui_winit::State,
    pub name: String,
    pub max_texture_dim: u32,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: egui_wgpu::Renderer,
    timer: Option<Timestamps>,
    reconfigure: bool,
}

pub struct Timing {
    pub gpu_ms: Option<f32>,
    pub submit: Duration,
    pub present: Duration,
}

impl Gpu {
    pub fn new(window: &Arc<Window>, proxy: EventLoopProxy<Fault>) -> Result<Self, String> {
        let mut reasons = Vec::new();
        let candidates = if let Some(backends) = Backends::from_env() {
            vec![backends]
        } else if cfg!(windows) {
            vec![Backends::DX12, Backends::VULKAN]
        } else {
            vec![Backends::PRIMARY]
        };
        for backend in candidates {
            match pollster::block_on(Self::init(window, backend, proxy.clone())) {
                Ok(gpu) => return Ok(gpu),
                Err(e) => reasons.push(format!("{backend:?} {e}")),
            }
        }
        Err(reasons.join(", "))
    }

    async fn init(
        window: &Arc<Window>,
        backends: Backends,
        proxy: EventLoopProxy<Fault>,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: wgpu::PowerPreference::LowPower,
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let name = format!("{:?}  {}", info.backend, info.name);
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("no display format for this adapter")?;
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| matches!(f, TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm))
        {
            config.format = format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Rust Audio Meter"),
                required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;

        let notified = Arc::new(AtomicBool::new(false));
        let lost = notified.clone();
        let wake = proxy.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed && !lost.swap(true, Ordering::Relaxed) {
                let _ = wake.send_event(Fault::Lost(message));
            }
        });
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            if !notified.swap(true, Ordering::Relaxed) {
                let _ = proxy.send_event(Fault::Fatal(e.to_string()));
            }
        }));
        let max_texture_dim = device.limits().max_texture_dimension_2d;
        let gui = egui_winit::State::new(
            egui::Context::default(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            Some(winit::window::Theme::Dark),
            Some(max_texture_dim as usize),
        );
        ui_framework::apply_theme(gui.egui_ctx());
        let renderer = egui_wgpu::Renderer::new(&device, config.format, Default::default());
        let meters = render_engine::Meters::new(&device, config.format);
        let timer = Timestamps::new(&device, &queue);
        tracing::info!(%name, max_texture_dim, timestamps=timer.is_some(),"graphics initialized");
        Ok(Self {
            device,
            queue,
            surface,
            config,
            gui,
            renderer,
            meters,
            timer,
            name,
            max_texture_dim,
            reconfigure: true,
        })
    }

    pub fn mark_reconfigure(&mut self) {
        self.reconfigure = true;
    }

    pub fn acquire(&mut self, size: PhysicalSize<u32>) -> Acquire {
        if size.width == 0 || size.height == 0 {
            return Acquire::Retry(Duration::from_millis(250));
        }
        let width = size.width.min(self.max_texture_dim).max(1);
        let height = size.height.min(self.max_texture_dim).max(1);
        if self.reconfigure || (self.config.width, self.config.height) != (width, height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.reconfigure = false;
        }
        match self.surface.get_current_texture() {
            SurfaceFrame::Success(frame) => Acquire::Ready(frame),
            SurfaceFrame::Suboptimal(frame) => {
                self.reconfigure = true;
                Acquire::Ready(frame)
            }
            SurfaceFrame::Outdated => {
                self.reconfigure = true;
                Acquire::Retry(Duration::from_millis(20))
            }
            SurfaceFrame::Lost | SurfaceFrame::Validation => Acquire::Recreate,
            SurfaceFrame::Timeout => Acquire::Retry(Duration::from_millis(50)),
            SurfaceFrame::Occluded => Acquire::Retry(Duration::from_millis(500)),
        }
    }

    pub fn paint(
        &mut self,
        window: &Window,
        frame: SurfaceTexture,
        mut output: egui::FullOutput,
        clear_rgb: [f32; 3],
    ) -> Timing {
        let _ = self.device.poll(wgpu::PollType::Poll);
        let gpu_ms = self.timer.as_ref().and_then(Timestamps::collect_ms);
        let timer = self.timer.as_ref().filter(|t| t.available());
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: output.pixels_per_point,
        };
        let shapes = self
            .gui
            .egui_ctx()
            .tessellate(output.shapes, output.pixels_per_point);
        self.gui
            .handle_platform_output(window, output.platform_output);
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                self.renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let commands =
            self.renderer
                .update_buffers(&self.device, &self.queue, &mut encoder, &shapes, &screen);
        let view = frame.texture.create_view(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("meters and controls"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(clear_rgb[0]),
                            g: f64::from(clear_rgb[1]),
                            b: f64::from(clear_rgb[2]),
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: timer.map(Timestamps::writes),
                ..Default::default()
            });
            self.meters.draw(&mut pass);
            pass.set_viewport(
                0.,
                0.,
                self.config.width as f32,
                self.config.height as f32,
                0.,
                1.,
            );
            pass.set_scissor_rect(0, 0, self.config.width, self.config.height);
            self.renderer
                .render(&mut pass.forget_lifetime(), &shapes, &screen);
        }
        if let Some(t) = timer {
            t.resolve(&mut encoder);
        }
        let command = encoder.finish();
        let start = Instant::now();
        self.queue.submit(commands.into_iter().chain([command]));
        let submit = start.elapsed();
        if let Some(t) = timer {
            t.after_submit();
        }
        for id in &output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        output.textures_delta.clear();
        window.pre_present_notify();
        let start = Instant::now();
        self.queue.present(frame);
        Timing {
            gpu_ms,
            submit,
            present: start.elapsed(),
        }
    }
}
