//! CPU side of the instanced strip renderer. One quad per horizontal
//! bucket, per stereo point or per bar, independent of the height in pixels.
use analysis_engine::{Header, Snapshot};
use bytemuck::{Pod, Zeroable};
use std::ops::Range;

use crate::{Layout, Scale, View};

const MAX_WIDTH: usize = 16_384;
const MAX_POINTS: usize = 2048;
pub(crate) const MAX_INSTANCES: usize = 6 + 2 * MAX_WIDTH + 2 * MAX_POINTS + 7;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Strip {
    // [plot (0..5 background, 6..11 data), left, right, lane]
    meta: [f32; 4],
    values: [f32; 4],
}

impl Strip {
    fn new(plot: u32, left: f32, right: f32, lane: u32, values: [f32; 4]) -> Self {
        Self {
            meta: [plot as f32, left, right, lane as f32],
            values,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Bucket {
    start: usize,
    end: usize,
    fraction: f32,
}

impl Bucket {
    fn sample(self, src: &[f32]) -> f32 {
        if self.start < self.end {
            src[self.start..self.end]
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max)
        } else {
            let a = src[self.start];
            let b = src[(self.start + 1).min(src.len() - 1)];
            a + (b - a) * self.fraction
        }
    }
}

#[derive(Default)]
struct SpectrumMap {
    key: Option<(usize, u32, Scale, usize)>,
    buckets: Vec<Bucket>,
}

impl SpectrumMap {
    fn configure(&mut self, h: Header, view: &View, width: usize) {
        let key = (h.fft_size, h.sample_rate, view.scale, width);
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.buckets.clear();
        let step = h.fft_size as f32 / h.sample_rate as f32;
        let min = if view.scale == Scale::Log { 1.0 } else { 0.0 };
        let max = (h.fft_size / 2) as f32;
        let bin = |x: f32| {
            (view.frequency_hz((x / width as f32).clamp(0.0, 1.0), h.sample_rate) * step)
                .clamp(min, max)
        };
        // Display the highest bin whose center lies in this pixel. Between
        // centers, interpolate for presentation without modifying the FFT.
        for i in 0..=width {
            let center = bin(i as f32);
            let start = bin(i as f32 - 0.5).ceil() as usize;
            let end = if i == width {
                center.floor() as usize + 1
            } else {
                bin(i as f32 + 0.5).ceil() as usize
            };
            self.buckets.push(if start < end {
                Bucket {
                    start,
                    end,
                    fraction: 0.0,
                }
            } else {
                Bucket {
                    start: center as usize,
                    end: 0,
                    fraction: center.fract(),
                }
            });
        }
    }

    fn build(&mut self, out: &mut Vec<Strip>, snapshot: &Snapshot, view: &View, width: usize) {
        let h = snapshot.header;
        let bins = h.fft_size / 2 + 1;
        if h.sample_rate <= 40 || h.fft_size < 2 || snapshot.smoothed_db.len() != bins {
            return;
        }
        self.configure(h, view, width);
        let sample = |b: Bucket| {
            [
                b.sample(if snapshot.mid_db.len() == bins {
                    &snapshot.mid_db
                } else {
                    &snapshot.smoothed_db
                }),
                if snapshot.side_db.len() == bins {
                    b.sample(&snapshot.side_db)
                } else {
                    -512.0
                },
            ]
        };
        let mut a = sample(self.buckets[0]);
        let step = 1.0 / width as f32;
        for (i, bucket) in self.buckets[1..].iter().enumerate() {
            let b = sample(*bucket);
            out.push(Strip::new(
                6,
                i as f32 * step,
                (i + 1) as f32 * step,
                0,
                [a[0], b[0], a[1], b[1]],
            ));
            a = b;
        }
    }
}

fn waveform(out: &mut Vec<Strip>, samples: &[[f32; 2]], width: usize, lane: u32) {
    let count = samples.len().min(width).min(MAX_POINTS);
    let mut previous: Option<[f32; 2]> = None;
    for i in 0..count {
        let source = &samples[i * samples.len() / count..(i + 1) * samples.len() / count];
        let [mut lo, mut hi] = source
            .iter()
            .fold([f32::INFINITY, f32::NEG_INFINITY], |[lo, hi], s| {
                [lo.min(s[0]), hi.max(s[1])]
            });
        // Join single-sample buckets to avoid holes in short time windows.
        let current = [lo, hi];
        if let Some([a, b]) = previous {
            lo = lo.min(b);
            hi = hi.max(a);
        }
        previous = Some(current);
        out.push(Strip::new(
            8,
            i as f32 / count as f32,
            (i + 1) as f32 / count as f32,
            lane,
            [lo, hi, 0.0, 0.0],
        ));
    }
}

/// Smooth only the color over a short region of sample time. The peaks of
/// filtered envelopes approximate relative energy for display, never metering.
/// Geometry always comes from the original full-band signal.
fn ribbon(out: &mut Vec<Strip>, scratch: &mut Vec<Strip>, s: &Snapshot, width: usize) {
    let n = s.waveform.len();
    if n == 0 {
        return;
    }
    scratch.clear();
    waveform(scratch, &s.waveform, width, 0);
    let count = scratch.len();
    if s.bands.iter().all(|band| band.len() == n) {
        // About 3 ms to either side. Prefix sums would require extra storage
        // and lose small transients after a loud peak, so keep a small kernel.
        let radius = (0.003 * s.header.sample_rate as f32 * n as f32
            / s.waveform_frames.max(1) as f32)
            .round()
            .clamp(1.0, 10.0) as usize;
        for (i, strip) in scratch.iter_mut().enumerate() {
            let start = (i * n / count).saturating_sub(radius);
            let end = ((i + 1) * n / count + radius).min(n);
            let [low, mid, high] = s.bands.each_ref().map(|band| {
                band[start..end]
                    .iter()
                    .map(|v| {
                        let peak = v[0].abs().max(v[1].abs()).min(1000.0);
                        peak * peak
                    })
                    .sum::<f32>()
            });
            let total = (low + mid + high).max(1e-20);
            strip.values[2] = low / total;
            strip.values[3] = high / total;
        }
    }
    if count == width {
        out.extend_from_slice(scratch);
        return;
    }
    // Wide or high-DPI windows and startup previews can have more pixels
    // than source buckets. Interpolate between their centers, preserving the
    // exact extrema at each center instead of stretching broad rectangles.
    for x in 0..width {
        let at = ((x as f32 + 0.5) * count as f32 / width as f32 - 0.5).max(0.0);
        let a = scratch[at as usize].values;
        let b = scratch[(at as usize + 1).min(count - 1)].values;
        let t = at.fract();
        let mut values = std::array::from_fn(|i| a[i] + t * (b[i] - a[i]));
        let nearest = at.round() as usize;
        let center = ((nearest as f32 + 0.5) * width as f32 / count as f32) as usize;
        if x == center {
            values = scratch[nearest.min(count - 1)].values;
        }
        out.push(Strip::new(
            8,
            x as f32 / width as f32,
            (x + 1) as f32 / width as f32,
            0,
            values,
        ));
    }
}

fn levels(out: &mut Vec<Strip>, snap: &Snapshot) {
    let l = snap.levels;
    let values = [
        Some(l.peak_db),
        Some(l.rms_db),
        l.true_peak_db,
        l.momentary_lufs,
        l.short_term_lufs,
        l.integrated_lufs,
        Some(l.vu),
    ];
    for (i, db) in values.into_iter().enumerate() {
        if let Some(value) = db.filter(|v| v.is_finite()) {
            out.push(Strip::new(
                11,
                (i as f32 + 0.16) / 7.0,
                (i as f32 + 0.84) / 7.0,
                i as u32,
                [value, if l.clipped && i == 0 { 1.0 } else { 0.0 }, 0.0, 0.0],
            ));
        }
    }
}

#[derive(Default)]
pub(crate) struct Geometry {
    map: SpectrumMap,
    strips: Vec<Strip>,
    ribbon_buckets: Vec<Strip>,
    ranges: [Range<u32>; 6],
}

impl Geometry {
    #[cfg(test)]
    pub fn build(&mut self, layout: &Layout, view: &View, snapshot: Option<&Snapshot>) -> &[Strip] {
        self.build_modules(layout, view, [snapshot; 6])
    }

    pub fn build_modules(
        &mut self,
        layout: &Layout,
        view: &View,
        snapshots: [Option<&Snapshot>; 6],
    ) -> &[Strip] {
        let out = &mut self.strips;
        out.clear();
        for (id, rect) in layout.rects().into_iter().enumerate() {
            let start = out.len() as u32;
            if rect.visible() {
                let style = if id == 3 { view.stereo_style as u32 } else { 0 };
                out.push(Strip::new(id as u32, 0.0, 1.0, style, [0.0; 4]));
                if let Some(s) = snapshots[id] {
                    let width = (rect.width.ceil() as usize).min(MAX_WIDTH);
                    match id {
                        0 => self.map.build(out, s, view, width),
                        2 if view.ribbon => ribbon(out, &mut self.ribbon_buckets, s, width),
                        2 if view.multiband && !s.bands[0].is_empty() => {
                            for (i, lane) in s.bands.iter().enumerate() {
                                waveform(out, lane, width, i as u32 + 1);
                            }
                        }
                        2 => waveform(out, &s.waveform, width, 0),
                        3 if style != 0 => {
                            // Connect chronological pairs within this snapshot only.
                            let samples = &s.stereo[s.stereo.len().saturating_sub(MAX_POINTS)..];
                            let fit = stereo_fit(samples, view, false);
                            let count = samples.len().saturating_sub(1);
                            for (i, pair) in samples.windows(2).enumerate() {
                                let [[l, r], [next_l, next_r]] = [pair[0], pair[1]];
                                out.push(Strip::new(
                                    9,
                                    (i + 1) as f32 / count as f32,
                                    view.stereo_width,
                                    style,
                                    [l * fit, r * fit, next_l * fit, next_r * fit],
                                ));
                            }
                        }
                        3 => {
                            let fit = stereo_fit(&s.stereo, view, true);
                            for (i, p) in s.stereo.iter().take(MAX_POINTS).enumerate() {
                                let age = i as f32 / s.stereo.len() as f32;
                                out.push(Strip::new(
                                    9,
                                    0.0,
                                    view.stereo_width,
                                    0,
                                    [p[0] * fit, p[1] * fit, age, 0.0],
                                ));
                            }
                        }
                        4 => {
                            let count = s.scope.len().min(MAX_POINTS).saturating_sub(1);
                            for (i, p) in s.scope.windows(2).take(count).enumerate() {
                                out.push(Strip::new(
                                    10,
                                    i as f32 / count as f32,
                                    (i + 1) as f32 / count as f32,
                                    0,
                                    [p[0], p[1], 0.0, 0.0],
                                ));
                            }
                        }
                        5 => levels(out, s),
                        _ => {}
                    }
                }
            }
            self.ranges[id] = start..out.len() as u32;
        }
        debug_assert!(out.len() <= MAX_INSTANCES);
        out
    }

    pub fn ranges(&self) -> &[Range<u32>; 6] {
        &self.ranges
    }
}

// Fit the whole trace uniformly; preserve phase and leave room for the halo.
fn stereo_fit(samples: &[[f32; 2]], view: &View, diamond: bool) -> f32 {
    // Restore the original +3 dB strip magnification independently of Waveform.
    let magnification = if view.ribbon {
        10_f32.powf(3.0 / 20.0)
    } else {
        0.88
    };
    let limit = if view.ribbon { 0.96 } else { 0.88 };
    let extent = samples.iter().fold(limit / magnification, |peak, &[l, r]| {
        let x = (r - l).abs() * view.stereo_width;
        let y = (l + r).abs();
        peak.max(if diamond {
            (x + y) * 0.5
        } else {
            x.max(y) * 0.5
        })
    });
    limit / extent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_stereo_magnifies_quiet_traces_and_fits_peaks() {
        let view = View {
            ribbon: true,
            ..Default::default()
        };
        for diamond in [false, true] {
            let fit = stereo_fit(&[[0.4, 0.4]], &view, diamond);
            assert!((fit - 1.41254).abs() < 0.001);
            assert_eq!(stereo_fit(&[[1., 1.]], &view, diamond), 0.96);
        }
    }

    #[test]
    fn stereo_headroom_fits_high_gain_and_width_without_changing_phase() {
        let samples = [[1., 1.], [-1., 1.], [2., -0.5], [-0.25, 0.75]];
        let view = View {
            gain_db: 12.,
            stereo_width: 2.,
            ..Default::default()
        };
        for diamond in [false, true] {
            let fit = stereo_fit(&samples, &view, diamond);
            for [l, r] in samples {
                let x = (r - l).abs() * view.stereo_width;
                let y = (l + r).abs();
                let extent = if diamond { x + y } else { x.max(y) };
                assert!(extent * 0.5 * fit <= 0.881);
            }
        }
    }

    #[test]
    fn log_map_preserves_peak_and_excludes_dc() {
        let h = Header {
            sample_rate: 48000,
            fft_size: 4096,
            ..Default::default()
        };
        let mut map = SpectrumMap::default();
        map.configure(h, &View::default(), 64);
        let mut bins = vec![-120.0; 2049];
        bins[0] = 3.0;
        bins[1242] = -6.0;
        let peak = map
            .buckets
            .iter()
            .map(|b| b.sample(&bins))
            .fold(-120.0, f32::max);
        assert_eq!(peak, -6.0);
        map.configure(
            h,
            &View {
                scale: Scale::Linear,
                ..Default::default()
            },
            64,
        );
        assert_eq!(map.buckets[0].sample(&bins), 3.0);
    }

    #[test]
    fn impulse_survives_viewport_decimation() {
        let mut samples = vec![[0.0; 2]; 2048];
        samples[2022] = [-1.0, 1.5];
        let mut out = Vec::new();
        waveform(&mut out, &samples, 29, 0);
        assert_eq!(out.len(), 29);
        assert_eq!(out[28].values, [-1.0, 1.5, 0.0, 0.0]);
    }

    #[test]
    fn ribbon_preserves_full_signal_at_startup_and_across_widths() {
        let mut geometry = Geometry::default();
        let view = View {
            ribbon: true,
            multiband: true,
            ..Default::default()
        };
        let mut s = Snapshot::default();
        for width in [1, 19, 1080, 3840, MAX_WIDTH] {
            let layout = Layout {
                waveform: crate::Rect::new(0., 0., width as f32, 80.),
                ..Default::default()
            };
            s.waveform.clear();
            assert_eq!(geometry.build(&layout, &view, Some(&s)).len(), 1);
            s.waveform = vec![[0.; 2]; 57];
            s.waveform[24] = [-0.5, 1.2];
            // Missing bands during an initial preview still draw the signal.
            let data = &geometry.build(&layout, &view, Some(&s))[1..];
            assert_eq!(data.len(), width);
            assert!(data.iter().any(|strip| strip.values == [-0.5, 1.2, 0., 0.]));
            assert!(data.iter().all(|strip| strip.meta[3] == 0.));
        }
    }
}
