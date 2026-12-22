use analysis_engine::{Channel, Snapshot};
use app_config::Settings;
use egui::{Align2, Color32, FontId, Rect, Stroke, Ui, pos2, vec2};
use std::collections::VecDeque;

const N: usize = 160;
const DEPTH: usize = 36;

pub(super) struct Terrain {
    rows: VecDeque<[[f32; 2]; N]>,
    key: Option<(u64, u64, u32, Channel)>,
    last: u64,
    tick: u64,
    live: [[f32; 2]; N],
}
impl Default for Terrain {
    fn default() -> Self {
        Self {
            rows: VecDeque::with_capacity(DEPTH),
            key: None,
            last: 0,
            tick: 0,
            live: [[0.; 2]; N],
        }
    }
}
fn label(ui: &Ui, r: Rect, ch: Channel, color: Color32) {
    if r.height() < 20. || r.width() < 54. {
        return;
    }
    let p = ui.painter_at(r);
    let text = if ch == Channel::Pan {
        "Pan  +R / −L".to_string()
    } else {
        format!("{ch:?}")
    };
    let at = r.min + vec2(6., 4.);
    let font = FontId::monospace(11.);
    p.text(
        at + vec2(1., 1.),
        Align2::LEFT_TOP,
        &text,
        font.clone(),
        Color32::BLACK,
    );
    p.text(at, Align2::LEFT_TOP, text, font, color);
}
fn ink_at(s: &Settings, t: f32) -> Color32 {
    if s.view.color_mode == render_engine::WaveformColorMode::ColorMap {
        let [r, g, b] = s.view.palette.sample(t);
        Color32::from_rgb(r, g, b)
    } else {
        let pal = crate::palette(s.theme);
        pal.accent.lerp_to_gamma(pal.text, (t - 0.55).max(0.) * 1.5)
    }
}

fn lanes(r: Rect, s: &Settings) -> impl Iterator<Item = (Rect, Channel, Color32)> {
    let secondary = s.waveform.channel_2.channel();
    let mut top = r;
    let mut bottom = r;
    if secondary.is_some() {
        top.max.y = r.center().y;
        bottom.min.y = r.center().y;
    }
    std::iter::once((top, s.analysis.channel, ink_at(s, 0.55)))
        .chain(secondary.map(move |ch| (bottom, ch, ink_at(s, 0.84))))
}

impl Terrain {
    fn slice_step(rate: u32, s: &Settings) -> u64 {
        (u64::from(rate) * u64::from(s.effective_strip_ms()) / 160_000).max(1)
    }

    pub fn replay_if_needed<'a>(
        &mut self,
        frames: impl Iterator<Item = &'a Snapshot>,
        selected: Option<&Snapshot>,
        s: &Settings,
    ) {
        let Some(selected) = selected else {
            self.rows.clear();
            return;
        };
        let h = selected.header;
        let channel = s.analysis.channel;
        if !self.rows.is_empty()
            && self.key == Some((h.epoch, h.generation, h.sample_rate, channel))
            && self.last == h.latest_sample
        {
            return;
        }
        *self = Self::default();
        for frame in frames {
            self.update(
                frame,
                channel,
                Self::slice_step(frame.header.sample_rate, s),
            );
        }
    }

    fn update(&mut self, f: &Snapshot, channel: Channel, step: u64) {
        let h = f.header;
        let key = (h.epoch, h.generation, h.sample_rate, channel);
        if self.key != Some(key)
            || h.latest_sample < self.last
            || h.latest_sample.saturating_sub(self.last) > step * DEPTH as u64
        {
            self.rows.clear();
            self.key = Some(key);
        }
        if !self.rows.is_empty() && h.latest_sample == self.last {
            return;
        }
        let samples = &f.stereo;
        if samples.len() < N {
            return;
        }
        // Align both channels on the same rising edge, retaining stereo phase.
        let span = (h.sample_rate as usize / 100).clamp(N, samples.len());
        let end = samples.len() - span;
        let mix = |i: usize| channel.mix(samples[i][0], samples[i][1]);
        let start = (1..=end)
            .rev()
            .find(|&i| mix(i - 1) <= 0. && mix(i) > 0.)
            .unwrap_or(end);
        let raw: [[f32; 2]; N] = std::array::from_fn(|i| {
            let a = start + i * span / N;
            let b = start + (i + 1) * span / N;
            let sum = samples[a..b]
                .iter()
                .fold([0., 0.], |[l, r], v| [l + v[0], r + v[1]]);
            sum.map(|v| v / (b - a) as f32)
        });
        // Spatial low-pass before temporal interpolation keeps short peaks stable.
        let smooth: [[f32; 2]; N] = std::array::from_fn(|i| {
            std::array::from_fn(|c| {
                (raw[i.saturating_sub(1)][c] + 2. * raw[i][c] + raw[(i + 1).min(N - 1)][c]) * 0.25
            })
        });
        if self.rows.is_empty() {
            self.live = smooth;
            self.tick = h.latest_sample;
            self.rows.push_front(smooth);
        } else {
            let delta = (h.latest_sample - self.last) as f32;
            let weight = 1. - (-delta / (h.sample_rate.max(1) as f32 * 0.035)).exp();
            let old = self.live;
            self.live = blend(&old, &smooth, weight);
            // Store exact 25 ms slices, even at 30 Hz or with uneven redraws.
            while h.latest_sample - self.tick >= step {
                self.tick += step;
                if self.rows.len() == DEPTH {
                    self.rows.pop_back();
                }
                self.rows.push_front(blend(
                    &old,
                    &self.live,
                    (self.tick - self.last) as f32 / delta,
                ));
            }
        }
        self.last = h.latest_sample;
    }

    pub fn paint(&mut self, ui: &Ui, r: Rect, f: Option<&Snapshot>, s: &Settings) {
        let Some(frame) = f else {
            self.rows.clear();
            return;
        };
        // Preserve the original 25 ms cadence at the default 4 s window.
        let step = Self::slice_step(frame.header.sample_rate, s);
        if self.tick > self.last || self.last - self.tick >= step {
            self.tick = self.last;
        }
        self.update(frame, s.analysis.channel, step);
        if self.rows.is_empty() {
            return;
        }
        let phase = (self.last - self.tick) as f32 / step as f32;
        let gain = 10f32.powf(s.strip_gain_db / 20.);
        let pal = crate::palette(s.theme);
        for (lane, ch, ink) in lanes(r, s) {
            let p = ui.painter_at(lane);
            p.rect_filled(lane, 0., pal.meter_bg);
            let mut mesh = egui::Mesh::default();
            let count = (lane.height() / 3.).clamp(12., DEPTH as f32) as usize;
            mesh.vertices.reserve((count + 1) * N * 5);
            mesh.indices.reserve((count + 1) * (N - 1) * 24);
            for i in (0..self.rows.len().min(count)).rev() {
                let z = (i as f32 + phase) / count as f32;
                ridge(
                    &mut mesh,
                    lane,
                    &self.rows[i],
                    ch,
                    gain,
                    z,
                    s,
                    if i == 0 { phase } else { 1. },
                );
            }
            ridge(&mut mesh, lane, &self.live, ch, gain, 0., s, 1.);
            p.add(mesh);
            if s.waveform.channel_2.channel().is_some() || ch == Channel::Pan {
                label(ui, lane, ch, ink);
            }
        }
    }
}

fn blend(a: &[[f32; 2]; N], b: &[[f32; 2]; N], t: f32) -> [[f32; 2]; N] {
    std::array::from_fn(|i| std::array::from_fn(|c| a[i][c] + (b[i][c] - a[i][c]) * t))
}

// Project the receding wavefronts toward a common vanishing point.
// Five vertices across each stroke give it a bright core and soft edges.
#[allow(clippy::too_many_arguments)]
fn ridge(
    mesh: &mut egui::Mesh,
    lane: Rect,
    row: &[[f32; 2]; N],
    ch: Channel,
    gain: f32,
    z: f32,
    s: &Settings,
    fade: f32,
) {
    let scale = 1. / (1. + 0.86 * z);
    let depth = (1. - scale) * 2.16;
    let ink = ink_at(s, 0.75 - 0.45 * z);
    let base = ink_at(s, 0.48 - 0.28 * z);
    let point = |j: usize| {
        let t = j as f32 / (N - 1) as f32;
        let [l, r] = row[j];
        let edge = (t.min(1. - t) * 12.).clamp(0., 1.);
        let v = (ch.mix(l, r) * gain * 1.6).tanh() * edge * edge * (3. - 2. * edge);
        let y = if ch == Channel::Pan {
            v * 0.27
        } else {
            v * 0.30 + v.abs() * 0.12
        };
        (
            pos2(
                lane.center().x + lane.width() * (t - 0.5) * 0.94 * scale,
                lane.top()
                    + lane.height() * (0.46 + 0.36 * depth + (t - 0.5) * 0.055 * scale - y * scale),
            ),
            v.abs(),
        )
    };
    let mut prev = point(0).0;
    for j in 0..N {
        let (pos, amp) = point(j);
        let tangent = point((j + 1).min(N - 1)).0 - prev;
        let normal = vec2(-tangent.y, tangent.x).normalized();
        prev = pos;
        let light = (0.52 + 0.48 * amp) * (1. - z).powf(0.9) * fade;
        let core = base
            .lerp_to_gamma(ink, amp)
            .lerp_to_gamma(Color32::WHITE, amp * 0.48);
        let halo = 1.6 + amp * 3.2;
        let k = mesh.vertices.len() as u32;
        for (offset, alpha) in [
            (-halo, 0.),
            (-0.85, 0.09 + 0.10 * amp),
            (0., 1.),
            (0.85, 0.09 + 0.10 * amp),
            (halo, 0.),
        ] {
            mesh.colored_vertex(pos + normal * offset, core.gamma_multiply(light * alpha));
        }
        if j > 0 {
            for a in k..k + 4 {
                mesh.add_triangle(a - 5, a - 4, a);
                mesh.add_triangle(a, a - 4, a + 1);
            }
        }
    }
}

pub fn split_wave(ui: &Ui, r: Rect, f: Option<&Snapshot>, s: &Settings) -> Rect {
    let mut parts = lanes(r, s);
    let (top, first, ink) = parts.next().unwrap();
    let Some((bottom, ch, color)) = parts.next() else {
        if first == Channel::Pan {
            label(ui, r, first, ink);
        }
        return r;
    };
    let p = ui.painter_at(bottom);
    p.hline(
        bottom.x_range(),
        bottom.top(),
        Stroke::new(1., crate::palette(s.theme).border),
    );
    let gain = 10f32.powf(s.strip_gain_db / 20.);
    if let Some(frame) = f {
        let v = &frame.secondary;
        let n = v
            .len()
            .min((bottom.width() * ui.ctx().pixels_per_point()) as usize);
        let dx = bottom.width() / n.max(1) as f32;
        let mut mesh = egui::Mesh::default();
        let mut prev = None;
        for i in 0..n {
            let [lo, hi] = v[i * v.len() / n..(i + 1) * v.len() / n]
                .iter()
                .fold([f32::INFINITY, f32::NEG_INFINITY], |[a, b], x| {
                    [a.min(x[0]), b.max(x[1])]
                });
            let [a, b] = prev.unwrap_or([lo, hi]);
            prev = Some([lo, hi]);
            let y = |x: f32| bottom.center().y - (gain * x).clamp(-1., 1.) * bottom.height() * 0.5;
            let x = bottom.left() + i as f32 * dx;
            mesh.add_colored_rect(
                Rect::from_min_max(
                    pos2(x, y(hi.max(a)) - 0.5),
                    pos2(x + dx, y(lo.min(b)) + 0.5),
                ),
                ink_at(
                    s,
                    0.22 + 0.76 * (gain * hi.abs().max(lo.abs())).sqrt().min(1.),
                ),
            );
        }
        p.add(mesh);
    }
    label(ui, top, first, ink);
    label(ui, bottom, ch, color);
    top
}

#[test]
fn terrain_tracks_audio_time_and_resets_on_discontinuity() {
    let mut terrain = Terrain::default();
    let mut f = Snapshot::default();
    f.header.sample_rate = 48000;
    f.stereo = vec![[0.5, -0.5]; 1024];
    for i in 0..50 {
        f.header.latest_sample = i * 1200;
        terrain.update(
            &f,
            f.header.channel,
            (f.header.sample_rate as u64 / 40).max(1),
        );
        terrain.update(
            &f,
            f.header.channel,
            (f.header.sample_rate as u64 / 40).max(1),
        );
        assert_eq!(terrain.rows.len(), DEPTH.min(i as usize + 1));
    }
    f.header.generation += 1;
    terrain.update(
        &f,
        f.header.channel,
        (f.header.sample_rate as u64 / 40).max(1),
    );
    assert_eq!(terrain.rows.len(), 1);
    assert_eq!(terrain.rows[0][0], [0.5, -0.5]);
}

#[test]
fn terrain_interpolates_between_ticks_and_recolors_without_reset() {
    let mut terrain = Terrain::default();
    let mut f = Snapshot::default();
    f.header.sample_rate = 48000;
    f.stereo = vec![[0., 0.]; 1024];
    terrain.update(
        &f,
        f.header.channel,
        (f.header.sample_rate as u64 / 40).max(1),
    );
    f.header.latest_sample = 800;
    f.stereo.fill([1., 1.]);
    terrain.update(
        &f,
        f.header.channel,
        (f.header.sample_rate as u64 / 40).max(1),
    );
    let v = terrain.live[0][0];
    assert!(v > 0. && v < 1.);
    assert_eq!(terrain.rows.len(), 1);
    f.header.latest_sample = 3200;
    terrain.update(
        &f,
        f.header.channel,
        (f.header.sample_rate as u64 / 40).max(1),
    );
    assert_eq!(terrain.rows.len(), 3);
    assert!(terrain.rows[1][0][0] > v && terrain.rows[1][0][0] < terrain.live[0][0]);
    let mut s = Settings::default();
    let mut colors = std::collections::HashSet::new();
    for theme in app_config::ThemeName::ALL {
        s.theme = theme;
        assert_eq!(ink_at(&s, 0.48), crate::palette(theme).accent);
    }
    s.view.color_mode = render_engine::WaveformColorMode::ColorMap;
    for map in render_engine::Palette::ALL_COLOR_MAPS {
        s.view.palette = map;
        colors.insert(ink_at(&s, 0.55));
    }
    assert_eq!(colors.len(), render_engine::Palette::ALL_COLOR_MAPS.len());
}
