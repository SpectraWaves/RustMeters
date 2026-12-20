use cpal::{FromSample, Sample};

#[inline]
pub(crate) fn pcm<T: Sample>(value: T) -> f32
where
    f32: FromSample<T>,
{
    let value = f32::from_sample(value);
    if value.is_finite() { value } else { 0.0 }
}

/// WASAPI mix buffers use little-endian samples. An integer with fewer valid bits
/// than its container is left aligned, so scale by container width.
#[cfg(windows)]
pub(crate) fn decode(bytes: &[u8], float: bool) -> f32 {
    match *bytes {
        [a] => pcm(a),
        [a, b] => pcm(i16::from_le_bytes([a, b])),
        [a, b, c] => pcm(i32::from_le_bytes([0, a, b, c])),
        [a, b, c, d] if float => pcm(f32::from_le_bytes([a, b, c, d])),
        [a, b, c, d] => pcm(i32::from_le_bytes([a, b, c, d])),
        [a, b, c, d, e, f, g, h] => pcm(f64::from_le_bytes([a, b, c, d, e, f, g, h])),
        _ => unreachable!("previously validated WASAPI sample size"),
    }
}

#[cfg(all(windows, test))]
mod tests {
    use super::*;

    #[test]
    fn pcm_formats_and_sanitization() {
        assert_eq!(decode(&[128], false), 0.0);
        assert_eq!(decode(&[0, 128], false), -1.0);
        assert_eq!(decode(&[0, 0, 64], false), 0.5);
        assert_eq!(decode(&[0, 0, 128], false), -1.0);
        assert_eq!(decode(&[0, 0, 0, 128], false), -1.0);
        assert_eq!(decode(&f32::INFINITY.to_le_bytes(), true), 0.0);
        assert_eq!(decode(&(-1.25f64).to_le_bytes(), true), -1.25);
    }
}
