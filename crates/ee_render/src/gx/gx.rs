//! GX's logic behind one lock: the object table, the CPU/GPU bookkeeping of the surfaces, the blits, the pass and ring
//! tracking and presentation. Everything that talks to a GPU goes through [`Backend`], so all of this runs against a fake
//! in `cargo test`; the real backend is thin (`gpu.rs`).

use slab::Slab;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use crate::gx::abi::*;
use crate::gx::keys::{BlitFilter, BlitMode};
use crate::gx::modes::{self, DisplayInfo};
use crate::gx::surface::{cpu_blt, CpuTarget, CpuView, Surface, SurfaceId};
use crate::gx::uniform::{self, BlitUniform};
pub use ee_base::plat_winit::GameWindow;

pub const UNIFORM_RING_SIZE: u64 = 8 << 20;
pub const UNIFORM_BINDING: u64 = 2048;

const XRGB32: GxPixelFormat = GxPixelFormat::rgb(32, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff);
const RGB565: GxPixelFormat = GxPixelFormat::rgb(16, 0xf800, 0x07e0, 0x001f);

pub fn mode_format(bits: u32) -> GxPixelFormat {
    if bits == 16 {
        RGB565
    } else {
        XRGB32
    }
}

/// What a read-back answered.
#[derive(Debug, PartialEq, Eq)]
pub enum ReadBack {
    /// the rows, `width * 4` bytes each
    Pixels(Vec<u8>),
    Failed,
    TimedOut,
}

/// A texture's size in texels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TexSize {
    pub width: u32,
    pub height: u32,
}

impl TexSize {
    pub const fn new(width: u32, height: u32) -> TexSize {
        TexSize { width, height }
    }

    /// The size as one layer of a wgpu texture.
    pub fn extent(self) -> wgpu::Extent3d {
        wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 }
    }
}

/// What a surface's texture holds: colour (BGRA, sampled, its MIP levels) or depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureKind {
    Color { mip_levels: u32 },
    Depth,
}

/// A surface's texture as the backend makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureDesc {
    pub size: TexSize,
    pub kind: TextureKind,
}

/// A blit's draw into the open pass (`DrawBlit`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlitDraw {
    /// the target's texture size
    pub size: TexSize,
    pub source: Option<SurfaceId>,
    pub filter: BlitFilter,
    pub mode: BlitMode,
    pub depth: bool,
    pub uniform_offset: u32,
}

pub use crate::renderer::gpu::{AdapterInfo, GpuConfig, GpuError};

/// What the UI overlay draws into (docs/progress/iced-migration-plan.md): the device, and the back buffer's texture
/// view, format and size in texels (`physical`) and in the game's pixels (`logical`; they differ under a render
/// scale).
pub struct OverlayTarget<'a> {
    pub adapter: &'a wgpu::Adapter,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub view: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    pub physical: (u32, u32),
    pub logical: (u32, u32),
}

/// Everything GX needs of a GPU. The real one is `gpu::WgpuBackend`.
pub trait Backend {
    fn start(&mut self, config: &GpuConfig) -> Result<AdapterInfo, GpuError>;
    fn create_texture(&mut self, id: SurfaceId, desc: TextureDesc) -> bool;
    fn release_surface(&mut self, id: SurfaceId);
    /// Copies `data` into the uniform ring at `offset`.
    fn write_uniforms(&mut self, offset: u64, data: &[u8]);
    fn upload_level(&mut self, top: SurfaceId, mip: u32, size: TexSize, bgra: &[u8]);
    fn read_texture(&mut self, id: SurfaceId, size: TexSize) -> ReadBack;
    fn begin_pass(&mut self, target: SurfaceId, depth: Option<SurfaceId>);
    fn end_pass(&mut self);
    fn submit(&mut self);
    fn draw_blit(&mut self, draw: &BlitDraw);
    /// Hands surface `target`'s texture to `draw` (the UI overlay, [`Gx::draw_overlay`]); a fake has none.
    fn overlay(&mut self, _target: SurfaceId, _logical: (u32, u32), _draw: &mut dyn FnMut(&OverlayTarget<'_>)) {}
    /// Hands the scene's colour target and its depth buffer to `draw` (the new renderer's passes,
    /// [`Gx::draw_into_frame`]); a fake has none.
    fn frame_targets(
        &mut self,
        _target: SurfaceId,
        _depth: Option<SurfaceId>,
        _logical: (u32, u32),
        _draw: &mut dyn FnMut(&crate::renderer::FrameTargets<'_>),
    ) {
    }
    /// The live GPU objects (the device tests' leak check); a fake has none.
    fn live(&self) -> LiveCounts {
        LiveCounts::default()
    }
}

/// The GPU objects alive now: `cached_groups` are the bind groups GX holds (per texture and the white texture's), the
/// rest wgpu-hal's counters (raw objects not yet destroyed, including those kept by submissions in flight).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiveCounts {
    pub cached_groups: usize,
    pub bind_groups: isize,
    pub textures: isize,
    pub texture_views: isize,
    pub samplers: isize,
    pub buffers: isize,
    /// submissions the GPU has not finished
    pub in_flight: usize,
}

/// The platform layer and the environment.
pub trait Platform {
    fn env(&self, name: &str) -> Option<String>;
    fn log(&self, line: &str);
    fn client_size(&self, window: GameWindow) -> (i32, i32);
    fn display_info(&self) -> DisplayInfo;
    fn now_ms(&self) -> u64;
    fn now_us(&self) -> u64;
    fn sleep_us(&self, microseconds: u64);
    fn redirect_stderr(&self, path: &str);
    fn install_wgpu_log(&self, level: &str);
}

/// A present to run after the hook has seen the frame (the hook runs outside the state borrow, it may call back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentRequest {
    pub primary: SurfaceId,
    pub source: SurfaceId,
    pub wait: bool,
}

/// A frame ready for its window (`Gx::prepare_present`): the presenter's inputs.
#[derive(Clone, Copy, Debug)]
pub struct PresentFrame {
    pub window: GameWindow,
    /// the window's client area, in pixels
    pub client: (u32, u32),
    /// the surface whose texture is the frame (None: none, the frame is white)
    pub texture: Option<SurfaceId>,
    /// wait for v-sync
    pub wait: bool,
    /// the brightness gamma
    pub gamma: f32,
    /// the frame rate setting
    pub frame_limit: i64,
}

/// A `Blt` or `Flip` result: what to tell the caller, and a present left for the caller to run.
pub struct Outcome {
    pub result: GxResult,
    pub present: Option<PresentRequest>,
}

/// The display settings (`GXSetRenderPercent` and the others) and the requests the game's other threads leave for the
/// graphics thread: the settings code and the map's teardown write them, without GX's lock; the frame reads them.
#[derive(Debug)]
pub struct DisplaySettings {
    render_percent: AtomicU32,
    frame_limit: AtomicI64,
    brightness_bits: AtomicU32,
    stats_every: AtomicU64,
    map_released: AtomicBool,
    /// TEST ONLY: the capture hook, run before every presented frame (the fixture's `frame.bmp`).
    capture_hook: std::sync::Mutex<Option<PresentHook>>,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        DisplaySettings {
            render_percent: AtomicU32::new(100),
            frame_limit: AtomicI64::new(0),
            brightness_bits: AtomicU32::new(1.0f32.to_bits()),
            stats_every: AtomicU64::new(0),
            map_released: AtomicBool::new(false),
            capture_hook: std::sync::Mutex::new(None),
        }
    }
}

impl DisplaySettings {
    pub fn set_render_percent(&self, percent: u32) {
        self.render_percent.store(percent.clamp(50, 100), Ordering::Relaxed);
    }

    pub fn render_percent(&self) -> u32 {
        self.render_percent.load(Ordering::Relaxed)
    }

    pub fn set_frame_limit(&self, frames_per_second: i64) {
        self.frame_limit.store(frames_per_second, Ordering::Relaxed);
    }

    pub fn frame_limit(&self) -> i64 {
        self.frame_limit.load(Ordering::Relaxed)
    }

    pub fn set_brightness(&self, gamma: f32) {
        let gamma = if gamma > 0.25 && gamma < 4.0 { gamma } else { 1.0 };
        self.brightness_bits.store(gamma.to_bits(), Ordering::Relaxed);
    }

    pub fn brightness(&self) -> f32 {
        f32::from_bits(self.brightness_bits.load(Ordering::Relaxed))
    }

    /// The renderer's stats line every `frames` frames (0: none; `EE_RENDER_STATS`).
    pub fn set_stats_every(&self, frames: u64) {
        self.stats_every.store(frames, Ordering::Relaxed);
    }

    pub fn stats_every(&self) -> u64 {
        self.stats_every.load(Ordering::Relaxed)
    }

    /// The active map was destroyed: the next frame drops the dynamic meshes it made.
    pub fn release_map(&self) {
        self.map_released.store(true, Ordering::Release);
    }

    /// Whether a map was destroyed since the last call (the request taken).
    pub fn take_map_released(&self) -> bool {
        self.map_released.swap(false, Ordering::Acquire)
    }

    /// TEST ONLY: the capture hook, set from the fixture's thread.
    pub fn set_capture_hook(&self, hook: Option<PresentHook>) {
        *self.capture_hook.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = hook;
    }

    /// The capture hook, if one is set.
    pub fn capture_hook(&self) -> Option<PresentHook> {
        *self.capture_hook.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// A frame read back from the GPU: 32-bit BGRA rows, top down.
pub struct FrameImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// A frame about to be presented, as the test present hook sees it: it can read itself back (with the display the
/// present holds: the hook calls nothing that locks it).
pub struct PresentedFrame<'a> {
    read: &'a mut dyn FnMut() -> Option<FrameImage>,
}

impl<'a> PresentedFrame<'a> {
    pub fn new(read: &'a mut dyn FnMut() -> Option<FrameImage>) -> Self {
        PresentedFrame { read }
    }

    /// The frame read back from the GPU; None for an implausible size or a failed read-back.
    pub fn read(self) -> Option<FrameImage> {
        (self.read)()
    }
}

/// The test hook run before every presented frame (`gx::ffi::test_set_present_hook`; ee_game's fixture).
pub type PresentHook = fn(PresentedFrame<'_>);

pub struct Gx<B: Backend, P: Platform> {
    pub backend: B,
    pub plat: P,
    surfaces: Slab<Surface>,
    // the device
    started: bool,
    failed: bool,
    pub adapter: AdapterInfo,
    // the command stream
    pub pass_open: bool,
    pub pass_target: Option<SurfaceId>,
    pub pass_depth: Option<SurfaceId>,
    pub serial: u64,
    /// the uniform ring's first free byte
    pub uniform_offset: u64,
    // the display settings
    pub settings: Arc<DisplaySettings>,
    // diagnostics and caches of the environment
    pub null3d_ms: i64,
    pub draw_scene: bool,
    pub next_key_scene: u64,
    render_scale_override: Option<Option<String>>,
    last_present_size: (u32, u32),
    /// the surface the last present showed: the back buffer the overlay draws into
    last_present_source: Option<SurfaceId>,
    /// the target of the last 3D draw: the scene the new renderer's passes draw into
    pub scene_target: Option<SurfaceId>,
}

impl<B: Backend, P: Platform> Gx<B, P> {
    pub fn new(backend: B, plat: P) -> Self {
        Self::with_settings(backend, plat, Arc::default())
    }

    /// A GX sharing `settings`, which are set without its lock (the C++'s setters took none).
    pub fn with_settings(backend: B, plat: P, settings: Arc<DisplaySettings>) -> Self {
        Gx {
            backend,
            plat,
            surfaces: Slab::new(),
            started: false,
            failed: false,
            adapter: AdapterInfo::default(),
            pass_open: false,
            pass_target: None,
            pass_depth: None,
            serial: 1,
            uniform_offset: 0,
            settings,
            null3d_ms: -2,
            draw_scene: true,
            next_key_scene: 0,
            render_scale_override: None,
            last_present_size: (0, 0),
            last_present_source: None,
            scene_target: None,
        }
    }

    pub fn log(&self, line: &str) {
        self.plat.log(line);
    }

    // ---- the object table

    pub fn add_surface(&mut self, surface: Surface) -> SurfaceId {
        self.surfaces.insert(surface)
    }

    fn remove_surface(&mut self, id: SurfaceId) {
        if self.last_present_source == Some(id) {
            self.last_present_source = None;
        }
        self.backend.release_surface(id);
        self.surfaces.remove(id);
    }

    pub fn s(&self, id: SurfaceId) -> &Surface {
        &self.surfaces[id]
    }

    pub fn m(&mut self, id: SurfaceId) -> &mut Surface {
        &mut self.surfaces[id]
    }

    /// `Top`: a mip level's chain top (itself otherwise).
    pub fn top(&self, id: SurfaceId) -> SurfaceId {
        self.s(id).mip_top.unwrap_or(id)
    }

    pub fn live_surfaces(&self) -> usize {
        self.surfaces.len()
    }

    pub fn add_ref(&mut self, id: SurfaceId) -> u32 {
        let surface = self.m(id);
        surface.references += 1;
        surface.references
    }

    /// `GXSurface::Release`; returns the references left (0: destroyed).
    pub fn release(&mut self, id: SurfaceId) -> u32 {
        let surface = self.m(id);
        surface.references -= 1;
        let count = surface.references;
        if count == 0 {
            self.destroy(id);
        }
        count
    }

    fn destroy(&mut self, id: SurfaceId) {
        if self.pass_target == Some(id) || self.pass_depth == Some(id) {
            self.end_pass();
        }
        let attached = std::mem::take(&mut self.m(id).attached);
        for other in attached {
            self.release(other);
        }
        self.remove_surface(id);
    }

    // ---- the core

    /// `GXCore::Start`.
    pub fn start(&mut self) -> bool {
        if self.started {
            return true;
        }
        if self.failed {
            return false;
        }
        self.failed = true;
        if let Some(path) = self.plat.env("EE_GX_STDERR") {
            self.plat.redirect_stderr(&path);
        }
        if let Some(level) = self.plat.env("EE_GX_LOG") {
            self.plat.install_wgpu_log(&level);
        }
        let config = GpuConfig::from_env(|name| self.plat.env(name));
        match self.backend.start(&config) {
            Ok(info) => {
                self.log(&format!("GX: adapter {} (backend {}, type {})", info.name, info.backend, info.device_type));
                self.adapter = info;
                self.started = true;
                self.failed = false;
                true
            }
            Err(error) => {
                self.log(&format!("GX: {error}"));
                false
            }
        }
    }

    pub fn end_pass(&mut self) {
        if self.pass_open {
            self.backend.end_pass();
            self.pass_open = false;
        }
        self.pass_target = None;
        self.pass_depth = None;
    }

    pub fn begin_pass(&mut self, target: SurfaceId, depth: Option<SurfaceId>) {
        if self.pass_open && self.pass_target == Some(target) && self.pass_depth == depth {
            return;
        }
        self.end_pass();
        self.backend.begin_pass(target, depth);
        self.pass_open = true;
        self.pass_target = Some(target);
        self.pass_depth = depth;
        let serial = self.serial;
        if let Some(depth) = depth {
            self.m(depth).used_serial = serial;
        }
        self.m(target).used_serial = serial;
    }

    pub fn submit(&mut self) {
        self.end_pass();
        self.backend.submit();
        self.uniform_offset = 0;
        self.serial += 1;
    }

    /// `GXCore::Ring`: copies `data` into the uniform ring (aligned), submitting first when it is full; returns the
    /// offset.
    pub fn ring(&mut self, size: u64, data: &[u8], align: u64) -> u64 {
        let mut offset = self.uniform_offset.div_ceil(align) * align;
        let padded = (data.len() as u64 + 3) & !3;
        if offset + padded > size {
            self.submit();
            offset = 0;
        }
        if padded == data.len() as u64 {
            self.backend.write_uniforms(offset, data);
        } else {
            let mut copy = vec![0u8; padded as usize];
            copy[..data.len()].copy_from_slice(data);
            self.backend.write_uniforms(offset, &copy);
        }
        self.uniform_offset = offset + padded;
        offset
    }

    // ---- the display settings

    pub fn set_render_percent(&mut self, percent: u32) {
        self.settings.set_render_percent(percent);
    }

    pub fn set_frame_limit(&mut self, frames_per_second: i64) {
        self.settings.set_frame_limit(frames_per_second);
    }

    pub fn set_brightness(&mut self, gamma: f32) {
        self.settings.set_brightness(gamma);
    }

    /// `GXRenderScale`.
    pub fn render_scale(&mut self, mode_height: u32) -> f32 {
        if self.render_scale_override.is_none() {
            self.render_scale_override = Some(self.plat.env("EE_GX_RENDER_SCALE"));
        }
        let info = self.plat.display_info();
        let display_height = info.pixels.map(|p| p.1);
        modes::render_scale(
            mode_height,
            display_height,
            self.settings.render_percent(),
            self.render_scale_override.as_ref().unwrap().as_deref(),
        )
    }

    // ---- CPU/GPU bookkeeping

    pub fn create_texture(&mut self, id: SurfaceId) -> bool {
        let top = self.top(id);
        let surface = self.s(top);
        if surface.has_texture {
            return true;
        }
        if surface.is_primary {
            return false;
        }
        let size = TexSize::new(surface.tex_width().max(1), surface.tex_height().max(1));
        let kind =
            if surface.is_z { TextureKind::Depth } else { TextureKind::Color { mip_levels: surface.mip_levels } };
        if !self.backend.create_texture(top, TextureDesc { size, kind }) {
            return false;
        }
        self.m(top).has_texture = true;
        true
    }

    fn upload_level(&mut self, top: SurfaceId, level: SurfaceId) {
        if self.s(level).memory.is_none() || !self.s(top).has_texture {
            return;
        }
        if self.s(top).used_serial == self.serial {
            self.submit(); // the open encoder used the old pixels: keep them for it
        }
        let (pixels, mip, size) = {
            let surface = self.s(level);
            (surface.upload_pixels(), surface.mip_level, TexSize::new(surface.width, surface.height))
        };
        self.backend.upload_level(top, mip, size, &pixels);
        self.m(level).gpu_valid = true;
    }

    fn upload(&mut self, id: SurfaceId) {
        let top = self.top(id);
        if !self.create_texture(top) {
            return;
        }
        if self.s(top).scale != 1.0 {
            if !self.s(top).gpu_valid {
                self.upload_scaled(top);
            }
            self.m(top).gpu_valid = true;
            return;
        }
        if !self.s(top).gpu_valid {
            self.upload_level(top, top);
        }
        if self.s(top).levels_dirty {
            let mut level = Some(top);
            while let Some(current) = level {
                if !self.s(current).gpu_valid {
                    self.upload_level(top, current);
                }
                let attached = self.s(current).attached.clone();
                let next = attached.into_iter().rfind(|&a| self.s(a).mip_top == Some(top));
                level = next;
            }
            self.m(top).levels_dirty = false;
        }
        self.m(top).gpu_valid = true;
    }

    fn download(&mut self, id: SurfaceId) {
        if self.s(id).cpu_valid {
            return;
        }
        if !self.m(id).allocate_memory() || !self.s(id).has_texture {
            self.m(id).cpu_valid = true;
            return;
        }
        if self.s(id).scale != 1.0 {
            self.download_scaled(id);
            self.m(id).cpu_valid = true;
            return;
        }
        self.submit();
        let (width, height) = (self.s(id).width, self.s(id).height);
        match self.backend.read_texture(id, TexSize::new(width, height)) {
            ReadBack::Pixels(rows) => self.m(id).set_from_bgra_rows(&rows),
            ReadBack::TimedOut => {
                self.log(&format!("GX: read-back of {width}x{height} timed out"));
                self.log("GX: read-back failed");
            }
            ReadBack::Failed => self.log("GX: read-back failed"),
        }
        self.m(id).cpu_valid = true;
    }

    pub fn for_gpu_read(&mut self, id: SurfaceId) {
        let top = self.top(id);
        let surface = self.s(top);
        if !surface.gpu_valid || surface.levels_dirty || !surface.has_texture {
            self.upload(top);
        }
    }

    pub fn for_gpu_write(&mut self, id: SurfaceId) {
        self.for_gpu_read(id);
        self.m(id).cpu_valid = false;
    }

    pub fn for_cpu_read(&mut self, id: SurfaceId) {
        if !self.s(id).cpu_valid {
            self.download(id);
        }
        self.m(id).allocate_memory();
    }

    pub fn for_cpu_write(&mut self, id: SurfaceId) {
        self.for_cpu_read(id);
        self.m(id).gpu_valid = false;
        if let Some(top) = self.s(id).mip_top {
            self.m(top).levels_dirty = true;
        }
    }

    // ---- the blits

    /// `BlitUniform`, returning the uniform's ring offset.
    #[allow(clippy::too_many_arguments)]
    fn blit_uniform(
        &mut self,
        width: u32,
        height: u32,
        destination: &Rect,
        source: Option<SurfaceId>,
        source_rect: Option<&Rect>,
        mode: BlitMode,
        color: Option<[f32; 4]>,
        depth: f32,
        opaque: bool,
    ) -> u32 {
        let mut u = BlitUniform { destination: uniform::to_ndc(destination, width, height), ..Default::default() };
        match (source, source_rect) {
            (Some(s), Some(rect)) => {
                let (w, h) = (self.s(s).width as f32, self.s(s).height as f32);
                u.source = [rect.left as f32 / w, rect.top as f32 / h, rect.right as f32 / w, rect.bottom as f32 / h];
            }
            _ => {
                u.source[2] = 1.0;
                u.source[3] = 1.0;
            }
        }
        if let Some(c) = color {
            u.color = c;
        }
        u.mode[0] = match mode {
            BlitMode::Fill | BlitMode::Depth => 2,
            _ => 0,
        };
        u.misc[0] = depth;
        u.mode[1] = u32::from(opaque);
        u.misc[1] = if opaque { self.settings.brightness() } else { 0.0 };
        self.ring(UNIFORM_RING_SIZE - UNIFORM_BINDING, &u.to_bytes(), 256) as u32
    }

    /// `GXBlit`: a quad from a source texture (or a fill colour) into a target surface.
    #[allow(clippy::too_many_arguments)]
    pub fn blit(
        &mut self,
        target: SurfaceId,
        destination: &Rect,
        source: Option<SurfaceId>,
        source_rect: Option<&Rect>,
        mode: BlitMode,
        color: Option<[f32; 4]>,
        depth: f32,
        linear: bool,
    ) {
        if let Some(source) = source {
            self.for_gpu_read(source);
        }
        if mode == BlitMode::Depth {
            let Some(depth_surface) = self.s(target).depth else { return };
            self.create_texture(depth_surface);
        }
        self.for_gpu_write(target);
        if !self.create_texture(target) {
            return;
        }
        let (width, height) = (self.s(target).width, self.s(target).height);
        // the uniform first: a full ring submits, which would close the pass
        let offset = self.blit_uniform(width, height, destination, source, source_rect, mode, color, depth, false);
        let pass_depth = if mode == BlitMode::Depth {
            self.s(target).depth
        } else if self.pass_open && self.pass_target == Some(target) {
            self.pass_depth
        } else {
            None
        };
        self.begin_pass(target, pass_depth);
        let size = TexSize::new(self.s(target).tex_width(), self.s(target).tex_height());
        let linear = linear || self.s(target).scale != 1.0;
        let draw = self.blit_draw(size, source, mode, linear, offset);
        self.backend.draw_blit(&draw);
        if let Some(source) = source {
            let top = self.top(source);
            let serial = self.serial;
            self.m(top).used_serial = serial;
        }
    }

    fn blit_draw(
        &self,
        size: TexSize,
        source: Option<SurfaceId>,
        mode: BlitMode,
        linear: bool,
        uniform_offset: u32,
    ) -> BlitDraw {
        BlitDraw {
            size,
            source: source.and_then(|s| self.sampled_texture(s)),
            filter: BlitFilter::new(linear),
            mode,
            depth: self.pass_depth.is_some(),
            uniform_offset,
        }
    }

    /// `GXCore::Group`'s choice: a mip level samples its chain's texture; a surface without one (primary, Z) samples
    /// white.
    pub fn sampled_texture(&self, id: SurfaceId) -> Option<SurfaceId> {
        let top = self.top(id);
        if self.s(top).has_texture {
            Some(top)
        } else {
            self.log(&format!(
                "GX: sampling a surface without a texture ({}x{})",
                self.s(top).width,
                self.s(top).height
            ));
            None
        }
    }

    fn new_temporary(&mut self, width: u32, height: u32, like: SurfaceId) -> SurfaceId {
        let like = self.s(like);
        let temporary = Surface {
            width,
            height,
            pixel_format: like.pixel_format,
            format: like.format,
            is_render_target: true,
            ..Default::default()
        };
        self.add_surface(temporary)
    }

    fn free_temporary(&mut self, id: SurfaceId) {
        if self.pass_target == Some(id) {
            self.end_pass();
        }
        self.remove_surface(id);
    }

    /// `UploadScaled`: the CPU copy through a texture of its logical size stretched onto the GPU copy.
    fn upload_scaled(&mut self, id: SurfaceId) {
        if self.s(id).memory.is_none() {
            return;
        }
        let (width, height) = (self.s(id).width, self.s(id).height);
        let temporary = self.new_temporary(width, height, id);
        let (memory, pitch) = (self.m(id).memory.take(), self.s(id).pitch);
        self.m(temporary).memory = memory;
        self.m(temporary).pitch = pitch;
        self.m(temporary).gpu_valid = false;
        self.upload(temporary);
        self.m(id).memory = self.m(temporary).memory.take();
        // the blit must not upload the target again (its GPU copy is being made) nor mark its CPU copy stale (it is
        // the source of these pixels)
        self.m(id).gpu_valid = true;
        let all = Rect::whole(width, height);
        self.blit(id, &all, Some(temporary), Some(&all), BlitMode::Copy, None, 0.0, true);
        self.m(id).cpu_valid = true;
        self.free_temporary(temporary);
    }

    /// `DownloadScaled`: the GPU copy brought down to its logical size into the CPU copy.
    fn download_scaled(&mut self, id: SurfaceId) {
        let (width, height) = (self.s(id).width, self.s(id).height);
        let temporary = self.new_temporary(width, height, id);
        if !self.create_texture(temporary) {
            self.free_temporary(temporary);
            return;
        }
        self.m(temporary).cpu_valid = false;
        self.m(temporary).gpu_valid = true;
        let all = Rect::whole(width, height);
        self.blit(temporary, &all, Some(id), Some(&all), BlitMode::Copy, None, 0.0, true);
        self.download(temporary);
        let copied = {
            let temp = self.s(temporary);
            temp.memory().map(|m| (m.to_vec(), temp.pitch))
        };
        if let Some((rows, temp_pitch)) = copied {
            let surface = self.m(id);
            let pitch = surface.pitch;
            if let Some(memory) = surface.memory.as_deref_mut() {
                let bytes = pitch.min(temp_pitch) as usize;
                for y in 0..height as usize {
                    memory[y * pitch as usize..][..bytes].copy_from_slice(&rows[y * temp_pitch as usize..][..bytes]);
                }
            }
        }
        self.free_temporary(temporary);
    }

    // ---- presentation

    /// `GXTestReadFrame`.
    /// TEST ONLY: surface `surface` read back from the GPU (the present hook's frame).
    pub fn read_frame(&mut self, surface: SurfaceId) -> Option<FrameImage> {
        let (width, height) = (self.s(surface).width, self.s(surface).height);
        if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
            return None;
        }
        let size = width.checked_mul(height)?.checked_mul(4)?;
        let mut bgra = vec![0; size as usize];
        let (result, _, _) = self.test_read_frame(surface, Some(&mut bgra), size);
        (result == 0).then_some(FrameImage { width, height, bgra })
    }

    pub fn test_read_frame(&mut self, frame: SurfaceId, out: Option<&mut [u8]>, capacity: u32) -> (i32, u32, u32) {
        let (width, height) = (self.s(frame).width, self.s(frame).height);
        let Some(size) = width.checked_mul(height).and_then(|n| n.checked_mul(4)) else {
            return (1, width, height);
        };
        let out = match out {
            Some(out) if capacity >= size && out.len() >= size as usize => out,
            _ => return (1, width, height),
        };
        self.for_cpu_read(frame); // a read-back; the GPU copy stays valid
        if self.s(frame).memory.is_none() {
            return (1, width, height);
        }
        for y in 0..height {
            self.s(frame).bgra_row(y, &mut out[y as usize * width as usize * 4..][..width as usize * 4]);
        }
        (0, width, height)
    }

    /// A present of `source` on the window of `primary` would run if it has a window; the caller runs the hook.
    pub fn request_present(&self, primary: SurfaceId, source: SurfaceId, wait: bool) -> Option<PresentRequest> {
        self.s(primary).window?;
        Some(PresentRequest { primary, source, wait })
    }

    /// The UI overlay: `draw` gets the back buffer the last present showed (the frame being built, before the
    /// game's software pointer goes on top), after GX's own work is submitted, so that the overlay's submission
    /// follows it on the queue. False when nothing was presented yet.
    pub fn draw_overlay(&mut self, draw: &mut dyn FnMut(&OverlayTarget<'_>)) -> bool {
        let Some(source) = self.last_present_source else { return false };
        if !self.surfaces.contains(source) {
            return false;
        }
        self.for_gpu_write(source);
        self.submit();
        let logical = (self.s(source).width, self.s(source).height);
        self.backend.overlay(source, logical, draw);
        true
    }

    /// The new renderer's passes (docs/progress/renderer-simplification-plan.md R2): `draw` gets the scene's colour
    /// target and its depth buffer (the target of the frame's 3D draws) after GX's own work is submitted, so that
    /// GX's later draws load what the pass drew. False when no scene was drawn yet.
    pub fn draw_into_frame(&mut self, draw: &mut dyn FnMut(&crate::renderer::FrameTargets<'_>)) -> bool {
        let Some(target) = self.scene_target.or(self.last_present_source) else { return false };
        if !self.surfaces.contains(target) {
            if self.scene_target == Some(target) {
                self.scene_target = None;
            }
            return false;
        }
        self.for_gpu_write(target);
        if !self.create_texture(target) {
            return false;
        }
        let depth = self.s(target).depth;
        let depth = depth.filter(|&d| self.create_texture(d));
        self.submit();
        let logical = (self.s(target).width, self.s(target).height);
        self.backend.frame_targets(target, depth, logical, draw);
        true
    }

    /// `GXSurfaceData::Present` after the hook, up to the swap chain: the frame made current on the GPU and every
    /// draw so far submitted, then what the presenter (`renderer::present`) needs to show it. None when the window
    /// has no size.
    pub fn prepare_present(&mut self, request: &PresentRequest) -> Option<PresentFrame> {
        let PresentRequest { primary, source, wait } = *request;
        self.last_present_source = Some(source);
        let window = self.s(primary).window?;
        let (client_width, client_height) = self.plat.client_size(window);
        if client_width <= 0 || client_height <= 0 {
            return None;
        }
        let (source_width, source_height) = (self.s(source).width, self.s(source).height);
        if (source_width, source_height) != self.last_present_size {
            self.log(&format!(
                "GX: presenting {source_width}x{source_height} frames into a {client_width}x{client_height} window"
            ));
            self.last_present_size = (source_width, source_height);
        }
        self.for_gpu_read(source);
        self.submit();
        Some(PresentFrame {
            window,
            client: (client_width as u32, client_height as u32),
            texture: self.sampled_texture(source),
            wait,
            gamma: self.settings.brightness(),
            frame_limit: self.settings.frame_limit(),
        })
    }

    // ---- GXSurface

    pub fn add_attached(&mut self, id: SurfaceId, other: SurfaceId) -> GxResult {
        self.add_ref(other);
        self.m(id).attached.push(other);
        if self.s(other).is_z {
            if self.pass_target == Some(id) {
                self.end_pass();
            }
            self.m(id).depth = Some(other);
        }
        GX_OK
    }

    pub fn delete_attached(&mut self, id: SurfaceId, other: SurfaceId) -> GxResult {
        let Some(position) = self.s(id).attached.iter().position(|&a| a == other) else {
            return GXERR_NOTFOUND;
        };
        self.m(id).attached.remove(position);
        if self.s(id).depth == Some(other) {
            if self.pass_target == Some(id) {
                self.end_pass();
            }
            self.m(id).depth = None;
        }
        self.release(other);
        GX_OK
    }

    /// `GetAttachedSurface`: the attachment matching the caps, or `GXERR_NOTFOUND`; the caller gets a reference.
    pub fn get_attached(&mut self, id: SurfaceId, caps: u32) -> Option<SurfaceId> {
        for index in 0..self.s(id).attached.len() {
            let other = self.s(id).attached[index];
            let surface = self.s(other);
            let matched = if caps & GXSCAPS_ZBUFFER != 0 {
                surface.is_z
            } else if caps & GXSCAPS_MIPMAP != 0 {
                surface.mip_top.is_some()
            } else if caps & GXSCAPS_FLIP != 0 {
                !surface.is_z && surface.mip_top.is_none()
            } else {
                false
            };
            if matched {
                self.add_ref(other);
                return Some(other);
            }
        }
        None
    }

    /// `GXSurface::Blt`.
    pub fn blt(
        &mut self,
        target: SurfaceId,
        destination: Option<Rect>,
        source: Option<SurfaceId>,
        source_rect: Option<Rect>,
        flags: u32,
        fill: u32,
    ) -> Outcome {
        let done = |result| Outcome { result, present: None };
        if self.s(target).is_z {
            return done(GXERR_UNSUPPORTED);
        }
        if flags & GXBLT_COLORFILL != 0 {
            if self.s(target).is_primary {
                return done(GX_OK);
            }
            let rect = self.s(target).clip(destination.unwrap_or_else(|| self.s(target).whole()));
            if rect.right <= rect.left || rect.bottom <= rect.top {
                return done(GX_OK);
            }
            if !self.s(target).gpu_preferred() {
                self.for_cpu_write(target);
                let surface = self.m(target);
                for y in rect.top..rect.bottom {
                    for x in rect.left..rect.right {
                        surface.write_pixel(x as u32, y as u32, fill);
                    }
                }
            } else {
                let bgra = self.s(target).format.to_bgra(fill);
                let color = [
                    f32::from(bgra[2]) / 255.0,
                    f32::from(bgra[1]) / 255.0,
                    f32::from(bgra[0]) / 255.0,
                    f32::from(bgra[3]) / 255.0,
                ];
                self.blit(target, &rect, None, None, BlitMode::Fill, Some(color), 0.0, false);
            }
            return done(GX_OK);
        }
        let Some(source) = source else {
            return done(GXERR_INVALIDPARAMS);
        };
        if self.s(target).is_primary {
            // the window shows whole frames only
            return Outcome { result: GX_OK, present: self.request_present(target, source, true) };
        }
        let source_rect = source_rect.unwrap_or_else(|| self.s(source).whole());
        let destination = destination.unwrap_or_else(|| self.s(target).whole());
        if !self.s(target).gpu_preferred()
            && self.s(source).cpu_valid
            && self.s(source).memory.is_some()
            && source != target
        {
            self.for_cpu_write(target);
            self.cpu_blt_between(target, destination, source, source_rect);
        } else if source == target {
            // overlapping copy inside one surface: through the CPU
            self.for_cpu_write(source);
            self.cpu_blt_self(target, destination, source_rect);
        } else {
            self.blit(target, &destination, Some(source), Some(&source_rect), BlitMode::Copy, None, 0.0, false);
        }
        done(GX_OK)
    }

    fn cpu_blt_between(&mut self, target: SurfaceId, destination: Rect, source: SurfaceId, source_rect: Rect) {
        let mut memory = self.m(target).memory.take().expect("for_cpu_write allocated it");
        {
            let s = self.s(source);
            let view = CpuView { memory: s.memory().expect("the source's CPU copy"), layout: s.layout() };
            let target = CpuTarget { memory: &mut memory, layout: self.s(target).layout() };
            cpu_blt(target, destination, &view, source_rect, false);
        }
        self.m(target).memory = Some(memory);
    }

    fn cpu_blt_self(&mut self, target: SurfaceId, destination: Rect, source_rect: Rect) {
        let mut memory = self.m(target).memory.take().expect("for_cpu_write allocated it");
        let copy = memory.clone();
        {
            let t = self.s(target);
            let view = CpuView { memory: &copy, layout: t.layout() };
            cpu_blt(CpuTarget { memory: &mut memory, layout: t.layout() }, destination, &view, source_rect, true);
        }
        self.m(target).memory = Some(memory);
    }

    /// `GXSurface::Flip`.
    pub fn flip(&mut self, primary: SurfaceId, flags: u32) -> Outcome {
        let mut back = None;
        for &attached in &self.s(primary).attached {
            if !self.s(attached).is_z {
                back = Some(attached);
            }
        }
        let present = back.and_then(|back| self.request_present(primary, back, flags & GXFLIP_NOVSYNC == 0));
        Outcome { result: GX_OK, present }
    }

    /// `GXSurface::Lock`: the byte offset of the first pixel of `rect` within locked storage.
    pub fn lock(&mut self, id: SurfaceId, rect: Option<Rect>, flags: u32) -> Result<usize, GxResult> {
        let surface = self.s(id);
        if surface.is_primary || surface.is_z {
            return Err(GXERR_UNSUPPORTED);
        }
        if flags & (GXLOCK_WRITEONLY | GXLOCK_DISCARDCONTENTS) != 0 {
            self.m(id).cpu_valid = true; // the old pixels are not wanted
        }
        self.for_cpu_read(id);
        let surface = self.m(id);
        if surface.memory.is_none() {
            return Err(GXERR_OUTOFMEMORY);
        }
        surface.locked = true;
        let (pitch, bytes) = (surface.pitch as usize, (surface.format.bits / 8) as usize);
        let start = rect.map_or(0, |r| r.top as usize * pitch + r.left as usize * bytes);
        Ok(start)
    }

    /// Borrow CPU storage while all requested surfaces are locked. A self-copy
    /// receives the first slice only. The GX borrow excludes unlock and release.
    pub(crate) fn with_locked_pixels(
        &mut self,
        id: SurfaceId,
        other: Option<SurfaceId>,
        access: impl FnOnce(&mut [u8], Option<&mut [u8]>),
    ) {
        fn locked(surface: &mut Surface) -> Option<&mut [u8]> {
            if surface.locked {
                surface.memory.as_deref_mut()
            } else {
                None
            }
        }

        if let Some(other) = other.filter(|&o| o != id) {
            let Ok([a, b]) = self.surfaces.get_disjoint_mut([id, other]) else { return };
            if let (Some(a), Some(b)) = (locked(a), locked(b)) {
                access(a, Some(b));
            }
        } else if let Some(bytes) = self.surfaces.get_mut(id).and_then(locked) {
            access(bytes, None);
        }
    }

    pub fn unlock(&mut self, id: SurfaceId) -> GxResult {
        if !self.s(id).locked {
            return GXERR_NOTLOCKED;
        }
        self.m(id).locked = false;
        self.for_cpu_write(id);
        GX_OK
    }

    pub fn surface_desc(&self, id: SurfaceId) -> GxSurfaceDesc {
        let s = self.s(id);
        GxSurfaceDesc {
            dwSize: std::mem::size_of::<GxSurfaceDesc>() as _,
            dwFlags: (GXSD_CAPS | GXSD_WIDTH | GXSD_HEIGHT | GXSD_PIXELFORMAT) as _,
            dwWidth: s.width as _,
            dwHeight: s.height as _,
            lPitch: (if s.pitch != 0 { s.pitch } else { ((s.width * (s.format.bits / 8) + 3) & !3) as i32 }) as _,
            ddpfPixelFormat: s.pixel_format,
            ddsCaps: GxSCaps { dwCaps: s.caps as _, dwCaps2: s.caps2 as _ },
            ..Default::default()
        }
    }
}
