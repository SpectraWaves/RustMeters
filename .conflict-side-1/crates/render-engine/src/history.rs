use analysis_engine::{Column, Header};
use half::f16;

use crate::{View, resources::Ring};

const BUDGET: u32 = 32 * 1024 * 1024;
const GAP: u16 = f16::MAX.to_bits();
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// An analysis column occupies one or more physical rows. Tiling over rows
/// also accommodates the 8193-bin transform on devices limited to 8192.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    width: u32,
    rows: u32,
    per_layer: u32,
    layers: u32,
}

impl Shape {
    fn plan(bins: u32, requested: u32, limit: u32, layer_limit: u32) -> Self {
        let rows = bins.div_ceil(limit);
        let width = bins.div_ceil(rows);
        let max_rows = limit / rows;
        let max_cols = (BUDGET / (2 * width * rows)).min(max_rows.saturating_mul(layer_limit));
        let count = requested
            .min(max_cols)
            .max(1)
            .next_power_of_two()
            .min(max_cols);
        let layers = count.div_ceil(max_rows);
        let per_layer = count.div_ceil(layers).min(max_cols / layers);
        Self {
            width,
            rows,
            per_layer,
            layers,
        }
    }

    fn capacity(self) -> u32 {
        self.per_layer * self.layers
    }

    fn origin(self, head: u32) -> wgpu::Origin3d {
        wgpu::Origin3d {
            x: 0,
            y: (head % self.per_layer) * self.rows,
            z: head / self.per_layer,
        }
    }

    fn extent(self) -> wgpu::Extent3d {
        wgpu::Extent3d {
            width: self.width,
            height: self.per_layer * self.rows,
            depth_or_array_layers: self.layers,
        }
    }

    fn bytes(self) -> u64 {
        u64::from(self.capacity() * self.width * self.rows * 2)
    }
}

pub(crate) fn compatible(a: Header, b: Header) -> bool {
    a.epoch == b.epoch
        && a.sample_rate == b.sample_rate
        && a.fft_size == b.fft_size
        && a.hop_size == b.hop_size
        && a.channel == b.channel
        && a.window == b.window
}

fn slots(header: Header, seconds: f32) -> u32 {
    (header.sample_rate as f32 * seconds / header.hop_size as f32).ceil() as u32
}

fn missing(old: Header, next: Header) -> u64 {
    let seq = next.sequence.wrapping_sub(old.sequence).saturating_sub(1);
    let dt = next.center_sample.wrapping_sub(old.center_sample);
    let hop = next.hop_size as u64;
    let elapsed = dt.saturating_add(hop / 2) / hop;
    seq.max(elapsed.saturating_sub(1))
        .max(u64::from(next.gap || next.generation != old.generation))
}

pub(crate) struct History {
    texture: wgpu::Texture,
    shape: Shape,
    staging: Vec<u16>,
    gap_marker: Vec<u16>,
    head: u32,
    valid: u32,
    pub last: Option<Header>,
    pub gaps: u64,
    pub uploaded: u64,
}

impl History {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::allocate(device, Shape::plan(1, 1, 1, 1))
    }

    fn allocate(device: &wgpu::Device, shape: Shape) -> Self {
        // R16Float sampling via textureLoad is guaranteed in WebGPU.
        // No sampler or floating-point filtering feature is required.
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        debug_assert!(
            FORMAT
                .guaranteed_format_features(device.features())
                .allowed_usages
                .contains(usage)
        );
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("STFT history (dBFS)"),
            size: shape.extent(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
        });
        Self {
            texture,
            shape,
            staging: vec![0; (shape.width * shape.rows) as usize],
            gap_marker: vec![GAP; (shape.per_layer * shape.rows) as usize],
            head: 0,
            valid: 0,
            last: None,
            gaps: 0,
            uploaded: 0,
        }
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.valid = 0;
        self.last = None;
    }

    fn write(&mut self, queue: &wgpu::Queue, columns: u32, gap: bool) {
        let shape = self.shape;
        let (data, width) = if gap {
            (&self.gap_marker, 1)
        } else {
            (&self.staging, shape.width)
        };
        let height = shape.rows * columns;
        let texels = width * height;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: shape.origin(self.head),
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&data[..texels as usize]),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 2),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.uploaded += u64::from(texels * 2);
        self.head = (self.head + columns) % shape.capacity();
        self.valid = (self.valid + columns).min(shape.capacity());
    }

    /// Returns true only when the GPU binding must be rebuilt.
    pub fn push(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &View,
        column: &Column,
    ) -> bool {
        let h = column.header;
        if h.sample_rate <= 40
            || h.hop_size == 0
            || h.hop_size > h.fft_size
            || !(1024..=16384).contains(&h.fft_size)
            || column.db.len() != h.fft_size / 2 + 1
        {
            return false;
        }
        let limits = device.limits();
        let shape = Shape::plan(
            column.db.len() as u32,
            slots(h, view.history_secs),
            limits.max_texture_dimension_2d,
            limits.max_texture_array_layers,
        );
        let replace = shape.width != self.shape.width
            || shape.rows != self.shape.rows
            || shape.capacity() > self.shape.capacity();
        if replace {
            let mut next = Self::allocate(device, shape);
            next.gaps = self.gaps;
            next.uploaded = self.uploaded;
            *self = next;
        }
        if let Some(last) = self.last {
            if !compatible(last, h) {
                self.clear();
            } else if last.sequence == h.sequence && last.generation == h.generation {
                return replace;
            } else {
                let mut count = missing(last, h).min(u64::from(self.shape.capacity() - 1)) as u32;
                if count != 0 {
                    self.gaps += 1;
                    // Mark missing columns in the DC texel, never interpolate
                    // across a gap. One upload per contiguous run per layer.
                    while count != 0 {
                        let run =
                            count.min(self.shape.per_layer - self.head % self.shape.per_layer);
                        self.write(queue, run, true);
                        count -= run;
                    }
                }
            }
        }
        for (dst, &db) in self.staging.iter_mut().zip(&column.db) {
            *dst = f16::from_f32(if db.is_finite() {
                db.clamp(-512.0, 512.0)
            } else {
                -512.0
            })
            .to_bits();
        }
        self.write(queue, 1, false);
        self.last = Some(h);
        replace
    }

    pub fn ring(&self, view: &View) -> Ring {
        let visible = self.last.map_or(0.0, |h| {
            self.seconds(view) * h.sample_rate as f32 / h.hop_size as f32
        });
        Ring {
            head: self.head,
            valid: self.valid,
            capacity: self.shape.capacity(),
            visible: visible.min(self.shape.capacity() as f32),
        }
    }

    pub fn tile(&self) -> [u32; 4] {
        [self.shape.width, self.shape.rows, self.shape.per_layer, 0]
    }

    pub fn bytes(&self) -> u64 {
        self.shape.bytes()
    }

    pub fn seconds(&self, view: &View) -> f32 {
        self.last.map_or(0.0, |h| {
            let maximum = self.shape.capacity() as f32 * h.hop_size as f32 / h.sample_rate as f32;
            maximum.min(view.history_secs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fit_device_and_memory_budget() {
        for limit in [2048, 8192, 16384] {
            for bins in [513, 1025, 2049, 4097, 8193] {
                for requested in [1, 469, 8193, 45000] {
                    let shape = Shape::plan(bins, requested, limit, 256);
                    assert!(shape.bytes() <= BUDGET.into());
                    assert!(shape.width * shape.rows >= bins);
                    assert!(shape.width <= limit && shape.extent().height <= limit);
                    assert!(shape.layers <= 256);
                    let end = shape.origin(shape.capacity() - 1);
                    assert_eq!(end.z + 1, shape.layers);
                    assert_eq!(end.y + shape.rows, shape.extent().height);
                }
            }
        }
        let shape = Shape::plan(2049, 469, 8192, 256);
        assert_eq!(shape.capacity(), 512);
        assert_eq!(shape.bytes(), 2049 * 512 * 2);
    }

    #[test]
    fn gaps_follow_sample_time_and_sequence_wrap() {
        let old = Header {
            sequence: u64::MAX,
            center_sample: 1024,
            hop_size: 1024,
            ..Default::default()
        };
        let mut next = Header {
            sequence: 0,
            center_sample: 2048,
            ..old
        };
        assert_eq!(missing(old, next), 0);
        next.gap = true;
        assert_eq!(missing(old, next), 1);
        next.center_sample += 8 * 1024;
        assert_eq!(missing(old, next), 8);
        next.sequence = 12;
        assert_eq!(missing(old, next), 12);
    }
}
