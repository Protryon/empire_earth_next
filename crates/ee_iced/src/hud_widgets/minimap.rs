//! The minimap: the game's texture, the flares and the frame, and the clicks on it.

use super::*;

/// Mouse button for [`MinimapEvent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinimapButton {
    Left,
    Right,
}

/// Interactive minimap pointer event with normalized `[0..1]` coordinates inside the minimap bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapEvent {
    pub u: f32,
    pub v: f32,
    pub button: MinimapButton,
    pub drag: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Default)]
struct HudMinimapState {
    dragging: bool,
    modifiers: keyboard::Modifiers,
}

#[cfg(not(target_os = "emscripten"))]
const GPU_TEXTURE_SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, in.uv);
}
"#;

/// Zero-readback `iced_wgpu` custom primitive that samples a shared `wgpu::TextureView` directly
/// inside `iced_wgpu`'s existing render pass.
#[cfg(not(target_os = "emscripten"))]
#[derive(Debug)]
struct GpuTexturePrimitive {
    view: wgpu::TextureView,
    revision: u64,
}

#[cfg(not(target_os = "emscripten"))]
struct GpuTexturePipeline {
    render_pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    bind_group: Option<wgpu::BindGroup>,
    cached_revision: u64,
}

#[cfg(not(target_os = "emscripten"))]
impl iced_wgpu::primitive::Pipeline for GpuTexturePipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ee_iced gpu texture shader"),
            source: wgpu::ShaderSource::Wgsl(GPU_TEXTURE_SHADER.into()),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ee_iced gpu texture bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ee_iced gpu texture layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ee_iced gpu texture pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ee_iced gpu texture sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Self { render_pipeline, bind_group_layout, sampler, bind_group: None, cached_revision: 0 }
    }
}

#[cfg(not(target_os = "emscripten"))]
impl iced_wgpu::primitive::Primitive for GpuTexturePrimitive {
    type Pipeline = GpuTexturePipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _bounds: &Rectangle,
        _viewport: &iced_graphics::Viewport,
    ) {
        if pipeline.bind_group.is_none() || pipeline.cached_revision != self.revision {
            pipeline.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ee_iced gpu texture bg"),
                layout: &pipeline.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&self.view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&pipeline.sampler) },
                ],
            }));
            pipeline.cached_revision = self.revision;
        }
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(bg) = &pipeline.bind_group else {
            return false;
        };
        render_pass.set_pipeline(&pipeline.render_pipeline);
        render_pass.set_bind_group(0, bg, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

/// A signal flare with bounds in normalized minimap coordinates, including any part outside the map.
#[derive(Clone, Debug, PartialEq)]
pub struct MinimapFlare {
    pub image: image::Handle,
    /// Left, top, width and height.
    pub bounds: [f32; 4],
}

/// Minimap widget: black backdrop, minimap texture (CPU `image::Handle` or zero-readback `wgpu::TextureView`),
/// 4 crisp 1px white camera viewport trapezoid lines clipped to `bounds`, and interactive click/drag handling.
pub struct HudMinimap<'a, M> {
    pub(super) image: Option<image::Handle>,
    gpu_texture: Option<(wgpu::TextureView, u64)>,
    /// Four line segments in normalized `[0..1]` minimap coordinates: `[x0, y0, x1, y1]`.
    camera_lines: [[f32; 4]; 4],
    show_lines: bool,
    pub(super) flare: Option<MinimapFlare>,
    pub(super) width: Length,
    pub(super) height: Length,
    pub(super) on_event: Option<Box<dyn Fn(MinimapEvent) -> M + 'a>>,
}

impl<'a, M> HudMinimap<'a, M> {
    pub fn new(image: Option<image::Handle>, camera_lines: [[f32; 4]; 4], show_lines: bool) -> Self {
        Self {
            image,
            gpu_texture: None,
            camera_lines,
            show_lines,
            flare: None,
            width: Length::Fill,
            height: Length::Fill,
            on_event: None,
        }
    }

    pub fn flare(mut self, flare: Option<MinimapFlare>) -> Self {
        self.flare = flare;
        self
    }

    /// Binds a shared GPU `wgpu::TextureView` directly for zero-readback rendering under `iced_wgpu`.
    pub fn gpu_texture(mut self, view: wgpu::TextureView, revision: u64) -> Self {
        self.gpu_texture = Some((view, revision));
        self
    }

    pub fn on_event(mut self, handler: impl Fn(MinimapEvent) -> M + 'a) -> Self {
        self.on_event = Some(Box::new(handler));
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

/// Draws a 1px axis-stepped line clipped to `clip` using `renderer.fill_quad`.
fn draw_thin_line<R: iced_core::Renderer>(
    renderer: &mut R,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Color,
    clip: Rectangle,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil() as i32;
    if steps <= 0 {
        return;
    }
    let steps = steps.min(512);
    // Fast path for horizontal/vertical lines: 1 quad instead of `steps` quads.
    if dy.abs() < 0.5 {
        let left = x0.min(x1).round();
        let right = x0.max(x1).round().max(left + 1.0);
        let y = y0.round();
        if let Some(q) = Rectangle::new(Point::new(left, y), Size::new(right - left, 1.0)).intersection(&clip) {
            renderer.fill_quad(renderer::Quad { bounds: q, ..renderer::Quad::default() }, Background::Color(color));
        }
        return;
    }
    if dx.abs() < 0.5 {
        let top = y0.min(y1).round();
        let bottom = y0.max(y1).round().max(top + 1.0);
        let x = x0.round();
        if let Some(q) = Rectangle::new(Point::new(x, top), Size::new(1.0, bottom - top)).intersection(&clip) {
            renderer.fill_quad(renderer::Quad { bounds: q, ..renderer::Quad::default() }, Background::Color(color));
        }
        return;
    }
    let inv = 1.0 / steps as f32;
    for i in 0..=steps {
        let t = i as f32 * inv;
        let px = (x0 + dx * t).round();
        let py = (y0 + dy * t).round();
        let pt = Rectangle::new(Point::new(px, py), Size::new(1.0, 1.0));
        if let Some(q) = pt.intersection(&clip) {
            renderer.fill_quad(renderer::Quad { bounds: q, ..renderer::Quad::default() }, Background::Color(color));
        }
    }
}

impl<M, R: crate::UiRenderer + 'static> Widget<M, iced_core::Theme, R> for HudMinimap<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<HudMinimapState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(HudMinimapState::default())
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        let mut tag = ProbeTag { key: "hud_minimap", label: String::new() };
        operation.custom(None, layout.bounds(), &mut tag);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<HudMinimapState>();
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) = event {
            state.modifiers = *mods;
        }
        let bounds = layout.bounds();
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let norm = |p: Point| -> (f32, f32) {
            (((p.x - bounds.x) / bounds.width).clamp(0.0, 1.0), ((p.y - bounds.y) / bounds.height).clamp(0.0, 1.0))
        };
        let emit = |shell: &mut Shell<'_, M>, on_event: &Option<Box<dyn Fn(MinimapEvent) -> M + '_>>, ev| {
            if let Some(f) = on_event {
                shell.publish(f(ev));
            }
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = cursor.position_over(bounds) {
                    state.dragging = true;
                    let (u, v) = norm(p);
                    emit(
                        shell,
                        &self.on_event,
                        MinimapEvent {
                            u,
                            v,
                            button: MinimapButton::Left,
                            drag: false,
                            shift: state.modifiers.shift(),
                            ctrl: state.modifiers.control(),
                            alt: state.modifiers.alt(),
                        },
                    );
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let (u, v) = norm(*position);
                emit(
                    shell,
                    &self.on_event,
                    MinimapEvent {
                        u,
                        v,
                        button: MinimapButton::Left,
                        drag: true,
                        shift: state.modifiers.shift(),
                        ctrl: state.modifiers.control(),
                        alt: state.modifiers.alt(),
                    },
                );
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(p) = cursor.position_over(bounds) {
                    let (u, v) = norm(p);
                    emit(
                        shell,
                        &self.on_event,
                        MinimapEvent {
                            u,
                            v,
                            button: MinimapButton::Right,
                            drag: false,
                            shift: state.modifiers.shift(),
                            ctrl: state.modifiers.control(),
                            alt: state.modifiers.alt(),
                        },
                    );
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &R,
    ) -> mouse::Interaction {
        if self.on_event.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };
        renderer.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, Background::Color(Color::BLACK));
        #[cfg(not(target_os = "emscripten"))]
        let mut drew_gpu = false;
        #[cfg(not(target_os = "emscripten"))]
        if let Some((view, revision)) = &self.gpu_texture {
            if let Some(wgpu_renderer) = (renderer as &mut dyn Any).downcast_mut::<iced_wgpu::Renderer>() {
                use iced_wgpu::primitive::Renderer as _;
                wgpu_renderer.draw_primitive(bounds, GpuTexturePrimitive { view: view.clone(), revision: *revision });
                drew_gpu = true;
            }
        }
        #[cfg(target_os = "emscripten")]
        let drew_gpu = false;
        if !drew_gpu {
            if let Some(handle) = &self.image {
                let picture = image::Image::new(handle.clone()).filter_method(image::FilterMethod::Nearest).snap(true);
                renderer.draw_image(picture, bounds, clip);
            }
        }
        if let Some(flare) = &self.flare {
            let [x, y, width, height] = flare.bounds;
            let rect = Rectangle {
                x: bounds.x + bounds.width * x,
                y: bounds.y + bounds.height * y,
                width: bounds.width * width,
                height: bounds.height * height,
            };
            // Keep the overlay separate from the cached texture. Off-map portions are clipped, never stretched.
            if let Some(visible) = rect.intersection(&clip) {
                renderer.with_layer(clip, |renderer| {
                    renderer.draw_image(image::Image::new(flare.image.clone()).snap(true), rect, visible);
                });
            }
        }
        if self.show_lines {
            // Draw camera lines in a new layer so iced_wgpu composites them ON TOP of the minimap image.
            renderer.with_layer(clip, |renderer| {
                for [nx0, ny0, nx1, ny1] in self.camera_lines {
                    let x0 = bounds.x + nx0 * bounds.width;
                    let y0 = bounds.y + ny0 * bounds.height;
                    let x1 = bounds.x + nx1 * bounds.width;
                    let y1 = bounds.y + ny1 * bounds.height;
                    draw_thin_line(renderer, x0, y0, x1, y1, Color::WHITE, clip);
                }
            });
        }
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'static> From<HudMinimap<'a, M>> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: HudMinimap<'a, M>) -> Self {
        Element::new(w)
    }
}
