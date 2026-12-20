//! The graphics thread object's engine bodies (LLE round 8, from `src/RTS Engine/Graphics/RTSGraphics.cpp`): the
//! graphics thread's construction and teardown, one pass of its loop, its messages, the frame (`Render`), the WON
//! lobby's iced frame, the render objects' passes, the pause and resume handshakes and the render target.
//!
//! LLE/UI round 8 folded the original's pair (RTSGraphics, the engine's abstract base, and EEGraphics, the game's one
//! concrete class) into one class with no virtuals, `EEGraphics` (`ee/EEGraphics.h`); its members are the record
//! [`EeRtsGraphicsFields`], its only base. The six slots EEGraphics overrode (HandleMessage, RestoreSurfaces,
//! FrameStarting, SceneStarting, RenderScene, FrameDone) are direct calls into the game's bodies (gamecpp
//! graphics.rs), which call the engine's here; the render objects are kinds ([`super::render_objects`]). The thread
//! and the events are Rust objects (ee_base ts) reached through their slots; the rasterizer, surfaces and mouse
//! are one-statement shims of `EEGraphics.cpp` ([`GraphicsCpp`]).
//!
//! The loop's pass is Rust but its `Sleep(1)` stays in the C++ `EEGraphics::Main`: the legacy harness's time shim
//! caps the frame rate at that call by its return address (tools/harness/timeshim.py `RENDER_MAIN`).

use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, Ordering};
use ee_base::ts::Event;
use ee_render::renderer::system::Graphics;
use std::sync::{Arc, Mutex};

use crate::rts::render_objects::{RenderObject, RenderPass};

use core::num::NonZeroUsize;
use ee_render::ge::cppobj::SurfaceShell;
use ee_render::ge::rastobj::RasterizerId;

/// The graphics object (`gGraphics`): the key of its [`EeRtsGraphicsFields`] record, never null.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GraphicsId(NonZeroUsize);

impl GraphicsId {
    /// The object at `raw` (none for null).
    pub fn from_raw(raw: usize) -> Option<Self> {
        NonZeroUsize::new(raw).map(Self)
    }

    /// `gGraphics` (none before the graphics object is made and after it is deleted).
    pub fn current() -> Option<Self> {
        Self::from_raw(crate::gamecpp::globals::get!(gGraphics) as usize)
    }

    /// The record's key.
    pub fn raw(self) -> usize {
        self.0.get()
    }
}

#[cfg(test)]
impl ee_base::seam::FakeArg for GraphicsId {}

/// A new graphics worker starts paused. Post and acknowledge use the same
/// state, independent of the mutable render record and its lifetime.
struct PauseState {
    paused: AtomicBool,
    pause_pending: AtomicBool,
    resume_pending: AtomicBool,
}

impl Default for PauseState {
    fn default() -> Self {
        Self { paused: true.into(), pause_pending: false.into(), resume_pending: false.into() }
    }
}

impl PauseState {
    fn paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    /// Callers serialize requests on the queue. A conflicting request must
    /// wait until the graphics thread has handled the previous one.
    fn request(&self, pause: bool) -> bool {
        let (pending, opposite) = if pause {
            (&self.pause_pending, &self.resume_pending)
        } else {
            (&self.resume_pending, &self.pause_pending)
        };
        if opposite.load(Ordering::Acquire) {
            return false;
        }
        pending.store(true, Ordering::Release);
        true
    }

    fn acknowledge(&self, pause: bool) {
        self.paused.store(pause, Ordering::Release);
        let pending = if pause { &self.pause_pending } else { &self.resume_pending };
        pending.store(false, Ordering::Release);
    }
}

/// The physics, save and graphics threads may use these signals concurrently.
/// A waiter keeps its own reference and never holds the sender lock while waiting.
#[derive(Default)]
pub(crate) struct GraphicsSignals {
    owner: Option<Arc<Graphics>>,
    pause: PauseState,
    render_now: Option<Event>,
    created: Option<Event>,
    done: Option<Event>,
    pub(crate) queue_done: Option<Event>,
    pub(crate) lock_mode: AtomicI32,
    /// The GE releases other threads made while the graphics thread was live ([`release`]).
    releases: Mutex<Vec<Release>>,
}

pub(crate) fn signals(graphics: GraphicsId) -> Option<Arc<GraphicsSignals>> {
    SENDER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|sender| sender.address == graphics)
        .map(|sender| Arc::clone(&sender.state))
}

#[cfg(not(test))]
pub(crate) fn signal_render_now(graphics: usize) {
    if let Some(state) = GraphicsId::from_raw(graphics).and_then(signals) {
        if let Some(event) = &state.render_now {
            event.set();
        }
    }
}

pub(crate) fn wait_render_now(graphics: GraphicsId) {
    if let Some(state) = signals(graphics) {
        if let Some(event) = &state.render_now {
            event.wait();
        }
    }
}

/// Hold the scheduler registration through a post. Removing this sender
/// before freeing the platform handles also excludes late posts.
struct GraphicsSender {
    address: GraphicsId,
    thread: Arc<ee_base::ts::MessageThread>,
    state: Arc<GraphicsSignals>,
    stopping: bool,
}

static SENDER: Mutex<Option<GraphicsSender>> = Mutex::new(None);

pub(crate) fn is_paused() -> bool {
    SENDER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.state.pause.paused())
}

// Releases from other threads wait for the graphics worker while it is drawing.
thread_local! {
    /// Whether this thread is the graphics thread (set by [`main_start`]).
    static ON_GRAPHICS_THREAD: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// The graphics thread's signals while it is live (drawing frames): None when it is paused, stopping or not made.
fn live_signals() -> Option<Arc<GraphicsSignals>> {
    let slot = SENDER.lock().unwrap_or_else(|e| e.into_inner());
    slot.as_ref().filter(|s| !s.stopping && !s.state.pause.paused()).map(|s| Arc::clone(&s.state))
}

/// A GE object's reference given back from outside the graphics system: its last one destroys it, releasing its
/// GX surfaces.
pub(crate) enum Release {
    /// `GESurface::Dereference()`.
    Surface(ee_render::ge::cppobj::HeldSurface),
    /// `GETexture::Dereference()`: the texture manager's count.
    Texture(ee_render::ge::cppobj::HeldTexture),
}

impl GraphicsSignals {
    fn owns(&self, graphics: &ee_render::renderer::system::Graphics) -> bool {
        self.owner.as_deref().is_some_and(|owner| std::ptr::eq(owner, graphics))
    }
}

impl Release {
    fn run(self, gx: &mut dyn ee_render::dx7::api::Gx) {
        match self {
            Release::Surface(held) => held.release(gx),
            Release::Texture(held) => held.dereference(gx),
        }
    }
}

/// Gives `release` back: now on the graphics thread or with the graphics thread paused or not running; queued for
/// the graphics thread's next pass while it is live.
pub(crate) fn release(graphics: &ee_render::renderer::system::Graphics, release: Release) {
    if !ON_GRAPHICS_THREAD.get() {
        if let Some(state) = live_signals().filter(|state| state.owns(graphics)) {
            state.releases.lock().unwrap_or_else(|e| e.into_inner()).push(release);
            return;
        }
    }
    crate::gamecpp::texture_manager::serialized(|| graphics.with_gx(|gx| release.run(gx)));
}

/// The queued releases run, under the texture manager's lock (a texture's last reference changes its manager).
fn drain_releases(state: &GraphicsSignals) {
    let pending = core::mem::take(&mut *state.releases.lock().unwrap_or_else(|e| e.into_inner()));
    if pending.is_empty() {
        return;
    }
    crate::gamecpp::texture_manager::serialized(|| {
        state.owner.as_ref().expect("queued releases belong to a worker").with_gx(|gx| {
            for release in pending {
                release.run(gx);
            }
        });
    });
}

impl GraphicsSender {
    fn post(&self, message: u32, (first, second): (usize, usize)) -> Result<(), ee_base::ts::Error> {
        if self.stopping {
            return Err(ee_base::ts::Error::NotFound);
        }
        self.thread.post(message, first, second, true);
        Ok(())
    }
}

pub(crate) fn request_pause(pause: bool) -> Result<(), ee_base::ts::Error> {
    loop {
        {
            let slot = SENDER.lock().unwrap_or_else(|e| e.into_inner());
            let Some(sender) = slot.as_ref() else { return Err(ee_base::ts::Error::NotFound) };
            if sender.stopping {
                return Err(ee_base::ts::Error::NotFound);
            }
            if sender.state.pause.request(pause) {
                return sender.post(if pause { 0x402 } else { 0x403 }, (0, 0));
            }
        }
        ee_base::plat_core::time::sleep(1);
    }
}

/// Worker-owned graphics data. The queue shares only the synchronization state.
#[derive(Clone, Default)]
#[allow(non_snake_case)]
pub struct EeRtsGraphicsFields {
    /// the rasterizer's screen
    pub mScreen: u32,
    /// message 0x40e: the overdraw display mode
    pub mShowOverdraw: bool,
    /// message 0x401: the thread ends
    pub mIsQuitting: bool,
    /// message 0x40a
    pub mIsSlowPlayback: bool,
    signals: Arc<GraphicsSignals>,
    session: Option<(&'static crate::sim_world::WorldCell, Arc<ee_sim::world::game_hooks::SharedWorld>)>,
    /// (named by the ctor's asserts)
    mThread: Option<Arc<ee_base::ts::MessageThread>>,
    pub mRasterizer: usize,
    pub mMouse: usize,
    /// the screen's secondary surface
    pub mSurface: usize,
    /// the render objects' kinds in draw order ([`super::render_objects`]; were a `std::vector<RTSRenderObject*>`,
    /// changed by the messages 0x404..0x406)
    pub mRenderObjects: [u8; 16],
    pub mRenderObjectCount: usize,
}

#[cfg(not(test))]
use ee_render::renderer::system::System as FrameSystem;
#[cfg(test)]
#[derive(Debug)]
pub struct FrameSystem;
#[cfg(test)]
impl ee_base::seam::FakeArg for &mut FrameSystem {}
#[cfg(test)]
fn frame_access<R>(_: GraphicsId, f: impl FnOnce(&mut FrameSystem) -> R) -> R {
    f(&mut FrameSystem)
}

#[cfg(not(test))]
fn frame_access<R>(id: GraphicsId, f: impl FnOnce(&mut FrameSystem) -> R) -> R {
    let owner = gf(&mut Ffi, id).signals.owner.clone().expect("frame with no graphics worker");
    owner.access(f)
}

ee_base::seam! {
    trait GraphicsCpp;
    fn fields(graphics: GraphicsId) -> usize = rust::fields;
    fn rasterizer(graphics: GraphicsId) -> Option<RasterizerId> = rust::rasterizer;
    fn set_rasterizer(graphics: GraphicsId, rasterizer: Option<RasterizerId>) = rust::set_rasterizer;
    fn surface(graphics: GraphicsId) -> usize = rust::surface;
    fn set_surface_field(graphics: GraphicsId, surface: usize) = rust::set_surface_field;
    fn mouse(graphics: GraphicsId) -> usize = rust::mouse;
    fn set_mouse(graphics: GraphicsId, mouse: usize) = rust::set_mouse;
    fn handle_message(graphics: GraphicsId, message: u32, first: usize, second: usize) = rust::game_handle_message;
    fn render(graphics: GraphicsId, draw_mouse: bool, show_scene: bool) = rust::render;
    fn restore_surfaces(graphics: GraphicsId) -> i32 = rust::game_restore_surfaces;
    fn frame_starting(system: &mut FrameSystem, graphics: GraphicsId) = rust::game_frame_starting;
    fn scene_starting(system: &mut FrameSystem, graphics: GraphicsId) = rust::scene_starting;
    fn render_scene(system: &mut FrameSystem, graphics: GraphicsId) = rust::render_scene;
    fn frame_done(system: &mut FrameSystem, graphics: GraphicsId) = rust::game_frame_done;
    fn objects_size(graphics: GraphicsId) -> usize = rust::objects_size;
    fn object_at(graphics: GraphicsId, index: usize) -> usize = rust::object_at;
    fn objects_push(graphics: GraphicsId, object: usize) = rust::objects_push;
    fn objects_pop(graphics: GraphicsId) = rust::objects_pop;
    fn objects_clear(graphics: GraphicsId) = rust::objects_clear;
    fn sim_mode() -> bool = crate::rts::ge_direct::sim_mode;
    fn mouse_input_enter() = crate::rts::ge_direct::mouse_input_enter;
    fn mouse_input_leave() = crate::rts::ge_direct::mouse_input_leave;
    fn mouse_refresh_xy() = crate::rts::ge_direct::mouse_refresh_xy;
    fn mouse_update() = crate::rts::ge_direct::mouse_update;
    fn lobby_shown() -> bool = crate::won_glue::entry::lobby_shown;
    fn lobby_lock() = crate::won_glue::entry::lobby_lock;
    fn lobby_unlock() = crate::won_glue::entry::lobby_unlock;
    fn raster_secondary(rasterizer: Option<RasterizerId>, screen: u32) -> Option<SurfaceShell> = crate::rts::ge_direct::raster_secondary;
    fn raster_vsync(rasterizer: Option<RasterizerId>, on: bool, screen: u32) = crate::rts::ge_direct::raster_vsync;
    fn raster_overdraw(rasterizer: Option<RasterizerId>, on: bool, screen: u32) = crate::rts::ge_direct::raster_debug_mode;
    fn raster_no_texture(rasterizer: Option<RasterizerId>, on: bool, screen: u32) = crate::rts::ge_direct::raster_debug_mode;
    fn raster_clear_view(system: &mut FrameSystem, rasterizer: Option<RasterizerId>, screen: u32) = crate::rts::ge_direct::raster_clear_view;
    fn raster_begin(system: &mut FrameSystem, rasterizer: Option<RasterizerId>, surface: usize, screen: u32) -> i32 = crate::rts::ge_direct::raster_begin;
    fn raster_end(system: &mut FrameSystem, rasterizer: Option<RasterizerId>, screen: u32) -> i32 = crate::rts::ge_direct::raster_end;
    fn raster_show(system: &mut FrameSystem, rasterizer: Option<RasterizerId>, screen: u32) -> i32 = crate::rts::ge_direct::raster_show;
    fn raster_alpha_ref_zero(system: &mut FrameSystem, rasterizer: Option<RasterizerId>, screen: u32) = crate::rts::ge_direct::raster_alpha_ref_zero;
    fn raster_text_unlock(rasterizer: Option<RasterizerId>, screen: u32) = crate::rts::ge_direct::raster_text_unlock;
    fn surf_width(surface: SurfaceShell) -> u32 = crate::rts::ge_direct::surf_width;
    fn surf_height(surface: SurfaceShell) -> u32 = crate::rts::ge_direct::surf_height;
}

/// The Rust objects' calls (the Thread System, the time, the floating-point control), a trait for the tests.
pub trait GraphicsPlat {
    fn thread_new(&mut self, slot: &mut Option<Arc<ee_base::ts::MessageThread>>, parameter: usize) -> i32;
    fn thread_set_priority(
        &mut self,
        thread: &ee_base::ts::MessageThread,
        priority: ee_base::ts::ThreadPriority,
    ) -> i32;
    /// Names the graphics thread.
    fn thread_set_name(&mut self, thread: &ee_base::ts::MessageThread);
    fn thread_receive(
        &mut self,
        thread: &ee_base::ts::MessageThread,
        message: &mut u32,
        first: &mut usize,
        second: &mut usize,
    ) -> i32;
    fn fp_precision24(&mut self);
    fn fp_check24(&mut self);
    fn verify(&mut self, ok: bool, line: u32, expression: &'static [u8]);
}

/// The calls [`GraphicsCpp`] answers in Rust: the record's members (the record is the object), the game's bodies
/// (gamecpp graphics.rs: were EEGraphics' overrides), the render objects' list and kinds and the UI manager.
#[cfg(not(test))]
mod rust {
    use super::*;
    use crate::gamecpp::graphics as game;

    pub fn fields(graphics: GraphicsId) -> usize {
        graphics.raw()
    }
    pub fn game_handle_message(graphics: GraphicsId, message: u32, first: usize, second: usize) {
        let (owner, session) = gf(&mut Ffi, graphics).session.expect("graphics session");
        game::ee_gamecpp_gfx_handle_message(owner, &session, graphics, message, first, second)
    }
    pub fn render(graphics: GraphicsId, draw_mouse: bool, show_scene: bool) {
        super::render(&mut Ffi, graphics, draw_mouse, show_scene)
    }
    pub fn game_restore_surfaces(graphics: GraphicsId) -> i32 {
        game::ee_gamecpp_gfx_restore_surfaces(graphics)
    }
    pub fn game_frame_starting(system: &mut FrameSystem, graphics: GraphicsId) {
        let owner = edit(graphics.raw(), |g| g.session.as_ref().expect("graphics session").0);
        game::ee_gamecpp_gfx_frame_starting(owner, system, graphics)
    }
    pub fn scene_starting(system: &mut FrameSystem, graphics: GraphicsId) {
        objects_pass_direct(system, graphics, RenderPass::SceneStarting)
    }
    pub fn render_scene(system: &mut FrameSystem, graphics: GraphicsId) {
        objects_pass_direct(system, graphics, RenderPass::RenderScene)
    }
    pub fn game_frame_done(system: &mut FrameSystem, graphics: GraphicsId) {
        game::ee_gamecpp_gfx_frame_done(system, graphics)
    }
    pub fn objects_size(graphics: GraphicsId) -> usize {
        edit(graphics.raw(), |g| g.mRenderObjectCount)
    }
    pub fn object_at(graphics: GraphicsId, index: usize) -> usize {
        edit(graphics.raw(), |g| g.mRenderObjects[index] as usize)
    }
    pub fn objects_push(graphics: GraphicsId, object: usize) {
        edit(graphics.raw(), |r| {
            if r.mRenderObjectCount < r.mRenderObjects.len() {
                r.mRenderObjects[r.mRenderObjectCount] = object as u8;
                r.mRenderObjectCount += 1;
            }
        })
    }
    pub fn objects_pop(graphics: GraphicsId) {
        edit(graphics.raw(), |r| r.mRenderObjectCount = r.mRenderObjectCount.saturating_sub(1))
    }
    pub fn objects_clear(graphics: GraphicsId) {
        edit(graphics.raw(), |r| r.mRenderObjectCount = 0)
    }
    pub fn rasterizer(graphics: GraphicsId) -> Option<RasterizerId> {
        edit(graphics.raw(), |r| RasterizerId::from_address(r.mRasterizer))
    }
    pub fn set_rasterizer(graphics: GraphicsId, rasterizer: Option<RasterizerId>) {
        edit(graphics.raw(), |r| r.mRasterizer = rasterizer.map_or(0, RasterizerId::address))
    }
    pub fn surface(graphics: GraphicsId) -> usize {
        edit(graphics.raw(), |r| r.mSurface)
    }
    pub fn set_surface_field(graphics: GraphicsId, surface: usize) {
        edit(graphics.raw(), |r| r.mSurface = surface)
    }
    pub fn mouse(graphics: GraphicsId) -> usize {
        edit(graphics.raw(), |r| r.mMouse)
    }
    pub fn set_mouse(graphics: GraphicsId, mouse: usize) {
        edit(graphics.raw(), |r| r.mMouse = mouse)
    }
}

const OK: i32 = 0;
/// `kErrorFailed`: the surfaces were lost.
const FAILED: i32 = 9;
const MESSAGE_QUIT: u32 = 0x401;

static RECORDS: crate::gamecpp::slots::Slots<Mutex<EeRtsGraphicsFields>> = crate::gamecpp::slots::Slots::new();
#[cfg(not(test))]
pub(crate) fn allocate() -> GraphicsId {
    GraphicsId::from_raw(RECORDS.insert(Mutex::default())).unwrap()
}
pub(crate) fn release_record(key: usize) {
    RECORDS.remove(key);
}
fn edit<R>(key: usize, f: impl FnOnce(&mut EeRtsGraphicsFields) -> R) -> R {
    let owner = RECORDS.get(key).expect("live graphics record");
    let mut fields = owner.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut fields)
}
// Never keep the record locked across a renderer call or a worker wait.
fn gf(c: &mut impl GraphicsCpp, graphics: GraphicsId) -> EeRtsGraphicsFields {
    edit(c.fields(graphics), |f| f.clone())
}

/// `RTSGraphics::RTSGraphics`: the events, the members, the thread (waited for).
#[allow(clippy::too_many_arguments)]
pub fn construct<C: GraphicsCpp, P: GraphicsPlat>(
    c: &mut C,
    p: &mut P,
    session: (&'static crate::sim_world::WorldCell, Arc<ee_sim::world::game_hooks::SharedWorld>),
    graphics: GraphicsId,
    rasterizer: Option<RasterizerId>,
    screen: u32,
    mouse: usize,
    priority: ee_base::ts::ThreadPriority,
) {
    let render_now = Some(Event::new(false));
    let created = Some(Event::new(true));
    let done = Some(Event::new(true));
    let queue_done = Some(Event::new(true));
    let state = Arc::new(GraphicsSignals {
        owner: Some(session.0.graphics()),
        render_now,
        created,
        done,
        queue_done,
        ..Default::default()
    });
    c.set_rasterizer(graphics, rasterizer);
    let surface = c.raster_secondary(rasterizer, screen);
    set_surface(c, graphics, surface.map_or(0, SurfaceShell::handle));
    c.set_mouse(graphics, mouse);
    let key = c.fields(graphics);
    let (r, thread) = edit(key, |f| {
        f.session = Some(session);
        f.mScreen = screen;
        f.signals = Arc::clone(&state);
        f.mIsQuitting = false;
        f.mIsSlowPlayback = false;
        f.mShowOverdraw = false;
        f.mRenderObjectCount = 0;
        let r = p.thread_new(&mut f.mThread, graphics.raw());
        (r, f.mThread.clone())
    });
    p.verify(r == OK, 111, b"TSScheduler::CreateThread(this->mThread, RTSGraphics::Main, (void*)this) == keseOK");
    let thread = thread.expect("registered graphics thread");
    let r = p.thread_set_priority(&thread, priority);
    p.verify(r == OK, 112, b"this->mThread->SetPriority(inThreadPriority) == keseOK");
    if let Some(created) = &state.created {
        created.wait();
    }
    p.thread_set_name(&thread);
    #[cfg(not(test))]
    {
        *SENDER.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(GraphicsSender { address: graphics, thread, state, stopping: false });
    }
    #[cfg(test)]
    drop((thread, state));
}

/// `RTSGraphics::~RTSGraphics` destroys the events and the thread.
fn destruct<C: GraphicsCpp>(
    c: &mut C,
    graphics: GraphicsId,
    stop: impl FnOnce(Option<Arc<ee_base::ts::MessageThread>>),
) {
    let key = c.fields(graphics);
    let thread = edit(key, |f| {
        f.signals = Arc::default();
        f.mThread.take()
    });
    stop(thread);
    edit(key, |f| f.session = None);
}

/// `RTSGraphics::Main`'s start: the creation event set, single precision.
pub fn main_start<C: GraphicsCpp, P: GraphicsPlat>(c: &mut C, p: &mut P, graphics: GraphicsId) {
    ON_GRAPHICS_THREAD.set(true);
    let state = Arc::clone(&gf(c, graphics).signals);
    if let Some(created) = &state.created {
        created.set();
    }
    p.fp_precision24();
}

#[derive(Debug, PartialEq, Eq)]
enum Frame {
    Game,
    Lobby,
}

/// Winit can deliver a redraw while the graphics thread is still copying the
/// preceding frame. Keep one outstanding request and consume it *before* the
/// copy so a request during that work survives until the next pass.
struct Redraw(AtomicU8);

impl Redraw {
    const STARTUP: u8 = 0;
    const REQUESTED: u8 = 1;
    const WAITING: u8 = 2;

    const fn new() -> Self {
        Self(AtomicU8::new(Self::STARTUP))
    }

    fn request(&self) {
        self.0.store(Self::REQUESTED, Ordering::Release);
    }

    fn take(&self) -> bool {
        // Allow loading frames until the first window redraw. Only a pending
        // request switches us to waiting, including when startup races a redraw.
        matches!(
            self.0.compare_exchange(Self::REQUESTED, Self::WAITING, Ordering::Acquire, Ordering::Relaxed),
            Ok(_) | Err(Self::STARTUP)
        )
    }
}

static REDRAW: Redraw = Redraw::new();

/// Winit's RedrawRequested callback. Never wait here for the frame, world,
/// lobby or GPU locks. The graphics thread takes the latest snapshot under
/// the usual FrameStarting locks and owns the swap chain through presentation.
pub(crate) fn redraw_requested() {
    REDRAW.request();
}

fn next_frame(c: &mut impl GraphicsCpp, f: &EeRtsGraphicsFields, redraw: &Redraw) -> Option<Frame> {
    // StartLoading can arrive while the joining player still has the connect dialog open.
    // Once we acknowledge Pause, the UI thread can deactivate the rasterizer and replace
    // its screens. The lobby renderer must leave them alone until Resume.
    if f.signals.pause.paused() || f.mIsQuitting || c.sim_mode() || !redraw.take() {
        return None;
    }
    Some(if c.lobby_shown() { Frame::Lobby } else { Frame::Game })
}

/// One pass of `RTSGraphics::Main`'s loop (its `Sleep(1)` is the C++'s): false when the thread is to end (the done
/// event set). Always service messages, including pause acknowledgments and offscreen captures while
/// minimized. Only normal game and lobby frames are paced by window redraws.
pub fn main_pass<C: GraphicsCpp, P: GraphicsPlat>(c: &mut C, p: &mut P, graphics: GraphicsId) -> bool {
    let f = gf(c, graphics);
    if f.mIsQuitting {
        crate::iced_ui::release_graphics_runtime();
        let state = Arc::clone(&f.signals);
        if let Some(done) = &state.done {
            done.set();
        }
        return false;
    }
    let (mut message, mut first, mut second) = (0u32, 0usize, 0usize);
    let thread = f.mThread.clone().expect("live graphics thread");
    let r = p.thread_receive(&thread, &mut message, &mut first, &mut second);
    p.fp_check24();
    if r == OK {
        c.handle_message(graphics, message, first, second);
    }
    // The message handler may have mutated the graphics record.
    let f = gf(c, graphics);
    if !f.signals.pause.paused() {
        drain_releases(&f.signals);
    }
    match next_frame(c, &f, &REDRAW) {
        None => {}
        Some(Frame::Game) => {
            c.mouse_input_enter();
            c.mouse_refresh_xy();
            c.mouse_update();
            c.mouse_input_leave();
            c.render(graphics, true, true);
        }
        #[cfg(not(test))]
        Some(Frame::Lobby) if crate::iced_ui::lobby_covered() => render_iced_lobby(c, graphics),
        // Keep the last presented frame while the UI thread installs a lobby screen.
        Some(Frame::Lobby) => {}
    }
    true
}

/// Draw the lobby on the same back buffer as the game's screens, with the game pointer on top.
#[cfg(not(test))]
fn render_iced_lobby<C: GraphicsCpp>(c: &mut C, graphics: GraphicsId) {
    let f = gf(c, graphics);
    let screen = f.mScreen;
    let rasterizer = c.rasterizer(graphics);
    let Some(target) = c.raster_secondary(rasterizer, screen) else { return };
    // the mouse and the pointer read before the graphics system is held (the mouse's lock is not taken under it)
    c.mouse_input_enter();
    c.mouse_refresh_xy();
    c.mouse_update();
    c.mouse_input_leave();
    let pointer = super::frame::pointer(c.mouse(graphics));
    let (width, height) = (c.surf_width(target) as f32, c.surf_height(target) as f32);
    let rast = super::ge_direct::rs(rasterizer, screen);
    let (shown, leftovers) = frame_access(graphics, |g| {
        super::frame::begin(g);
        rast.clear_black_on(
            &mut g.gx(),
            &ee_base::math::types::GeRectangle { bottom: height, left: 0.0, right: width, top: 0.0 },
        );
        let leftovers = crate::iced_ui::draw_frame(g);
        super::frame::draw_pointer(g, pointer);
        let shown = rast.show_scene_on(&mut g.gx());
        super::frame::end(g);
        (shown, leftovers)
    });
    drop(leftovers);
    // lost surfaces restored with the system let go (their restore takes it per call)
    if shown == FAILED {
        c.restore_surfaces(graphics);
    }
}

/// `RTSGraphics::HandleMessage`: quit, vsync, pause and resume, the render objects, the rasterizer and the UI
/// manager, the flags, the debug display modes (the original's 0x40c and 0x40d started and stopped a movie). The bool
/// messages take the parameter's low bit pattern as the C++'s `(bool)` cast did (any non-zero is true).
pub fn handle_message<C: GraphicsCpp>(c: &mut C, graphics: GraphicsId, message: u32, first: usize, second: usize) {
    let key = c.fields(graphics);
    let (screen, signals) = edit(key, |f| (f.mScreen, f.signals.clone()));
    let on = first != 0;
    match message {
        MESSAGE_QUIT => edit(key, |f| f.mIsQuitting = true),
        0x40b => {
            let r = c.rasterizer(graphics);
            c.raster_vsync(r, on, screen)
        }
        0x402 => {
            // the other threads' releases made before they asked for the pause, while the graphics thread holds the
            // system
            drain_releases(&signals);
            signals.pause.acknowledge(true)
        }
        0x403 => signals.pause.acknowledge(false),
        0x404 => c.objects_push(graphics, first),
        0x405 => c.objects_pop(graphics),
        0x406 => c.objects_clear(graphics),
        0x407 => {
            c.set_rasterizer(graphics, RasterizerId::from_address(first));
            edit(key, |f| f.mScreen = second as u32);
        }
        0x40a => edit(key, |f| f.mIsSlowPlayback = on),
        0x40e => {
            let r = c.rasterizer(graphics);
            c.raster_overdraw(r, on, screen);
            edit(key, |f| f.mShowOverdraw = on);
        }
        0x40f => {
            let r = c.rasterizer(graphics);
            c.raster_no_texture(r, on, screen)
        }
        _ => {}
    }
}

/// `RTSGraphics::Render`: every render object's scene, then the mouse pointer and the flip as asked; lost surfaces
/// restored on failure.
pub fn render<C: GraphicsCpp>(c: &mut C, graphics: GraphicsId, draw_mouse: bool, show_scene: bool) {
    // Read the pointer and enter the world before taking the graphics system.
    #[cfg(not(test))]
    let pointer = draw_mouse.then(|| super::frame::pointer(c.mouse(graphics))).flatten();
    #[cfg(all(feature = "test_profile", not(test)))]
    let before_world = std::time::Instant::now();
    #[cfg(not(test))]
    if !crate::gamecpp::graphics::try_lock_frame(graphics) {
        REDRAW.request();
        return;
    }
    #[cfg(all(feature = "test_profile", not(test)))]
    let before_graphics = std::time::Instant::now();
    #[cfg(not(test))]
    let mut leftovers = None;
    let result = frame_access(graphics, |system| {
        #[cfg(all(feature = "test_profile", not(test)))]
        let entered = std::time::Instant::now();
        #[cfg(not(test))]
        crate::fixture::scene::pin_render_clock(|now| crate::gamecpp::render_object::restart_frame_clocks(system, now));
        #[cfg(test)]
        crate::fixture::scene::pin_render_clock(|_| {});
        #[cfg(not(test))]
        super::frame::begin(system);
        let f = gf(c, graphics);
        let screen = f.mScreen;
        let rasterizer = c.rasterizer(graphics);
        c.frame_starting(system, graphics);
        let mut result = 5;
        {
            let _draw_pass = crate::sim_world::enter_render_draw_pass();
            c.scene_starting(system, graphics);
            if f.mShowOverdraw {
                c.raster_clear_view(system, rasterizer, screen);
            }
            c.lobby_lock();
            if !c.lobby_shown() {
                let surface = c.surface(graphics);
                result = c.raster_begin(system, rasterizer, surface, screen);
                if result == OK {
                    c.render_scene(system, graphics);
                    result = c.raster_end(system, rasterizer, screen);
                }
            }
            c.lobby_unlock();
            c.frame_done(system, graphics);
        }
        c.raster_text_unlock(rasterizer, screen);
        #[cfg(all(feature = "test_profile", not(test)))]
        let after_scene = std::time::Instant::now();
        if result == OK {
            // an iced screen into the frame, under the pointer (docs/progress/iced-migration-plan.md)
            #[cfg(not(test))]
            {
                leftovers = Some(crate::iced_ui::draw_frame(system));
            }
            // the pointer as a sprite over the frame (renderer::pointer: R3.9)
            #[cfg(not(test))]
            super::frame::draw_pointer(system, pointer);
            #[cfg(test)]
            let _ = draw_mouse;
            #[cfg(all(feature = "test_profile", not(test)))]
            let after_ui = std::time::Instant::now();
            #[cfg(all(feature = "test_profile", not(test)))]
            let profile = system.settings().stats_every() == 1;
            #[cfg(all(feature = "test_profile", not(test)))]
            if profile {
                system.begin_present_profile();
            }
            if show_scene {
                c.lobby_lock();
                if !c.lobby_shown() {
                    c.raster_show(system, rasterizer, screen);
                }
                c.lobby_unlock();
            }
            #[cfg(all(feature = "test_profile", not(test)))]
            if profile {
                let done = std::time::Instant::now();
                let p = system.end_present_profile();
                let stats = system.renderer().model_upload_stats();
                ee_render::renderer::system::log_line(&format!(
                    "frame_us world={} graphics={} scene={} ui={} present={} total={} model_bytes={} staging_growths={} mesh_uploads={} resident_meshes={} mesh_bytes={} gpu_creations={} shown={} readbacks={} hook={} prepare={} acquire={} submit={} swap={} wait={} limit={} textures={} texture_bytes={} buffers={} buffer_bytes={}",
                    before_graphics.duration_since(before_world).as_micros(),
                    entered.duration_since(before_graphics).as_micros(),
                    after_scene.duration_since(entered).as_micros(),
                    after_ui.duration_since(after_scene).as_micros(),
                    done.duration_since(after_ui).as_micros(),
                    done.duration_since(before_world).as_micros(),
                    stats.bytes, stats.staging_growths, stats.mesh_uploads, stats.resident_meshes, stats.resident_bytes,
                    stats.gpu_buffer_creations, p.shown, p.readbacks, p.hook, p.prepare, p.acquire, p.submit,
                    p.swap, p.wait, p.limit, p.textures, p.texture_bytes, p.buffers, p.buffer_bytes,
                ));
            }
        }
        #[cfg(not(test))]
        super::frame::end(system);
        result
    });
    // TIMING-TEMP
    #[cfg(not(test))]
    {
        static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
        let now = std::time::Instant::now();
        let mut last = LAST.lock().unwrap();
        if let Some(prev) = *last {
            let gap = now.duration_since(prev).as_millis();
            if gap > 40 {
                ee_render::renderer::system::log_line(&format!("TIMING-TEMP render gap_ms={gap}"));
            }
        }
        *last = Some(now);
    }
    // Gesture destruction and surface restoration may both acquire the system.
    #[cfg(not(test))]
    drop(leftovers);
    if result == FAILED {
        c.restore_surfaces(graphics);
    }
}

/// The render objects' pass `which`, each object's slot in order (a byte naming no object is skipped); RenderScene
/// first resets the alpha test reference.
fn objects_pass<C: GraphicsCpp>(
    system: &mut FrameSystem,
    c: &mut C,
    graphics: GraphicsId,
    which: RenderPass,
    mut visit: impl FnMut(&mut FrameSystem, RenderObject, RenderPass),
) {
    if which == RenderPass::RenderScene {
        let screen = gf(c, graphics).mScreen;
        let r = c.rasterizer(graphics);
        c.raster_alpha_ref_zero(system, r, screen);
    }
    let mut i = 0;
    while i < c.objects_size(graphics) {
        if let Some(object) = RenderObject::from_u8(c.object_at(graphics, i) as u8) {
            visit(system, object, which);
        }
        i += 1;
    }
}

/// `RTSGraphics::Shutdown`: the quit posted, then waited for.
#[cfg(not(test))]
fn shutdown(graphics: GraphicsId) {
    // Queue quit and close admissions atomically: a later capture or queue
    // barrier cannot be accepted behind the worker's last message.
    let state = {
        let mut slot = SENDER.lock().unwrap_or_else(|e| e.into_inner());
        let Some(sender) = slot.as_mut().filter(|s| s.address == graphics) else { return };
        if !sender.stopping {
            if sender.post(MESSAGE_QUIT, (0, 0)).is_err() {
                return;
            }
            sender.stopping = true;
        }
        Arc::clone(&sender.state)
    };
    if let Some(done) = &state.done {
        done.wait();
    }
    // the releases queued behind the graphics thread's last pass
    drain_releases(&state);
}

/// Select the render target. The pointer is composited by the renderer, so no secondary
/// restore target is needed from the attached surfaces.
pub fn set_surface<C: GraphicsCpp>(c: &mut C, graphics: GraphicsId, surface: usize) {
    c.set_surface_field(graphics, surface);
}

/// The Rust objects' calls.
#[cfg(not(test))]
pub struct Plat;

#[cfg(not(test))]
impl GraphicsPlat for Plat {
    fn thread_new(&mut self, slot: &mut Option<Arc<ee_base::ts::MessageThread>>, parameter: usize) -> i32 {
        let started = ee_base::ts::SCHEDULER.spawn_with(
            0,
            |thread| *slot = Some(Arc::clone(thread)),
            move || {
                ee_rtsgcpp_main(parameter);
            },
        );
        if started.is_ok() {
            OK
        } else {
            1
        }
    }
    fn thread_set_priority(
        &mut self,
        thread: &ee_base::ts::MessageThread,
        priority: ee_base::ts::ThreadPriority,
    ) -> i32 {
        thread.set_priority(priority);
        OK
    }
    fn thread_set_name(&mut self, thread: &ee_base::ts::MessageThread) {
        thread.set_name(crate::rts::ge_direct::graphics_thread_name_str());
    }
    fn thread_receive(
        &mut self,
        thread: &ee_base::ts::MessageThread,
        message: &mut u32,
        first: &mut usize,
        second: &mut usize,
    ) -> i32 {
        match thread.receive(&ee_base::ts::SCHEDULER) {
            Ok(m) => {
                *message = m.message;
                *first = m.first;
                *second = m.second;
                OK
            }
            Err(_) => 3,
        }
    }
    fn fp_precision24(&mut self) {
        ee_base::util::fp::set_precision(FP_PRECISION_24);
    }
    fn fp_check24(&mut self) {
        if ee_base::util::fp::precision() != FP_PRECISION_24 {
            ee_base::util::fp::set_precision(FP_PRECISION_24);
        }
        if ee_base::util::fp::rounding() != 0 {
            ee_base::util::fp::set_rounding(0);
        }
    }
    fn verify(&mut self, ok: bool, line: u32, expression: &'static [u8]) {
        if !ok {
            ee_base::error::verify_bytes(b"C:\\EEX\\RTS Engine\\Graphics\\RTSGraphics.cpp", line, expression);
        }
    }
}

/// `kFPPrecision24`'s `_PC_24`.
#[cfg(not(test))]
const FP_PRECISION_24: u32 = 0x20000;

/// `EEGraphics::Main` (exported under its MSVC name on Windows x64 so `tools/harness/timeshim.c` caps frame rate by
/// `Sleep`'s caller return address inside `EEGraphics::Main`).
///
/// cbindgen:ignore
#[cfg(not(test))]
#[cfg_attr(all(windows, target_arch = "x86_64"), expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(all(windows, target_arch = "x86_64"), export_name = "?Main@EEGraphics@@SAKPEAX@Z")]
#[inline(never)]
pub fn ee_rtsgcpp_main(graphics: usize) -> u32 {
    let graphics = GraphicsId::from_raw(graphics).expect("a graphics object");
    main_start(&mut Ffi, &mut Plat, graphics);
    while main_pass(&mut Ffi, &mut Plat, graphics) {
        #[cfg(windows)]
        ee_game_platform::frame_sleep();
        #[cfg(not(windows))]
        ee_base::plat_core::time::sleep(1);
    }
    0
}

#[cfg(not(test))]
use ee_base::seam::Live as Ffi;

/// `EEGraphics::EEGraphics`: RTSGraphics' construction, then the game's (gamecpp render_to.rs).
#[cfg(not(test))]
pub fn construct_direct(
    owner: &'static crate::sim_world::WorldCell,
    shared: Arc<ee_sim::world::game_hooks::SharedWorld>,
    graphics: GraphicsId,
    rasterizer: Option<RasterizerId>,
    screen: u32,
    mouse: usize,
    priority: ee_base::ts::ThreadPriority,
) {
    construct(&mut Ffi, &mut Plat, (owner, shared), graphics, rasterizer, screen, mouse, priority);
}

/// `EEGraphics::~EEGraphics`: the game's teardown, then RTSGraphics'.
#[cfg(not(test))]
pub fn destruct_direct(graphics: GraphicsId, sim_world: &mut ee_sim::World) {
    SENDER.lock().unwrap_or_else(|e| e.into_inner()).take_if(|s| s.address == graphics);
    let owner = gf(&mut Ffi, graphics).session.as_ref().expect("graphics session").0;
    crate::gamecpp::render_object::release_scene(owner, sim_world);
    destruct(&mut Ffi, graphics, |thread| {
        if let Some(thread) = thread {
            let _ = ee_base::ts::SCHEDULER.unregister(&thread);
        }
    })
}

/// `RTSGraphics::RestoreSurfaces`: the screen's surfaces restored (the game's restore, gamecpp graphics.rs, calls it
/// first).
#[cfg(not(test))]
pub fn restore_surfaces_direct(graphics: GraphicsId) -> i32 {
    let screen = gf(&mut Ffi, graphics).mScreen;
    let rasterizer = Ffi.rasterizer(graphics);
    frame_access(graphics, |g| super::ge_direct::raster_restore_all(&mut g.gx(), rasterizer, screen))
}

/// A message posted to the graphics thread (`mThread->Post(message, first, second, true)`); the post's result.
pub(crate) fn post_direct(
    graphics: GraphicsId,
    message: u32,
    params: (usize, usize),
) -> Result<(), ee_base::ts::Error> {
    let slot = SENDER.lock().unwrap_or_else(|e| e.into_inner());
    slot.as_ref()
        .filter(|sender| sender.address == graphics)
        .map_or(Err(ee_base::ts::Error::NotFound), |sender| sender.post(message, params))
}

/// `RTSGraphics::HandleMessage` (the game's, gamecpp graphics.rs, passes it the engine's messages).
#[cfg(not(test))]
pub fn handle_message_direct(graphics: GraphicsId, message: u32, first: usize, second: usize) {
    handle_message(&mut Ffi, graphics, message, first, second)
}

/// `RTSGraphics::Render`.
#[cfg(not(test))]
pub fn render_direct(graphics: GraphicsId, draw_mouse: bool, show_scene: bool) {
    render(&mut Ffi, graphics, draw_mouse, show_scene)
}

/// The render objects' passes.
#[cfg(not(test))]
pub fn objects_pass_direct(system: &mut FrameSystem, graphics: GraphicsId, which: RenderPass) {
    let (owner, session) = gf(&mut Ffi, graphics).session.clone().expect("graphics session");
    objects_pass(system, &mut Ffi, graphics, which, |g, kind, pass| {
        crate::rts::render_objects::pass(g, owner, &session, kind, pass)
    })
}

/// `RTSGraphics::Shutdown`.
#[cfg(not(test))]
pub fn shutdown_direct(graphics: GraphicsId) {
    shutdown(graphics)
}

/// `RTSGraphics::SetSurface`.
#[cfg(not(test))]
pub fn set_surface_direct(graphics: GraphicsId, surface: usize) {
    set_surface(&mut Ffi, graphics, surface)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::seam::Fake;

    fn id() -> GraphicsId {
        GraphicsId::from_raw(1).unwrap()
    }

    fn record() -> Box<EeRtsGraphicsFields> {
        Box::new(EeRtsGraphicsFields {
            mScreen: 2,
            mShowOverdraw: false,
            signals: Arc::default(),
            session: None,
            mIsQuitting: false,
            mIsSlowPlayback: false,
            mThread: None,
            mRasterizer: 0,
            mMouse: 0,
            mSurface: 0,
            mRenderObjects: [0; 16],
            mRenderObjectCount: 0,
        })
    }

    struct Registered(usize);
    impl Drop for Registered {
        fn drop(&mut self) {
            release_record(self.0);
        }
    }
    fn fake(f: &mut EeRtsGraphicsFields) -> (Fake, Registered) {
        let mut value = f.clone();
        value.session = f.session.take();
        let key = RECORDS.insert(Mutex::new(value));
        let mut c = Fake::default();
        c.answer("fields", &[key as i64; 64]);
        c.answer("surface", &[0x80; 64]);
        c.answer("mouse", &[0x90; 64]);
        (c, Registered(key))
    }

    #[test]
    fn a_physics_signal_survives_worker_release_and_resets_after_one_wait() {
        let mut f = record();
        f.signals = Arc::new(GraphicsSignals {
            render_now: Some(Event::new(false)),
            queue_done: Some(Event::new(true)),
            ..Default::default()
        });
        let waiter = Arc::clone(&f.signals);
        let sender = Arc::clone(&f.signals);
        drop(f);
        let worker = std::thread::spawn(move || {
            sender.render_now.as_ref().unwrap().set();
            sender.queue_done.as_ref().unwrap().set();
        });
        worker.join().unwrap();
        let render = waiter.render_now.as_ref().unwrap();
        assert!(render.wait_timeout(0));
        assert!(!render.wait_timeout(0));
        let queue = waiter.queue_done.as_ref().unwrap();
        assert!(queue.wait_timeout(0));
        assert!(queue.wait_timeout(0));
    }

    #[test]
    fn unregistered_graphics_rejects_posts_without_touching_a_thread() {
        assert_eq!(post_direct(id(), 0x407, (0, 0)), Err(ee_base::ts::Error::NotFound));
        assert_eq!(request_pause(true), Err(ee_base::ts::Error::NotFound));
        assert!(!is_paused());
    }

    #[test]
    fn opposite_requests_wait_for_the_graphics_thread_to_acknowledge() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        let state = Arc::clone(&f.signals);
        let pause = &state.pause;
        assert!(pause.paused());
        assert!(pause.request(false));
        assert!(!pause.request(true));
        handle_message(&mut c, id(), 0x403, 0, 0);
        assert!(!pause.paused());
        assert!(pause.request(true));
        assert!(!pause.request(false));
        handle_message(&mut c, id(), 0x402, 0, 0);
        assert!(pause.paused());
        assert!(pause.request(false));
    }

    #[test]
    fn changing_render_targets_only_updates_the_draw_surface() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        set_surface(&mut c, id(), 0x10);
        set_surface(&mut c, id(), 0);
        assert_eq!(c.calls(), "set_surface_field(GraphicsId(1), 16)\nset_surface_field(GraphicsId(1), 0)");
    }

    #[test]
    fn a_lobby_frame_waits_for_resume_while_loading_replaces_the_rasterizer() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        let redraw = Redraw::new();
        c.answer("lobby_shown", &[1, 1, 0]);
        handle_message(&mut c, id(), 0x403, 0, 0);
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Lobby));
        handle_message(&mut c, id(), 0x402, 0, 0);
        assert_eq!(next_frame(&mut c, &f, &redraw), None);
        handle_message(&mut c, id(), 0x403, 0, 0);
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Lobby));
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Game));
    }

    #[test]
    fn headless_passes_leave_the_window_redraw_pending() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        handle_message(&mut c, id(), 0x403, 0, 0);
        let redraw = Redraw::new();
        redraw.request();
        c.answer("sim_mode", &[1, 0]);
        assert_eq!(next_frame(&mut c, &f, &redraw), None);
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Game));
    }

    #[test]
    fn window_redraws_coalesce_and_survive_a_graphics_pause() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        c.answer("lobby_shown", &[0, 1, 0]);
        redraw_requested();
        redraw_requested();
        assert_eq!(next_frame(&mut c, &f, &REDRAW), None);
        handle_message(&mut c, id(), 0x403, 0, 0);
        assert_eq!(next_frame(&mut c, &f, &REDRAW), Some(Frame::Game));
        assert_eq!(next_frame(&mut c, &f, &REDRAW), None);
        redraw_requested();
        assert_eq!(next_frame(&mut c, &f, &REDRAW), Some(Frame::Lobby));
        redraw_requested();
        assert_eq!(next_frame(&mut c, &f, &REDRAW), Some(Frame::Game));
        assert_eq!(next_frame(&mut c, &f, &REDRAW), None);
    }

    #[test]
    fn messages_set_the_flags_and_call_the_rasterizer() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        handle_message(&mut c, id(), 0x403, 0, 0);
        handle_message(&mut c, id(), 0x40e, 7, 0);
        handle_message(&mut c, id(), 0x407, 0x71, 5);
        handle_message(&mut c, id(), 0x401, 0, 0);
        assert!(!f.signals.pause.paused());
        let f = edit(_registration.0, |f| f.clone());
        assert!(f.mShowOverdraw);
        assert_eq!(f.mScreen, 5);
        assert!(f.mIsQuitting);
        let calls = c.calls();
        // (the fake answers no rasterizer: an id is not a number it can make)
        assert!(calls.contains("raster_overdraw(None, true, 2)"));
        assert!(calls.contains("set_rasterizer(GraphicsId(1), Some(RasterizerId(113)))"));
    }

    #[test]
    fn a_frame_draws_the_scene_and_shows() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        render(&mut c, id(), true, true);
        let order: Vec<&str> = c
            .log
            .iter()
            .map(|l| l.split('(').next().unwrap())
            .filter(|n| *n != "fields" && *n != "rasterizer" && *n != "surface" && *n != "mouse")
            .collect();
        assert_eq!(
            order,
            [
                "frame_starting",
                "scene_starting",
                "lobby_lock",
                "lobby_shown",
                "raster_begin",
                "render_scene",
                "raster_end",
                "lobby_unlock",
                "frame_done",
                "raster_text_unlock",
                "lobby_lock",
                "lobby_shown",
                "raster_show",
                "lobby_unlock"
            ]
        );
        // a lost surface: restored, nothing drawn
        let (mut c, _registration) = fake(&mut f);
        c.answer("raster_begin", &[9]);
        render(&mut c, id(), true, true);
        assert_eq!(c.count("restore_surfaces"), 1);
        assert_eq!(c.count("raster_show"), 0);
    }

    #[test]
    fn capture_clears_overdraw_but_skips_present_and_restores_on_failed_end() {
        let mut f = record();
        f.mShowOverdraw = true;
        let (mut c, _registration) = fake(&mut f);
        c.answer("raster_end", &[FAILED as i64]);
        render(&mut c, id(), false, false);
        assert_eq!(c.count("raster_clear_view"), 1);
        assert_eq!(c.count("render_scene"), 1);
        assert_eq!(c.count("frame_done"), 1);
        assert_eq!(c.count("raster_show"), 0);
        assert!(c.log.last().unwrap().starts_with("restore_surfaces("));
    }

    #[test]
    fn a_worker_only_accepts_releases_from_its_own_display() {
        let owner = crate::graphics_owner::start();
        let other = crate::graphics_owner::start();
        let worker = GraphicsSignals { owner: Some(owner.clone()), ..Default::default() };
        assert!(worker.owns(&owner));
        assert!(!worker.owns(&other));
    }

    #[test]
    fn graphics_releases_its_session_after_the_worker_stops() {
        let mut f = record();
        let session = Arc::default();
        let weak = Arc::downgrade(&session);
        f.session = Some((crate::sim_world::cell(), session));
        let waiter = Arc::clone(&f.signals);
        let (mut c, _registration) = fake(&mut f);
        destruct(&mut c, id(), |_| assert!(weak.upgrade().is_some()));
        assert!(weak.upgrade().is_none());
        drop(waiter);
    }

    #[test]
    fn the_object_passes_call_each_object_in_order() {
        let mut f = record();
        let (mut c, _registration) = fake(&mut f);
        c.answer("objects_size", &[2, 2, 2]);
        c.answer("object_at", &[4, 5]);
        let mut passes = Vec::new();
        objects_pass(&mut FrameSystem, &mut c, id(), RenderPass::RenderScene, |_, kind, pass| {
            passes.push((kind, pass))
        });
        let calls = c.calls();
        assert!(calls.starts_with(
            "fields(GraphicsId(1))\nrasterizer(GraphicsId(1))\nraster_alpha_ref_zero(FrameSystem, None, 2)"
        ));
        assert_eq!(
            passes,
            [(RenderObject::Water, RenderPass::RenderScene), (RenderObject::UserInterface, RenderPass::RenderScene)]
        );
    }
}
