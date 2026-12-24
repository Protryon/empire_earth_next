//! The frame the passes draw into, on the device that owns it: its colour and depth textures, the clears between the
//! passes, the read-back, and the scene's viewport. [`crate::renderer::system`] joins it to the renderer and the
//! presenter.
//!
//! A frame has two sizes: the game's pixels (`size`: what the layouts, the viewport and a clear's rectangle are in)
//! and its texels, larger under a render scale (`renderer::modes::render_scale`).

use std::sync::{Arc, OnceLock};

use ee_base::math::types::GeRectangle;
use ee_base::plat_winit::GameWindow;
use wgpu::TextureFormat;

use crate::renderer::commands::{FrameCommands, GpuCounts};
use crate::renderer::gpu::{wait_for, Gpu, GpuConfig, GPU_WAIT_MS};
use crate::renderer::log::{install_wgpu_log, log_line};
use crate::renderer::modes;
use crate::renderer::present::{Copy, CopyPass};
use crate::renderer::scene_target::{ScenePass, SceneTarget};
use crate::renderer::settings::{DisplaySettings, FrameImage, Screen};
use crate::renderer::targets::{FrameTargets, DEPTH_FORMAT};

/// The colour format of a frame.
pub const COLOR_FORMAT: TextureFormat = TextureFormat::Bgra8Unorm;

/// An area of the frame in the game's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Area {
    fn whole((width, height): (u32, u32)) -> Area {
        Area { left: 0, top: 0, right: width as i32, bottom: height as i32 }
    }

    /// The rectangle with its edges rounded to the nearest pixel (a half rounds up).
    fn rounded(r: &GeRectangle) -> Area {
        let edge = |v: f32| (v + 0.5).floor() as i32;
        Area { left: edge(r.left), top: edge(r.top), right: edge(r.right), bottom: edge(r.bottom) }
    }

    fn within(self, other: Area) -> Area {
        Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// `by` smaller at each edge.
    fn inset(self, by: i32) -> Area {
        Area { left: self.left + by, top: self.top + by, right: self.right - by, bottom: self.bottom - by }
    }

    /// The texels whose centres the area covers, as x, y, width and height; None when it covers none.
    fn texels(self, size: (u32, u32), texels: (u32, u32)) -> Option<[u32; 4]> {
        let edge = |at: i32, size: u32, texels: u32| {
            (at as f32 / size as f32 * texels as f32 - 0.5).ceil().clamp(0.0, texels as f32) as u32
        };
        let (left, right) = (edge(self.left, size.0, texels.0), edge(self.right, size.0, texels.0));
        let (top, bottom) = (edge(self.top, size.1, texels.1), edge(self.bottom, size.1, texels.1));
        (left < right && top < bottom).then(|| [left, top, right - left, bottom - top])
    }
}

/// The frame's textures.
struct Frame {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth: Option<wgpu::TextureView>,
    /// where the 3D scene is drawn first, at a lower resolution than the frame's; None: straight into the frame
    scene: Option<SceneTarget>,
    size: (u32, u32),
    /// what a clear is limited to: the scene's view rectangle
    viewport: Area,
}

fn texture(
    device: &wgpu::Device,
    size: (u32, u32),
    format: TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

impl Frame {
    /// A black frame of `size` game pixels, `scale` texels to each; the 3D scene at `scene_scale` of its resolution.
    fn new(device: &wgpu::Device, size: (u32, u32), scale: f32, scene_scale: f32, depth: bool) -> Frame {
        let scaled = |(width, height): (u32, u32), scale: f32| {
            let side = |side: u32| if scale == 1.0 { side } else { (side as f32 * scale + 0.5) as u32 }.max(1);
            (side(width), side(height))
        };
        let texels = scaled(size, scale);
        let read = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC;
        let color = texture(device, texels, COLOR_FORMAT, read);
        let depth_view = |texels| {
            texture(device, texels, DEPTH_FORMAT, wgpu::TextureUsages::empty()).create_view(&Default::default())
        };
        let scene = (depth && scene_scale < 1.0).then(|| {
            let texels = scaled(texels, scene_scale);
            let color = texture(device, texels, COLOR_FORMAT, wgpu::TextureUsages::TEXTURE_BINDING);
            SceneTarget { color: color.create_view(&Default::default()), depth: depth_view(texels), texels }
        });
        Frame {
            color_view: color.create_view(&Default::default()),
            color,
            depth: depth.then(|| depth_view(texels)),
            scene,
            size,
            viewport: Area::whole(size),
        }
    }

    fn texels(&self) -> (u32, u32) {
        (self.color.width(), self.color.height())
    }

    fn targets<'a>(&'a self, gpu: &'a Gpu, commands: &'a FrameCommands) -> FrameTargets<'a> {
        FrameTargets {
            device: &gpu.device,
            queue: &gpu.queue,
            color: &self.color_view,
            color_format: COLOR_FORMAT,
            depth: self.depth.as_ref(),
            physical: self.texels(),
            logical: self.size,
            commands,
        }
    }

    /// The scene's own targets, which stand for the frame's while the world is drawn.
    fn scene_targets<'a>(&'a self, gpu: &'a Gpu, commands: &'a FrameCommands) -> Option<FrameTargets<'a>> {
        let scene = self.scene.as_ref()?;
        let depth = Some(&scene.depth);
        Some(FrameTargets { color: &scene.color, depth, physical: scene.texels, ..self.targets(gpu, commands) })
    }
}

/// A world being drawn at a resolution of its own.
#[derive(Default)]
struct SceneDraw {
    /// the depth clears so far: the frame gets them too, before the scene
    depths: Vec<(Area, f32)>,
    /// a pass drew into the scene (without a map none does, and the frame keeps its picture)
    drawn: bool,
}

/// What a clear writes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Clear {
    Color([f32; 3]),
    Depth(f32),
}

/// The clears' pipelines: a triangle over the target, cut to the area by the scissor. The colour is the blend
/// constant and the depth the viewport's (its near and far both).
struct ClearPass {
    /// in the pass of a frame without a depth buffer, and with one
    color: [wgpu::RenderPipeline; 2],
    depth: wgpu::RenderPipeline,
}

const CLEAR_SHADER: &str = r#"
@vertex fn vertex_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment fn fragment_main() -> @location(0) vec4f { return vec4f(1.0); }
"#;

impl ClearPass {
    fn new(device: &wgpu::Device) -> ClearPass {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("clear"),
            source: wgpu::ShaderSource::Wgsl(CLEAR_SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor::default());
        let constant = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        };
        // what a clear writes: the colour, the depth
        let pipeline = |color: bool, depth: Option<bool>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("clear"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: depth.map(|depth_write_enabled| wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled,
                    depth_compare: wgpu::CompareFunction::Always,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: color.then_some(wgpu::BlendState { color: constant, alpha: constant }),
                        write_mask: if color { wgpu::ColorWrites::ALL } else { wgpu::ColorWrites::empty() },
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        ClearPass { color: [pipeline(true, None), pipeline(true, Some(false))], depth: pipeline(false, Some(true)) }
    }

    /// Clears `area` inside `view`, the scene's view rectangle: by the pass's own beginning where that does it.
    fn draw(&self, targets: &FrameTargets<'_>, view: Area, area: Area, clear: Clear) {
        let limit = view.within(Area::whole(targets.logical));
        let (width, height) = targets.physical;
        let Some(texels) = area.within(limit).texels(targets.logical, targets.physical) else { return };
        let done = match clear {
            Clear::Color([r, g, b]) => {
                let color = wgpu::Color { r: r.into(), g: g.into(), b: b.into(), a: 1.0 };
                texels == [0, 0, width, height] && targets.clear_frame(color)
            }
            Clear::Depth(z) => targets.depth.is_none() || (z == 1.0 && targets.depth_is_far()),
        };
        if done {
            return;
        }
        targets.draw(|pass| {
            let z = match clear {
                Clear::Color([r, g, b]) => {
                    pass.set_pipeline(&self.color[usize::from(targets.depth.is_some())]);
                    pass.set_blend_constant(wgpu::Color { r: r.into(), g: g.into(), b: b.into(), a: 1.0 });
                    0.0
                }
                Clear::Depth(z) => {
                    pass.set_pipeline(&self.depth);
                    z
                }
            };
            pass.set_viewport(0.0, 0.0, width as f32, height as f32, z, z);
            let [x, y, width, height] = texels;
            pass.set_scissor_rect(x, y, width, height);
            pass.draw(0..3, 0..1);
        });
    }
}

/// `EE_GX_NULL3D=<ms>` (the harness's `--no-render`): the 3D world is drawn only in one key scene every so many
/// milliseconds of the game's clock (0: never).
#[derive(Clone, Copy, Debug)]
struct KeyScenes {
    every_ms: i64,
    next: u64,
}

impl KeyScenes {
    fn from_env() -> Option<KeyScenes> {
        let every_ms = crate::cformat::strtol_10(&std::env::var("EE_GX_NULL3D").ok()?);
        log_line(&format!("GX: null 3D device, one scene every {every_ms} ms"));
        (every_ms >= 0).then_some(KeyScenes { every_ms, next: 0 })
    }

    fn draws(&mut self, now: u64) -> bool {
        let key = self.every_ms > 0 && now >= self.next;
        if key {
            self.next = now + self.every_ms as u64;
        }
        key
    }
}

/// The device and the frame.
pub(crate) struct Display {
    pub(crate) settings: Arc<DisplaySettings>,
    gpu: Option<Gpu>,
    /// no GPU answered: not asked again
    failed: bool,
    pub(crate) window: Option<GameWindow>,
    frame: Option<Frame>,
    clears: Option<ClearPass>,
    commands: FrameCommands,
    /// between [`Display::begin_world`] and [`Display::finish_world`], when the frame has a scene of its own
    world: Option<SceneDraw>,
    scene_pass: Option<ScenePass>,
    /// brings a scaled frame down to the game's pixels for a read-back
    copy: Option<CopyPass>,
    /// None until the first scene
    key_scenes: Option<Option<KeyScenes>>,
    /// the scene draws the 3D world (false between key scenes: its clears are skipped too)
    pub(crate) draws_world: bool,
}

impl Display {
    pub(crate) fn new(settings: Arc<DisplaySettings>) -> Display {
        Display {
            settings,
            gpu: None,
            failed: false,
            window: None,
            frame: None,
            clears: None,
            commands: FrameCommands::default(),
            world: None,
            scene_pass: None,
            copy: None,
            key_scenes: None,
            draws_world: true,
        }
    }

    /// The GPU started, the first time; false when none answers.
    pub(crate) fn start(&mut self) -> bool {
        if self.gpu.is_none() && !self.failed {
            if let Ok(path) = std::env::var("EE_GX_STDERR") {
                // a bad path leaves standard error where it was
                let _ = ee_base::plat_core::message::redirect_stderr(std::path::Path::new(&path));
            }
            if let Ok(level) = std::env::var("EE_GX_LOG") {
                install_wgpu_log(&level);
            }
            match Gpu::new(&GpuConfig::from_env(|name| std::env::var(name).ok()), log_line) {
                Ok(gpu) => {
                    let info = gpu.info();
                    log_line(&format!(
                        "GX: adapter {} (backend {}, type {})",
                        info.name, info.backend, info.device_type
                    ));
                    self.gpu = Some(gpu);
                }
                Err(error) => {
                    log_line(&format!("GX: {error}"));
                    self.failed = true;
                }
            }
        }
        self.gpu.is_some()
    }

    /// The screen described at the desktop's mode, without a window or a frame yet; false without a GPU.
    pub(crate) fn open(&mut self) -> bool {
        let started = self.start();
        if started {
            self.settings.open_screen(Screen::new(&modes::display_info()));
        }
        started
    }

    /// The frame for a window of `window_size`: full screen it has the mode's size. One of the mode's size (windowed:
    /// the desktop's) is drawn at the render scale.
    pub(crate) fn make_frame(&mut self, window_size: (u32, u32), depth: bool) -> bool {
        let Some(gpu) = &self.gpu else { return false };
        let settings = &self.settings;
        let Some((mode, full_screen)) = settings.with_screen(|s| (s.mode.size(), s.full_screen)) else {
            return false;
        };
        let size = if full_screen { mode } else { window_size };
        // a frame of the mode's size is enlarged to the display; a window's frame is not
        let display = (size == mode).then(|| modes::display_info().pixels.map(|p| p.1)).flatten();
        let (percent, fixed) = (settings.render_percent(), std::env::var("EE_GX_RENDER_SCALE").ok());
        let scale = if size == mode { modes::render_scale(size.1, display, percent, fixed.as_deref()) } else { 1.0 };
        let scene_scale = modes::scene_scale(size.1, display, percent, fixed.as_deref());
        self.submit(); // (into the frame before)
        let frame = Frame::new(&gpu.device, size, scale, scene_scale, depth);
        if let Some(scene) = &frame.scene {
            log_line(&format!("GX: the 3D scene at {}x{}", scene.texels.0, scene.texels.1));
        }
        self.frame = Some(frame);
        if depth {
            self.clears.get_or_insert_with(|| ClearPass::new(&gpu.device));
        }
        settings.edit_screen(|s| s.frame = Some(size));
        true
    }

    /// The frame, the window and the screen's description gone. The GPU stays.
    pub(crate) fn close(&mut self) {
        self.submit();
        self.frame = None;
        self.window = None;
        self.settings.close_screen();
    }

    /// A scene begins: whether there is a frame to draw it into.
    pub(crate) fn begin_scene(&mut self) -> bool {
        let key_scenes = self.key_scenes.get_or_insert_with(KeyScenes::from_env);
        if let Some(key_scenes) = key_scenes {
            self.draws_world = key_scenes.draws(ee_base::plat_core::time::milliseconds64());
        }
        self.commands.keep_depth(key_scenes.is_some());
        self.frame.is_some()
    }

    /// The 3D scene from here to [`Display::finish_world`]: its clears and draws go to the scene's own targets, when
    /// the frame has them. (Not on the null 3D device: it draws over an earlier frame's depth.)
    pub(crate) fn begin_world(&mut self) {
        let null_device = self.key_scenes.get_or_insert_with(KeyScenes::from_env).is_some();
        let scene = self.frame.as_ref().is_some_and(|frame| frame.scene.is_some());
        self.world = (scene && !null_device).then(SceneDraw::default);
        if let (Some(_), Some((_, targets))) = (&self.world, self.targets()) {
            targets.clear_frame(wgpu::Color::BLACK);
        }
    }

    /// The scene done: into the frame's view rectangle, behind the interface's panels.
    pub(crate) fn finish_world(&mut self) {
        let Some(world) = self.world.take().filter(|world| world.drawn) else { return };
        let (Some(gpu), Some(frame)) = (&self.gpu, &self.frame) else { return };
        let (Some(scene), targets) = (&frame.scene, frame.targets(gpu, &self.commands)) else { return };
        let view = frame.viewport.within(Area::whole(frame.size));
        let (Some(from), Some(to)) = (view.texels(frame.size, scene.texels), view.texels(frame.size, targets.physical))
        else {
            return;
        };
        let clears = self.clears.get_or_insert_with(|| ClearPass::new(&gpu.device));
        for (area, z) in world.depths {
            clears.draw(&targets, frame.viewport, area, Clear::Depth(z));
        }
        self.scene_pass
            .get_or_insert_with(|| ScenePass::new(&gpu.device, COLOR_FORMAT))
            .draw(scene, from, &targets, to);
    }

    /// A pass draws into the targets.
    pub(crate) fn drawing(&mut self) {
        if let Some(world) = &mut self.world {
            world.drawn = true;
        }
    }

    /// The scene's view rectangle: what the clears are limited to from here on.
    pub(crate) fn set_view(&mut self, view: GeRectangle) {
        if let Some(frame) = &mut self.frame {
            frame.viewport = Area::rounded(&view);
        }
        self.settings.edit_screen(|s| s.view = view);
    }

    pub(crate) fn clear_color(&mut self, rectangle: &GeRectangle, color: [f32; 3]) {
        self.clear(rectangle, Clear::Color(color));
    }

    pub(crate) fn clear_depth(&mut self, rectangle: &GeRectangle, z: f32) {
        self.clear(rectangle, Clear::Depth(z));
    }

    fn clear(&mut self, rectangle: &GeRectangle, clear: Clear) {
        let (Some(gpu), Some(frame), true) = (&self.gpu, &self.frame, self.draws_world) else { return };
        let clears = self.clears.get_or_insert_with(|| ClearPass::new(&gpu.device));
        let mut area = Area::rounded(rectangle);
        let scene = self.world.as_mut().zip(frame.scene_targets(gpu, &self.commands));
        let targets = match scene {
            None => frame.targets(gpu, &self.commands),
            Some((world, targets)) => {
                if let Clear::Depth(z) = clear {
                    world.depths.push((area, z));
                    if z < 1.0 {
                        // the scene goes on a little behind a panel: the filter reads two texels at the panel's edge
                        area = area.inset((2 * targets.logical.0).div_ceil(targets.physical.0) as i32);
                    }
                }
                targets
            }
        };
        clears.draw(&targets, frame.viewport, area, clear);
    }

    /// The commands recorded so far submitted.
    pub(crate) fn submit(&self) {
        if let Some((_, targets)) = self.targets() {
            targets.submit();
        }
    }

    /// The render passes and submits since the last call.
    pub(crate) fn take_counts(&self) -> GpuCounts {
        self.commands.take_counts()
    }

    /// The device and the frame's targets (the scene's own while it is drawn); None without a frame.
    pub(crate) fn targets(&self) -> Option<(&Gpu, FrameTargets<'_>)> {
        let (gpu, frame) = (self.gpu.as_ref()?, self.frame.as_ref()?);
        let scene = self.world.as_ref().and_then(|_| frame.scene_targets(gpu, &self.commands));
        Some((gpu, scene.unwrap_or_else(|| frame.targets(gpu, &self.commands))))
    }

    /// The frame read back at the game's size; None without one or when the read-back fails (logged).
    pub(crate) fn read(&mut self) -> Option<FrameImage> {
        self.submit();
        let (gpu, frame) = (self.gpu.as_ref()?, self.frame.as_ref()?);
        read(gpu, frame, &mut self.copy)
    }
}

fn read(gpu: &Gpu, frame: &Frame, copy: &mut Option<CopyPass>) -> Option<FrameImage> {
    let size = frame.size;
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let scaled = (frame.texels() != size).then(|| {
        let small = texture(&gpu.device, size, COLOR_FORMAT, wgpu::TextureUsages::COPY_SRC);
        let copy = copy.get_or_insert_with(|| CopyPass::new(&gpu.device));
        copy.draw(
            gpu,
            &mut encoder,
            &Copy {
                from: &frame.color_view,
                from_size: frame.texels(),
                to: &small.create_view(&Default::default()),
                to_format: COLOR_FORMAT,
                to_size: size,
                gamma: 0.0,
            },
        );
        small
    });
    let source = scaled.as_ref().unwrap_or(&frame.color);
    let row = size.0 as usize * 4;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("frame read-back"),
        size: padded as u64 * u64::from(size.1),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        source.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded as u32),
                rows_per_image: Some(size.1),
            },
        },
        source.size(),
    );
    let submission = gpu.queue.submit(Some(encoder.finish()));
    let done = Arc::new(OnceLock::new());
    let signal = done.clone();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
        let _ = signal.set(result.is_ok());
    });
    if !wait_for(gpu, &submission, || done.get().is_some()) {
        log_line(&format!("GX: read-back of {}x{} unfinished after {GPU_WAIT_MS} ms", size.0, size.1));
    }
    if done.get() != Some(&true) {
        log_line("GX: read-back failed");
        return None;
    }
    let mut bgra = Vec::with_capacity(row * size.1 as usize);
    for line in buffer.slice(..).get_mapped_range().chunks_exact(padded) {
        bgra.extend_from_slice(&line[..row]);
    }
    // a frame is opaque whatever the passes blended into its alpha
    bgra.iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = 255);
    Some(FrameImage { width: size.0, height: size.1, bgra })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::test_gpu;

    fn rectangle(left: f32, top: f32, right: f32, bottom: f32) -> GeRectangle {
        GeRectangle { bottom, left, right, top }
    }

    fn pixel(image: &FrameImage, x: u32, y: u32) -> [u8; 4] {
        image.bgra[(y * image.width + x) as usize * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn edges_round_to_the_nearest_pixel() {
        let area = Area::rounded(&rectangle(0.4, 0.5, 9.49, 10.5));
        assert_eq!(area, Area { left: 0, top: 1, right: 9, bottom: 11 });
    }

    #[test]
    fn an_area_covers_the_texels_with_their_centres_inside() {
        let area = Area { left: 1, top: 0, right: 3, bottom: 2 };
        assert_eq!(area.texels((4, 4), (4, 4)), Some([1, 0, 2, 2]));
        assert_eq!(area.texels((4, 4), (8, 8)), Some([2, 0, 4, 4]));
        // 1.5 texels a pixel: 1.5..4.5 holds the centres 1.5, 2.5 and 3.5
        assert_eq!(area.texels((4, 4), (6, 6)), Some([1, 0, 3, 3]));
        assert_eq!(Area { right: 1, ..area }.texels((4, 4), (4, 4)), None);
        assert_eq!(Area { left: -5, right: 90, ..area }.texels((4, 4), (4, 4)), Some([0, 0, 4, 2]));
        // every whole area is the whole target, at any scale the modes give
        for width in 640..2600 {
            let size = (width, 768);
            let texels = ((width as f32 * 1.40625 + 0.5) as u32, 1080);
            assert_eq!(Area::whole(size).texels(size, texels), Some([0, 0, texels.0, texels.1]));
        }
    }

    #[test]
    fn a_key_scene_comes_once_an_interval() {
        let mut scenes = KeyScenes { every_ms: 100, next: 0 };
        assert_eq!([5, 50, 104, 105, 106, 300].map(|now| scenes.draws(now)), [true, false, false, true, false, true]);
        let mut never = KeyScenes { every_ms: 0, next: 0 };
        assert!(!never.draws(1_000));
    }

    #[test]
    fn device_a_clear_stays_inside_its_rectangle_and_the_view() {
        let Some(test) = test_gpu::fallback() else { return };
        let gpu = test.gpu();
        let clears = ClearPass::new(&gpu.device);
        let mut frame = Frame::new(&gpu.device, (8, 8), 1.0, 1.0, false);
        let clear = |frame: &Frame, area, color| {
            let commands = FrameCommands::immediate();
            clears.draw(&frame.targets(&gpu, &commands), frame.viewport, area, Clear::Color(color));
            frame.targets(&gpu, &commands).submit();
        };
        let shade = |r: u8, g: u8, b: u8| [r, g, b].map(|c| f32::from(c) / 255.0);
        clear(&frame, Area::whole((8, 8)), shade(0x10, 0x20, 0x31));
        frame.viewport = Area { left: 2, top: 0, right: 8, bottom: 8 };
        clear(&frame, Area { left: 0, top: 3, right: 5, bottom: 5 }, shade(255, 0, 0));
        let image = read(&gpu, &frame, &mut None).expect("a read-back");
        for y in 0..8 {
            for x in 0..8 {
                let red = (2..5).contains(&x) && (3..5).contains(&y);
                let expected = if red { [0, 0, 255, 255] } else { [0x31, 0x20, 0x10, 255] };
                assert_eq!(pixel(&image, x, y), expected, "{x},{y}");
            }
        }
    }

    #[test]
    fn device_a_new_frame_reads_back_black_and_opaque() {
        let Some(test) = test_gpu::fallback() else { return };
        let gpu = test.gpu();
        // 70 pixels: the rows are padded in the read-back's buffer
        let image = read(&gpu, &Frame::new(&gpu.device, (70, 3), 1.0, 1.0, true), &mut None).expect("a read-back");
        assert_eq!((image.width, image.height, image.bgra.len()), (70, 3, 70 * 3 * 4));
        assert!(image.bgra.as_chunks::<4>().0.iter().all(|p| *p == [0, 0, 0, 255]));
    }

    #[test]
    fn device_a_scaled_frame_reads_back_at_the_games_size() {
        let Some(test) = test_gpu::fallback() else { return };
        let gpu = test.gpu();
        let frame = Frame::new(&gpu.device, (8, 6), 2.0, 1.0, false);
        assert_eq!((frame.size, frame.texels()), ((8, 6), (16, 12)));
        let clears = ClearPass::new(&gpu.device);
        let green = Clear::Color([0.0, 1.0, 0.0]);
        let commands = FrameCommands::immediate();
        let left = Area { left: 0, top: 0, right: 4, bottom: 6 };
        clears.draw(&frame.targets(&gpu, &commands), frame.viewport, left, green);
        let image = read(&gpu, &frame, &mut None).expect("a read-back");
        assert_eq!((image.width, image.height), (8, 6));
        for y in 0..6 {
            for x in 0..8 {
                assert_eq!(pixel(&image, x, y), if x < 4 { [0, 255, 0, 255] } else { [0, 0, 0, 255] }, "{x},{y}");
            }
        }
    }

    /// The depth a clear leaves, seen by a draw that passes only in front of it.
    #[test]
    fn device_a_depth_clear_writes_its_depth_in_the_rectangle_only() {
        let Some(test) = test_gpu::fallback() else { return };
        let gpu = test.gpu();
        let clears = ClearPass::new(&gpu.device);
        let frame = Frame::new(&gpu.device, (4, 1), 1.0, 1.0, true);
        let commands = FrameCommands::immediate();
        let depth = |area, z| clears.draw(&frame.targets(&gpu, &commands), frame.viewport, area, Clear::Depth(z));
        depth(Area::whole((4, 1)), 1.0);
        depth(Area { left: 2, top: 0, right: 4, bottom: 1 }, 0.0);
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(CLEAR_SHADER.into()),
        });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment_main"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            multiview: None,
            cache: None,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: frame.depth.as_ref().unwrap(),
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_viewport(0.0, 0.0, 4.0, 1.0, 0.5, 0.5);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit(Some(encoder.finish()));
        let image = read(&gpu, &frame, &mut None).expect("a read-back");
        let drawn: Vec<bool> = (0..4).map(|x| pixel(&image, x, 0)[0] == 255).collect();
        assert_eq!(drawn, [true, true, false, false]);
    }

    /// The scene is all green, the frame before it red: what is green afterwards is where the scene went.
    #[test]
    fn a_smaller_scene_fills_its_view_and_stays_behind_the_panels() {
        let Some(test) = test_gpu::fallback() else { return };
        const SIZE: u32 = 40;
        let rectangle = |left: f32, top: f32, right: f32, bottom: f32| GeRectangle { bottom, left, right, top };
        let whole = rectangle(0.0, 0.0, SIZE as f32, SIZE as f32);
        let (red, green) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        for (scene_scale, frame_scale) in [(0.5, 1.0), (0.75, 1.0), (0.6, 1.5), (0.93, 1.0)] {
            let mut display = Display::new(Arc::default());
            display.gpu = Some(test.gpu());
            display.frame = Some(Frame::new(&test.device, (SIZE, SIZE), frame_scale, scene_scale, true));
            display.key_scenes = Some(None);
            display.commands.keep_depth(false);
            let picture = |display: &mut Display, draws: bool| {
                display.set_view(whole);
                display.clear_color(&whole, red);
                // bars above and below, at rows no scene texel ends at
                display.set_view(rectangle(0.0, 5.0, SIZE as f32, 33.0));
                display.begin_world();
                display.clear_depth(&whole, 1.0);
                display.clear_depth(&rectangle(27.0, 21.0, SIZE as f32, 33.0), 0.0); // a panel in the corner
                if draws {
                    display.drawing();
                    display.clear_color(&whole, green);
                }
                display.finish_world();
                display.read().expect("a read-back")
            };
            let image = picture(&mut display, true);
            for y in 0..SIZE {
                for x in 0..SIZE {
                    let scene = (5..33).contains(&y) && !(x >= 27 && y >= 21);
                    let at = (y * SIZE + x) as usize * 4;
                    let wanted = if scene { [0, 255, 0] } else { [0, 0, 255] }; // BGR
                                                                                // (a scaled frame's read-back mixes the pixels beside an edge)
                    if frame_scale == 1.0 {
                        assert_eq!(image.bgra[at..at + 3], wanted, "{x}, {y} at {scene_scale}");
                    }
                }
            }
            let counts = display.take_counts();
            assert_eq!(counts.submits, 1, "the scene and the frame together");
            assert!(counts.passes <= 3, "the bars' clear, the scene, the frame: {counts:?}");
            let image = picture(&mut display, false);
            assert!(image.bgra.chunks(4).all(|p| p[..3] == [0, 0, 255]), "no world drawn: the frame stays");
        }
    }
}
