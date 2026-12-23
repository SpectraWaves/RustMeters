use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use wgpu::{
    Buffer, BufferUsages as Usage, CommandEncoder, Device, QuerySet, RenderPassTimestampWrites,
};

/// Only one asynchronous readback can be in flight. Skip samples under load
/// instead of waiting for the GPU or allocating new staging buffers.
pub struct Timestamps {
    queries: QuerySet,
    resolve: Buffer,
    read: Buffer,
    state: Arc<AtomicU8>,
    period: f64,
}

const AVAILABLE: u8 = 0;
const PENDING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

impl Timestamps {
    pub fn new(device: &Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame timestamps"),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("meters and controls"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buffer(Usage::QUERY_RESOLVE | Usage::COPY_SRC),
            read: buffer(Usage::MAP_READ | Usage::COPY_DST),
            state: Arc::new(AtomicU8::new(AVAILABLE)),
            period: queue.get_timestamp_period() as f64,
        })
    }

    pub fn collect_ms(&self) -> Option<f32> {
        match self.state.load(Ordering::Acquire) {
            READY => {
                let value = self.read.slice(..).get_mapped_range().ok().map(|bytes| {
                    let start = u64::from_ne_bytes(bytes[..8].try_into().unwrap());
                    let stop = u64::from_ne_bytes(bytes[8..].try_into().unwrap());
                    (stop.wrapping_sub(start) as f64 * self.period * 1e-6) as f32
                });
                self.read.unmap();
                self.state.store(AVAILABLE, Ordering::Release);
                value
            }
            FAILED => {
                self.state.store(AVAILABLE, Ordering::Release);
                None
            }
            _ => None,
        }
    }

    pub fn available(&self) -> bool {
        self.state.load(Ordering::Acquire) == AVAILABLE
    }

    pub fn writes(&self) -> RenderPassTimestampWrites<'_> {
        RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        }
    }

    pub fn resolve(&self, encoder: &mut CommandEncoder) {
        encoder.resolve_query_set(&self.queries, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, 16);
    }

    pub fn after_submit(&self) {
        let state = self.state.clone();
        state.store(PENDING, Ordering::Release);
        self.read
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                state.store(
                    if result.is_ok() { READY } else { FAILED },
                    Ordering::Release,
                );
            });
    }
}
