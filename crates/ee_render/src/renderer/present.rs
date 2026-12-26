//! The present: each game window's swap chain, the copy of a finished frame onto it (with the brightness gamma),
//! the frame rate limit, the frame latency, and the capture hook that sees every frame before it goes out.
//!
//! The frame is a texture the display hands over. The swap chain's choices
//! are made by [`SwapState`] and [`FrameLimiter`], tested without a device; [`Presenter`] turns them into wgpu calls.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(not(target_os = "emscripten"))]
use ee_base::plat_ui::window::NativeKind;
use ee_base::plat_winit::{GameWindow, SurfaceWindow};
use wgpu::{PresentMode, TextureFormat};

use crate::renderer::commands::FrameCommands;
use crate::renderer::gpu::{wait_for, Gpu, GPU_WAIT_MS};
use crate::renderer::settings::FrameLimit;

/// Presented frames the GPU may be behind by before a present waits for the oldest one's work (DXGI's frame latency).
const MAX_FRAMES_IN_FLIGHT: usize = 2;
/// `get_current_texture` errors logged before going quiet.
const ACQUIRE_ERRORS_LOGGED: u32 = 8;

/// What a window's surface offers.
#[derive(Clone, Debug, Default)]
pub struct SwapCaps {
    pub formats: Vec<TextureFormat>,
    pub present_modes: Vec<PresentMode>,
}

/// A swap chain configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwapConfig {
    pub format: TextureFormat,
    pub width: u32,
    pub height: u32,
    pub mode: PresentMode,
}

/// The no-v-sync choice: the last immediate or mailbox mode the surface lists, else FIFO.
pub fn select_present_mode(caps: &SwapCaps) -> PresentMode {
    let mut mode = PresentMode::Fifo;
    for &candidate in &caps.present_modes {
        if candidate == PresentMode::Immediate || candidate == PresentMode::Mailbox {
            mode = candidate;
        }
    }
    mode
}

/// The format of a window's swap chain: BGRA8Unorm when listed, otherwise the first listed without an sRGB conversion.
/// The frame's texels are already what the screen shows, and wgpu lists the sRGB formats first on every backend: one of
/// them would brighten the picture.
pub fn select_swap_format(caps: &SwapCaps) -> TextureFormat {
    let listed = |wanted: fn(&TextureFormat) -> bool| caps.formats.iter().copied().find(wanted);
    listed(|format| *format == TextureFormat::Bgra8Unorm)
        .or_else(|| listed(|format| !format.is_srgb()))
        .or_else(|| listed(|_| true))
        .unwrap_or(TextureFormat::Bgra8Unorm)
}

/// A window's swap chain as configured.
#[derive(Clone, Copy, Debug, Default)]
pub struct SwapState {
    format: Option<TextureFormat>,
    /// the configuration in force (None: configure at the next present)
    current: Option<SwapConfig>,
}

impl SwapState {
    /// The configuration a present into a `client`-sized window needs, when it is not the one in force.
    /// `unthrottled` (no v-sync wanted, or a frame rate setting) takes the surface's fastest mode, otherwise FIFO.
    pub fn plan(
        &mut self,
        caps: &mut dyn FnMut() -> SwapCaps,
        client: (u32, u32),
        unthrottled: bool,
    ) -> Option<SwapConfig> {
        let mode = if unthrottled { select_present_mode(&caps()) } else { PresentMode::Fifo };
        let format = *self.format.get_or_insert_with(|| select_swap_format(&caps()));
        let wanted = SwapConfig { format, width: client.0, height: client.1, mode };
        (self.current != Some(wanted)).then_some(wanted)
    }

    pub fn configured(&mut self, config: SwapConfig) {
        self.current = Some(config);
    }

    /// No image was acquired: configure again next time.
    pub fn lost(&mut self) {
        self.current = None;
    }
}

/// At most a set number of frames a second.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameLimiter {
    next_us: u64,
}

impl FrameLimiter {
    /// How long to wait before the next frame at `now_us`; a schedule fallen two frames behind restarts.
    pub fn delay(&mut self, now_us: u64, frames_per_second: u64) -> Option<u64> {
        let period = 1_000_000 / frames_per_second;
        let mut wait = None;
        if self.next_us > now_us && self.next_us - now_us < period * 2 {
            wait = Some(self.next_us - now_us);
        } else {
            self.next_us = now_us;
        }
        self.next_us += period;
        wait
    }
}

/// A frame for a window.
pub struct Present<'a> {
    pub window: GameWindow,
    /// the window's client area, in pixels
    pub client: (u32, u32),
    /// the frame and its texture's size
    pub frame: &'a wgpu::TextureView,
    pub frame_size: (u32, u32),
    /// the frame's commands not submitted yet: the copy goes behind them, in one submit
    pub commands: &'a FrameCommands,
    /// wait for v-sync (a flip without `NOVSYNC`)
    pub wait: bool,
    /// the brightness gamma (0 or 1: none)
    pub gamma: f32,
    pub frame_limit: FrameLimit,
}

/// A window's swap chain.
struct Swap {
    surface: wgpu::Surface<'static>,
    state: SwapState,
}

/// A texture copied over the whole of another, stretched when their sizes differ.
pub(crate) struct Copy<'a> {
    pub from: &'a wgpu::TextureView,
    pub from_size: (u32, u32),
    pub to: &'a wgpu::TextureView,
    pub to_format: TextureFormat,
    pub to_size: (u32, u32),
    /// the brightness gamma (0 or 1: none)
    pub gamma: f32,
}

/// The copy's pipeline objects.
pub(crate) struct CopyPass {
    layout: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<TextureFormat, wgpu::RenderPipeline>,
    samplers: [wgpu::Sampler; 2],
    uniform: wgpu::Buffer,
}

const SHADER: &str = r#"
struct P { gamma: vec4f };
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var t: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
struct V { @builtin(position) p: vec4f, @location(0) uv: vec2f };
@vertex fn vertex_main(@builtin(vertex_index) i: u32) -> V {
    var c = array<vec2f, 6>(vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0),
                            vec2f(1.0, 1.0));
    let k = c[i];
    var o: V;
    o.p = vec4f(mix(-1.0, 1.0, k.x), mix(1.0, -1.0, k.y), 0.0, 1.0);
    o.uv = k;
    return o;
}
@fragment fn fragment_main(v: V) -> @location(0) vec4f {
    let c = textureSampleLevel(t, s, v.uv, 0.0);
    if (p.gamma.x > 0.0 && p.gamma.x != 1.0) { return vec4f(pow(c.rgb, vec3f(1.0 / p.gamma.x)), 1.0); }
    return vec4f(c.rgb, 1.0);
}
"#;

impl CopyPass {
    pub(crate) fn new(device: &wgpu::Device) -> CopyPass {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("present"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("present"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("present"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let sampler = |filter| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("present"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: wgpu::FilterMode::Nearest,
                lod_min_clamp: 0.0,
                lod_max_clamp: 0.0,
                ..Default::default()
            })
        };
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("present"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        CopyPass {
            layout,
            shader,
            pipeline_layout,
            pipelines: HashMap::new(),
            samplers: [sampler(wgpu::FilterMode::Nearest), sampler(wgpu::FilterMode::Linear)],
            uniform,
        }
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: TextureFormat) -> &wgpu::RenderPipeline {
        let CopyPass { shader, pipeline_layout, pipelines, .. } = self;
        pipelines.entry(format).or_insert_with(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("present"),
                layout: Some(pipeline_layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vertex_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fragment_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        })
    }

    /// Records the copy. One draw per submission: the draws share the gamma's buffer.
    pub(crate) fn draw(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, copy: &Copy<'_>) {
        let linear = copy.to_size != copy.from_size;
        gpu.queue.write_buffer(&self.uniform, 0, [copy.gamma.to_ne_bytes(), [0; 4], [0; 4], [0; 4]].as_flattened());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(copy.from) },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.samplers[usize::from(linear)]),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("present"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: copy.to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let (width, height) = copy.to_size;
        pass.set_pipeline(self.pipeline(&gpu.device, copy.to_format));
        pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, width, height);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..6, 0..1);
    }
}

/// CPU wall times in microseconds for a profiled frame. Completion waits are for
/// the oldest in-flight submission, not necessarily the frame being shown.
#[derive(Default)]
pub struct PresentStats {
    pub readbacks: u32,
    pub hook: u64,
    pub prepare: u64,
    pub acquire: u64,
    pub submit: u64,
    pub swap: u64,
    pub wait: u64,
    pub limit: u64,
    pub shown: u32,
    pub textures: isize,
    pub texture_bytes: isize,
    pub buffers: isize,
    pub buffer_bytes: isize,
}

pub(super) struct Profile {
    pub stats: PresentStats,
    since: Instant,
}

impl Profile {
    pub fn start() -> Self {
        Self { stats: PresentStats::default(), since: Instant::now() }
    }

    pub fn lap(&mut self) -> u64 {
        let now = Instant::now();
        let us = now.duration_since(self.since).as_micros() as u64;
        self.since = now;
        us
    }
}

/// The game's presents: one swap chain per window, the capture hook, the frame pacing.
pub struct Presenter {
    pub(super) profile: Option<Profile>,
    swaps: HashMap<GameWindow, Swap>,
    copy: Option<CopyPass>,
    /// the GPU work of the last presented frames, oldest first
    frames: VecDeque<Submitted>,
    limiter: FrameLimiter,
    started: Instant,
    /// `EE_GX_NOVSYNC`: never wait for v-sync
    no_vsync: Option<bool>,
    /// wgpu's empty backend draws, which has no swap chain (`EE_WGPU_BACKEND=noop`)
    draws_nothing: Option<bool>,
    wait_timed_out: bool,
    acquire_errors_logged: u32,
    log: fn(&str),
}

impl Presenter {
    pub fn new(log: fn(&str)) -> Self {
        Presenter {
            profile: None,
            swaps: HashMap::new(),
            copy: None,
            frames: VecDeque::new(),
            limiter: FrameLimiter::default(),
            started: Instant::now(),
            no_vsync: None,
            draws_nothing: None,
            wait_timed_out: false,
            acquire_errors_logged: 0,
            log,
        }
    }

    /// The window is gone: its swap chain goes with it.
    pub fn forget(&mut self, window: GameWindow) {
        self.swaps.remove(&window);
    }

    /// Shows `present.frame` in its window; false when nothing was shown (no surface for the window, or no image
    /// acquired).
    pub fn present(&mut self, gpu: &Gpu, present: &Present<'_>) -> bool {
        if *self.draws_nothing.get_or_insert_with(|| gpu.adapter.get_info().backend == wgpu::Backend::Noop) {
            return false;
        }
        let no_vsync = *self.no_vsync.get_or_insert_with(|| std::env::var_os("EE_GX_NOVSYNC").is_some());
        let unthrottled = !present.wait || present.frame_limit != FrameLimit::VSync || no_vsync;
        let swap = match self.swaps.entry(present.window) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let Some(window) = present.window.surface_window() else { return false };
                let Some(surface) = create_swap_surface(&gpu.instance, window) else { return false };
                entry.insert(Swap { surface, state: SwapState::default() })
            }
        };
        let surface = &swap.surface;
        let mut caps = || {
            let caps = surface.get_capabilities(&gpu.adapter);
            SwapCaps { formats: caps.formats, present_modes: caps.present_modes }
        };
        if let Some(config) = swap.state.plan(&mut caps, present.client, unthrottled) {
            surface.configure(
                &gpu.device,
                &wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: config.format,
                    width: config.width,
                    height: config.height,
                    present_mode: config.mode,
                    desired_maximum_frame_latency: 2,
                    alpha_mode: wgpu::CompositeAlphaMode::Auto,
                    view_formats: Vec::new(),
                },
            );
            swap.state.configured(config);
        }
        let image = match swap.surface.get_current_texture() {
            Ok(image) => image,
            Err(error) => {
                swap.state.lost();
                if self.acquire_errors_logged < ACQUIRE_ERRORS_LOGGED {
                    self.acquire_errors_logged += 1;
                    (self.log)(&format!("GX: no swap chain image: {error}"));
                }
                return false;
            }
        };
        if let Some(p) = &mut self.profile {
            p.stats.acquire += p.lap();
        }
        let view = image.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let copy = Copy {
            from: present.frame,
            from_size: present.frame_size,
            to: &view,
            to_format: image.texture.format(),
            to_size: (image.texture.width(), image.texture.height()),
            gamma: present.gamma,
        };
        let copies = self.copy.get_or_insert_with(|| CopyPass::new(&gpu.device));
        present.commands.encode(&gpu.device, |encoder| copies.draw(gpu, encoder, &copy));
        let submission = present.commands.submit(&gpu.queue).expect("the copy, just recorded");
        let done = Submitted::new(gpu, submission);
        drop(view);
        if let Some(p) = &mut self.profile {
            p.stats.submit += p.lap();
        }
        image.present();
        present.window.reveal_if_deferred();
        if let Some(p) = &mut self.profile {
            p.stats.swap += p.lap();
        }
        self.pace(gpu, done);
        if let Some(p) = &mut self.profile {
            p.stats.wait += p.lap();
        }
        if let FrameLimit::AtMost(frames) = present.frame_limit {
            let now = self.started.elapsed().as_micros() as u64;
            if let Some(wait) = self.limiter.delay(now, u64::from(frames.get())) {
                std::thread::sleep(Duration::from_micros(wait));
            }
        }
        if let Some(p) = &mut self.profile {
            p.stats.limit += p.lap();
            p.stats.shown += 1;
            let hal = gpu.device.get_internal_counters().hal;
            p.stats.textures = hal.textures.read();
            p.stats.texture_bytes = hal.texture_memory.read();
            p.stats.buffers = hal.buffers.read();
            p.stats.buffer_bytes = hal.buffer_memory.read();
        }
        true
    }

    /// A frame drawn but not shown (a minimized window, no swap chain image): the GPU's lag is limited all the same.
    pub fn skipped(&mut self, gpu: &Gpu) {
        // (an empty submission: a place in the queue after all the frame's)
        self.pace(gpu, Submitted::new(gpu, gpu.queue.submit(None)));
    }

    /// Waits while the GPU is more than [`MAX_FRAMES_IN_FLIGHT`] frames behind the one `done` stands for. Without a
    /// limit the resources of the frames in flight pile up (on WARP, past DX12's 2048 shader-visible samplers).
    fn pace(&mut self, gpu: &Gpu, done: Submitted) {
        self.frames.push_back(done);
        while self.frames.len() > MAX_FRAMES_IN_FLIGHT {
            let oldest = self.frames.pop_front().expect("more than two");
            if !wait_for(gpu, &oldest.submission, || oldest.done()) && !self.wait_timed_out {
                self.wait_timed_out = true;
                (self.log)(&format!("GX: a presented frame is unfinished after {GPU_WAIT_MS} ms; not waiting for it"));
            }
        }
    }
}

/// A frame's last submission.
struct Submitted {
    submission: wgpu::SubmissionIndex,
    /// set when the GPU has finished it and everything before it
    done: Arc<AtomicBool>,
}

impl Submitted {
    /// `submission`, the last one so far.
    fn new(gpu: &Gpu, submission: wgpu::SubmissionIndex) -> Submitted {
        let done = Arc::new(AtomicBool::new(false));
        let signal = done.clone();
        gpu.queue.on_submitted_work_done(move || signal.store(true, Ordering::SeqCst));
        Submitted { submission, done }
    }

    fn done(&self) -> bool {
        self.done.load(Ordering::SeqCst)
    }
}

/// wgpu retains the window for the lifetime of the surface. Win32 and AppKit
/// require the window thread to acquire the native handle.
#[cfg(target_os = "emscripten")]
fn create_swap_surface(_instance: &wgpu::Instance, window: SurfaceWindow) -> Option<wgpu::Surface<'static>> {
    match window {}
}

#[cfg(not(target_os = "emscripten"))]
fn create_swap_surface(instance: &wgpu::Instance, window: SurfaceWindow) -> Option<wgpu::Surface<'static>> {
    let dispatch = surface_on_window_thread(window.kind());
    let target = window.into_window();
    if dispatch {
        let instance = instance.clone();
        return ee_base::plat_winit::dispatch_main(move || instance.create_surface(target).ok()).flatten();
    }
    instance.create_surface(target).ok()
}

#[cfg(not(target_os = "emscripten"))]
fn surface_on_window_thread(kind: NativeKind) -> bool {
    match kind {
        NativeKind::Win32 | NativeKind::AppKit => true,
        NativeKind::Wayland | NativeKind::X11 => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_shader_validates() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("the WGSL parses");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("the WGSL validates");
    }

    fn caps(formats: Vec<TextureFormat>, present_modes: Vec<PresentMode>) -> SwapCaps {
        SwapCaps { formats, present_modes }
    }

    fn offered() -> SwapCaps {
        caps(
            vec![TextureFormat::Rgba8Unorm, TextureFormat::Bgra8Unorm],
            vec![PresentMode::Fifo, PresentMode::Immediate],
        )
    }

    #[test]
    fn present_mode_selection_picks_the_last_of_immediate_and_mailbox() {
        let modes = |modes| caps(vec![], modes);
        assert_eq!(select_present_mode(&modes(vec![PresentMode::Fifo])), PresentMode::Fifo);
        assert_eq!(
            select_present_mode(&modes(vec![PresentMode::Mailbox, PresentMode::Immediate])),
            PresentMode::Immediate
        );
        assert_eq!(
            select_present_mode(&modes(vec![PresentMode::Immediate, PresentMode::Mailbox])),
            PresentMode::Mailbox
        );
    }

    #[test]
    fn swap_format_selection_prefers_bgra_and_avoids_srgb() {
        let formats = |formats| caps(formats, vec![]);
        assert_eq!(
            select_swap_format(&formats(vec![TextureFormat::Rgba8Unorm, TextureFormat::Bgra8Unorm])),
            TextureFormat::Bgra8Unorm
        );
        assert_eq!(select_swap_format(&formats(vec![TextureFormat::Rgba8Unorm])), TextureFormat::Rgba8Unorm);
        assert_eq!(select_swap_format(&formats(vec![])), TextureFormat::Bgra8Unorm);
        // DX12's and Metal's lists as wgpu gives them: the sRGB formats first
        assert_eq!(
            select_swap_format(&formats(vec![TextureFormat::Bgra8UnormSrgb, TextureFormat::Bgra8Unorm])),
            TextureFormat::Bgra8Unorm
        );
        assert_eq!(
            select_swap_format(&formats(vec![TextureFormat::Rgba8UnormSrgb, TextureFormat::Rgba8Unorm])),
            TextureFormat::Rgba8Unorm
        );
        assert_eq!(
            select_swap_format(&formats(vec![TextureFormat::Bgra8UnormSrgb])),
            TextureFormat::Bgra8UnormSrgb,
            "a surface that offers nothing else"
        );
    }

    #[test]
    fn the_first_present_configures_fifo_and_prefers_bgra_then_keeps_it() {
        let mut state = SwapState::default();
        let mut asked = 0;
        let mut ask = || {
            asked += 1;
            offered()
        };
        let config = state.plan(&mut ask, (1024, 768), false).unwrap();
        assert_eq!(
            config,
            SwapConfig { format: TextureFormat::Bgra8Unorm, width: 1024, height: 768, mode: PresentMode::Fifo }
        );
        state.configured(config);
        assert_eq!(state.plan(&mut ask, (1024, 768), false), None, "a second present keeps the configuration");
        assert_eq!(asked, 1, "the surface is asked once");
    }

    #[test]
    fn a_resized_window_reconfigures() {
        let mut state = SwapState::default();
        let config = state.plan(&mut offered, (1024, 768), false).unwrap();
        state.configured(config);
        let resized = state.plan(&mut offered, (800, 600), false).unwrap();
        assert_eq!((resized.width, resized.height, resized.format), (800, 600, TextureFormat::Bgra8Unorm));
    }

    #[test]
    fn an_unthrottled_present_takes_the_fastest_mode_and_the_same_format() {
        let mut state = SwapState::default();
        let config = state.plan(&mut offered, (1024, 768), true).unwrap();
        assert_eq!(
            config,
            SwapConfig { format: TextureFormat::Bgra8Unorm, width: 1024, height: 768, mode: PresentMode::Immediate }
        );
    }

    #[test]
    fn a_lost_image_reconfigures_next_time() {
        let mut state = SwapState::default();
        let config = state.plan(&mut offered, (1024, 768), false).unwrap();
        state.configured(config);
        state.lost();
        assert_eq!(state.plan(&mut offered, (1024, 768), false), Some(config));
    }

    #[test]
    fn the_frame_limiter_waits_for_the_next_frame() {
        let mut limiter = FrameLimiter::default();
        assert_eq!(limiter.delay(1_000_000, 10), None, "the first frame only sets the clock");
        assert_eq!(limiter.delay(1_050_000, 10), Some(50_000));
        // too far behind: the schedule restarts instead of bursting
        assert_eq!(limiter.delay(9_000_000, 10), None);
    }

    #[test]
    fn surface_creation_obeys_window_thread_requirements() {
        assert!(surface_on_window_thread(NativeKind::Win32));
        assert!(surface_on_window_thread(NativeKind::AppKit));
        assert!(!surface_on_window_thread(NativeKind::X11));
        assert!(!surface_on_window_thread(NativeKind::Wayland));
    }

    /// Frames nobody is shown (a minimized window) must not let the CPU run away from the GPU.
    #[test]
    fn device_skipped_frames_keep_the_gpu_within_two_frames() {
        let Some(test) = crate::renderer::test_gpu::fallback() else { return };
        let gpu = test.gpu();
        let (big, _) = crate::renderer::test_gpu::target(&test, (1024, 1024));
        let view = big.create_view(&Default::default());
        let mut presenter = Presenter::new(|line| panic!("{line}"));
        for _ in 0..20 {
            for _ in 0..8 {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let whole = (1024, 1024);
                let format = TextureFormat::Bgra8Unorm;
                let from = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: 32, height: 32, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let from = &from.create_view(&Default::default());
                let copy = Copy { from, from_size: (32, 32), to: &view, to_format: format, to_size: whole, gamma: 0.0 };
                presenter.copy.get_or_insert_with(|| CopyPass::new(&gpu.device)).draw(&gpu, &mut encoder, &copy);
                gpu.queue.submit(Some(encoder.finish()));
            }
            presenter.skipped(&gpu);
            let behind = presenter.frames.iter().filter(|frame| !frame.done()).count();
            assert!(behind <= MAX_FRAMES_IN_FLIGHT, "{behind} frames behind");
        }
    }
}
