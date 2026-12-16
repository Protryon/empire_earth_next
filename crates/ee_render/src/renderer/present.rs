//! The present: each game window's swap chain, the copy of a finished frame onto it (with the brightness gamma),
//! the frame rate limit, the frame latency, and the capture hook that sees every frame before it goes out.
//!
//! The frame is a texture the display hands over (GX's back buffer until `iced` Phase 3). The swap chain's choices
//! are made by [`SwapState`] and [`FrameLimiter`], tested without a device; [`Presenter`] turns them into wgpu calls.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ee_base::plat_ui::window::{
    PlatNativeWindow as NativeWindow, PLAT_NATIVE_APPKIT, PLAT_NATIVE_WAYLAND, PLAT_NATIVE_WIN32, PLAT_NATIVE_X11,
};
use wgpu::{PresentMode, SurfaceTargetUnsafe, TextureFormat};

use crate::gx::gx::PresentHook;
use crate::renderer::gpu::Gpu;

/// Presented frames the GPU may be behind by before a present waits for the oldest one's work (DXGI's frame latency).
const MAX_FRAMES_IN_FLIGHT: usize = 2;
/// How long a wait for the GPU polls before it gives up (and says so).
const GPU_WAIT_MS: u64 = 10_000;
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

/// The first-time format choice: BGRA8Unorm when listed, otherwise the first listed (or BGRA8Unorm).
pub fn select_swap_format(caps: &SwapCaps) -> TextureFormat {
    if caps.formats.contains(&TextureFormat::Bgra8Unorm) {
        TextureFormat::Bgra8Unorm
    } else {
        caps.formats.first().copied().unwrap_or(TextureFormat::Bgra8Unorm)
    }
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
    /// `unthrottled` (no v-sync wanted, or a frame rate setting) takes the surface's fastest mode and, the first
    /// time, its first format as listed (the original's choice); otherwise FIFO and BGRA when offered.
    pub fn plan(
        &mut self,
        caps: &mut dyn FnMut() -> SwapCaps,
        client: (u32, u32),
        unthrottled: bool,
    ) -> Option<SwapConfig> {
        let mut mode = PresentMode::Fifo;
        if unthrottled {
            let caps = caps();
            mode = select_present_mode(&caps);
            if self.format.is_none() {
                self.format = caps.formats.first().copied();
            }
        }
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
    pub window: NativeWindow,
    /// the window's client area, in pixels
    pub client: (u32, u32),
    /// the frame and its texture's size
    pub frame: &'a wgpu::TextureView,
    pub frame_size: (u32, u32),
    /// wait for v-sync (a flip without `NOVSYNC`)
    pub wait: bool,
    /// the brightness gamma (0 or 1: none)
    pub gamma: f32,
    /// the frame rate setting (0: none; < 0: as fast as possible)
    pub frame_limit: i64,
}

/// A window's swap chain.
struct Swap {
    surface: wgpu::Surface<'static>,
    state: SwapState,
}

/// The present's pipeline objects.
struct CopyPass {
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
    fn new(device: &wgpu::Device) -> CopyPass {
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
}

/// The game's presents: one swap chain per window, the capture hook, the frame pacing.
pub struct Presenter {
    swaps: HashMap<usize, Swap>,
    copy: Option<CopyPass>,
    /// the GPU work of the last presented frames, oldest first
    frames: VecDeque<Arc<AtomicBool>>,
    limiter: FrameLimiter,
    started: Instant,
    /// `EE_GX_NOVSYNC`: never wait for v-sync
    no_vsync: Option<bool>,
    wait_timed_out: bool,
    acquire_errors_logged: u32,
    /// the capture hook (the fixture's `frame.bmp`): sees every frame before it is presented
    pub hook: Option<PresentHook>,
    log: fn(&str),
}

impl Presenter {
    pub fn new(log: fn(&str)) -> Self {
        Presenter {
            swaps: HashMap::new(),
            copy: None,
            frames: VecDeque::new(),
            limiter: FrameLimiter::default(),
            started: Instant::now(),
            no_vsync: None,
            wait_timed_out: false,
            acquire_errors_logged: 0,
            hook: None,
            log,
        }
    }

    /// The window (its platform handle, [`NativeWindow::window`]) is gone: its swap chain goes with it.
    pub fn forget(&mut self, window: *mut core::ffi::c_void) {
        self.swaps.remove(&window.addr());
    }

    /// Shows `present.frame` in its window; false when nothing was shown (no surface for the window, or no image
    /// acquired).
    pub fn present(&mut self, gpu: &Gpu, present: &Present<'_>) -> bool {
        let no_vsync = *self.no_vsync.get_or_insert_with(|| std::env::var_os("EE_GX_NOVSYNC").is_some());
        let unthrottled = !present.wait || present.frame_limit != 0 || no_vsync;
        let swap = match self.swaps.entry(present.window.window.addr()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let Some(surface) = create_swap_surface(&gpu.instance, &present.window) else { return false };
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
        let view = image.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (width, height) = (image.texture.width(), image.texture.height());
        let linear = (width, height) != present.frame_size;
        let copy = self.copy.get_or_insert_with(|| CopyPass::new(&gpu.device));
        gpu.queue.write_buffer(&copy.uniform, 0, &[present.gamma.to_ne_bytes(), [0; 4], [0; 4], [0; 4]].concat());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present"),
            layout: &copy.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: copy.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(present.frame) },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&copy.samplers[usize::from(linear)]),
                },
            ],
        });
        let pipeline = copy.pipeline(&gpu.device, image.texture.format()).clone();
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
            pass.set_pipeline(&pipeline);
            pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, width, height);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..6, 0..1);
        }
        gpu.queue.submit(Some(encoder.finish()));
        let done = Arc::new(AtomicBool::new(false));
        let signal = done.clone();
        gpu.queue.on_submitted_work_done(move || signal.store(true, Ordering::SeqCst));
        drop(view);
        image.present();
        self.frames.push_back(done);
        while self.frames.len() > MAX_FRAMES_IN_FLIGHT {
            let oldest = self.frames.pop_front().expect("more than two");
            self.wait_for(gpu, &oldest);
        }
        if present.frame_limit > 0 {
            let now = self.started.elapsed().as_micros() as u64;
            if let Some(wait) = self.limiter.delay(now, present.frame_limit as u64) {
                std::thread::sleep(Duration::from_micros(wait));
            }
        }
        true
    }

    /// Polls the device until the work `done` stands for has finished, at most `GPU_WAIT_MS` (no blocking wait: a
    /// blocking device poll never returned in an x64 session on DX12/WARP).
    fn wait_for(&mut self, gpu: &Gpu, done: &AtomicBool) {
        let start = Instant::now();
        let mut spin = 0u64;
        while !done.load(Ordering::SeqCst) {
            let _ = gpu.device.poll(wgpu::PollType::Poll);
            gpu.instance.poll_all(false);
            if done.load(Ordering::SeqCst) {
                break;
            }
            if start.elapsed() > Duration::from_millis(GPU_WAIT_MS) {
                if !self.wait_timed_out {
                    self.wait_timed_out = true;
                    (self.log)(&format!(
                        "GX: a presented frame is unfinished after {GPU_WAIT_MS} ms; not waiting for it"
                    ));
                }
                break;
            }
            if spin > 1000 {
                std::thread::sleep(Duration::from_millis(1));
            } else if spin > 64 {
                std::thread::yield_now();
            }
            spin += 1;
        }
    }
}

fn create_swap_surface(instance: &wgpu::Instance, native: &NativeWindow) -> Option<wgpu::Surface<'static>> {
    if native.kind == PLAT_NATIVE_APPKIT {
        // wgpu attaches a CAMetalLayer to the NSView. AppKit requires that work on the main thread even when the
        // first present comes from the graphics thread. The synchronous call completes before the window can be
        // released.
        let instance = instance.clone();
        let view = native.window.expose_provenance();
        return ee_base::plat_winit::dispatch_main(move || {
            let native = NativeWindow {
                kind: PLAT_NATIVE_APPKIT,
                window: std::ptr::with_exposed_provenance_mut(view),
                ..Default::default()
            };
            surface_of(&instance, &native)
        })
        .flatten();
    }
    surface_of(instance, native)
}

fn surface_of(instance: &wgpu::Instance, native: &NativeWindow) -> Option<wgpu::Surface<'static>> {
    let target = surface_target(native)?;
    // SAFETY: The platform window owns these handles until its swap chain is forgotten (the primary surface's
    // release). AppKit callers run on the main thread, where wgpu may access the view.
    unsafe { instance.create_surface_unsafe(target) }.ok()
}

/// Convert the platform window into a matching display and window pair.
fn surface_target(native: &NativeWindow) -> Option<SurfaceTargetUnsafe> {
    use raw_window_handle::*;
    use std::ptr::NonNull;
    let window = NonNull::new(native.window)?;
    let handles = |display: RawDisplayHandle, window: RawWindowHandle| {
        Some(SurfaceTargetUnsafe::RawHandle { raw_display_handle: display, raw_window_handle: window })
    };
    match native.kind {
        PLAT_NATIVE_WIN32 => {
            let mut window = Win32WindowHandle::new(std::num::NonZeroIsize::new(native.window as isize)?);
            window.hinstance = std::num::NonZeroIsize::new(native.display as isize);
            handles(RawDisplayHandle::Windows(WindowsDisplayHandle::new()), RawWindowHandle::Win32(window))
        }
        PLAT_NATIVE_X11 => {
            let window = XlibWindowHandle::new(window.as_ptr() as usize as std::ffi::c_ulong);
            let display = XlibDisplayHandle::new(Some(NonNull::new(native.display)?), 0);
            handles(RawDisplayHandle::Xlib(display), RawWindowHandle::Xlib(window))
        }
        PLAT_NATIVE_WAYLAND => {
            let window = WaylandWindowHandle::new(window);
            let display = WaylandDisplayHandle::new(NonNull::new(native.display)?);
            handles(RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(window))
        }
        PLAT_NATIVE_APPKIT => handles(
            RawDisplayHandle::AppKit(AppKitDisplayHandle::new()),
            RawWindowHandle::AppKit(AppKitWindowHandle::new(window)),
        ),
        _ => None,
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
    fn swap_format_selection_prefers_bgra_else_the_first() {
        let formats = |formats| caps(formats, vec![]);
        assert_eq!(
            select_swap_format(&formats(vec![TextureFormat::Rgba8Unorm, TextureFormat::Bgra8Unorm])),
            TextureFormat::Bgra8Unorm
        );
        assert_eq!(select_swap_format(&formats(vec![TextureFormat::Rgba8Unorm])), TextureFormat::Rgba8Unorm);
        assert_eq!(select_swap_format(&formats(vec![])), TextureFormat::Bgra8Unorm);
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
    fn an_unthrottled_present_takes_the_fastest_mode_and_the_first_format() {
        let mut state = SwapState::default();
        let config = state.plan(&mut offered, (1024, 768), true).unwrap();
        // the frame-limit path takes formats[0] as is (no BGRA preference), as the original did
        assert_eq!(
            config,
            SwapConfig { format: TextureFormat::Rgba8Unorm, width: 1024, height: 768, mode: PresentMode::Immediate }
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
    fn native_kinds_without_a_surface_are_refused() {
        assert!(surface_target(&NativeWindow::default()).is_none());
        for kind in [PLAT_NATIVE_WIN32, PLAT_NATIVE_X11, PLAT_NATIVE_WAYLAND, PLAT_NATIVE_APPKIT] {
            assert!(surface_target(&NativeWindow { kind, ..Default::default() }).is_none());
        }
        // No display for Xlib or Wayland, and the retired Metal layer tag must never be read as a view.
        for kind in [PLAT_NATIVE_X11, PLAT_NATIVE_WAYLAND, 4] {
            let n = NativeWindow { kind, window: std::ptr::dangling_mut(), ..Default::default() };
            assert!(surface_target(&n).is_none());
        }
    }

    #[test]
    fn native_handles_keep_their_platform_and_identity() {
        use raw_window_handle::{RawDisplayHandle as Display, RawWindowHandle as Window};
        let mut tokens = [0u8; 2];
        let [display, window] = tokens.each_mut().map(|v| std::ptr::from_mut(v).cast());
        let pair = |kind| {
            let native = NativeWindow { kind, display, window };
            let Some(SurfaceTargetUnsafe::RawHandle { raw_display_handle, raw_window_handle }) =
                surface_target(&native)
            else {
                panic!("missing raw handles for kind {kind}")
            };
            (raw_display_handle, raw_window_handle)
        };

        let (Display::Windows(_), Window::Win32(win)) = pair(1) else { panic!("expected Win32") };
        assert_eq!(win.hwnd.get(), window as isize);
        assert_eq!(win.hinstance.unwrap().get(), display as isize);

        let (Display::Xlib(x), Window::Xlib(win)) = pair(2) else { panic!("expected Xlib") };
        assert_eq!(x.display.unwrap().as_ptr(), display);
        assert_eq!(win.window, window as usize as std::ffi::c_ulong);

        let (Display::Wayland(wl), Window::Wayland(win)) = pair(3) else { panic!("expected Wayland") };
        assert_eq!(wl.display.as_ptr(), display);
        assert_eq!(win.surface.as_ptr(), window);

        let (Display::AppKit(_), Window::AppKit(view)) = pair(5) else { panic!("expected AppKit") };
        assert_eq!(view.ns_view.as_ptr(), window);
    }
}
