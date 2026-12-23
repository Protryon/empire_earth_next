//! The graphics thread object's engine bodies (LLE round 8, from `src/RTS Engine/Graphics/RTSGraphics.cpp`): the
//! graphics thread's construction and teardown, one pass of its loop, its messages, the frame (`Render`), the
//! lobby's iced frame, the render objects' passes, and the pause and resume handshakes.
//!
//! LLE/UI round 8 folded the original's pair (RTSGraphics, the engine's abstract base, and EEGraphics, the game's one
//! concrete class) into one class with no virtuals, `EEGraphics` (`ee/EEGraphics.h`). Its members are the graphics
//! thread's own [`GraphicsWorker`]: the other threads post messages and share its [`GraphicsSignals`]. The slots
//! EEGraphics overrode (HandleMessage, FrameStarting, SceneStarting, RenderScene, FrameDone) are direct calls into the game's bodies (gamecpp
//! graphics.rs), which call the engine's here; the render objects are kinds ([`super::render_objects`]). The thread
//! and the events are Rust objects (ee_base ts) reached through their slots; the display and the mouse are
//! reached through [`GraphicsCpp`].
//!
//! The loop's pass is Rust but its `Sleep(1)` stays in the C++ `EEGraphics::Main`: the legacy harness's time shim
//! caps the frame rate at that call by its return address (tools/harness/timeshim.py `RENDER_MAIN`).

use core::sync::atomic::{AtomicU8, Ordering};
use core::time::Duration;
use ee_base::ts::Event;
use ee_render::renderer::system::Graphics;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::rts::render_objects::{RenderObject, RenderPass};

use core::num::NonZeroUsize;

/// The graphics worker's id, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GraphicsId(NonZeroUsize);

impl GraphicsId {
    /// The object at `raw` (none for null).
    pub fn from_raw(raw: usize) -> Option<Self> {
        NonZeroUsize::new(raw).map(Self)
    }

    /// The registered graphics object: from its construction's end until its deletion starts. A stopping worker
    /// still counts, but refuses new posts.
    pub fn current() -> Option<Self> {
        registration().sender.as_ref().map(|sender| sender.address)
    }

    pub fn raw(self) -> usize {
        self.0.get()
    }
}

#[cfg(test)]
impl ee_base::seam::FakeArg for GraphicsId {}

/// A new graphics worker starts paused. Post and acknowledge use the same
/// state, independent of the mutable render record and its lifetime.
#[derive(Default)]
struct PauseState {
    flags: Mutex<PauseFlags>,
    /// signalled when the graphics thread acknowledges a request, and when it ends
    answered: Condvar,
}

struct PauseFlags {
    paused: bool,
    pause_pending: bool,
    resume_pending: bool,
    /// the graphics thread is over: it answers no request any more
    ended: bool,
}

impl Default for PauseFlags {
    fn default() -> Self {
        Self { paused: true, pause_pending: false, resume_pending: false, ended: false }
    }
}

impl PauseState {
    fn flags(&self) -> MutexGuard<'_, PauseFlags> {
        self.flags.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn paused(&self) -> bool {
        self.flags().paused
    }

    /// Waits while `unfinished`, but not for a graphics thread that has ended.
    fn wait_while(&self, unfinished: impl Fn(&PauseFlags) -> bool) {
        let waited = self.answered.wait_while(self.flags(), |flags| !flags.ended && unfinished(flags));
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }

    fn end(&self) {
        self.flags().ended = true;
        self.answered.notify_all();
    }

    /// Callers serialize requests on the queue. A conflicting request must
    /// wait until the graphics thread has handled the previous one.
    fn request(&self, pause: bool) -> bool {
        let mut flags = self.flags();
        let PauseFlags { pause_pending, resume_pending, .. } = &mut *flags;
        let (pending, opposite) = if pause { (pause_pending, resume_pending) } else { (resume_pending, pause_pending) };
        if *opposite {
            return false;
        }
        *pending = true;
        true
    }

    fn acknowledge(&self, pause: bool) {
        let mut flags = self.flags();
        flags.paused = pause;
        if pause {
            flags.pause_pending = false;
        } else {
            flags.resume_pending = false;
        }
        drop(flags);
        self.answered.notify_all();
    }
}

/// The message that marks a place in the graphics thread's queue: its parameter is the mark.
pub(crate) const MESSAGE_MARK: u32 = 0x50a;

/// The last mark the graphics thread has reached in its queue. Several threads can wait at once, each for its own.
#[derive(Default)]
pub(crate) struct QueueMarks {
    reached: Mutex<usize>,
    moved: Condvar,
}

impl QueueMarks {
    #[cfg(test)]
    pub(crate) fn reached(&self) -> usize {
        *self.reached.lock().unwrap()
    }

    pub(crate) fn reach(&self, mark: usize) {
        *self.reached.lock().unwrap_or_else(PoisonError::into_inner) = mark;
        self.moved.notify_all();
    }

    fn wait_for(&self, mark: usize) {
        let reached = self.reached.lock().unwrap_or_else(PoisonError::into_inner);
        drop(self.moved.wait_while(reached, |reached| *reached < mark).unwrap_or_else(PoisonError::into_inner));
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
    pub(crate) marks: QueueMarks,
    /// How many screenshots were saved or given up.
    pub(crate) captures: QueueMarks,
}

/// The graphics system the running graphics thread draws with.
pub(crate) fn current_graphics() -> Option<Arc<Graphics>> {
    registration().sender.as_ref().and_then(|sender| sender.state.owner.clone())
}

pub(crate) fn signals(graphics: GraphicsId) -> Option<Arc<GraphicsSignals>> {
    registration().sender.as_ref().filter(|sender| sender.address == graphics).map(|sender| Arc::clone(&sender.state))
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
    world: &'static crate::sim_world::WorldCell,
    stopping: bool,
    /// How many marks were posted: the last one's number.
    marks: usize,
    /// How many screenshots were asked for.
    captures: usize,
}

struct Registration {
    /// How many workers were made: the last one's id.
    made: usize,
    sender: Option<GraphicsSender>,
}

static SENDER: Mutex<Registration> = Mutex::new(Registration { made: 0, sender: None });

fn registration() -> MutexGuard<'static, Registration> {
    SENDER.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn is_paused() -> bool {
    registration().sender.as_ref().is_some_and(|s| s.state.pause.paused())
}

/// Waits until the graphics thread is paused, or runs again. Without a graphics thread there is nothing to wait for.
pub(crate) fn wait_paused(paused: bool) {
    let state = registration().sender.as_ref().map(|s| Arc::clone(&s.state));
    if let Some(state) = state {
        state.pause.wait_while(|flags| flags.paused != paused);
    }
}

impl GraphicsSender {
    fn post(&self, message: u32, (first, second): (usize, usize)) -> Result<(), ee_base::ts::Error> {
        if self.stopping {
            return Err(ee_base::ts::Error::NotFound);
        }
        self.thread.post(message, first, second, true);
        Ok(())
    }

    /// The next mark posted behind everything queued so far. The caller has the registration, so the marks are queued
    /// in their numbers' order.
    fn post_mark(&mut self) -> Result<usize, ee_base::ts::Error> {
        self.post(MESSAGE_MARK, (self.marks + 1, 0))?;
        self.marks += 1;
        Ok(self.marks)
    }
}

/// Waits until the graphics thread has handled every message queued so far; at once without a thread to handle them.
pub(crate) fn wait_for_queue() {
    let (state, mark) = {
        let mut slot = registration();
        let Some(sender) = slot.sender.as_mut() else { return };
        let Ok(mark) = sender.post_mark() else { return };
        (Arc::clone(&sender.state), mark)
    };
    state.marks.wait_for(mark);
}

/// Asks for a screenshot by its `message` and waits until it is saved. The graphics thread puts it off, behind later
/// messages, while another thread has the World.
#[cfg(not(test))]
pub(crate) fn capture_and_wait(message: u32, width: i32) {
    let (state, capture) = {
        let mut slot = registration();
        let Some(sender) = slot.sender.as_mut() else { return };
        if sender.post(message, (width as u32 as usize, 0)).is_err() {
            return;
        }
        sender.captures += 1;
        (Arc::clone(&sender.state), sender.captures)
    };
    state.captures.wait_for(capture);
}

pub(crate) fn request_pause(pause: bool) -> Result<(), ee_base::ts::Error> {
    loop {
        let state = {
            let slot = registration();
            let Some(sender) = slot.sender.as_ref() else { return Err(ee_base::ts::Error::NotFound) };
            if sender.stopping {
                return Err(ee_base::ts::Error::NotFound);
            }
            if sender.state.pause.request(pause) {
                return sender.post(if pause { 0x402 } else { 0x403 }, (0, 0));
            }
            Arc::clone(&sender.state)
        };
        state.pause.wait_while(|flags| if pause { flags.resume_pending } else { flags.pause_pending });
    }
}

/// What the graphics thread draws with, owned by that thread. The others change it by messages.
#[allow(non_snake_case)]
pub struct GraphicsWorker {
    /// message 0x401: the thread ends
    pub mIsQuitting: bool,
    /// message 0x40a
    pub mIsSlowPlayback: bool,
    /// message 0x502: the mode of the World's lock in a frame ([`crate::gamecpp::graphics`])
    pub(crate) lock_mode: i32,
    /// the changes asked of the scene since the last frame, in their order
    pub(crate) scene_changes: Vec<ee_render::gfx::game_scene::SceneChange>,
    pub(crate) signals: Arc<GraphicsSignals>,
    session: Option<(&'static crate::sim_world::WorldCell, Arc<ee_sim::world::game_hooks::SharedWorld>)>,
    /// the render objects' kinds in draw order ([`super::render_objects`]; were a `std::vector<RTSRenderObject*>`,
    /// changed by the messages 0x404..0x406)
    pub mRenderObjects: Vec<u8>,
    /// what the frame being drawn reads of the world, copied at its start
    pub(crate) frame: crate::gamecpp::ro_views::Snapshot,
    pub(crate) ambient: crate::gamecpp::ambient_io::AmbientSounds,
    /// how many screenshots were saved or given up
    captured: usize,
}

/// The most render objects drawn; a further one is ignored.
const RENDER_OBJECTS: usize = 16;

impl GraphicsWorker {
    pub(crate) fn new(signals: Arc<GraphicsSignals>) -> Self {
        Self {
            mIsQuitting: false,
            mIsSlowPlayback: false,
            lock_mode: 0,
            scene_changes: Vec::new(),
            signals,
            session: None,
            mRenderObjects: Vec::new(),
            frame: Default::default(),
            ambient: crate::gamecpp::ambient_io::AmbientSounds::new(&[]),
            captured: 0,
        }
    }

    /// The oldest screenshot asked for is saved, or given up: whoever waits for it goes on.
    pub(crate) fn capture_done(&mut self) {
        self.captured += 1;
        self.signals.captures.reach(self.captured);
    }
}

impl core::fmt::Debug for GraphicsWorker {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("worker")
    }
}

#[cfg(test)]
impl ee_base::seam::FakeArg for &GraphicsWorker {}
#[cfg(test)]
impl ee_base::seam::FakeArg for &mut GraphicsWorker {}

#[cfg(not(test))]
use ee_render::renderer::system::System as FrameSystem;
#[cfg(test)]
#[derive(Debug)]
pub struct FrameSystem;
#[cfg(test)]
impl ee_base::seam::FakeArg for &mut FrameSystem {}
#[cfg(test)]
fn frame_access<R>(_: &GraphicsSignals, f: impl FnOnce(&mut FrameSystem) -> R) -> R {
    f(&mut FrameSystem)
}

#[cfg(not(test))]
fn frame_access<R>(signals: &GraphicsSignals, f: impl FnOnce(&mut FrameSystem) -> R) -> R {
    signals.owner.as_ref().expect("frame with no graphics worker").access(f)
}

ee_base::seam! {
    trait GraphicsCpp;
    fn handle_message(worker: &mut GraphicsWorker, message: u32, first: usize) = rust::game_handle_message;
    fn render(worker: &mut GraphicsWorker, draw_mouse: bool, show_scene: bool) = rust::render;
    fn frame_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::game_frame_starting;
    fn scene_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::scene_starting;
    fn render_scene(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::render_scene;
    fn frame_done(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::game_frame_done;
    fn sim_mode() -> bool = crate::rts::ge_direct::sim_mode;
    fn mouse_follow() = crate::rts::ge_direct::mouse_follow;
    fn lobby_shown() -> bool = crate::won_glue::entry::lobby_shown;
    fn begin_scene(system: &mut FrameSystem) -> bool = crate::rts::ge_direct::begin_scene;
    fn draw_interface(system: &mut FrameSystem) -> Option<crate::iced_ui::FrameLeftovers> = rust::draw_interface;
    fn show_frame(system: &mut FrameSystem) = crate::rts::ge_direct::show_frame;
    fn reset_alpha_reference(system: &mut FrameSystem) = crate::rts::ge_direct::reset_alpha_reference;
}

/// The graphics thread's queue and floating-point control, a trait for the tests.
pub trait GraphicsPlat {
    /// The next queued message, if there is one, and its first parameter.
    fn receive(&mut self) -> Option<(u32, usize)>;
    fn round_to_nearest(&mut self);
}

/// The calls [`GraphicsCpp`] answers in Rust: the game's bodies (gamecpp graphics.rs: were EEGraphics' overrides).
#[cfg(not(test))]
mod rust {
    use super::*;
    use crate::gamecpp::graphics as game;

    pub fn game_handle_message(worker: &mut GraphicsWorker, message: u32, first: usize) {
        let (owner, session) = worker.session.clone().expect("graphics session");
        game::ee_gamecpp_gfx_handle_message(owner, &session, worker, message, first)
    }
    pub fn render(worker: &mut GraphicsWorker, draw_mouse: bool, show_scene: bool) {
        super::render(&mut Ffi, worker, draw_mouse, show_scene, true);
    }
    /// An iced screen into the frame, under the pointer (docs/progress/iced-migration-plan.md).
    pub fn draw_interface(system: &mut FrameSystem) -> Option<crate::iced_ui::FrameLeftovers> {
        Some(crate::iced_ui::draw_frame(system))
    }
    pub fn game_frame_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        let owner = worker.session.as_ref().expect("graphics session").0;
        game::ee_gamecpp_gfx_frame_starting(owner, system, worker)
    }
    pub fn scene_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        objects_pass_direct(system, worker, RenderPass::SceneStarting)
    }
    pub fn render_scene(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        objects_pass_direct(system, worker, RenderPass::RenderScene)
    }
    pub fn game_frame_done(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        game::ee_gamecpp_gfx_frame_done(system, worker)
    }
}

const MESSAGE_QUIT: u32 = 0x401;

/// `RTSGraphics::Main`'s start: the creation event set.
pub fn main_start(worker: &GraphicsWorker) {
    if let Some(created) = &worker.signals.created {
        created.set();
    }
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

fn next_frame(c: &mut impl GraphicsCpp, f: &GraphicsWorker, redraw: &Redraw) -> Option<Frame> {
    // StartLoading can arrive while the joining player still has the connect dialog open.
    // Once we acknowledge Pause, the UI thread can close the display and open it again.
    // The lobby renderer must leave it alone until Resume.
    if f.signals.pause.paused() || f.mIsQuitting || c.sim_mode() || !redraw.take() {
        return None;
    }
    Some(if c.lobby_shown() { Frame::Lobby } else { Frame::Game })
}

/// One pass of `RTSGraphics::Main`'s loop (its `Sleep(1)` is the C++'s): false when the thread is to end (the done
/// event set). Always service messages, including pause acknowledgments and offscreen captures while
/// minimized. Only normal game and lobby frames are paced by window redraws.
pub fn main_pass<C: GraphicsCpp, P: GraphicsPlat>(c: &mut C, p: &mut P, worker: &mut GraphicsWorker) -> bool {
    if worker.mIsQuitting {
        crate::iced_ui::release_graphics_runtime();
        // Whoever waits for the end may count on the session and the sounds' samples being let go.
        worker.session = None;
        worker.ambient = crate::gamecpp::ambient_io::AmbientSounds::new(&[]);
        worker.signals.pause.end();
        if let Some(done) = &worker.signals.done {
            done.set();
        }
        return false;
    }
    let message = p.receive();
    p.round_to_nearest();
    if let Some((message, first)) = message {
        c.handle_message(worker, message, first);
    }
    match next_frame(c, worker, &REDRAW) {
        None => {}
        Some(Frame::Game) => {
            c.mouse_follow();
            c.render(worker, true, true);
        }
        #[cfg(not(test))]
        Some(Frame::Lobby) if crate::iced_ui::lobby_covered() => render_iced_lobby(c, worker),
        // Keep the last presented frame while the UI thread installs a lobby screen.
        Some(Frame::Lobby) => {}
    }
    true
}

/// Draw the lobby into the same frame as the game's screens, with the game pointer on top.
#[cfg(not(test))]
fn render_iced_lobby<C: GraphicsCpp>(c: &mut C, worker: &GraphicsWorker) {
    let owner = worker.signals.owner.as_ref().expect("frame with no graphics worker");
    let Some((width, height)) = owner.settings().with_screen(|screen| screen.frame).flatten() else { return };
    // the mouse and the pointer read before the graphics system is held (its lock is not taken under it)
    c.mouse_follow();
    let pointer = super::frame::pointer();
    let whole = ee_base::math::types::GeRectangle { bottom: height as f32, left: 0.0, right: width as f32, top: 0.0 };
    let leftovers = owner.access(|g| {
        super::frame::begin(g);
        g.clear_color(&whole, [0.0; 3]);
        let leftovers = crate::iced_ui::draw_frame(g);
        super::frame::draw_pointer(g, pointer);
        g.show();
        super::frame::end(g);
        leftovers
    });
    drop(leftovers);
}

/// `RTSGraphics::HandleMessage`: quit, pause and resume, the render objects, the slow playback flag.
pub fn handle_message(worker: &mut GraphicsWorker, message: u32, first: usize) {
    match message {
        MESSAGE_QUIT => worker.mIsQuitting = true,
        0x402 => worker.signals.pause.acknowledge(true),
        0x403 => worker.signals.pause.acknowledge(false),
        0x404 => {
            if worker.mRenderObjects.len() < RENDER_OBJECTS {
                worker.mRenderObjects.push(first as u8);
            }
        }
        0x405 => drop(worker.mRenderObjects.pop()),
        0x406 => worker.mRenderObjects.clear(),
        0x40a => worker.mIsSlowPlayback = first != 0,
        _ => {}
    }
}

/// `RTSGraphics::Render`: every render object's scene, then the interface, the mouse pointer and the flip as asked.
/// False without a frame: another thread has the World or the frame's lock.
pub fn render<C: GraphicsCpp>(
    c: &mut C,
    worker: &mut GraphicsWorker,
    draw_mouse: bool,
    show_scene: bool,
    interface: bool,
) -> bool {
    // Read the pointer and enter the world before taking the graphics system.
    #[cfg(not(test))]
    let pointer = draw_mouse.then(super::frame::pointer).flatten();
    #[cfg(all(feature = "test_profile", not(test)))]
    let before_world = std::time::Instant::now();
    #[cfg(not(test))]
    if !crate::gamecpp::graphics::try_lock_frame(worker) {
        REDRAW.request();
        return false;
    }
    #[cfg(all(feature = "test_profile", not(test)))]
    let before_graphics = std::time::Instant::now();
    // Dropped at the end, after the system: gesture destruction may acquire it.
    let mut _leftovers = None;
    let signals = Arc::clone(&worker.signals);
    frame_access(&signals, |system| {
        #[cfg(all(feature = "test_profile", not(test)))]
        let entered = std::time::Instant::now();
        #[cfg(not(test))]
        crate::fixture::scene::pin_render_clock(|now| crate::gamecpp::render_object::restart_frame_clocks(system, now));
        #[cfg(test)]
        crate::fixture::scene::pin_render_clock(|_| {});
        #[cfg(not(test))]
        super::frame::begin(system);
        c.frame_starting(system, worker);
        let mut drawn = false;
        {
            let _draw_pass = crate::sim_world::enter_render_draw_pass();
            c.scene_starting(system, worker);
            // The lobby can open while the scene is drawn. It covers the next frame.
            if !c.lobby_shown() {
                drawn = c.begin_scene(system);
                if drawn {
                    c.render_scene(system, worker);
                }
            }
            c.frame_done(system, worker);
        }
        #[cfg(all(feature = "test_profile", not(test)))]
        let after_scene = std::time::Instant::now();
        if drawn {
            if interface {
                _leftovers = c.draw_interface(system);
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
            if show_scene && !c.lobby_shown() {
                c.show_frame(system);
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
    });
    true
}

/// The render objects' pass `which`, each object's slot in order (a byte naming no object is skipped); RenderScene
/// first resets the alpha test reference. Without a map (a load that failed, or has not made it yet) only the user
/// interface is drawn: the others are parts of the map's scene, and stay in the list until a menu replaces them.
fn objects_pass<C: GraphicsCpp>(
    system: &mut FrameSystem,
    c: &mut C,
    objects: &[u8],
    has_map: bool,
    which: RenderPass,
    mut visit: impl FnMut(&mut FrameSystem, RenderObject, RenderPass),
) {
    if which == RenderPass::RenderScene {
        c.reset_alpha_reference(system);
    }
    for object in objects.iter().filter_map(|&kind| RenderObject::from_u8(kind)) {
        if has_map || object == RenderObject::UserInterface {
            visit(system, object, which);
        }
    }
}

/// `RTSGraphics::Shutdown`: the quit posted, then waited for.
#[cfg(not(test))]
fn shutdown(graphics: GraphicsId) {
    // Queue quit and close admissions atomically: a later capture or queue
    // barrier cannot be accepted behind the worker's last message.
    let state = {
        let mut slot = registration();
        let Some(sender) = slot.sender.as_mut().filter(|s| s.address == graphics) else { return };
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
}

/// The graphics thread's own queue.
#[cfg(not(test))]
struct Plat(Arc<ee_base::ts::MessageThread>);

#[cfg(not(test))]
impl GraphicsPlat for Plat {
    fn receive(&mut self) -> Option<(u32, usize)> {
        self.0.receive(&ee_base::ts::SCHEDULER).ok().map(|m| (m.message, m.first))
    }
    fn round_to_nearest(&mut self) {
        ee_base::util::fp::round_to_nearest();
    }
}

/// The headless simulation's pause between two passes: until a message is there. After the quit nothing more comes.
fn wait_for_message(queue: &ee_base::ts::MessageThread, worker: &GraphicsWorker) {
    if !worker.mIsQuitting {
        queue.wait_posted(Duration::from_secs(1));
    }
}

/// `EEGraphics::Main` (exported under its MSVC name on Windows x64 so `tools/harness/timeshim.c` caps frame rate by
/// `Sleep`'s caller return address inside `EEGraphics::Main`).
///
/// cbindgen:ignore
#[cfg(not(test))]
#[cfg_attr(all(windows, target_arch = "x86_64"), expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(all(windows, target_arch = "x86_64"), export_name = "?Main@EEGraphics@@SAKPEAX@Z")]
#[inline(never)]
fn ee_rtsgcpp_main(mut plat: Plat, mut worker: GraphicsWorker) -> u32 {
    main_start(&worker);
    while main_pass(&mut Ffi, &mut plat, &mut worker) {
        // The headless simulation draws no frame: there is nothing to do before the next message.
        if crate::rts::ge_direct::sim_mode() {
            wait_for_message(&plat.0, &worker);
            continue;
        }
        #[cfg(windows)]
        ee_game_platform::frame_sleep();
        #[cfg(not(windows))]
        ee_base::plat_core::time::sleep(1);
    }
    0
}

#[cfg(not(test))]
use ee_base::seam::Live as Ffi;

/// `EEGraphics::EEGraphics`: the events, the members, the thread (waited for).
#[cfg(not(test))]
pub fn construct_direct(
    owner: &'static crate::sim_world::WorldCell,
    shared: Arc<ee_sim::world::game_hooks::SharedWorld>,
    priority: ee_base::ts::ThreadPriority,
) {
    let made = {
        let mut slot = registration();
        slot.made += 1;
        slot.made
    };
    let id = GraphicsId::from_raw(made).expect("graphics workers are counted from 1");
    let state = Arc::new(GraphicsSignals {
        owner: Some(owner.graphics()),
        render_now: Some(Event::new(false)),
        created: Some(Event::new(true)),
        done: Some(Event::new(true)),
        ..Default::default()
    });
    let worker = GraphicsWorker {
        session: Some((owner, shared)),
        ambient: crate::gamecpp::ambient_io::AmbientSounds::new(&crate::gamecpp::database::ambient()),
        ..GraphicsWorker::new(Arc::clone(&state))
    };
    // The scheduler makes the thread's queue before it starts the thread.
    let (queue, own_queue) = std::sync::mpsc::channel();
    let thread = ee_base::ts::SCHEDULER
        .spawn_with(
            0,
            |thread| drop(queue.send(Arc::clone(thread))),
            move || {
                let queue = own_queue.recv().expect("the graphics thread's queue");
                ee_rtsgcpp_main(Plat(queue), worker);
            },
        )
        .expect("registered graphics thread");
    thread.set_priority(priority);
    if let Some(created) = &state.created {
        created.wait();
    }
    thread.set_name(crate::rts::ge_direct::graphics_thread_name_str());
    registration().sender =
        Some(GraphicsSender { address: id, thread, state, world: owner, stopping: false, marks: 0, captures: 0 });
}

/// `EEGraphics::~EEGraphics`: the game's teardown, then the thread's queue given back. The worker ended in
/// [`shutdown`].
#[cfg(not(test))]
pub fn destruct_direct(graphics: GraphicsId, sim_world: &mut ee_sim::World) {
    let sender = registration().sender.take_if(|s| s.address == graphics);
    let Some(sender) = sender else { return };
    crate::gamecpp::render_object::release_scene(sender.world, sim_world);
    let _ = ee_base::ts::SCHEDULER.unregister(&sender.thread);
}

/// A message posted to the graphics thread (`mThread->Post(message, first, second, true)`); the post's result.
pub(crate) fn post_direct(
    graphics: GraphicsId,
    message: u32,
    params: (usize, usize),
) -> Result<(), ee_base::ts::Error> {
    registration()
        .sender
        .as_ref()
        .filter(|sender| sender.address == graphics)
        .map_or(Err(ee_base::ts::Error::NotFound), |sender| sender.post(message, params))
}

/// `RTSGraphics::Render`.
#[cfg(not(test))]
pub fn render_direct(worker: &mut GraphicsWorker, draw_mouse: bool, show_scene: bool, interface: bool) -> bool {
    render(&mut Ffi, worker, draw_mouse, show_scene, interface)
}

/// The render objects' passes.
#[cfg(not(test))]
pub fn objects_pass_direct(system: &mut FrameSystem, worker: &mut GraphicsWorker, which: RenderPass) {
    let GraphicsWorker { session, mRenderObjects: objects, frame, ambient, .. } = worker;
    let (owner, session) = session.as_ref().expect("graphics session");
    objects_pass(system, &mut Ffi, objects, frame.map != 0, which, |g, kind, pass| {
        crate::rts::render_objects::pass(g, frame, ambient, owner, session, kind, pass)
    })
}

/// `RTSGraphics::Shutdown`.
#[cfg(not(test))]
pub fn shutdown_direct(graphics: GraphicsId) {
    shutdown(graphics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::seam::Fake;

    fn id() -> GraphicsId {
        GraphicsId::from_raw(1).unwrap()
    }

    fn worker() -> GraphicsWorker {
        GraphicsWorker::new(Arc::default())
    }

    /// A graphics thread's queue with these messages waiting.
    struct Queue(Vec<(u32, usize)>);
    impl GraphicsPlat for Queue {
        fn receive(&mut self) -> Option<(u32, usize)> {
            (!self.0.is_empty()).then(|| self.0.remove(0))
        }
        fn round_to_nearest(&mut self) {}
    }

    #[test]
    fn a_physics_signal_survives_worker_release_and_resets_after_one_wait() {
        let mut f = worker();
        f.signals = Arc::new(GraphicsSignals { render_now: Some(Event::new(false)), ..Default::default() });
        let waiter = Arc::clone(&f.signals);
        let sender = Arc::clone(&f.signals);
        drop(f);
        let worker = std::thread::spawn(move || {
            sender.render_now.as_ref().unwrap().set();
            sender.marks.reach(1);
        });
        worker.join().unwrap();
        let render = waiter.render_now.as_ref().unwrap();
        assert!(render.wait_timeout(0));
        assert!(!render.wait_timeout(0));
        waiter.marks.wait_for(1);
    }

    /// The queue's one event was never reset: only the first barrier of a run waited, the later ones came back at once.
    #[test]
    fn every_waiter_on_the_queue_waits_for_its_own_mark() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        use std::time::Duration;
        let scheduler = ee_base::ts::Scheduler::new();
        let thread = scheduler.register_current();
        let state = Arc::new(GraphicsSignals::default());
        let world = crate::sim_world::cell();
        let mut sender = GraphicsSender {
            address: id(),
            thread: Arc::clone(&thread),
            state: Arc::clone(&state),
            world,
            stopping: false,
            marks: 0,
            captures: 0,
        };
        let session = world.shared();
        let mut worker = GraphicsWorker::new(Arc::clone(&state));
        let waiting: Vec<_> = (0..2)
            .map(|_| {
                let (done, finished) = channel();
                let (mark, state) = (sender.post_mark().unwrap(), Arc::clone(&state));
                std::thread::spawn(move || {
                    state.marks.wait_for(mark);
                    done.send(()).unwrap();
                });
                finished
            })
            .collect();
        for finished in waiting {
            assert_eq!(finished.recv_timeout(Duration::from_millis(50)), Err(RecvTimeoutError::Timeout));
            let message = thread.receive(&scheduler).unwrap();
            crate::gamecpp::graphics::ee_gamecpp_gfx_handle_message(
                world,
                &session,
                &mut worker,
                message.message,
                message.first,
            );
            finished.recv_timeout(Duration::from_secs(20)).expect("the mark was reached");
        }
        sender.stopping = true;
        assert_eq!(sender.post_mark(), Err(ee_base::ts::Error::NotFound));
        scheduler.shutdown();
    }

    #[test]
    fn unregistered_graphics_rejects_posts_without_touching_a_thread() {
        assert_eq!(post_direct(id(), 0x404, (0, 0)), Err(ee_base::ts::Error::NotFound));
        assert_eq!(request_pause(true), Err(ee_base::ts::Error::NotFound));
        assert!(!is_paused());
    }

    #[test]
    fn opposite_requests_wait_for_the_graphics_thread_to_acknowledge() {
        let mut f = worker();
        let state = Arc::clone(&f.signals);
        let pause = &state.pause;
        assert!(pause.paused());
        assert!(pause.request(false));
        assert!(!pause.request(true));
        handle_message(&mut f, 0x403, 0);
        assert!(!pause.paused());
        assert!(pause.request(true));
        assert!(!pause.request(false));
        handle_message(&mut f, 0x402, 0);
        assert!(pause.paused());
        assert!(pause.request(false));
    }

    #[test]
    fn a_wait_ends_when_the_graphics_thread_acknowledges() {
        let mut f = worker();
        let state = Arc::clone(&f.signals);
        state.pause.wait_while(|flags| !flags.paused); // at once: paused from the start
        assert!(state.pause.request(false));
        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| state.pause.wait_while(|flags| flags.paused));
            handle_message(&mut f, 0x403, 0);
            waiter.join().unwrap();
        });
        assert!(!state.pause.paused());
        // no graphics thread: nothing to wait for
        wait_paused(true);
        wait_paused(false);
    }

    #[test]
    fn a_wait_ends_with_the_graphics_thread() {
        let mut f = worker();
        let state = Arc::clone(&f.signals);
        handle_message(&mut f, 0x403, 0);
        // asked for after the quit: nobody acknowledges it
        handle_message(&mut f, MESSAGE_QUIT, 0);
        assert!(state.pause.request(true));
        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| state.pause.wait_while(|flags| !flags.paused));
            assert!(!main_pass(&mut Fake::default(), &mut Queue(Vec::new()), &mut f));
            waiter.join().unwrap();
        });
        assert!(!state.pause.paused());
    }

    #[test]
    fn a_graphics_thread_waiting_for_a_message_answers_and_ends() {
        let mut f = worker();
        let state = Arc::clone(&f.signals);
        let scheduler = ee_base::ts::Scheduler::new();
        let (registered, own_queue) = std::sync::mpsc::channel();
        let passes = std::sync::atomic::AtomicU32::new(0);
        std::thread::scope(|scope| {
            let graphics = scope.spawn(|| {
                let queue = scheduler.register_current();
                registered.send(Arc::clone(&queue)).unwrap();
                while !f.mIsQuitting {
                    if let Ok(m) = queue.receive(&scheduler) {
                        handle_message(&mut f, m.message, m.first);
                    }
                    passes.fetch_add(1, Ordering::Release);
                    wait_for_message(&queue, &f);
                }
                main_pass(&mut Fake::default(), &mut Queue(Vec::new()), &mut f)
            });
            let queue = own_queue.recv().unwrap();
            let mut before = 0;
            for pause in [false, true, false, true] {
                // the thread has nothing to do: it is in its wait, or on the way there
                while passes.load(Ordering::Acquire) == before {
                    std::thread::yield_now();
                }
                before = passes.load(Ordering::Acquire);
                std::thread::sleep(Duration::from_millis(5));
                assert!(state.pause.request(pause));
                queue.post(if pause { 0x402 } else { 0x403 }, 0, 0, true);
                state.pause.wait_while(|flags| flags.paused != pause);
                assert_eq!(state.pause.paused(), pause);
            }
            queue.post(MESSAGE_QUIT, 0, 0, true);
            assert!(!graphics.join().unwrap());
        });
        assert!(state.pause.flags().ended);
        scheduler.shutdown();
    }

    #[test]
    fn a_lobby_frame_waits_for_resume_while_loading_reopens_the_display() {
        let (mut f, mut c) = (worker(), Fake::default());
        let redraw = Redraw::new();
        c.answer("lobby_shown", &[1, 1, 0]);
        handle_message(&mut f, 0x403, 0);
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Lobby));
        handle_message(&mut f, 0x402, 0);
        assert_eq!(next_frame(&mut c, &f, &redraw), None);
        handle_message(&mut f, 0x403, 0);
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Lobby));
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Game));
    }

    #[test]
    fn headless_passes_leave_the_window_redraw_pending() {
        let (mut f, mut c) = (worker(), Fake::default());
        handle_message(&mut f, 0x403, 0);
        let redraw = Redraw::new();
        redraw.request();
        c.answer("sim_mode", &[1, 0]);
        assert_eq!(next_frame(&mut c, &f, &redraw), None);
        assert_eq!(next_frame(&mut c, &f, &redraw), Some(Frame::Game));
    }

    #[test]
    fn window_redraws_coalesce_and_survive_a_graphics_pause() {
        let (mut f, mut c) = (worker(), Fake::default());
        c.answer("lobby_shown", &[0, 1, 0]);
        redraw_requested();
        redraw_requested();
        assert_eq!(next_frame(&mut c, &f, &REDRAW), None);
        handle_message(&mut f, 0x403, 0);
        assert_eq!(next_frame(&mut c, &f, &REDRAW), Some(Frame::Game));
        assert_eq!(next_frame(&mut c, &f, &REDRAW), None);
        redraw_requested();
        assert_eq!(next_frame(&mut c, &f, &REDRAW), Some(Frame::Lobby));
        redraw_requested();
        assert_eq!(next_frame(&mut c, &f, &REDRAW), Some(Frame::Game));
        assert_eq!(next_frame(&mut c, &f, &REDRAW), None);
    }

    #[test]
    fn messages_set_the_flags() {
        let mut f = worker();
        handle_message(&mut f, 0x403, 0);
        handle_message(&mut f, 0x40a, 7);
        handle_message(&mut f, 0x401, 0);
        assert!(!f.signals.pause.paused());
        assert!(f.mIsSlowPlayback && f.mIsQuitting);
    }

    #[test]
    fn a_frame_draws_the_scene_and_shows() {
        let (mut f, mut c) = (worker(), Fake::default());
        c.answer("begin_scene", &[1]);
        render(&mut c, &mut f, true, true, true);
        let order: Vec<&str> = c.log.iter().map(|l| l.split('(').next().unwrap()).collect();
        assert_eq!(
            order,
            [
                "frame_starting",
                "scene_starting",
                "lobby_shown",
                "begin_scene",
                "render_scene",
                "frame_done",
                "draw_interface",
                "lobby_shown",
                "show_frame"
            ]
        );
        // no frame to draw into: nothing drawn or shown
        let mut c = Fake::default();
        render(&mut c, &mut f, true, true, true);
        assert_eq!((c.count("begin_scene"), c.count("render_scene"), c.count("show_frame")), (1, 0, 0));
        assert_eq!(c.count("frame_done"), 1);
    }

    #[test]
    fn a_lobby_that_opens_during_a_frame_keeps_the_frame_off_the_window() {
        let (mut f, mut c) = (worker(), Fake::default());
        c.answer("lobby_shown", &[0, 1]).answer("begin_scene", &[1]);
        render(&mut c, &mut f, true, true, true);
        assert_eq!((c.count("render_scene"), c.count("show_frame")), (1, 0));
    }

    #[test]
    fn a_capture_draws_the_scene_without_showing_it() {
        let (mut f, mut c) = (worker(), Fake::default());
        c.answer("begin_scene", &[1]);
        render(&mut c, &mut f, false, false, true);
        assert_eq!(c.count("render_scene"), 1);
        assert_eq!(c.count("frame_done"), 1);
        assert_eq!(c.count("draw_interface"), 1);
        assert_eq!(c.count("show_frame"), 0);
    }

    #[test]
    fn only_the_captures_own_frame_leaves_the_interface_out() {
        let (mut f, mut c) = (worker(), Fake::default());
        c.answer("begin_scene", &[1, 1]);
        render(&mut c, &mut f, false, false, false);
        assert_eq!((c.count("render_scene"), c.count("draw_interface")), (1, 0));
        // the next frame of the screen has it again
        render(&mut c, &mut f, true, true, true);
        assert_eq!((c.count("render_scene"), c.count("draw_interface")), (2, 1));
    }

    #[test]
    fn a_quitting_worker_lets_its_session_go_before_it_reports_its_end() {
        let mut f = worker();
        let session = Arc::default();
        let weak = Arc::downgrade(&session);
        f.session = Some((crate::sim_world::cell(), session));
        f.signals = Arc::new(GraphicsSignals { done: Some(Event::new(true)), ..Default::default() });
        let signals = Arc::clone(&f.signals);
        let mut queue = Queue(vec![(MESSAGE_QUIT, 0)]);
        let mut c = Fake::default();
        // the game's handler passes the message on
        assert!(main_pass(&mut c, &mut queue, &mut f));
        assert!(c.calls().starts_with("handle_message(worker, 1025, 0)"), "{}", c.calls());
        handle_message(&mut f, MESSAGE_QUIT, 0);
        assert!(weak.upgrade().is_some());
        let waiter = std::thread::spawn(move || {
            signals.done.as_ref().unwrap().wait();
            weak.upgrade().is_none()
        });
        assert!(!main_pass(&mut c, &mut queue, &mut f));
        assert!(waiter.join().unwrap());
    }

    #[test]
    fn the_render_objects_are_a_bounded_list() {
        let mut f = worker();
        for kind in 0..20 {
            handle_message(&mut f, 0x404, kind);
        }
        assert_eq!(f.mRenderObjects, (0..16).collect::<Vec<u8>>());
        handle_message(&mut f, 0x405, 0);
        assert_eq!(f.mRenderObjects.len(), 15);
        handle_message(&mut f, 0x406, 0);
        handle_message(&mut f, 0x405, 0);
        assert!(f.mRenderObjects.is_empty());
    }

    #[test]
    fn the_object_passes_call_each_object_in_order() {
        let (mut f, mut c) = (worker(), Fake::default());
        // (200 names no object)
        f.mRenderObjects = vec![4, 200, 5];
        let mut passes = Vec::new();
        objects_pass(&mut FrameSystem, &mut c, &f.mRenderObjects, true, RenderPass::RenderScene, |_, kind, pass| {
            passes.push((kind, pass))
        });
        assert_eq!(c.calls(), "reset_alpha_reference(FrameSystem)");
        assert_eq!(
            passes,
            [(RenderObject::Water, RenderPass::RenderScene), (RenderObject::UserInterface, RenderPass::RenderScene)]
        );
    }

    /// A restart whose load failed left the game's objects in the list and no map: the next frame read the terrain of
    /// the deleted map and the game stopped.
    #[test]
    fn without_a_map_only_the_user_interface_is_drawn() {
        for pass in
            [RenderPass::FrameStarting, RenderPass::SceneStarting, RenderPass::RenderScene, RenderPass::FrameDone]
        {
            let mut f = worker();
            let mut c = Fake::default();
            f.mRenderObjects = RenderObject::ALL.map(|object| object as u8).to_vec();
            let mut drawn = Vec::new();
            objects_pass(&mut FrameSystem, &mut c, &f.mRenderObjects, false, pass, |_, kind, _| drawn.push(kind));
            assert_eq!(drawn, [RenderObject::UserInterface]);
        }
    }
}
