use crate::theme::ThemePalette;
use egui::{Align2, Color32, FontId, Rect, Stroke, Ui, pos2};
use render_engine::View;

fn hz(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}

fn midi(frequency: f32) -> i32 {
    (69.0 + 12.0 * (frequency.max(0.001) / 440.0).log2()).round() as i32
}

fn black(note: i32) -> bool {
    matches!(note.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

pub(crate) fn note_name(frequency: f32) -> String {
    if frequency <= 0.0 {
        return "—".to_owned();
    }
    let n = midi(frequency);
    let names = [
        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
    ];
    format!(
        "{}{}",
        names[n.rem_euclid(12) as usize],
        n.div_euclid(12) - 1
    )
}

/// Draw on the exact same frequency axis as the spectrum, including linear mode.
/// Fractional MIDI positions map key boundaries onto equal-temperament frequencies.
pub(crate) fn paint(ui: &Ui, rect: Rect, cursor_x: f32, view: &View, rate: u32, pal: ThemePalette) {
    if rate == 0 || rect.width() < 20. || rect.height() < 32. {
        return;
    }
    let [low, high] = view.frequency_range(rate);
    let pointer_hz = view.frequency_hz((cursor_x - rect.left()) / rect.width(), rate);
    let selected = midi(pointer_hz);
    let first = midi(low.max(1.)) - 2;
    let last = midi(high) + 2;
    let height = (rect.height() * 0.24).clamp(18., 30.);
    let keys = Rect::from_min_max(pos2(rect.left(), rect.bottom() - height), rect.max);
    let p = ui.painter_at(keys);
    let x = |n: f32| rect.left() + rect.width() * view.frequency_x(hz(n), rate);
    let white = pal.text.lerp_to_gamma(pal.meter_bg, 0.18);
    let dark = pal.meter_bg.lerp_to_gamma(pal.text, 0.1);
    for n in first..=last {
        if black(n) {
            continue;
        }
        let prev = n - if black(n - 1) { 2 } else { 1 };
        let next = n + if black(n + 1) { 2 } else { 1 };
        let key = Rect::from_min_max(
            pos2(x((prev + n) as f32 * 0.5), keys.top()),
            pos2(x((next + n) as f32 * 0.5), keys.bottom()),
        );
        p.rect_filled(key, 0., if n == selected { pal.accent } else { white });
        p.vline(key.left(), key.y_range(), Stroke::new(0.65, pal.meter_bg));
        if (n.rem_euclid(12) == 0 || n == selected) && key.width() >= 19. {
            p.text(
                pos2(key.center().x, key.bottom() - 2.),
                Align2::CENTER_BOTTOM,
                note_name(hz(n as f32)),
                FontId::monospace(8.5),
                if n == selected {
                    pal.accent_text
                } else {
                    pal.meter_bg
                },
            );
        }
    }
    for n in first..=last {
        if !black(n) {
            continue;
        }
        let key = Rect::from_min_max(
            pos2(x(n as f32 - 0.31), keys.top()),
            pos2(x(n as f32 + 0.31), keys.top() + height * 0.63),
        );
        p.rect_filled(key, 0., if n == selected { pal.accent } else { dark });
        p.rect_stroke(
            key,
            0.,
            Stroke::new(0.65, pal.meter_bg),
            egui::StrokeKind::Inside,
        );
    }
    p.hline(keys.x_range(), keys.top(), Stroke::new(1., pal.border));
    // A small marker pins the readout to the actual cursor frequency.
    p.vline(
        cursor_x,
        keys.y_range(),
        Stroke::new(1., Color32::WHITE.gamma_multiply(0.65)),
    );
}

#[test]
fn tuning_and_octave_boundaries() {
    assert_eq!(note_name(440.), "A4");
    assert_eq!(note_name(261.62555), "C4");
    assert_eq!(note_name(277.18262), "C♯4");
    assert_eq!(note_name(0.), "—");
    for note in 0..128 {
        assert_eq!(midi(hz(note as f32)), note);
    }
}
