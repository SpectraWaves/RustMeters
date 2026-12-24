//! Single-pass native GPU meters. Capture and analysis never borrow GPU state.
#![forbid(unsafe_code)]

mod geometry;
mod history;
mod resources;
mod view;

use analysis_engine::{Column, Header, Snapshot};
use geometry::Geometry;
use history::{History, compatible};
use resources::{Params, Resources};
use wgpu::{Device, Queue, RenderPass, TextureFormat};

pub use view::{Layout, Palette, Rect, Scale, SpectrumMode, StereoStyle, View, WaveformColorMode};

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// GPU memory occupied by the scalar history, excluding driver overhead.
    pub history_bytes: u64,
    /// Payload bytes submitted to the GPU since this renderer was created.
    pub uploaded_bytes: u64,
    /// Effective span of the time axis, subject to texture/budget limits.
    pub history_secs: f32,
    /// Discontinuities observed between ordered columns.
    pub gaps: u64,
}

#[derive(Clone, Copy, PartialEq)]
struct GeometryKey {
    headers: [Option<Header>; 6],
    layout: Layout,
    scale: Scale,
    stereo_style: StereoStyle,
    stereo_width: f32,
    multiband: bool,
    ribbon: bool,
}

pub struct Meters {
    history: History,
    resources: Resources,
    geometry: Geometry,
    previous: Option<GeometryKey>,
    params: Option<Params>,
    view: View,
    buffer_bytes: u64,
}

impl Meters {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let history = History::new(device);
        let resources = Resources::new(device, format, &history);
        Self {
            history,
            resources,
            geometry: Geometry::default(),
            previous: None,
            params: None,
            view: View::default(),
            buffer_bytes: 0,
        }
    }

    /// Forget any previous stream without a texture clear or GPU synchronization.
    pub fn clear(&mut self) {
        self.history.clear();
        self.previous = None;
        self.params = None;
    }

    pub fn clear_spectrogram(&mut self) {
        self.history.clear();
        self.params = None;
    }

    /// Call once per ordered column, before prepare. No FFT is repeated.
    pub fn push_column(&mut self, device: &Device, queue: &Queue, view: &View, column: &Column) {
        if self.history.push(device, queue, view, column) {
            self.resources.rebind(device, &self.history);
        }
        self.view = *view;
    }

    pub fn prepare(
        &mut self,
        _device: &Device,
        queue: &Queue,
        view: &View,
        layout: &Layout,
        snapshot: Option<&Snapshot>,
    ) {
        let snapshot = snapshot.filter(|s| {
            self.history.last.is_none_or(|last| {
                (last.epoch, last.generation) <= (s.header.epoch, s.header.generation)
            })
        });
        self.prepare_modules(_device, queue, view, layout, [snapshot; 6]);
    }

    pub fn prepare_modules(
        &mut self,
        _device: &Device,
        queue: &Queue,
        view: &View,
        layout: &Layout,
        mut snapshots: [Option<&Snapshot>; 6],
    ) {
        // Both queues are independent. A device or configuration switch can
        // arrive on either channel first. Never pair mismatched frequency axes.
        if let (Some(s), Some(last)) = (snapshots[1], self.history.last) {
            if (last.epoch, last.generation) > (s.header.epoch, s.header.generation) {
                snapshots[1] = None;
            } else if !compatible(last, s.header) {
                self.history.clear();
            }
        }
        self.view = *view;
        let header = snapshots[0].or(snapshots[1]).map(|s| s.header);
        let key = GeometryKey {
            headers: snapshots.map(|s| s.map(|s| s.header)),
            layout: *layout,
            scale: view.scale,
            stereo_style: view.stereo_style,
            stereo_width: view.stereo_width,
            multiband: view.multiband,
            ribbon: view.ribbon,
        };
        if self.previous != Some(key) {
            let strips = self.geometry.build_modules(layout, view, snapshots);
            if !strips.is_empty() {
                let bytes = bytemuck::cast_slice(strips);
                queue.write_buffer(&self.resources.strips, 0, bytes);
                self.buffer_bytes += bytes.len() as u64;
            }
            self.previous = Some(key);
        }
        let h = header.or(self.history.last).unwrap_or_default();
        let rate = if h.sample_rate > 40 {
            h.sample_rate
        } else {
            48000
        };
        let [lo, hi] = view.frequency_range(rate);
        let params = Params {
            size: layout.rects().map(|r| {
                let (w, h) = (r.width.max(1.0), r.height.max(1.0));
                [w, h, 1.0 / w, 1.0 / h]
            }),
            axis: [
                lo,
                hi,
                h.fft_size as f32 / rate as f32,
                (h.fft_size / 2) as f32,
            ],
            db: [
                view.floor_db,
                view.ceiling_db,
                view.gain_db,
                10_f32.powf(view.gain_db / 20.0),
            ],
            ring: self.history.ring(view),
            tile: self.history.tile(),
            options: [
                u32::from(self.resources.srgb)
                    | (((view.dpi_scale.clamp(0.5, 6.0) * 1000.0).round() as u32) << 16),
                u32::from(view.peak_hold)
                    | ((view.spectrum_mode as u32) << 1)
                    | (((view.color_bars_opacity.clamp(0.0, 1.0) * 1000.0).round() as u32) << 16),
                view.multiband.into(),
                if view.ribbon {
                    match view.color_mode {
                        WaveformColorMode::Static => 5,
                        WaveformColorMode::ColorMap => 6,
                        WaveformColorMode::MultiBand => match view.palette {
                            Palette::Aurora => 1,
                            Palette::Ember => 2,
                            Palette::Ice => 3,
                            _ => 4,
                        },
                    }
                } else {
                    0
                },
            ],
            lut: view.palette.lut(view.accent_rgb, view.meter_bg_rgb),
        };
        if self.params != Some(params) {
            let bytes = bytemuck::bytes_of(&params);
            queue.write_buffer(&self.resources.uniforms, 0, bytes);
            self.buffer_bytes += bytes.len() as u64;
            self.params = Some(params);
        }
    }

    /// Draw into the caller's pass. A subsequent overlay sets its own viewport.
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        let Some(key) = self.previous else {
            return;
        };
        pass.set_pipeline(&self.resources.pipeline);
        pass.set_bind_group(0, &self.resources.group, &[]);
        pass.set_vertex_buffer(0, self.resources.strips.slice(..));
        for (rect, range) in key.layout.rects().into_iter().zip(self.geometry.ranges()) {
            if !range.is_empty() {
                pass.set_viewport(rect.x, rect.y, rect.width, rect.height, 0.0, 1.0);
                pass.draw(0..6, range.clone());
            }
        }
    }

    pub fn stats(&self) -> Stats {
        Stats {
            history_bytes: self.history.bytes(),
            uploaded_bytes: self.history.uploaded + self.buffer_bytes,
            history_secs: self.history.seconds(&self.view),
            gaps: self.history.gaps,
        }
    }
}
