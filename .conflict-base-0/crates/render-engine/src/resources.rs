use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroup, Buffer, Device, RenderPipeline};

use crate::{
    geometry::{MAX_INSTANCES, Strip},
    history::History,
};

const SHADER: &str = concat!(
    include_str!("../shaders/common.wgsl"),
    "\n",
    include_str!("../shaders/grid.wgsl"),
    "\n",
    include_str!("../shaders/spectrum.wgsl"),
    "\n",
    include_str!("../shaders/spectrogram.wgsl"),
    "\n",
    include_str!("../shaders/waveform.wgsl"),
    "\n",
    include_str!("../shaders/vectorscope.wgsl"),
);

/// Keep each member at a vec4 boundary, as in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Ring {
    pub head: u32,
    pub valid: u32,
    pub capacity: u32,
    pub visible: f32,
}

#[repr(C, align(16))]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Params {
    pub size: [[f32; 4]; 6],
    pub axis: [f32; 4],
    pub db: [f32; 4],
    pub ring: Ring,
    pub tile: [u32; 4],
    pub options: [u32; 4],
    pub lut: [[f32; 4]; 6],
}

pub(crate) struct Resources {
    pub uniforms: Buffer,
    pub strips: Buffer,
    pub pipeline: RenderPipeline,
    pub group: BindGroup,
    pub srgb: bool,
}

impl Resources {
    pub fn new(device: &Device, format: wgpu::TextureFormat, history: &History) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Audio meter shaders"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Audio meters"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Strip>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Meter display controls"),
            size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let strips = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Meter strips"),
            size: (size_of::<Strip>() * MAX_INSTANCES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = bind(device, &pipeline, &uniforms, history);
        Self {
            pipeline,
            group,
            uniforms,
            strips,
            srgb: format.is_srgb(),
        }
    }

    pub fn rebind(&mut self, device: &Device, history: &History) {
        self.group = bind(device, &self.pipeline, &self.uniforms, history);
    }
}

fn bind(
    device: &Device,
    pipeline: &RenderPipeline,
    uniforms: &Buffer,
    history: &History,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Meter resources"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&history.view()),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu_struct_layouts() {
        assert_eq!(size_of::<Params>(), 17 * 16);
        assert_eq!(align_of::<Params>(), 16);
        assert_eq!(std::mem::offset_of!(Params, lut), 11 * 16);
        assert_eq!(size_of::<Strip>(), 32);
    }
}
