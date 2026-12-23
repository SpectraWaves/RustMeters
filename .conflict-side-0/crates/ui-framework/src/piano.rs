#[cfg(test)]
fn hz(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}

fn midi(frequency: f32) -> i32 {
    (69.0 + 12.0 * (frequency.max(0.001) / 440.0).log2()).round() as i32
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
