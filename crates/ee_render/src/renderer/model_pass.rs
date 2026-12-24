//! The models pass (R3.4) on the device: each mesh's frames and indices uploaded once ([`super::models::MeshTable`]),
//! the pieces and their states in two storage lists per flush, and one instanced draw per run of like pieces.
//!
//! The arithmetic is Direct3D 7's fixed-function lighting as the classic got it: the frame blended on the GPU (the
//! classic's `CopyAndSmooth*`: positions and normals between the two frames, colour and texture coordinate from the
//! current one), the vertex lit by the ambient times the material's ambient colour plus each directional light times
//! its diffuse colour and N.L (the material's colours, or the vertex's with GE's colour source 1), clamped; unlit, the
//! vertex colour alone; the texture modulating colour and alpha; the alpha test; the linear vertex fog over the
//! camera's depth; Direct3D 7's pixel centres. The pipeline holds the blending, the depth test and write and the
//! culling; the viewport the depth range.
//!
//! A run whose every pixel has alpha 1 ([`super::models::ModelPiece::replaces`]) is drawn in its place in the order by a
//! pipeline that neither blends nor discards, with the same picture. A GPU can then reject its hidden pixels before
//! shading them, and one that draws in tiles shades only what no later opaque run covers.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::gestate::{BlendFactor, CompareFunction, CullMode};
use rustc_hash::FxHashMap;
use wgpu::util::DeviceExt;

use super::commands::FramePass;
use super::models::{
    frame_uniforms, piece_words, runs_for, state_words, AddressMode, Blend, MeshId, MeshTable, ModelDraws, ModelPiece,
    OpaqueMedia, VERTEX_BYTES,
};
use super::pipelines::Pipelines;
use super::sky::scaled_viewport;
use super::targets::{FrameTargets, DEPTH_FORMAT};
use super::terrain::TerrainSampler;
use super::textures::{TextureId, TextureLibrary};
use super::upload::UploadBuffer;

const SHADER: &str = r#"
struct Frame { camera_inverse: mat4x4<f32>, camera_to_clip: mat4x4<f32>, pixel: vec4<f32> };
struct Piece { world: mat4x4<f32>, diffuse: vec4<f32>, ambient: vec4<f32>, specular: vec4<f32>, misc: vec4<u32> };
struct Light { diffuse: vec4<f32>, specular: vec4<f32>, to_light: vec4<f32> };
struct State {
    ambient: vec4<f32>,    // rgb, lit
    fog: vec4<f32>,        // start, end, on
    fog_color: vec4<f32>,
    modes: vec4<u32>,      // vertex colour | color_key<<1 | specular<<2, light count, alpha test code, alpha reference (bits)
    lights: array<Light, 8>,
};
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<storage, read> pieces: array<Piece>;
@group(0) @binding(2) var<storage, read> states: array<State>;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

struct In {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: u32,
    @location(3) uv: vec2<f32>,
    @location(4) next_position: vec3<f32>,
    @location(5) next_normal: vec3<f32>,
};

struct Out {
    // invariant: a mesh drawn opaque and drawn blended again passes the depth test at its own depth
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) fog: f32,
    @location(3) specular: vec3<f32>,
    // what the pixels need of the piece and its state: the fragment stage reads no buffer
    @location(4) @interpolate(flat) fog_color: vec3<f32>,
    @location(5) @interpolate(flat) lod_bias: f32,
    @location(6) @interpolate(flat) alpha_reference: f32,
    @location(7) @interpolate(flat) flags: u32, // the piece's stage flags | the state's modes.x << 8 | alpha test code << 16
};

@vertex
fn vs(v: In, @builtin(instance_index) instance: u32) -> Out {
    let p = pieces[instance];
    // a pointer: only the fields used are read, not the state's 448 bytes
    let s = &states[p.misc.y];
    let fraction = bitcast<f32>(p.misc.x);
    var position = v.position;
    var normal = v.normal;
    if (fraction != 0.0) {
        let inverse = 1.0 - fraction;
        position = v.next_position * fraction + v.position * inverse;
        normal = v.normal * inverse + v.next_normal * fraction;
    }
    let world = p.world * vec4<f32>(position, 1.0);
    let camera = f.camera_inverse * world;
    var clip = f.camera_to_clip * vec4<f32>(camera.xyz, 1.0);
    clip.x = clip.x + f.pixel.x * clip.w;
    clip.y = clip.y - f.pixel.y * clip.w;
    // the ARGB dword's bytes are B, G, R, A
    let col = unpack4x8unorm(v.color).zyxw;
    var color = col;
    var spec = vec3<f32>(0.0);
    if (s.ambient.w != 0.0) {
        let n = normalize((p.world * vec4<f32>(normal, 0.0)).xyz);
        let from_vertex = (s.modes.x & 1u) != 0u;
        let spec_on = ((s.modes.x >> 2u) & 1u) != 0u;
        let n_cam = normalize((f.camera_inverse * vec4<f32>(n, 0.0)).xyz);
        let md = select(p.diffuse, col, from_vertex);
        let ma = select(p.ambient.rgb, col.rgb, from_vertex);
        var acc = ma * s.ambient.rgb;
        var sacc = vec3<f32>(0.0);
        for (var i = 0u; i < min(s.modes.y, 8u); i = i + 1u) {
            let l = &s.lights[i];
            let dir = normalize(l.to_light.xyz);
            let ndl = dot(n, dir);
            acc = acc + md.rgb * l.diffuse.rgb * max(ndl, 0.0);
            if (spec_on && ndl > 0.0) {
                let dir_cam = normalize((f.camera_inverse * vec4<f32>(dir, 0.0)).xyz);
                let h = normalize(dir_cam + vec3<f32>(0.0, -1.0, 0.0));
                let ndh = max(dot(n_cam, h), 0.0);
                let shine = select(1.0, pow(ndh, p.specular.w), p.specular.w > 0.0);
                sacc = sacc + p.specular.rgb * l.specular.rgb * shine;
            }
        }
        color = vec4<f32>(clamp(acc, vec3<f32>(0.0), vec3<f32>(1.0)), md.a);
        spec = clamp(sacc, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    var out: Out;
    out.position = clip;
    out.color = color;
    out.uv = v.uv;
    out.fog_color = s.fog_color.rgb;
    out.lod_bias = bitcast<f32>(p.misc.z);
    out.alpha_reference = bitcast<f32>(s.modes.w);
    out.flags = p.misc.w | (s.modes.x << 8u) | (s.modes.z << 16u);
    out.specular = spec;
    out.fog = 1.0;
    if (s.fog.z != 0.0) {
        out.fog = clamp((s.fog.y - camera.y) / max(s.fog.y - s.fog.x, 1e-6), 0.0, 1.0);
    }
    return out;
}

fn passes(func: u32, a: f32, r: f32) -> bool {
    switch func {
        case 1u: { return false; }
        case 2u: { return a < r; }
        case 3u: { return a == r; }
        case 4u: { return a <= r; }
        case 5u: { return a > r; }
        case 6u: { return a != r; }
        case 7u: { return a >= r; }
        default: { return true; }
    }
}

// the texel combined with the colour, the specular added, fogged
fn shaded(in: Out, t: vec3<f32>) -> vec3<f32> {
    let color_mode = in.flags & 3u;
    var rgb = t * in.color.rgb;
    if (color_mode == 1u) {
        rgb = in.color.rgb;
    } else if (color_mode == 2u) {
        rgb = t;
    }
    if ((in.flags & 0x400u) != 0u) {
        rgb = min(rgb + in.specular, vec3<f32>(1.0));
    }
    return mix(in.fog_color, rgb, in.fog);
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let t = textureSampleBias(tex, smp, in.uv, in.lod_bias);
    let alpha_mode = (in.flags >> 2u) & 3u;
    var a = t.a * in.color.a;
    if (alpha_mode == 1u) {
        a = in.color.a;
    } else if (alpha_mode == 2u) {
        a = t.a;
    }
    // a textured piece under the colour key
    if ((in.flags & 0x210u) == 0x210u && t.a == 0.0) {
        discard;
    }
    let alpha_test = in.flags >> 16u;
    if (alpha_test != 0u && !passes(alpha_test, round(a * 255.0), in.alpha_reference)) {
        discard;
    }
    return vec4<f32>(shaded(in, t.rgb), a);
}

// a run whose alpha is 1 everywhere: no `discard`, no alpha worked out
@fragment
fn fs_opaque(in: Out) -> @location(0) vec4<f32> {
    let t = textureSampleBias(tex, smp, in.uv, in.lod_bias);
    return vec4<f32>(shaded(in, t.rgb), 1.0);
}
"#;

/// A mesh on the device: every frame's vertices, every level of detail's indices.
struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    vertex_count: u32,
    /// every vertex colour is fully opaque
    opaque_colors: bool,
}

/// What a pipeline holds: the target's format, the blending (None: it replaces what is there and discards nothing),
/// the depth test and write, the culling.
type PipelineKey = (wgpu::TextureFormat, Option<Blend>, Option<CompareFunction>, bool, CullMode);

/// The states a match is known to draw models with: blending (none: opaque), depth test, depth write, culling. From the
/// pictures of tools/render_compare.py and two late games.
const KNOWN_STATES: [(Option<Blend>, CompareFunction, bool, CullMode); 8] = [
    // units, buildings and objects
    (None, CompareFunction::LessEqual, true, CullMode::Cw),
    (Some(Blend::Alpha), CompareFunction::LessEqual, true, CullMode::Cw),
    (Some(Blend::Alpha), CompareFunction::LessEqual, true, CullMode::None),
    // see-through ones, shadows and effects
    (Some(Blend::Alpha), CompareFunction::LessEqual, false, CullMode::Cw),
    (Some(Blend::Alpha), CompareFunction::LessEqual, false, CullMode::None),
    (Some(Blend::Add), CompareFunction::LessEqual, false, CullMode::None),
    (None, CompareFunction::LessEqual, false, CullMode::None),
    // selection rings and placement ghosts
    (Some(Blend::Alpha), CompareFunction::Less, false, CullMode::None),
];

/// The factor as wgpu's.
fn blend_factor(factor: BlendFactor) -> wgpu::BlendFactor {
    use wgpu::BlendFactor as F;
    match factor {
        BlendFactor::Zero => F::Zero,
        BlendFactor::One => F::One,
        BlendFactor::SrcColor => F::Src,
        BlendFactor::InvSrcColor => F::OneMinusSrc,
        BlendFactor::SrcAlpha => F::SrcAlpha,
        BlendFactor::InvSrcAlpha => F::OneMinusSrcAlpha,
        BlendFactor::DestAlpha => F::DstAlpha,
        BlendFactor::InvDestAlpha => F::OneMinusDstAlpha,
        BlendFactor::DestColor => F::Dst,
        BlendFactor::InvDestColor => F::OneMinusDst,
        BlendFactor::SrcAlphaSat => F::SrcAlphaSaturated,
        BlendFactor::BothSrcAlpha | BlendFactor::BothInvSrcAlpha => F::One,
    }
}

/// The blending's factors (source, destination).
pub fn blend_factors(blend: Blend) -> (wgpu::BlendFactor, wgpu::BlendFactor) {
    match blend {
        Blend::Alpha => (wgpu::BlendFactor::SrcAlpha, wgpu::BlendFactor::OneMinusSrcAlpha),
        Blend::Add => (wgpu::BlendFactor::One, wgpu::BlendFactor::One),
        Blend::Other(source, destination) => (blend_factor(source), blend_factor(destination)),
    }
}

/// A comparison as wgpu's.
pub fn compare_function(c: CompareFunction) -> wgpu::CompareFunction {
    use wgpu::CompareFunction as C;
    match c {
        CompareFunction::Never => C::Never,
        CompareFunction::Less => C::Less,
        CompareFunction::LessEqual => C::LessEqual,
        CompareFunction::Equal => C::Equal,
        CompareFunction::NotEqual => C::NotEqual,
        CompareFunction::GreaterEqual => C::GreaterEqual,
        CompareFunction::Greater => C::Greater,
        CompareFunction::Always => C::Always,
    }
}

/// GE's culling as the faces wgpu culls (the classic's winding: counter-clockwise front, clockwise culling
/// the back).
pub fn cull_face(culling: CullMode) -> Option<wgpu::Face> {
    match culling {
        CullMode::Cw => Some(wgpu::Face::Back),
        CullMode::Ccw => Some(wgpu::Face::Front),
        CullMode::None => None,
    }
}

/// Model uploads for a single frame. Staging growths count non-empty CPU byte buffers
/// requiring capacity, including their first allocation. GPU bytes exclude textures.
#[derive(Default, Clone, Copy)]
pub struct UploadStats {
    pub bytes: u64,
    pub staging_growths: u64,
    pub gpu_buffer_creations: u64,
    pub mesh_uploads: u64,
    /// the frame's instanced draws and their pieces, and those of them drawn opaque
    pub draws: u64,
    pub pieces: u64,
    pub opaque_draws: u64,
    pub opaque_pieces: u64,
    pub resident_meshes: usize,
    pub resident_bytes: u64,
}

/// Encode one storage array without an intermediate vector of words. Return whether
/// this flush needed more CPU staging capacity than the previous high-water mark.
fn pack_words<T, const N: usize>(dest: &mut Vec<u8>, rows: &[T], words: fn(&T) -> [u32; N]) -> bool {
    dest.clear();
    let required = rows.len() * std::mem::size_of::<[u32; N]>();
    let grow = required > dest.capacity();
    dest.reserve(required);
    for row in rows {
        dest.extend_from_slice(words(row).map(u32::to_le_bytes).as_flattened());
    }
    grow
}

/// What a material's bind group is made of: its texture, its addressing and the sampler's filters. The group stays right
/// as long as the key does: a texture's pixels never change, and the id of one that went never names another.
type MaterialKey = (Option<TextureId>, AddressMode, (bool, u16));

/// A material on the device.
struct Material {
    group: wgpu::BindGroup,
    /// every texel is fully opaque
    opaque: bool,
    /// the frame that drew with it last
    used: u64,
}

/// The materials drawn lately, so that a frame makes no bind group that the last one had.
#[derive(Default)]
struct Materials {
    made: FxHashMap<MaterialKey, Material>,
    frame: u64,
}

impl Materials {
    /// The frames between two looks for materials to drop, and those that keep an unused one (a texture that went stays
    /// on the device while its material is here).
    const LOOK: u64 = 64;
    const KEPT: u64 = 256;

    fn begin_frame(&mut self) {
        self.frame += 1;
        if self.frame.is_multiple_of(Self::LOOK) {
            let frame = self.frame;
            self.made.retain(|_, material| material.used + Self::KEPT > frame);
        }
    }

    /// Whether `key` is made; it is then in use this frame.
    fn use_made(&mut self, key: &MaterialKey) -> bool {
        let frame = self.frame;
        self.made.get_mut(key).map(|material| material.used = frame).is_some()
    }
}

/// Models ready to draw in the frame's pass: everything on the device, the draw calls of their runs.
pub(super) struct PreparedModels<'a> {
    frame: wgpu::BindGroup,
    viewport: [f32; 4],
    pipelines: Vec<wgpu::RenderPipeline>,
    runs: Vec<PreparedRun<'a>>,
    /// each range of pieces that was asked for, by its first piece, and its runs
    ranges: Vec<(usize, Range<usize>)>,
}

/// One instanced draw.
struct PreparedRun<'a> {
    /// the pieces it draws, as instances
    pieces: Range<u32>,
    /// an index into the pipelines
    pipeline: usize,
    material: &'a wgpu::BindGroup,
    depth_range: (f32, f32),
    mesh: &'a GpuMesh,
    /// the current frame's vertices and the next one's
    vertices: [u64; 2],
    index_range: Range<u32>,
    base_vertex: i32,
}

/// Sets `last` to `value`; whether that is another one.
fn changes<T: PartialEq>(last: &mut Option<T>, value: T) -> bool {
    let changed = last.as_ref() != Some(&value);
    *last = Some(value);
    changed
}

impl PreparedModels<'_> {
    /// Draws the pieces of `range` (one that was prepared) in their order; the number of draw calls. What the last run
    /// set and the next one keeps is not set again: each command is checked and encoded for the device.
    pub(super) fn draw(&self, pass: &mut FramePass, range: &Range<usize>) -> u64 {
        let Ok(at) = self.ranges.binary_search_by_key(&range.start, |(first, _)| *first) else { return 0 };
        let runs = &self.runs[self.ranges[at].1.clone()];
        let [x, y, w, h] = self.viewport;
        pass.set_bind_group(0, &self.frame, &[]);
        let (mut depth, mut pipeline, mut material, mut indices) = (None, None, None, None);
        let mut vertices = [None; 2];
        for run in runs {
            if changes(&mut depth, run.depth_range) {
                let (near, far) = run.depth_range;
                pass.set_viewport(x, y, w, h, near.clamp(0.0, 1.0), far.clamp(0.0, 1.0));
            }
            if changes(&mut pipeline, run.pipeline) {
                pass.set_pipeline(&self.pipelines[run.pipeline]);
            }
            if changes(&mut material, std::ptr::from_ref(run.material)) {
                pass.set_bind_group(1, run.material, &[]);
            }
            let mesh = std::ptr::from_ref(run.mesh);
            for (slot, (last, &offset)) in (0..).zip(vertices.iter_mut().zip(&run.vertices)) {
                if changes(last, (mesh, offset)) {
                    pass.set_vertex_buffer(slot, run.mesh.vertices.slice(offset..));
                }
            }
            if changes(&mut indices, mesh) {
                pass.set_index_buffer(run.mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
            }
            pass.draw_indexed(run.index_range.clone(), run.base_vertex, run.pieces.clone());
        }
        runs.len() as u64
    }
}

/// The models pass: its pipelines, layouts, samplers, the meshes on the device.
pub struct ModelPass {
    uploads: UploadStats,
    frame_gpu: UploadBuffer,
    pieces_gpu: UploadBuffer,
    states_gpu: UploadBuffer,
    // The queue copies these bytes before returning from write_buffer.
    piece_bytes: Vec<u8>,
    state_bytes: Vec<u8>,
    pipelines: Pipelines<PipelineKey>,
    layout: Option<(wgpu::BindGroupLayout, wgpu::BindGroupLayout, wgpu::PipelineLayout, wgpu::ShaderModule)>,
    samplers: HashMap<(bool, u16, AddressMode), wgpu::Sampler>,
    meshes: FxHashMap<MeshId, GpuMesh>,
    materials: Materials,
    white: Option<wgpu::TextureView>,
}

impl Default for ModelPass {
    fn default() -> ModelPass {
        ModelPass {
            uploads: UploadStats::default(),
            frame_gpu: UploadBuffer::new("renderer models frame", wgpu::BufferUsages::UNIFORM),
            pieces_gpu: UploadBuffer::new("renderer models pieces", wgpu::BufferUsages::STORAGE),
            states_gpu: UploadBuffer::new("renderer models states", wgpu::BufferUsages::STORAGE),
            piece_bytes: Vec::new(),
            state_bytes: Vec::new(),
            pipelines: Pipelines::default(),
            layout: None,
            samplers: HashMap::new(),
            meshes: FxHashMap::default(),
            materials: Materials::default(),
            white: None,
        }
    }
}

impl ModelPass {
    pub(super) fn begin_frame(&mut self) {
        self.uploads = UploadStats::default();
        self.materials.begin_frame();
    }

    pub(super) fn upload_stats(&self) -> UploadStats {
        UploadStats {
            resident_meshes: self.meshes.len(),
            resident_bytes: self.meshes.values().map(|m| m.vertices.size() + m.indices.size()).sum(),
            ..self.uploads
        }
    }

    fn layout(
        &mut self,
        device: &wgpu::Device,
    ) -> &(wgpu::BindGroupLayout, wgpu::BindGroupLayout, wgpu::PipelineLayout, wgpu::ShaderModule) {
        self.layout.get_or_insert_with(|| {
            let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
            let (vertex, fragment) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT);
            let storage = wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            };
            let frame = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("renderer models frame"),
                entries: &[
                    entry(
                        0,
                        vertex,
                        wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                    ),
                    entry(1, vertex, storage),
                    entry(2, vertex, storage),
                ],
            });
            let material = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("renderer models material"),
                entries: &[
                    entry(
                        0,
                        fragment,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                    ),
                    entry(1, fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                ],
            });
            let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("renderer models"),
                bind_group_layouts: &[&frame, &material],
                push_constant_ranges: &[],
            });
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("renderer models"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            (frame, material, pipeline, module)
        })
    }

    fn pipeline(&mut self, device: &wgpu::Device, key: PipelineKey) -> wgpu::RenderPipeline {
        self.layout(device);
        let (_, _, layout, module) = self.layout.as_ref().expect("the layout");
        self.pipelines.for_draw("models", key, |key| Self::make_pipeline(device, layout, module, key))
    }

    /// Makes the pipelines a match is known to use; how many.
    pub(super) fn prepare_pipelines(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> usize {
        self.layout(device);
        let (_, _, layout, module) = self.layout.as_ref().expect("the layout");
        let keys = KNOWN_STATES.map(|(blend, test, write, cull)| (format, blend, Some(test), write, cull));
        self.pipelines.prepare(keys, |key| Self::make_pipeline(device, layout, module, key))
    }

    fn make_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        (format, blend, test, write, culling): PipelineKey,
    ) -> wgpu::RenderPipeline {
        let blending = blend.map(|blend| {
            let (src_factor, dst_factor) = blend_factors(blend);
            // Direct3D 7 blends alpha with the colour's factors
            let component = wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
            wgpu::BlendState { color: component, alpha: component }
        });
        let current = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 24, shader_location: 2 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 28, shader_location: 3 },
        ];
        let next = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 4 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 5 },
        ];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("renderer models"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: VERTEX_BYTES,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &current,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: VERTEX_BYTES,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &next,
                    },
                ],
            },
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: cull_face(culling),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: write,
                depth_compare: test.map_or(wgpu::CompareFunction::Always, compare_function),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(if blend.is_some() { "fs" } else { "fs_opaque" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: blending,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        })
    }

    fn sampler(&mut self, device: &wgpu::Device, s: TerrainSampler, mode: AddressMode) -> wgpu::Sampler {
        self.samplers
            .entry((s.mip_linear, s.anisotropy, mode))
            .or_insert_with(|| {
                let linear = s.mip_linear || s.anisotropy > 1;
                let address = match mode {
                    AddressMode::Wrap => wgpu::AddressMode::Repeat,
                    AddressMode::Clamp => wgpu::AddressMode::ClampToEdge,
                    AddressMode::Mirror => wgpu::AddressMode::MirrorRepeat,
                };
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("renderer models"),
                    address_mode_u: address,
                    address_mode_v: address,
                    address_mode_w: address,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: if linear { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                    lod_min_clamp: 0.0,
                    lod_max_clamp: 32.0,
                    anisotropy_clamp: s.anisotropy.max(1),
                    ..Default::default()
                })
            })
            .clone()
    }

    /// Whether the mesh is on the device.
    pub fn holds(&self, mesh: MeshId) -> bool {
        self.meshes.contains_key(&mesh)
    }

    /// Drops every uploaded mesh from the device (called with [`MeshTable::clear`]).
    pub fn clear_meshes(&mut self) {
        self.meshes.clear();
    }

    /// Drops uploaded meshes not in `keep` (called with [`MeshTable::retain_static`] on map teardown so persistent
    /// static meshes stay uploaded across games).
    pub fn retain_meshes(&mut self, keep: &HashSet<MeshId>) {
        self.meshes.retain(|id, _| keep.contains(id));
        self.materials = Materials::default();
        // The previous map's busiest frame need not set the next map's memory floor.
        self.piece_bytes = Vec::new();
        self.state_bytes = Vec::new();
        self.frame_gpu.release();
        self.pieces_gpu.release();
        self.states_gpu.release();
    }

    /// Uploads the meshes of the pieces not yet on the device (their data taken from the table).
    fn upload(&mut self, device: &wgpu::Device, meshes: &mut MeshTable, pieces: &[ModelPiece]) {
        let mut last = None;
        for p in pieces {
            if last.replace(p.mesh) == Some(p.mesh) || self.meshes.contains_key(&p.mesh) {
                continue;
            }
            let Some(data) = meshes.take_data(p.mesh) else { continue };
            let vertices: Vec<u8> = data.vertices.iter().flat_map(|v| v.gpu()).flat_map(|w| w.to_le_bytes()).collect();
            let mut indices: Vec<u8> = data.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            // a buffer's size is a multiple of 4
            indices.resize(indices.len().div_ceil(4) * 4, 0);
            let buffer = |label, contents: &[u8], usage| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: if contents.is_empty() { &[0; 4] } else { contents },
                    usage,
                })
            };
            let mesh = GpuMesh {
                vertices: buffer("renderer model vertices", &vertices, wgpu::BufferUsages::VERTEX),
                indices: buffer("renderer model indices", &indices, wgpu::BufferUsages::INDEX),
                vertex_count: data.vertex_count,
                opaque_colors: data.vertices.iter().all(|v| v.color >> 24 == 0xff),
            };
            self.uploads.mesh_uploads += 1;
            self.meshes.insert(p.mesh, mesh);
        }
    }

    /// Draws the pieces into the targets in their order, like ones instanced; the number of draw calls.
    pub fn draw(
        &mut self,
        draws: &ModelDraws,
        sampler: TerrainSampler,
        meshes: &mut MeshTable,
        textures: &TextureLibrary,
        targets: &FrameTargets<'_>,
    ) -> u64 {
        self.draw_range(draws, 0..draws.pieces.len(), sampler, meshes, textures, targets)
    }

    /// Draws `draws.pieces[piece_range]` into the targets in their order, like ones instanced; the number of draw calls.
    pub fn draw_range(
        &mut self,
        draws: &ModelDraws,
        piece_range: std::ops::Range<usize>,
        sampler: TerrainSampler,
        meshes: &mut MeshTable,
        textures: &TextureLibrary,
        targets: &FrameTargets<'_>,
    ) -> u64 {
        let ranges = std::slice::from_ref(&piece_range);
        let Some(models) = self.prepare(draws, ranges, sampler, meshes, textures, targets) else { return 0 };
        let mut calls = 0;
        targets.draw(|pass| calls = models.draw(pass, &piece_range));
        calls
    }

    /// Everything the pieces of `ranges` need put on the device, once for all of them, and their runs made (none over
    /// two ranges: something else is drawn between them); None when there is nothing to draw.
    pub(super) fn prepare(
        &mut self,
        draws: &ModelDraws,
        ranges: &[std::ops::Range<usize>],
        sampler: TerrainSampler,
        meshes: &mut MeshTable,
        textures: &TextureLibrary,
        targets: &FrameTargets<'_>,
    ) -> Option<PreparedModels<'_>> {
        let device = targets.device;
        let pieces = &draws.pieces[..];
        let ranges = || ranges.iter().filter(|range| range.end <= pieces.len() && !range.is_empty()).cloned();
        ranges().next()?;
        targets.depth?;
        let viewport = scaled_viewport(draws.viewport, targets.logical, targets.physical)?;
        for range in ranges() {
            self.upload(device, meshes, &pieces[range]);
        }
        let filters = (sampler.mip_linear, sampler.anisotropy);
        self.make_materials(ranges().flat_map(|range| &pieces[range]), sampler, textures, targets);
        let material = |p: &ModelPiece| &self.materials.made[&(p.texture, p.address_mode, filters)];
        let mut runs = Vec::new();
        let mut prepared_ranges = Vec::new();
        for range in ranges() {
            let first = range.start as u32;
            let before = runs.len();
            let found = runs_for(&pieces[range.clone()], &draws.states, |p| OpaqueMedia {
                colors: self.meshes.get(&p.mesh).is_some_and(|mesh| mesh.opaque_colors),
                texture: material(p).opaque,
            });
            // (a mesh whose data is gone has nothing on the device)
            let drawn =
                found.into_iter().filter(|run| self.meshes.contains_key(&pieces[range.clone()][run.first()].mesh));
            runs.extend(drawn.map(|run| run.moved(first)));
            prepared_ranges.push((range.start, before..runs.len()));
        }
        prepared_ranges.sort_unstable_by_key(|(first, _)| *first);
        self.uploads.opaque_draws += runs.iter().filter(|r| r.opaque).count() as u64;
        self.uploads.opaque_pieces += runs.iter().filter(|r| r.opaque).map(|r| r.pieces.len() as u64).sum::<u64>();
        self.uploads.draws += runs.len() as u64;
        self.uploads.pieces += ranges().map(|range| range.len() as u64).sum::<u64>();
        let frame_bytes = frame_uniforms(draws).map(f32::to_le_bytes);
        let frame_bytes = frame_bytes.as_flattened();
        let grew_pieces = pack_words(&mut self.piece_bytes, pieces, piece_words);
        let grew_states = pack_words(&mut self.state_bytes, &draws.states, state_words);
        self.uploads.bytes += (frame_bytes.len() + self.piece_bytes.len() + self.state_bytes.len()) as u64;
        self.uploads.staging_growths += u64::from(grew_pieces) + u64::from(grew_states);
        let (frame_upload, new_frame) = self.frame_gpu.write(targets, frame_bytes);
        let (pieces_upload, new_pieces) = self.pieces_gpu.write(targets, &self.piece_bytes);
        let (states_upload, new_states) = self.states_gpu.write(targets, &self.state_bytes);
        self.uploads.gpu_buffer_creations += u64::from(new_frame) + u64::from(new_pieces) + u64::from(new_states);
        // the few pipelines of the flush, and each run's
        let mut keys: Vec<PipelineKey> = Vec::new();
        let run_pipelines: Vec<usize> = runs
            .iter()
            .map(|r| {
                let s = &draws.states[pieces[r.first()].state as usize];
                let blend = (!r.opaque).then_some(s.blend);
                let key = (targets.color_format, blend, s.depth.test, s.depth.write, s.culling);
                keys.iter().position(|k| *k == key).unwrap_or_else(|| {
                    keys.push(key);
                    keys.len() - 1
                })
            })
            .collect();
        let pipelines = keys.into_iter().map(|key| self.pipeline(device, key)).collect();
        let (frame_layout, _, _, _) = self.layout.as_ref().expect("the layout");
        let frame = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("renderer models frame"),
            layout: frame_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_upload.binding() },
                wgpu::BindGroupEntry { binding: 1, resource: pieces_upload.binding() },
                wgpu::BindGroupEntry { binding: 2, resource: states_upload.binding() },
            ],
        });
        let (meshes, materials) = (&self.meshes, &self.materials.made);
        let runs = runs
            .into_iter()
            .zip(run_pipelines)
            .map(|(run, pipeline)| {
                let p = &pieces[run.first()];
                let mesh = &meshes[&p.mesh];
                let frame_offset = |frame: u32| u64::from(frame) * u64::from(mesh.vertex_count) * VERTEX_BYTES;
                PreparedRun {
                    pieces: run.pieces,
                    pipeline,
                    material: &materials[&(p.texture, p.address_mode, filters)].group,
                    depth_range: draws.states[p.state as usize].depth.range,
                    mesh,
                    vertices: [p.frame, p.next_frame].map(frame_offset),
                    index_range: p.indices.clone(),
                    base_vertex: p.vertex_start as i32,
                }
            })
            .collect();
        Some(PreparedModels { frame, viewport, pipelines, runs, ranges: prepared_ranges })
    }

    /// Makes the materials of `drawn` that no frame made lately.
    fn make_materials<'a>(
        &mut self,
        drawn: impl Iterator<Item = &'a ModelPiece>,
        sampler: TerrainSampler,
        textures: &TextureLibrary,
        targets: &FrameTargets<'_>,
    ) {
        let (device, queue) = (targets.device, targets.queue);
        let filters = (sampler.mip_linear, sampler.anisotropy);
        let mut new: Vec<MaterialKey> = Vec::new();
        let mut last = None;
        for p in drawn {
            let key = (p.texture, p.address_mode, filters);
            if last.replace(key) != Some(key) && !self.materials.use_made(&key) && !new.contains(&key) {
                new.push(key);
            }
        }
        if new.is_empty() {
            return;
        }
        let views = textures.views(device, queue, new.iter().map(|(texture, ..)| *texture));
        self.layout(device);
        for key in new {
            let (texture, mode, _) = key;
            let sampler = self.sampler(device, sampler, mode);
            let white = self.white.get_or_insert_with(|| super::textures::white(device, queue));
            let (_, layout, _, _) = self.layout.as_ref().expect("the layout");
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("renderer models material"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(views.get(texture).unwrap_or(white)),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            });
            let material = Material { group, opaque: views.opaque(texture), used: self.materials.frame };
            self.materials.made.insert(key, material);
        }
    }
}

#[cfg(test)]
mod staging_tests {
    use super::*;

    #[test]
    fn shorter_flush_reuses_capacity_without_trailing_words_and_teardown_releases_it() {
        let mut pass = ModelPass::default();
        let rows = [[0x12345678, 1], [2, u32::MAX]];
        assert!(pack_words(&mut pass.piece_bytes, &rows, |row| *row));
        assert_eq!(pass.piece_bytes, [120, 86, 52, 18, 1, 0, 0, 0, 2, 0, 0, 0, 255, 255, 255, 255]);
        assert!(!pack_words(&mut pass.piece_bytes, &rows[1..], |row| *row));
        assert_eq!(pass.piece_bytes, [2, 0, 0, 0, 255, 255, 255, 255]);
        assert!(pack_words(&mut pass.state_bytes, &rows, |row| *row));
        pass.retain_meshes(&HashSet::new());
        assert_eq!(pass.piece_bytes.capacity(), 0);
        assert_eq!(pass.state_bytes.capacity(), 0);
    }

    /// A material is made at its first use, one for each texture, addressing and filter, and goes when no frame drew with
    /// it for long or the map ends.
    #[test]
    fn a_material_is_made_once_for_each_of_its_inputs() {
        use crate::renderer::commands::FrameCommands;
        use crate::renderer::models::{MeshData, MeshKey, StageOp};
        use crate::renderer::{test_gpu, textures::Image, textures::TextureLoad};

        let Some(gpu) = test_gpu::fallback() else { return };
        let (color, depth) = test_gpu::target(&gpu, (8, 8));
        let (color_view, depth_view) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));
        let commands = FrameCommands::immediate();
        let targets = FrameTargets {
            device: &gpu.device,
            queue: &gpu.queue,
            color: &color_view,
            color_format: color.format(),
            depth: Some(&depth_view),
            physical: (8, 8),
            logical: (8, 8),
            commands: &commands,
        };
        let textures = TextureLibrary::default();
        let texture = |alpha| {
            let image = Image { width: 1, height: 1, rgba: vec![9, 9, 9, alpha] };
            Some(textures.textures().insert(image, TextureLoad::default()))
        };
        let (solid, glass) = (texture(255), texture(100));
        let mut meshes = MeshTable::default();
        let mesh = meshes.id(MeshKey::default(), MeshData::default);
        let piece = |texture, address_mode| ModelPiece {
            mesh,
            indices: 0..0,
            vertex_start: 0,
            frame: 0,
            next_frame: 0,
            fraction: 0.0,
            world: [[0.0; 4]; 4],
            texture,
            diffuse: [1.0; 4],
            ambient: [1.0; 3],
            specular: [0.0; 3],
            specular_power: 0.0,
            state: 0,
            mip_map_bias: 0.0,
            address_mode,
            color_mode: StageOp::Modulate,
            alpha_mode: StageOp::Modulate,
        };
        let mut pass = ModelPass::default();
        let plain = TerrainSampler { mip_linear: false, anisotropy: 1, lod_bias: 0.0 };
        let draw = |pass: &mut ModelPass, sampler, texture, mode| {
            pass.make_materials([piece(texture, mode)].iter(), sampler, &textures, &targets);
            pass.materials.made.len()
        };
        assert_eq!(draw(&mut pass, plain, solid, AddressMode::Wrap), 1);
        assert_eq!(draw(&mut pass, plain, solid, AddressMode::Wrap), 1, "the same again");
        assert_eq!(draw(&mut pass, plain, glass, AddressMode::Wrap), 2, "another texture");
        assert_eq!(draw(&mut pass, plain, None, AddressMode::Wrap), 3, "no texture");
        assert_eq!(draw(&mut pass, plain, solid, AddressMode::Clamp), 4, "another addressing");
        let linear = TerrainSampler { mip_linear: true, ..plain };
        assert_eq!(draw(&mut pass, linear, solid, AddressMode::Wrap), 5, "another MIP filter");
        let anisotropic = TerrainSampler { anisotropy: 8, ..plain };
        assert_eq!(draw(&mut pass, anisotropic, solid, AddressMode::Wrap), 6, "another anisotropy");
        let opaque = |texture| pass.materials.made[&(texture, AddressMode::Wrap, (false, 1))].opaque;
        assert!(opaque(solid) && !opaque(glass));

        for _ in 0..Materials::KEPT + Materials::LOOK {
            pass.begin_frame();
            assert!(pass.materials.use_made(&(solid, AddressMode::Wrap, (false, 1))), "drawn in every frame");
        }
        assert_eq!(pass.materials.made.len(), 1, "the others were not drawn");
        pass.retain_meshes(&HashSet::new());
        assert!(pass.materials.made.is_empty());
    }
}
