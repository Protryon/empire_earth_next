//! The graphics thread object's engine bodies (LLE round 8, from `src/RTS Engine/Graphics/RTSGraphics.cpp`): the
//! graphics thread's construction and teardown, one pass of its loop, its messages, the frame (`Render`), the
//! lobby's iced frame, the render objects' passes, and the pause and resume handshakes.
//!
//! LLE/UI round 8 folded the original's pair (RTSGraphics, the engine's abstract base, and EEGraphics, the game's one
//! concrete class) into one class with no virtuals, `EEGraphics` (`ee/EEGraphics.h`). Its members are the graphics
//! thread's own [`GraphicsWorker`]: the other threads send it a [`Request`] and read its [`GraphicsState`]. The slots
//! EEGraphics overrode (HandleMessage, FrameStarting, SceneStarting, RenderScene, FrameDone) are direct calls into the game's bodies (gamecpp
//! graphics.rs), which call the engine's here; the render objects are kinds ([`super::render_objects`]). The thread
//! and the events are Rust objects (ee_base ts) reached through their slots; the display and the mouse are
//! reached through [`GraphicsCpp`].
//!
//! The loop's pass is Rust but its `Sleep(1)` stays in the C++ `EEGraphics::Main`: the legacy harness's time shim
//! caps the frame rate at that call by its return address (tools/harness/timeshim.py `RENDER_MAIN`).

use core::sync::atomic::{AtomicU8, Ordering};
use ee_base::ts::Event;
use ee_render::frame::game_scene::SceneChange;
#[cfg(not(test))]
use ee_render::renderer::system::Graphics;
use std::convert::Infallible;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::gamecpp::{ambient_io, render_object::FillState, render_to::ScreenCapture};
use crate::rts::render_objects::{RenderObject, RenderPass};

/// What the other threads ask of the graphics thread, which does it between two frames, in the order asked.
#[derive(Debug)]
pub(crate) enum Request {
    /// The thread ends; that is the answer.
    Quit(Answer),
    Pause,
    Resume,
    /// One more render object for the frames to draw, after those there.
    AddObject(RenderObject),
    ClearObjects,
    Scene(SceneChange),
    AmbientSounds(ambient_io::Switch),
    /// The next mode of the terrain's grid, or the one before.
    StepGrid {
        backwards: bool,
    },
    ReleaseScene(Answer),
    Screenshot {
        capture: ScreenCapture,
        saved: Answer,
    },
    /// Only the answer: whatever was asked before it is done.
    Reached(Answer),
}

#[cfg(test)]
impl ee_base::seam::FakeArg for Request {}

/// Its drop tells whoever waits that the request is done, or never will be: a thread that ends drops the requests left.
pub(crate) struct Answer(#[expect(dead_code, reason = "held for its drop")] Sender<Infallible>);

impl std::fmt::Debug for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("..")
    }
}

/// The other end of an [`Answer`].
pub(crate) struct Answered(Receiver<Infallible>);

impl Answer {
    pub(crate) fn new() -> (Self, Answered) {
        let (answer, answered) = channel();
        (Self(answer), Answered(answered))
    }
}

impl Answered {
    pub(crate) fn wait(self) {
        let Err(_) = self.0.recv();
    }
}

/// Whether the graphics thread is paused, and what was asked of it. A new one starts paused.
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

    /// Asks for a pause or a resume with `send`, after the thread has handled an opposite request -> whether it was sent.
    fn request(&self, pause: bool, send: impl FnOnce() -> bool) -> bool {
        let opposite =
            |flags: &mut PauseFlags| !flags.ended && if pause { flags.resume_pending } else { flags.pause_pending };
        let waited = self.answered.wait_while(self.flags(), opposite);
        let mut flags = waited.unwrap_or_else(PoisonError::into_inner);
        // Sent with the flags in hand, so that the requests are queued as the flags say. The queue has no end: sending
        // never waits.
        if flags.ended || !send() {
            return false;
        }
        if pause {
            flags.pause_pending = true;
        } else {
            flags.resume_pending = true;
        }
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

/// What the graphics thread shares with the others.
pub(crate) struct GraphicsState {
    pause: PauseState,
    /// The physics thread's word that it had its turn.
    render_now: Event,
    redraw: Redraw,
}

impl Default for GraphicsState {
    fn default() -> Self {
        Self { pause: PauseState::default(), render_now: Event::new(false), redraw: Redraw::new() }
    }
}

/// The graphics thread's queue and state.
struct GraphicsThread {
    requests: Sender<Request>,
    state: Arc<GraphicsState>,
}

/// The graphics thread as the others reach it. It is made once, with the game's threads, and its end leaves this in
/// place: what is asked of it then is dropped, with the answer. Without a graphics thread nothing is asked and nobody
/// waits.
#[derive(Default)]
pub(crate) struct GraphicsLink(OnceLock<GraphicsThread>);

impl GraphicsLink {
    /// Whether the graphics thread was made.
    pub(crate) fn exists(&self) -> bool {
        self.0.get().is_some()
    }

    #[cfg(not(test))]
    pub(crate) fn signal_render_now(&self) {
        if let Some(thread) = self.0.get() {
            thread.state.render_now.set();
        }
    }

    /// Winit's RedrawRequested callback. Never wait here for the frame, world,
    /// lobby or GPU locks. The graphics thread takes the latest snapshot under
    /// the usual FrameStarting locks and owns the swap chain through presentation.
    pub(crate) fn redraw_requested(&self) {
        if let Some(thread) = self.0.get() {
            thread.state.redraw.request();
        }
    }

    pub(crate) fn wait_render_now(&self) {
        if let Some(thread) = self.0.get() {
            thread.state.render_now.wait();
        }
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.0.get().is_some_and(|thread| thread.state.pause.paused())
    }

    /// Waits until the graphics thread is paused, or runs again.
    pub(crate) fn wait_paused(&self, paused: bool) {
        if let Some(thread) = self.0.get() {
            thread.state.pause.wait_while(|flags| flags.paused != paused);
        }
    }

    /// Asks the graphics thread for something nobody waits for.
    pub(crate) fn post(&self, request: Request) {
        if let Some(thread) = self.0.get() {
            thread.post(request);
        }
    }

    /// Asks the graphics thread for something and waits until it is done.
    fn ask(&self, request: impl FnOnce(Answer) -> Request) {
        if let Some(thread) = self.0.get() {
            thread.ask(request);
        }
    }

    /// Waits until the graphics thread has handled every request made so far.
    pub(crate) fn wait_for_queue(&self) {
        self.ask(Request::Reached);
    }

    /// Asks for a screenshot and waits until it is saved. The graphics thread puts it off, behind later requests, while
    /// another thread has the World.
    #[cfg(not(test))]
    pub(crate) fn capture_and_wait(&self, capture: ScreenCapture) {
        self.ask(|saved| Request::Screenshot { capture, saved });
    }

    /// Waits until the graphics thread has released the scene between two frames. Call it with no World held: the
    /// release takes it.
    #[cfg(not(test))]
    pub(crate) fn release_scene_and_wait(&self) {
        self.ask(Request::ReleaseScene);
    }

    /// Asks for a pause or a resume -> whether there is a graphics thread to ask.
    pub(crate) fn request_pause(&self, pause: bool) -> bool {
        self.0.get().is_some_and(|thread| thread.request_pause(pause))
    }

    /// Asks for a resume and waits until the graphics thread runs.
    pub(crate) fn resume(&self) {
        self.request_pause(false);
        self.wait_paused(false);
    }

    /// Asks for a pause and waits until the graphics thread is paused.
    pub(crate) fn pause(&self) {
        self.request_pause(true);
        self.wait_paused(true);
    }

    /// `RTSGraphics::Shutdown`: the graphics thread asked to end, and waited for.
    #[cfg(not(test))]
    pub(crate) fn shut_down(&self) {
        self.ask(Request::Quit);
    }
}

impl GraphicsThread {
    fn post(&self, request: Request) {
        // (one that has ended drops it too)
        let _ = self.requests.send(request);
    }

    /// Waits until the request is done; not for a thread that has ended.
    fn ask(&self, request: impl FnOnce(Answer) -> Request) {
        let (answer, answered) = Answer::new();
        self.post(request(answer));
        answered.wait();
    }

    /// Whether the thread was there to ask.
    fn request_pause(&self, pause: bool) -> bool {
        let request = if pause { Request::Pause } else { Request::Resume };
        self.state.pause.request(pause, || self.requests.send(request).is_ok())
    }
}

/// What the graphics thread draws with, owned by that thread. The others change it by requests.
pub struct GraphicsWorker {
    /// the thread ends: the answer to whoever asked for that
    quitting: Option<Answer>,
    /// the changes asked of the scene since the last frame, in their order
    pub(crate) scene_changes: Vec<SceneChange>,
    state: Arc<GraphicsState>,
    /// the thread's own queue, for a request it puts off
    requests: Sender<Request>,
    #[cfg(not(test))]
    graphics: Arc<Graphics>,
    session: Option<(&'static crate::sim_world::WorldCell, Arc<ee_sim::world::game_hooks::SharedWorld>)>,
    /// the render objects in draw order ([`super::render_objects`]; were a `std::vector<RTSRenderObject*>`)
    pub render_objects: Vec<RenderObject>,
    /// what the frame being drawn reads of the world, copied at its start
    pub(crate) frame: crate::gamecpp::ro_views::Snapshot,
    pub(crate) fill: FillState,
    #[cfg(not(target_os = "emscripten"))]
    pub(crate) screens: crate::iced_ui::Screens,
}

/// The most render objects drawn; a further one is ignored.
const RENDER_OBJECTS: usize = 16;

impl GraphicsWorker {
    pub(crate) fn new(
        state: Arc<GraphicsState>,
        requests: Sender<Request>,
        #[cfg(not(test))] graphics: Arc<Graphics>,
    ) -> Self {
        Self {
            quitting: None,
            scene_changes: Vec::new(),
            state,
            requests,
            #[cfg(not(test))]
            graphics,
            session: None,
            render_objects: Vec::new(),
            frame: Default::default(),
            fill: FillState::new(&[]),
            #[cfg(not(target_os = "emscripten"))]
            screens: Default::default(),
        }
    }

    /// A request that cannot be done yet goes behind the others.
    pub(crate) fn put_off(&self, request: Request) {
        ee_base::plat_core::time::sleep(1);
        // (without a queue it is dropped, and whoever waits for it goes on)
        let _ = self.requests.send(request);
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
fn frame_access<R>(worker: &mut GraphicsWorker, f: impl FnOnce(&mut FrameSystem, &mut GraphicsWorker) -> R) -> R {
    f(&mut FrameSystem, worker)
}

#[cfg(not(test))]
fn frame_access<R>(worker: &mut GraphicsWorker, f: impl FnOnce(&mut FrameSystem, &mut GraphicsWorker) -> R) -> R {
    let graphics = Arc::clone(&worker.graphics);
    graphics.access(|system| f(system, worker))
}

ee_base::seam! {
    trait GraphicsCpp;
    fn handle(worker: &mut GraphicsWorker, request: Request) = rust::game_handle;
    fn render(worker: &mut GraphicsWorker, draw_mouse: bool, show_scene: bool) = rust::render;
    fn frame_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::game_frame_starting;
    fn scene_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::scene_starting;
    fn render_scene(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::render_scene;
    fn frame_done(system: &mut FrameSystem, worker: &mut GraphicsWorker) = rust::game_frame_done;
    fn sim_mode() -> bool = crate::rts::ge_direct::sim_mode;
    fn mouse_follow(worker: &GraphicsWorker) = rust::mouse_follow;
    fn lobby_shown() -> bool = crate::won_glue::entry::lobby_shown;
    fn begin_world(system: &mut FrameSystem) = crate::rts::ge_direct::begin_world;
    fn finish_world(system: &mut FrameSystem) = crate::rts::ge_direct::finish_world;
    fn begin_scene(system: &mut FrameSystem) -> bool = crate::rts::ge_direct::begin_scene;
    fn draw_interface(system: &mut FrameSystem, worker: &mut GraphicsWorker) -> Option<crate::iced_ui::FrameLeftovers> = rust::draw_interface;
    fn show_frame(system: &mut FrameSystem) = crate::rts::ge_direct::show_frame;
}

/// The graphics thread's queue and floating-point control, a trait for the tests.
pub(crate) trait GraphicsPlat {
    /// The next request, if there is one.
    fn receive(&mut self) -> Option<Request>;
    fn round_to_nearest(&mut self);
}

/// The calls [`GraphicsCpp`] answers in Rust: the game's bodies (gamecpp graphics.rs: were EEGraphics' overrides).
#[cfg(not(test))]
mod rust {
    use super::*;
    use crate::gamecpp::graphics as game;

    pub fn game_handle(worker: &mut GraphicsWorker, request: Request) {
        let (owner, session) = worker.session.clone().expect("graphics session");
        game::handle(owner, &session, worker, request)
    }
    pub fn render(worker: &mut GraphicsWorker, draw_mouse: bool, show_scene: bool) {
        super::render(&mut Ffi, worker, draw_mouse, show_scene, true);
    }
    /// An iced screen into the frame, under the pointer (docs/progress/iced-migration-plan.md).
    pub fn draw_interface(
        system: &mut FrameSystem,
        worker: &mut GraphicsWorker,
    ) -> Option<crate::iced_ui::FrameLeftovers> {
        #[cfg(target_os = "emscripten")]
        {
            let _ = (system, worker);
            None
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            let owner = worker.session.as_ref().expect("graphics session").0;
            Some(crate::iced_ui::draw_frame(system, &mut worker.screens, owner.mouse.position()))
        }
    }
    pub fn mouse_follow(worker: &GraphicsWorker) {
        worker.session.as_ref().expect("graphics session").0.mouse.follow();
    }
    pub fn game_frame_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        let owner = worker.session.as_ref().expect("graphics session").0;
        game::gfx_frame_starting(owner, system, worker)
    }
    pub fn scene_starting(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        objects_pass_direct(system, worker, RenderPass::SceneStarting)
    }
    pub fn render_scene(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        objects_pass_direct(system, worker, RenderPass::RenderScene)
    }
    pub fn game_frame_done(system: &mut FrameSystem, worker: &mut GraphicsWorker) {
        game::gfx_frame_done(system, worker)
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

    fn new() -> Self {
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

fn next_frame(c: &mut impl GraphicsCpp, f: &GraphicsWorker) -> Option<Frame> {
    // StartLoading can arrive while the joining player still has the connect dialog open.
    // Once we acknowledge Pause, the UI thread can close the display and open it again.
    // The lobby renderer must leave it alone until Resume.
    if f.state.pause.paused() || f.quitting.is_some() || c.sim_mode() || !f.state.redraw.take() {
        return None;
    }
    Some(if c.lobby_shown() { Frame::Lobby } else { Frame::Game })
}

/// One pass of `RTSGraphics::Main`'s loop (its `Sleep(1)` is the C++'s): false when the thread is to end. Always handle
/// requests, including a pause or an offscreen capture while minimized. Only normal game and lobby frames are paced by window redraws.
fn main_pass<C: GraphicsCpp, P: GraphicsPlat>(c: &mut C, p: &mut P, worker: &mut GraphicsWorker) -> bool {
    if let Some(ended) = worker.quitting.take() {
        #[cfg(not(target_os = "emscripten"))]
        {
            worker.screens = Default::default();
        }
        // Whoever waits for the end may count on the session and the sounds' samples being let go.
        worker.session = None;
        worker.fill = FillState::new(&[]);
        worker.state.pause.end();
        drop(ended);
        return false;
    }
    let request = p.receive();
    p.round_to_nearest();
    if let Some(request) = request {
        c.handle(worker, request);
    }
    match next_frame(c, worker) {
        None => {}
        Some(Frame::Game) => {
            c.mouse_follow(worker);
            c.render(worker, true, true);
        }
        #[cfg(not(test))]
        #[cfg(not(target_os = "emscripten"))]
        Some(Frame::Lobby) if crate::iced_ui::lobby_covered() => render_iced_lobby(c, worker),
        // Keep the last presented frame while the UI thread installs a lobby screen.
        Some(Frame::Lobby) => {}
    }
    true
}

/// Draw the lobby into the same frame as the game's screens, with the game pointer on top.
#[cfg(not(test))]
#[cfg(not(target_os = "emscripten"))]
fn render_iced_lobby<C: GraphicsCpp>(c: &mut C, worker: &mut GraphicsWorker) {
    c.mouse_follow(worker);
    let GraphicsWorker { graphics, screens, session, .. } = worker;
    let mouse = &session.as_ref().expect("graphics session").0.mouse;
    let Some((width, height)) = graphics.settings().with_screen(|screen| screen.frame).flatten() else { return };
    // the pointer read before the graphics system is held (its lock is not taken under it)
    let (at, pointer) = (mouse.position(), super::frame::pointer(mouse));
    let whole = ee_base::math::types::GeRectangle { bottom: height as f32, left: 0.0, right: width as f32, top: 0.0 };
    let leftovers = graphics.access(|g| {
        super::frame::begin(g);
        g.clear_color(&whole, [0.0; 3]);
        let leftovers = crate::iced_ui::draw_frame(g, screens, at);
        super::frame::draw_pointer(g, pointer);
        g.show();
        super::frame::end(g);
        leftovers
    });
    drop(leftovers);
}

/// `RTSGraphics::HandleMessage`: quit, pause and resume, the render objects. The others are the game's
/// ([`crate::gamecpp::graphics::handle`]).
pub(crate) fn handle(worker: &mut GraphicsWorker, request: Request) {
    match request {
        Request::Quit(ended) => worker.quitting = Some(ended),
        Request::Pause => worker.state.pause.acknowledge(true),
        Request::Resume => worker.state.pause.acknowledge(false),
        Request::AddObject(object) => {
            if worker.render_objects.len() < RENDER_OBJECTS {
                worker.render_objects.push(object);
            }
        }
        Request::ClearObjects => worker.render_objects.clear(),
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
    let mouse = worker.session.as_ref().filter(|_| draw_mouse).map(|(owner, _)| &owner.mouse);
    #[cfg(not(test))]
    let pointer = mouse.and_then(super::frame::pointer);
    #[cfg(not(test))]
    let paced_tick = worker.session.as_ref().filter(|_| crate::fixture::scene::paced()).map(|(owner, _)| {
        owner.inspect(std::panic::Location::caller(), |world| u64::from(world.saved_physics().num_ticks_done))
    });
    #[cfg(not(test))]
    if paced_tick.is_some_and(crate::fixture::scene::frame_waits) {
        worker.state.redraw.request();
        return false;
    }
    #[cfg(all(feature = "test_profile", not(test)))]
    let before_world = std::time::Instant::now();
    #[cfg(not(test))]
    if !crate::gamecpp::graphics::try_lock_frame() {
        worker.state.redraw.request();
        return false;
    }
    #[cfg(all(feature = "test_profile", not(test)))]
    let before_graphics = std::time::Instant::now();
    // Dropped at the end, after the system: gesture destruction may acquire it.
    let mut _leftovers = None;
    frame_access(worker, |system, worker| {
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
            c.begin_world(system);
            c.scene_starting(system, worker);
            // The lobby can open while the scene is drawn. It covers the next frame.
            if !c.lobby_shown() {
                drawn = c.begin_scene(system);
                if drawn {
                    c.render_scene(system, worker);
                }
            }
            // the labels, the selection box and the interface go over it at the frame's own resolution
            c.finish_world(system);
            c.frame_done(system, worker);
        }
        #[cfg(all(feature = "test_profile", not(test)))]
        let after_scene = std::time::Instant::now();
        if drawn {
            if interface {
                _leftovers = c.draw_interface(system, worker);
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
                let terrain = system.renderer().terrain_draw_stats();
                ee_render::renderer::system::log_line(&format!(
                    "frame_us world={} graphics={} scene={} ui={} present={} total={} model_bytes={} staging_growths={} mesh_uploads={} resident_meshes={} mesh_bytes={} gpu_creations={} shown={} readbacks={} hook={} prepare={} acquire={} submit={} swap={} wait={} limit={} textures={} texture_bytes={} buffers={} buffer_bytes={} model_draws={} model_pieces={} opaque_draws={} opaque_pieces={} terrain_draws={} terrain_polygons={} opaque_terrain_draws={} opaque_terrain_polygons={}",
                    before_graphics.duration_since(before_world).as_micros(),
                    entered.duration_since(before_graphics).as_micros(),
                    after_scene.duration_since(entered).as_micros(),
                    after_ui.duration_since(after_scene).as_micros(),
                    done.duration_since(after_ui).as_micros(),
                    done.duration_since(before_world).as_micros(),
                    stats.bytes, stats.staging_growths, stats.mesh_uploads, stats.resident_meshes, stats.resident_bytes,
                    stats.gpu_buffer_creations, p.shown, p.readbacks, p.hook, p.prepare, p.acquire, p.submit,
                    p.swap, p.wait, p.limit, p.textures, p.texture_bytes, p.buffers, p.buffer_bytes,
                    stats.draws, stats.pieces, stats.opaque_draws, stats.opaque_pieces,
                    terrain.draws, terrain.polygons, terrain.opaque_draws, terrain.opaque_polygons,
                ));
            }
        }
        #[cfg(not(test))]
        super::frame::end(system);
        #[cfg(not(test))]
        if let Some(tick) = paced_tick.filter(|_| drawn) {
            crate::fixture::scene::frame_drawn(tick);
        }
    });
    true
}

/// The render objects' pass `which`, each object's slot in order. Without a map (a load that failed, or has not made it yet) only the user
/// interface is drawn: the others are parts of the map's scene, and stay in the list until a menu replaces them.
fn objects_pass(
    system: &mut FrameSystem,
    objects: &[RenderObject],
    has_map: bool,
    which: RenderPass,
    mut visit: impl FnMut(&mut FrameSystem, RenderObject, RenderPass),
) {
    for &object in objects {
        if has_map || object == RenderObject::UserInterface {
            visit(system, object, which);
        }
    }
}

/// The graphics thread's own queue and floating-point control.
#[cfg(not(test))]
struct Plat(Receiver<Request>);

#[cfg(not(test))]
impl GraphicsPlat for Plat {
    fn receive(&mut self) -> Option<Request> {
        next_request(&self.0, crate::rts::ge_direct::sim_mode())
    }
    fn round_to_nearest(&mut self) {
        ee_base::util::fp::round_to_nearest();
    }
}

/// The next request. The headless simulation draws no frame: it has nothing to do before one is there.
fn next_request(requests: &Receiver<Request>, headless: bool) -> Option<Request> {
    if headless {
        requests.recv().ok()
    } else {
        requests.try_recv().ok()
    }
}

/// `EEGraphics::Main` (exported under its MSVC name on Windows x64 so `tools/harness/timeshim.c` caps frame rate by
/// `Sleep`'s caller return address inside `EEGraphics::Main`).
#[cfg(not(test))]
#[cfg_attr(all(windows, target_arch = "x86_64"), expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(all(windows, target_arch = "x86_64"), export_name = "?Main@EEGraphics@@SAKPEAX@Z")]
#[inline(never)]
fn graphics_main(mut plat: Plat, mut worker: GraphicsWorker) -> u32 {
    while main_pass(&mut Ffi, &mut plat, &mut worker) {
        // (it has waited for its request)
        if crate::rts::ge_direct::sim_mode() {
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

/// `EEGraphics::EEGraphics`: the thread, paused. Its requests wait until it runs.
#[cfg(not(test))]
pub fn construct_direct(
    owner: &'static crate::sim_world::WorldCell,
    shared: Arc<ee_sim::world::game_hooks::SharedWorld>,
) {
    let state = Arc::new(GraphicsState::default());
    let (requests, queue) = channel();
    let graphics = owner.graphics();
    let made = GraphicsThread { requests: requests.clone(), state: state.clone() };
    let ambient = crate::gamecpp::database::ambient();
    // (the worker stays on its thread: the screens it draws are no other thread's)
    let run = move || {
        let mut worker = GraphicsWorker::new(state, requests, graphics);
        worker.session = Some((owner, shared));
        worker.fill = FillState::new(&ambient);
        graphics_main(Plat(queue), worker);
    };
    ee_base::ts::MessageThread::<()>::spawn("graphics", 0, run).expect("a started graphics thread");
    assert!(owner.graphics_thread.0.set(made).is_ok(), "the graphics thread is made once");
}

/// `EEGraphics::~EEGraphics`: the game's teardown. The thread ended in [`GraphicsLink::shut_down`].
#[cfg(not(test))]
pub fn destruct_direct(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if owner.graphics_thread.exists() {
        crate::gamecpp::render_object::release_scene(owner, sim_world);
    }
}

/// `RTSGraphics::Render`.
#[cfg(not(test))]
pub fn render_direct(worker: &mut GraphicsWorker, draw_mouse: bool, show_scene: bool, interface: bool) -> bool {
    render(&mut Ffi, worker, draw_mouse, show_scene, interface)
}

/// The render objects' passes.
#[cfg(not(test))]
pub fn objects_pass_direct(system: &mut FrameSystem, worker: &mut GraphicsWorker, which: RenderPass) {
    let GraphicsWorker { session, render_objects: objects, frame, fill, .. } = worker;
    let (owner, session) = session.as_ref().expect("graphics session");
    objects_pass(system, objects, frame.map.is_some(), which, |g, kind, pass| {
        crate::rts::render_objects::pass(g, frame, fill, owner, session, kind, pass)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::time::Duration;
    use ee_base::seam::Fake;
    use std::sync::mpsc::RecvTimeoutError;

    /// A worker with no queue behind it, and its state.
    fn worker() -> GraphicsWorker {
        GraphicsWorker::new(Arc::default(), channel().0)
    }

    /// A worker's queue, and the worker as the other threads reach it.
    fn made() -> (GraphicsWorker, Queue, GraphicsThread) {
        let (queue, thread) = started();
        (worker_of(&thread), queue, thread)
    }

    /// The same without the worker, which another thread makes for itself with [`worker_of`].
    fn started() -> (Queue, GraphicsThread) {
        let (requests, queue) = channel();
        (Queue(queue), GraphicsThread { requests, state: Arc::default() })
    }

    fn worker_of(thread: &GraphicsThread) -> GraphicsWorker {
        GraphicsWorker::new(Arc::clone(&thread.state), thread.requests.clone())
    }

    struct Queue(Receiver<Request>);
    impl GraphicsPlat for Queue {
        fn receive(&mut self) -> Option<Request> {
            next_request(&self.0, false)
        }
        fn round_to_nearest(&mut self) {}
    }

    const SOON: Duration = Duration::from_millis(50);
    const LONG: Duration = Duration::from_secs(20);

    /// `wait` on a thread of its own, and word of its end.
    fn waiting<'a>(scope: &'a std::thread::Scope<'a, '_>, wait: impl FnOnce() + Send + 'a) -> Receiver<()> {
        let (done, finished) = channel();
        scope.spawn(move || {
            wait();
            done.send(()).unwrap();
        });
        finished
    }

    /// The physics thread's signal belongs to no worker, and ends one wait.
    #[test]
    fn a_physics_signal_survives_worker_release_and_resets_after_one_wait() {
        let (worker, _queue, thread) = made();
        drop(worker);
        std::thread::scope(|scope| drop(scope.spawn(|| thread.state.render_now.set())));
        assert!(thread.state.render_now.wait_timeout(0));
        assert!(!thread.state.render_now.wait_timeout(0));
    }

    /// The queue's one event was never reset: only the first barrier of a run waited, the later ones came back at once.
    #[test]
    fn every_waiter_on_the_queue_waits_for_its_own_request() {
        let (mut worker, mut queue, thread) = made();
        let world = crate::sim_world::cell();
        let session = world.shared();
        std::thread::scope(|scope| {
            for _ in 0..2 {
                let first = waiting(scope, || thread.ask(Request::Reached));
                assert_eq!(first.recv_timeout(SOON), Err(RecvTimeoutError::Timeout));
                let second = waiting(scope, || thread.ask(Request::Reached));
                assert_eq!(second.recv_timeout(SOON), Err(RecvTimeoutError::Timeout));
                for finished in [first, second] {
                    let request = queue.receive().expect("the waiter's request");
                    crate::gamecpp::graphics::handle(world, &session, &mut worker, request);
                    finished.recv_timeout(LONG).expect("its request was reached");
                }
            }
        });
    }

    /// Whoever asks a thread that ends goes on, whether the request was queued before or after the end.
    #[test]
    fn a_thread_that_ends_answers_what_it_leaves_undone() {
        let (mut worker, mut queue, thread) = made();
        std::thread::scope(|scope| {
            let quit = waiting(scope, || thread.ask(Request::Quit));
            assert_eq!(quit.recv_timeout(SOON), Err(RecvTimeoutError::Timeout));
            let late = waiting(scope, || thread.ask(Request::ReleaseScene));
            assert_eq!(late.recv_timeout(SOON), Err(RecvTimeoutError::Timeout));
            handle(&mut worker, queue.receive().expect("the quit"));
            assert_eq!(quit.recv_timeout(SOON), Err(RecvTimeoutError::Timeout));
            assert!(!main_pass(&mut Fake::default(), &mut queue, &mut worker));
            quit.recv_timeout(LONG).expect("the thread has ended");
            drop((worker, queue));
            late.recv_timeout(LONG).expect("nobody releases the scene any more");
        });
        thread.ask(Request::Reached);
        assert!(!thread.request_pause(true) && !thread.request_pause(false));
    }

    /// What could not be done yet goes behind the requests that came meanwhile.
    #[test]
    fn a_request_put_off_goes_behind_the_others() {
        let (worker, mut queue, thread) = made();
        thread.post(Request::Pause);
        worker.put_off(Request::ClearObjects);
        assert!(matches!(queue.receive(), Some(Request::Pause)));
        assert!(matches!(queue.receive(), Some(Request::ClearObjects)));
        assert!(queue.receive().is_none());
    }

    #[test]
    fn without_a_graphics_thread_nothing_waits() {
        let link = GraphicsLink::default();
        link.post(Request::ClearObjects);
        link.wait_for_queue();
        link.pause();
        link.resume();
        assert!(!link.request_pause(true) && !link.is_paused() && !link.exists());
    }

    #[test]
    fn opposite_requests_wait_for_the_graphics_thread_to_acknowledge() {
        let (mut worker, mut queue, thread) = made();
        assert!(thread.state.pause.paused());
        assert!(thread.request_pause(false));
        for pause in [true, false] {
            std::thread::scope(|scope| {
                let asked = waiting(scope, || assert!(thread.request_pause(pause)));
                assert_eq!(asked.recv_timeout(SOON), Err(RecvTimeoutError::Timeout));
                handle(&mut worker, queue.receive().expect("the request before it"));
                assert_eq!(thread.state.pause.paused(), !pause);
                asked.recv_timeout(LONG).expect("asked once the one before it is done");
            });
        }
        assert!(matches!(queue.receive(), Some(Request::Resume)));
        assert!(queue.receive().is_none());
    }

    #[test]
    fn a_wait_ends_when_the_graphics_thread_acknowledges() {
        let (mut worker, mut queue, thread) = made();
        let pause = &thread.state.pause;
        pause.wait_while(|flags| !flags.paused); // at once: paused from the start
        assert!(thread.request_pause(false));
        std::thread::scope(|scope| {
            let waiter = waiting(scope, || pause.wait_while(|flags| flags.paused));
            handle(&mut worker, queue.receive().unwrap());
            waiter.recv_timeout(LONG).expect("the thread runs");
        });
        assert!(!pause.paused());
    }

    #[test]
    fn a_wait_ends_with_the_graphics_thread() {
        let (mut worker, mut queue, thread) = made();
        worker.screens = crate::iced_ui::Screens::begun();
        handle(&mut worker, Request::Resume);
        handle(&mut worker, Request::Quit(Answer::new().0));
        // asked for after the quit: nobody acknowledges it
        assert!(thread.request_pause(true));
        std::thread::scope(|scope| {
            let waiter = waiting(scope, || thread.state.pause.wait_while(|flags| !flags.paused));
            let opposite = waiting(scope, || assert!(!thread.request_pause(false)));
            assert!(!main_pass(&mut Fake::default(), &mut queue, &mut worker));
            waiter.recv_timeout(LONG).expect("the thread has ended");
            opposite.recv_timeout(LONG).expect("the thread has ended");
        });
        assert!(!thread.state.pause.paused());
        assert!(worker.screens.are_gone(), "before the thread's own wgpu state");
    }

    #[test]
    fn a_headless_graphics_thread_waits_for_a_request_answers_and_ends() {
        let (Queue(queue), thread) = started();
        let thread = &thread;
        std::thread::scope(|scope| {
            let graphics = scope.spawn(move || {
                let mut worker = worker_of(thread);
                while worker.quitting.is_none() {
                    handle(&mut worker, next_request(&queue, true).expect("a request"));
                }
                main_pass(&mut Fake::default(), &mut Queue(queue), &mut worker)
            });
            for pause in [false, true, false, true] {
                // the thread has nothing to do: it is in its wait, or on the way there
                std::thread::sleep(Duration::from_millis(5));
                assert!(thread.request_pause(pause));
                thread.state.pause.wait_while(|flags| flags.paused != pause);
                assert_eq!(thread.state.pause.paused(), pause);
            }
            thread.ask(Request::Quit);
            assert!(!graphics.join().unwrap());
        });
        assert!(thread.state.pause.flags().ended);
    }

    #[test]
    fn a_lobby_frame_waits_for_resume_while_loading_reopens_the_display() {
        let (mut f, mut c) = (worker(), Fake::default());
        c.answer("lobby_shown", &[1, 1, 0]);
        handle(&mut f, Request::Resume);
        assert_eq!(next_frame(&mut c, &f), Some(Frame::Lobby));
        handle(&mut f, Request::Pause);
        assert_eq!(next_frame(&mut c, &f), None);
        handle(&mut f, Request::Resume);
        assert_eq!(next_frame(&mut c, &f), Some(Frame::Lobby));
        assert_eq!(next_frame(&mut c, &f), Some(Frame::Game));
    }

    #[test]
    fn headless_passes_leave_the_window_redraw_pending() {
        let (mut f, mut c) = (worker(), Fake::default());
        handle(&mut f, Request::Resume);
        f.state.redraw.request();
        c.answer("sim_mode", &[1, 0]);
        assert_eq!(next_frame(&mut c, &f), None);
        assert_eq!(next_frame(&mut c, &f), Some(Frame::Game));
    }

    #[test]
    fn window_redraws_coalesce_and_survive_a_graphics_pause() {
        let (mut f, mut c) = (worker(), Fake::default());
        c.answer("lobby_shown", &[0, 1, 0]);
        f.state.redraw.request();
        f.state.redraw.request();
        assert_eq!(next_frame(&mut c, &f), None);
        handle(&mut f, Request::Resume);
        assert_eq!(next_frame(&mut c, &f), Some(Frame::Game));
        assert_eq!(next_frame(&mut c, &f), None);
        f.state.redraw.request();
        assert_eq!(next_frame(&mut c, &f), Some(Frame::Lobby));
        f.state.redraw.request();
        assert_eq!(next_frame(&mut c, &f), Some(Frame::Game));
        assert_eq!(next_frame(&mut c, &f), None);
    }

    #[test]
    fn requests_set_the_flags() {
        let mut f = worker();
        handle(&mut f, Request::Resume);
        handle(&mut f, Request::Quit(Answer::new().0));
        assert!(!f.state.pause.paused());
        assert!(f.quitting.is_some());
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
                "begin_world",
                "scene_starting",
                "lobby_shown",
                "begin_scene",
                "render_scene",
                "finish_world",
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
        assert_eq!((c.count("begin_world"), c.count("finish_world"), c.count("frame_done")), (1, 1, 1));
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
        let (mut f, mut queue, thread) = made();
        let session = Arc::default();
        let weak = Arc::downgrade(&session);
        f.session = Some((crate::sim_world::cell(), session));
        let mut c = Fake::default();
        thread.post(Request::Quit(Answer::new().0));
        // the game's handler passes the request on
        assert!(main_pass(&mut c, &mut queue, &mut f));
        assert!(c.calls().starts_with("handle(worker, Quit(..))"), "{}", c.calls());
        let (ended, end) = Answer::new();
        handle(&mut f, Request::Quit(ended));
        assert!(weak.upgrade().is_some());
        let waiter = std::thread::spawn(move || {
            end.wait();
            weak.upgrade().is_none()
        });
        assert!(!main_pass(&mut c, &mut queue, &mut f));
        assert!(waiter.join().unwrap());
    }

    #[test]
    fn the_render_objects_are_a_bounded_list() {
        let mut f = worker();
        let objects: Vec<_> = RenderObject::ALL.into_iter().cycle().take(20).collect();
        for &object in &objects {
            handle(&mut f, Request::AddObject(object));
        }
        assert_eq!(f.render_objects, objects[..16]);
        handle(&mut f, Request::ClearObjects);
        assert!(f.render_objects.is_empty());
    }

    #[test]
    fn the_object_passes_call_each_object_in_order() {
        let mut f = worker();
        f.render_objects = vec![RenderObject::Water, RenderObject::UserInterface];
        let mut passes = Vec::new();
        objects_pass(&mut FrameSystem, &f.render_objects, true, RenderPass::RenderScene, |_, kind, pass| {
            passes.push((kind, pass))
        });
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
            f.render_objects = RenderObject::ALL.to_vec();
            let mut drawn = Vec::new();
            objects_pass(&mut FrameSystem, &f.render_objects, false, pass, |_, kind, _| drawn.push(kind));
            assert_eq!(drawn, [RenderObject::UserInterface]);
        }
    }
}
