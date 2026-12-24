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

use crate::renderer::commands::FrameCommands;
use crate::renderer::gpu::{poll_until, Gpu, GpuConfig, GPU_WAIT_MS};
use crate::renderer::log::{install_wgpu_log, log_line};
use crate::renderer::modes;
use crate::renderer::present::{Copy, CopyPass};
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
    /// A black frame of `size` game pixels, `scale` texels to each.
    fn new(device: &wgpu::Device, size: (u32, u32), scale: f32, depth: bool) -> Frame {
        let side = |side: u32| if scale == 1.0 { side } else { (side as f32 * scale + 0.5) as u32 }.max(1);
        let texels = (side(size.0), side(size.1));
        let read = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC;
        let color = texture(device, texels, COLOR_FORMAT, read);
        let depth = depth.then(|| {
            texture(device, texels, DEPTH_FORMAT, wgpu::TextureUsages::empty()).create_view(&Default::default())
        });
        Frame { color_view: color.create_view(&Default::default()), color, depth, size, viewport: Area::whole(size) }
    }

    fn texels(&self) -> (u32, u32) {
        (self.color.width(), self.color.height())
    }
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
    color: wgpu::RenderPipeline,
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
        let color_target = [Some(wgpu::ColorTargetState {
            format: COLOR_FORMAT,
            blend: Some(wgpu::BlendState { color: constant, alpha: constant }),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let pipeline = |depth: bool| {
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
                depth_stencil: depth.then_some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Always,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: (!depth).then_some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment_main"),
                    compilation_options: Default::default(),
                    targets: &color_target,
                }),
                multiview: None,
                cache: None,
            })
        };
        ClearPass { color: pipeline(false), depth: pipeline(true) }
    }

    fn draw(&self, gpu: &Gpu, commands: &FrameCommands, frame: &Frame, area: Area, clear: Clear) {
        let limit = frame.viewport.within(Area::whole(frame.size));
        let texels = frame.texels();
        let Some([x, y, width, height]) = area.within(limit).texels(frame.size, texels) else { return };
        let load = wgpu::LoadOp::Load;
        let store = wgpu::StoreOp::Store;
        let color = [Some(wgpu::RenderPassColorAttachment {
            view: &frame.color_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store },
        })];
        let (color_attachments, depth, z) = match (clear, &frame.depth) {
            (Clear::Color(_), _) => (&color[..], None, 0.0),
            (Clear::Depth(z), Some(view)) => (&[][..], Some(view), z),
            (Clear::Depth(_), None) => return,
        };
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments,
                depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if let Clear::Color([r, g, b]) = clear {
                pass.set_pipeline(&self.color);
                pass.set_blend_constant(wgpu::Color { r: r.into(), g: g.into(), b: b.into(), a: 1.0 });
            } else {
                pass.set_pipeline(&self.depth);
            }
            pass.set_viewport(0.0, 0.0, texels.0 as f32, texels.1 as f32, z, z);
            pass.set_scissor_rect(x, y, width, height);
            pass.draw(0..3, 0..1);
        }
        commands.submit(&gpu.queue, encoder);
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
    pub(crate) commands: FrameCommands,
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
        let scale = if size == mode {
            modes::render_scale(
                size.1,
                modes::display_info().pixels.map(|p| p.1),
                settings.render_percent(),
                std::env::var("EE_GX_RENDER_SCALE").ok().as_deref(),
            )
        } else {
            1.0
        };
        self.frame = Some(Frame::new(&gpu.device, size, scale, depth));
        settings.edit_screen(|s| s.frame = Some(size));
        true
    }

    /// The frame, the window and the screen's description gone. The GPU stays.
    pub(crate) fn close(&mut self) {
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
        self.frame.is_some()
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
        clears.draw(gpu, &self.commands, frame, Area::rounded(rectangle), clear);
    }

    /// The device and the frame's targets; None without a frame.
    pub(crate) fn targets(&self) -> Option<(&Gpu, FrameTargets<'_>)> {
        let (gpu, frame) = (self.gpu.as_ref()?, self.frame.as_ref()?);
        let targets = FrameTargets {
            device: &gpu.device,
            queue: &gpu.queue,
            color: &frame.color_view,
            color_format: COLOR_FORMAT,
            depth: frame.depth.as_ref(),
            physical: frame.texels(),
            logical: frame.size,
            commands: &self.commands,
        };
        Some((gpu, targets))
    }

    /// The frame read back at the game's size; None without one or when the read-back fails (logged).
    pub(crate) fn read(&mut self) -> Option<FrameImage> {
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
    gpu.queue.submit(Some(encoder.finish()));
    let done = Arc::new(OnceLock::new());
    let signal = done.clone();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
        let _ = signal.set(result.is_ok());
    });
    if !poll_until(gpu, || done.get().is_some()) {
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
        let mut frame = Frame::new(&gpu.device, (8, 8), 1.0, false);
        let clear =
            |frame: &Frame, area, color| clears.draw(&gpu, &FrameCommands::default(), frame, area, Clear::Color(color));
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
        let image = read(&gpu, &Frame::new(&gpu.device, (70, 3), 1.0, true), &mut None).expect("a read-back");
        assert_eq!((image.width, image.height, image.bgra.len()), (70, 3, 70 * 3 * 4));
        assert!(image.bgra.as_chunks::<4>().0.iter().all(|p| *p == [0, 0, 0, 255]));
    }

    #[test]
    fn device_a_scaled_frame_reads_back_at_the_games_size() {
        let Some(test) = test_gpu::fallback() else { return };
        let gpu = test.gpu();
        let frame = Frame::new(&gpu.device, (8, 6), 2.0, false);
        assert_eq!((frame.size, frame.texels()), ((8, 6), (16, 12)));
        let clears = ClearPass::new(&gpu.device);
        let green = Clear::Color([0.0, 1.0, 0.0]);
        clears.draw(&gpu, &FrameCommands::default(), &frame, Area { left: 0, top: 0, right: 4, bottom: 6 }, green);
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
        let frame = Frame::new(&gpu.device, (4, 1), 1.0, true);
        let depth = |area, z| clears.draw(&gpu, &FrameCommands::default(), &frame, area, Clear::Depth(z));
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
}
