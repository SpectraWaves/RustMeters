use analysis_engine::{Channel, Snapshot};
use app_config::Settings;
use egui::{Color32, ColorImage, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2};
use std::f32::consts::PI;

/// Audio-reactive Chladni-style nodal patterns from standing-wave modes.
#[derive(Default)]
pub(super) struct Cymatics {
    fft: Option<dsp_core::CalibratedFft>,
    plate: Option<TextureHandle>,
    energy: [f32; 16],
    key: Option<(u64, u64, Channel)>,
    last_sample: Option<u64>,
}

#[test]
fn cymatics_reacts_to_side_audio_and_holds_on_repeated_frames() {
    let mut state = Cymatics::default();
    let mut settings = Settings::default();
    let mut frame = Snapshot::default();
    frame.header.sample_rate = 48000;
    frame.header.latest_sample = 2048;
    frame.stereo = (0..2048)
        .map(|i| {
            let v = (2. * PI * 90. * i as f32 / 48000.).sin() * 0.7;
            [v, -v]
        })
        .collect();
    let ctx = egui::Context::default();
    let paint = |state: &mut Cymatics, settings: &Settings, frame: &Snapshot| {
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            state.paint(
                ui,
                Rect::from_min_size(pos2(0., 0.), vec2(401., 151.)),
                Some(frame),
                settings,
            );
        });
        if let Some(plate) = &state.plate {
            let mut bounds = Rect::NOTHING;
            for shape in &output.shapes {
                if let egui::Shape::Mesh(mesh) = &shape.shape
                    && mesh.texture_id == plate.id()
                {
                    for vertex in &mesh.vertices {
                        bounds.extend_with(vertex.pos);
                    }
                }
            }
            assert_eq!(bounds, Rect::from_min_size(pos2(0., 0.), vec2(401., 151.)));
        }
        output.drop_without_applying_deltas();
    };
    paint(&mut state, &settings, &frame);
    assert_eq!(state.energy, [0.; 16]);
    settings.cymatics.channel = Channel::Side;
    paint(&mut state, &settings, &frame);
    assert!(state.energy.iter().any(|v| *v > 0.01));
    assert!(state.energy.iter().all(|v| v.is_finite()));
    let held = state.energy;
    paint(&mut state, &settings, &frame);
    assert_eq!(held, state.energy);
    let dominant = |bands: &[f32]| {
        bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0
    };
    frame.header.latest_sample += 12000;
    for (i, pair) in frame.stereo.iter_mut().enumerate() {
        let v = (2. * PI * 1760. * i as f32 / 48000.).sin() * 0.7;
        *pair = [v, -v];
    }
    paint(&mut state, &settings, &frame);
    assert!(dominant(&state.energy) > dominant(&held));
}

impl Cymatics {
    pub fn paint(&mut self, ui: &Ui, rect: Rect, frame: Option<&Snapshot>, s: &Settings) {
        let pal = crate::palette(s.theme);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0., pal.meter_bg);
        let Some(f) = frame else {
            self.energy.fill(0.);
            self.last_sample = None;
            return;
        };
        if f.header.sample_rate == 0 {
            return;
        }
        let opt = s.cymatics;
        let key = (f.header.epoch, f.header.generation, opt.channel);
        if self.key != Some(key) || self.last_sample.is_some_and(|v| v > f.header.latest_sample) {
            self.energy.fill(0.);
            self.last_sample = None;
            self.key = Some(key);
        }
        if self.last_sample != Some(f.header.latest_sample) {
            let dt = self.last_sample.map_or(0.025, |v| {
                (f.header.latest_sample.saturating_sub(v) as f32 / f.header.sample_rate as f32)
                    .min(0.25)
            });
            self.last_sample = Some(f.header.latest_sample);
            let mut target = [0.; 16];
            // Crossfade neighbouring modes across the entire melodic range.
            // Complexity changes the number of shapes, never the audible range.
            const N: usize = 2048;
            let count = f.stereo.len().min(N);
            if count > 1 && !f.header.silent {
                let fft = self.fft.get_or_insert_with(|| {
                    dsp_core::CalibratedFft::new(N, dsp_core::Window::Hann).unwrap()
                });
                let mut input = [0.; N];
                let start = (N - count) / 2;
                for (v, sample) in input[start..]
                    .iter_mut()
                    .zip(&f.stereo[f.stereo.len() - count..])
                {
                    *v = opt.channel.mix(sample[0], sample[1]);
                }
                let mut bins = [0.; N / 2 + 1];
                if fft.analyze(&input, &[], &mut bins).is_err() {
                    return;
                }
                let last = opt.complexity as usize - 1;
                for (k, db) in bins.iter().enumerate().skip(1) {
                    let hz = k as f32 * f.header.sample_rate as f32 / N as f32;
                    if hz > 12000. {
                        break;
                    }
                    if *db < -88. {
                        continue;
                    }
                    let pos = ((hz / 45.).log2() / 8.).clamp(0., 1.) * last as f32;
                    let i = pos.floor() as usize;
                    let power = 10f32.powf(*db / 10.);
                    target[i] += power * (1. - pos.fract());
                    target[(i + 1).min(last)] += power * pos.fract();
                }
                for v in &mut target {
                    *v = v.sqrt() * 10f32.powf(opt.gain_db / 20.);
                }
            }
            let alpha = 1. - (-dt / (opt.response_ms * 0.001)).exp();
            for (energy, target) in self.energy.iter_mut().zip(target) {
                *energy += alpha * (target - *energy);
            }
        }
        let modes = opt.complexity as usize;
        let level = self.energy[..modes].iter().sum::<f32>();
        if level < 0.0001 {
            return;
        }

        // Compute one quadrant. Mirrored texture coordinates keep the four
        // quadrants aligned at the exact center, even on odd-sized panels.
        let density = ui.ctx().pixels_per_point() * 0.5;
        let w = (rect.width() * density).ceil().clamp(64., 512.) as usize;
        let h = (rect.height() * density).ceil().clamp(64., 320.) as usize;
        let rms_level = ((f.levels.rms_db + 60.0) / 60.0).clamp(0.0, 1.0);
        let brightness = ((level * 24.0).sqrt() * rms_level).min(1.0);
        let mut image = ColorImage::filled([w, h], pal.meter_bg);
        // Precompute the standing waves along each axis once per frame.
        let basis = |n: usize| {
            (0..n)
                .map(|i| {
                    let t = (i as f32 + 0.5) / n as f32;
                    std::array::from_fn::<_, 12, _>(|k| (PI * k as f32 * t).cos())
                })
                .collect::<Vec<_>>()
        };
        let xs = basis(w);
        let ys = basis(h);
        let scale = 1. / level;
        let centroid = self.energy[..modes]
            .iter()
            .enumerate()
            .map(|(i, e)| i as f32 * e)
            .sum::<f32>()
            * scale
            / (modes - 1) as f32;
        let rings = 3. + centroid * 8.;
        let width = opt.node_width * 0.7;
        let aa = 5. / w.min(h) as f32;
        for (y, cy) in ys.iter().enumerate() {
            let v = (y as f32 + 0.5) / h as f32;
            let mut weights = [0.; 12];
            for (i, energy) in self.energy.iter().enumerate().take(modes) {
                let a = 1 + i % 4;
                let b = 5 + i / 2;
                let b = b.min(11);
                let gain = *energy * scale;
                weights[a] += gain * cy[b];
                weights[b] += gain * cy[a];
            }
            for (x, cx) in xs.iter().enumerate() {
                let u = (x as f32 + 0.5) / w as f32;
                let r = (u * u + v * v).sqrt();
                let waves = weights.iter().zip(cx).map(|(a, b)| a * b).sum::<f32>();
                // A circular driver at the center couples into the square plate.
                let radial = (r * PI * rings).cos();
                let mix = (r * 1.45).clamp(0., 1.);
                let field = radial * (1. - 0.78 * mix) + waves * (0.25 + mix);
                let d = field.abs();
                let noise = ((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663))
                    .wrapping_mul(2654435761)
                    >> 24;
                let grain = noise as f32 / 255.;
                // Limit antialiasing to the contour edge. No halo outside it.
                let coverage = (0.5 + (width - d) / aa).clamp(0., 1.);
                let light = coverage * brightness * (0.78 + 0.22 * grain);
                image[(x, y)] = pal.meter_bg.lerp_to_gamma(pal.text, light);
            }
        }
        let options = TextureOptions::LINEAR;
        let id = if let Some(texture) = &mut self.plate {
            texture.set(image, options);
            texture.id()
        } else {
            let texture = ui.ctx().load_texture("cymatics", image, options);
            let id = texture.id();
            self.plate = Some(texture);
            id
        };
        for sx in [-1., 1.] {
            for sy in [-1., 1.] {
                let end = rect.center() + vec2(sx * rect.width(), sy * rect.height()) * 0.5;
                let quadrant = Rect::from_two_pos(rect.center(), end);
                let uv = Rect::from_min_max(
                    pos2((1. - sx) * 0.5, (1. - sy) * 0.5),
                    pos2((1. + sx) * 0.5, (1. + sy) * 0.5),
                );
                p.image(id, quadrant, uv, Color32::WHITE);
            }
        }
    }
}
