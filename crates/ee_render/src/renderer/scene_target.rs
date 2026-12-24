//! The 3D scene at a resolution of its own (the render resolution under 100 % where the frame has the display's
//! pixels): its colour and depth, and the draw that puts it into the frame. The interface stays at the frame's.

use wgpu::util::DeviceExt;

use super::targets::DEPTH_FORMAT;

/// The scene's textures. They cover the whole frame, so that every draw places itself in them as in the frame.
pub(super) struct SceneTarget {
    pub color: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub texels: (u32, u32),
}

/// The scene drawn over the frame: enlarged with linear filtering, where the frame's depth is not 0 (the interface's
/// panels, which the scene stays behind).
pub(super) struct ScenePass {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

const SHADER: &str = r#"
@group(0) @binding(0) var<uniform> drawn: vec4f;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
struct V { @builtin(position) position: vec4f, @location(0) uv: vec2f };
@vertex fn vertex_main(@builtin(vertex_index) i: u32) -> V {
    let corner = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var o: V;
    o.position = vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
    o.uv = corner;
    return o;
}
@fragment fn fragment_main(v: V) -> @location(0) vec4f {
    return textureSampleLevel(scene, linear_sampler, clamp(v.uv, drawn.xy, drawn.zw), 0.0);
}
"#;

/// The texture coordinates between the centres of the outermost texels of `drawn` (x, y, width, height): what is
/// sampled in between has no share of a texel beside them.
fn sampled(drawn: [u32; 4], texels: (u32, u32)) -> [f32; 4] {
    let [x, y, width, height] = drawn.map(|v| v as f32);
    let (w, h) = (texels.0 as f32, texels.1 as f32);
    [(x + 0.5) / w, (y + 0.5) / h, (x + width - 0.5) / w, (y + height - 0.5) / h]
}

impl ScenePass {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> ScenePass {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        ScenePass { pipeline, sampler }
    }

    /// Draws `scene` into `frame`'s texels `to`; `drawn` are the scene's own texels of the same view.
    pub(super) fn draw(
        &self,
        scene: &SceneTarget,
        drawn: [u32; 4],
        frame: &super::targets::FrameTargets<'_>,
        to: [u32; 4],
    ) {
        let bytes: Vec<u8> = sampled(drawn, scene.texels).into_iter().flat_map(f32::to_le_bytes).collect();
        let uniform = frame.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene"),
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&scene.color) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        frame.draw(|pass| {
            let [x, y, width, height] = to;
            pass.set_scissor_rect(x, y, width, height);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::sampled;

    #[test]
    fn the_scene_is_sampled_inside_what_was_drawn() {
        assert_eq!(sampled([0, 0, 4, 2], (4, 2)), [0.125, 0.25, 0.875, 0.75]);
        assert_eq!(sampled([1, 1, 2, 1], (4, 4)), [0.375, 0.375, 0.625, 0.375]);
    }
}
