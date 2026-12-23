use crate::{Dashboard, i18n::Strings, theme::*};
use analysis_engine::Channel;
use app_config::{Layout, Settings};
use egui::{Align2, Color32, FontId, Painter, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use render_engine::{Layout as Plots, Rect as Viewport, Scale};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Meter {
    Spectrum,
    History,
    Waveform,
    Stereo,
    Scope,
    Levels,
}

fn regions(area: Rect, layout: Layout, extended: bool) -> [(Meter, Rect); 6] {
    use Meter::*;
    let mut main = area;
    let mut aux = [Rect::NOTHING; 3];
    let gap = 8.;
    if extended {
        let y = area.top() + area.height() * 0.65;
        main.max.y = y - gap * 0.5;
        let w = (area.width() - gap * 2.) / 3.;
        for (i, r) in aux.iter_mut().enumerate() {
            let x = area.left() + i as f32 * (w + gap);
            *r = Rect::from_min_max(pos2(x, y + gap * 0.5), pos2(x + w, area.bottom()));
        }
    }
    let mut plots = [Rect::NOTHING; 3];
    match layout {
        Layout::Spectrum => plots[0] = main,
        Layout::History => plots[1] = main,
        Layout::Waveform => plots[2] = main,
        Layout::Studio if main.width() > 740. || main.height() < 350. => {
            let mid = main.center().x;
            let y = main.top() + main.height() * 0.66;
            plots[0] = Rect::from_min_max(main.min, pos2(mid - gap * 0.5, y - gap * 0.5));
            plots[1] = Rect::from_min_max(
                pos2(mid + gap * 0.5, main.top()),
                pos2(main.right(), y - gap * 0.5),
            );
            plots[2] = Rect::from_min_max(pos2(main.left(), y + gap * 0.5), main.max);
        }
        _ => {
            let h = (main.height() - gap * 2.) / 3.;
            for (i, r) in plots.iter_mut().enumerate() {
                let y = main.top() + i as f32 * (h + gap);
                *r = Rect::from_min_size(pos2(main.left(), y), vec2(main.width(), h));
            }
        }
    }
    [
        (Spectrum, plots[0]),
        (History, plots[1]),
        (Waveform, plots[2]),
        (Stereo, aux[0]),
        (Scope, aux[1]),
        (Levels, aux[2]),
    ]
}

fn frequency(value: f32) -> String {
    if value >= 1000. {
        let khz = value / 1000.;
        if khz.fract().abs() < 0.001 {
            format!("{khz:.0}k")
        } else {
            format!("{khz:.1}k")
        }
    } else {
        format!("{value:.0}")
    }
}

fn ticks(p: &Painter, rect: Rect, meter: Meter, settings: &Settings, rate: u32, seconds: f32) {
    use Meter::*;
    let t = Strings::for_settings(settings);
    let v = settings.view;
    let font = FontId::monospace(10.);
    let x_label = |x: f32, s: String| {
        p.text(
            pos2(rect.left() + x * rect.width(), rect.bottom() + 4.),
            Align2::CENTER_TOP,
            s,
            font.clone(),
            MUTED,
        );
    };
    let y_label = |y: f32, s: String| {
        p.text(
            pos2(rect.left() - 6., rect.bottom() - y * rect.height()),
            Align2::RIGHT_CENTER,
            s,
            font.clone(),
            MUTED,
        );
    };
    if matches!(meter, Spectrum | History) && rate > 0 {
        let mut prev = -100.;
        let horizontal = meter == Spectrum;
        let extent = if horizontal {
            rect.width()
        } else {
            rect.height()
        };
        let spacing = if horizontal { 44. } else { 16. };
        let mut tick = |hz: f32| {
            let t = v.frequency_x(hz, rate);
            if (0.0..=1.0).contains(&t) && t * extent - prev >= spacing {
                if horizontal {
                    x_label(t, frequency(hz));
                } else {
                    y_label(t, frequency(hz));
                }
                prev = t * extent;
            }
        };
        match v.scale {
            Scale::Log => {
                for hz in [
                    20., 50., 100., 200., 500., 1000., 2000., 5000., 10000., 20000.,
                ] {
                    tick(hz);
                }
            }
            Scale::Linear => {
                for i in 0..=4 {
                    tick(rate as f32 * i as f32 / 8.);
                }
            }
        }
    }
    match meter {
        Spectrum => {
            let span = v.ceiling_db - v.floor_db;
            let step = 12. * (span * 18. / (rect.height() * 12.)).ceil().max(1.);
            let mut db = (v.ceiling_db / step).floor() * step;
            while db >= v.floor_db {
                y_label((db - v.floor_db) / span, format!("{db:.0}"));
                db -= step;
            }
        }
        Waveform | History => {
            let n = if rect.width() > 440. { 4 } else { 2 };
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let age = seconds * (t - 1.);
                x_label(
                    t,
                    if i == n {
                        "0 s".into()
                    } else if seconds < 1. {
                        format!("{:.1}ms", age * 1000.)
                    } else {
                        format!("{age:.2}s")
                    },
                );
            }
            if meter == Waveform {
                if v.multiband {
                    for (i, name) in [t.high, t.channel_label(Channel::Mid), t.low]
                        .iter()
                        .enumerate()
                    {
                        y_label((i as f32 + 0.5) / 3., name.to_string());
                    }
                } else {
                    y_label(0., "-1".into());
                    y_label(1., "+1".into());
                    if rect.height() > 50. {
                        y_label(0.5, "0".into());
                    }
                }
            }
        }
        Levels => {
            for (i, key) in ["Pk", "RMS", "TP", "M", "S", "I", "VU"].iter().enumerate() {
                x_label((i as f32 + 0.5) / 7., key.to_string());
            }
        }
        _ => {}
    }
}

fn text(p: &Painter, r: Rect, label: &str, detail: &str, color: Color32) {
    p.rect_stroke(r, 6., Stroke::new(1., EDGE), StrokeKind::Inside);
    p.circle_filled(r.min + vec2(14., 15.), 3., color);
    p.text(
        r.min + vec2(24., 15.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.),
        TEXT,
    );
    if r.width() > 135. + detail.chars().count() as f32 * 6.6 {
        p.text(
            r.right_top() + vec2(-12., 15.),
            Align2::RIGHT_CENTER,
            detail,
            FontId::monospace(11.),
            MUTED,
        );
    }
}

pub fn plots(ui: &mut Ui, area: Rect, s: &Settings, data: &Dashboard<'_>) -> Plots {
    use Meter::*;
    let t = Strings::for_settings(s);
    let mut result = Plots::default();
    let rate = data
        .snapshot
        .map_or(data.status.sample_rate, |f| f.header.sample_rate);
    let ppp = ui.ctx().pixels_per_point();
    let history = if data.history_seconds > 0. {
        data.history_seconds
    } else {
        s.view.history_secs
    };
    let levels = data.snapshot.map(|f| f.levels);
    let waveform_seconds = data
        .snapshot
        .filter(|f| f.waveform_frames > 0 && rate > 0)
        .map_or(s.analysis.waveform_ms as f32 / 1000., |f| {
            f.waveform_frames as f32 / rate as f32
        });
    for (meter, r) in regions(area, s.layout, s.analysis.extended) {
        if r.width() < 90. || r.height() < 40. {
            continue;
        }
        let p = &ui.painter_at(r);
        let axes = matches!(meter, Spectrum | Waveform | History);
        let label_space = r.height() >= 78.;
        let right_pad = if axes { 24. } else { 10. };
        let mut rect = Rect::from_min_max(
            r.min + vec2(if axes { 41. } else { 10. }, 32.),
            r.max
                - vec2(
                    right_pad,
                    if label_space && (axes || meter == Levels) {
                        22.
                    } else {
                        8.
                    },
                ),
        );
        if meter == Stereo {
            rect = Rect::from_center_size(
                rect.center(),
                egui::Vec2::splat(rect.width().min(rect.height())),
            );
        }
        if !rect.is_positive() {
            continue;
        }
        let viewport = Viewport::new(
            rect.left() * ppp,
            rect.top() * ppp,
            rect.width() * ppp,
            rect.height() * ppp,
        );
        let (name, detail, color) = match meter {
            Spectrum => {
                result.spectrum = viewport;
                (
                    t.spectrum,
                    format!(
                        "{}  ·  {} FFT  ·  Hz / dBFS",
                        t.channel_label(s.analysis.channel),
                        s.analysis.fft_size
                    ),
                    MINT,
                )
            }
            History => {
                result.spectrogram = viewport;
                (
                    t.spectrogram,
                    format!("Hz  ·  {:.2} s  ·  {:?}", history, s.view.palette),
                    Color32::from_rgb(161, 153, 255),
                )
            }
            Waveform => {
                result.waveform = viewport;
                (
                    t.waveform,
                    t.waveform_detail(
                        if s.view.multiband {
                            t.three_bands
                        } else {
                            t.full_band
                        },
                        (waveform_seconds * 1000.).round() as u32,
                        s.view.gain_db,
                    ),
                    WARN,
                )
            }
            Stereo => {
                result.stereo = viewport;
                (
                    "Stereo",
                    levels.and_then(|l| l.correlation).map_or_else(
                        || format!("{} —", t.corr_label),
                        |c| format!("{} {c:+.3}", t.corr_label),
                    ),
                    MINT,
                )
            }
            Scope => {
                result.scope = viewport;
                (
                    "Scope",
                    if levels.is_some_and(|l| l.triggered) {
                        t.triggered
                    } else {
                        t.waiting
                    }
                    .into(),
                    Color32::LIGHT_BLUE,
                )
            }
            Levels => {
                result.levels = viewport;
                (t.levels, "dBFS   dBTP   LUFS   VU".into(), WARN)
            }
        };
        text(p, r, name, &detail, color);
        if label_space {
            ticks(
                p,
                rect,
                meter,
                s,
                rate,
                if meter == Waveform {
                    waveform_seconds
                } else {
                    history
                },
            );
        }
        let hover = ui.interact(rect, ui.scope_id().with(name), egui::Sense::hover());
        if let (Some(pos), Some(f)) = (hover.hover_pos(), data.snapshot) {
            let x = (pos.x - rect.left()) / rect.width();
            let y = (rect.bottom() - pos.y) / rect.height();
            if meter == Spectrum && rate > 0 {
                let k = (s.view.frequency_hz(x, rate) * f.header.fft_size as f32 / rate as f32)
                    .round() as usize;
                let k = k.max(usize::from(s.view.scale == Scale::Log));
                if let (Some(raw), Some(smoothed)) = (f.raw_db.get(k), f.smoothed_db.get(k)) {
                    let hz = k as f32 * rate as f32 / f.header.fft_size as f32;
                    p.vline(pos.x, rect.y_range(), Stroke::new(1., MUTED));
                    hover.on_hover_text(format!(
                        "{hz:.2} Hz   ·   Bin {k}\n{}  {raw:.2} dBFS\n{}  {smoothed:.2} dBFS",
                        t.raw_label, t.smoothed_label
                    ));
                }
            } else if meter == History && rate > 0 {
                hover.on_hover_text(format!(
                    "{:.1} Hz     {:.3} s",
                    s.view.frequency_hz(y, rate),
                    (x - 1.) * history
                ));
            } else if meter == Levels {
                hover.on_hover_text(t.levels_hint);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_plots_fit_and_do_not_overlap() {
        for size in [vec2(620., 300.), vec2(1250., 540.), vec2(1900., 960.)] {
            for mode in [
                Layout::Studio,
                Layout::Stack,
                Layout::Spectrum,
                Layout::History,
                Layout::Waveform,
            ] {
                let area = Rect::from_min_size(pos2(8., 62.), size);
                let rects = regions(area, mode, true);
                for (i, (_, r)) in rects
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, r))| r.is_positive())
                {
                    assert!(area.expand(0.01).contains_rect(*r));
                    assert!(rects[..i].iter().all(|(_, other)| !other.intersects(*r)));
                }
            }
        }
    }
}
