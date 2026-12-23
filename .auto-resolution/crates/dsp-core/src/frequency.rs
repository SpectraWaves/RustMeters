pub fn bin_hz(bin: f32, sample_rate: u32, fft_size: usize) -> f32 {
    bin * sample_rate as f32 / fft_size as f32
}

/// Quadratic peak interpolation on adjacent logarithmic magnitudes.
/// Only for isolated interior maxima. It does not resolve overlapping tones.
pub fn estimate_peak(db: &[f32], bin: usize) -> Option<(f32, f32)> {
    let start = bin.checked_sub(1)?;
    let &[a, b, c] = db.get(start..)?.first_chunk::<3>()?;
    if !a.is_finite() || !b.is_finite() || !c.is_finite() || b < -120. || b <= a || b <= c {
        return None;
    }
    let offset = (0.5 * (a - c) / (a - 2. * b + c)).clamp(-0.5, 0.5);
    Some((bin as f32 + offset, b - 0.25 * (a - c) * offset))
}
