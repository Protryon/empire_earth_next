//! The mods' part in what this machine shows (docs/MODS.md "What the screen shows"): one set of the scripts' states,
//! made when the game's program starts and kept until it ends. It hears the events of [`ViewEvent`], and the
//! simulation's for the cosmetic mods. Nothing that it does reaches a game: every player has an own one.
//!
//! The interface's thread and the drawing thread call it, each with the world that it has borrowed; a handler never
//! waits for the world. The simulation only leaves what it announces in [`tell_later`]'s list, so that a tick waits for
//! no drawing: the handlers hear it before the next thing they are asked, at the latest at the next frame.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use ee_data::mod_events::{EventSet, ScriptValue, SimEvent, ViewEvent, ViewSet};
use ee_mods::ui::hud::HudNow;
use ee_mods::ui::screens::{Did, Shown};
use ee_mods::{Answered, Game, Handlers, Machine, Part, SoundCounts, Sounds};
use ee_sim::World;
use parking_lot::{Mutex, ReentrantMutex};

use super::running::{is_edited, tell, Seen, Simulating};

/// How many of the simulation's events wait for the next frame at most.
const MOST_WAITING: usize = 20_000;

/// An event of the simulation's and its arguments.
type Heard = (SimEvent, Vec<ScriptValue>);

/// The camera's zoom, mode and pitch.
type CameraNow = (f32, i32, f32);

struct Presentation {
    views: ViewSet,
    watched: EventSet,
    handlers: ReentrantMutex<Handlers>,
    waiting: Mutex<Vec<Heard>>,
    /// The camera that the handlers were last asked about, and their answer.
    pitch: Mutex<Option<(CameraNow, f32)>>,
    /// A game has begun that the handlers have not been told of.
    game_begins: AtomicBool,
    /// What they made of the game's panels, for the interface: it does not wait for them.
    hud: Mutex<Arc<HudNow>>,
    /// When the last frame without a game was drawn.
    menu_frame: Mutex<Option<Instant>>,
}

static PRESENTATION: OnceLock<Option<Presentation>> = OnceLock::new();

struct ThisMachine;

impl Machine for ThisMachine {
    fn sounds(&self) -> Option<Sounds> {
        let (channels, in_use, samples) = ee_audio::sound::managerobj::current()?.play_counts()?;
        let counts = |c: ee_audio::sound::manager::PlayCounts| SoundCounts {
            asked: c.asked,
            played: c.played,
            replaced: c.replaced,
            paused: c.paused,
            dropped: c.dropped,
        };
        let samples = samples.into_iter().map(|(id, c)| (id.raw(), counts(c))).collect();
        Some(Sounds { channels, in_use, samples })
    }
}

/// Runs the scripts for it, once the mods are known.
pub(crate) fn begin() {
    PRESENTATION.get_or_init(|| {
        let scripts = super::active().scripts.as_ref()?;
        let (views, watched) = (scripts.views(), scripts.watched());
        let has_screens = !super::active().screens.is_empty() || scripts.has_editor_parts();
        if views.is_empty() && watched.is_empty() && !has_screens {
            return None;
        }
        match scripts.start(Part::Presentation(Arc::new(ThisMachine))) {
            Ok(handlers) => {
                // (its scripts say what the first run's did)
                handlers.take_log();
                let hud = Mutex::new(handlers.hud());
                let (handlers, waiting) = (ReentrantMutex::new(handlers), Mutex::default());
                let (pitch, menu_frame, game_begins) = (Mutex::default(), Mutex::default(), AtomicBool::new(false));
                Some(Presentation { views, watched, handlers, waiting, pitch, game_begins, hud, menu_frame })
            }
            Err(why) => {
                tell(vec![format!("the mods show nothing of their own: {why}")]);
                None
            }
        }
    });
}

fn presentation() -> Option<&'static Presentation> {
    PRESENTATION.get()?.as_ref()
}

/// Whether a handler hears the event: every place that asks one tests this first.
#[inline]
pub(crate) fn hears(event: ViewEvent) -> bool {
    presentation().is_some_and(|p| p.views.has(event))
}

/// Whether a mod hears anything here, or gives the scenario editor something.
pub(super) fn is_there() -> bool {
    presentation().is_some()
}

/// Runs `call` over the handlers and the game of the world -> None without handlers.
pub(super) fn with<R>(world: &World, call: impl FnOnce(&Handlers, &Seen<'_>) -> R) -> Option<R> {
    Some(presentation()?.with(world, call))
}

/// The simulation's events that cosmetic mods hear.
pub(super) fn watched() -> EventSet {
    presentation().map(|p| p.watched).unwrap_or_default()
}

/// An event of the simulation's for the cosmetic mods.
pub(super) fn tell_later(event: SimEvent, args: &[ScriptValue]) {
    let Some(p) = presentation().filter(|p| p.watched.has(event)) else { return };
    let mut waiting = p.waiting.lock();
    if waiting.len() < MOST_WAITING {
        waiting.push((event, args.to_vec()));
    }
}

/// Another game begins: what the one before it announced last is not heard, and its panels are as the game has them.
pub(super) fn forget_game() {
    if let Some(p) = presentation() {
        p.waiting.lock().clear();
        *p.pitch.lock() = None;
        p.game_begins.store(true, Ordering::Release);
    }
}

impl Presentation {
    /// Runs `call` over the handlers, once they have heard what the simulation announced.
    fn with<R>(&self, world: &World, call: impl FnOnce(&Handlers, &Seen<'_>) -> R) -> R {
        // (the physics thread moves the camera too)
        let _interface = Simulating::pause();
        let handlers = self.handlers.lock();
        let seen = Seen::showing(world);
        if self.game_begins.swap(false, Ordering::AcqRel) {
            handlers.begin_game();
        }
        let waiting = std::mem::take(&mut *self.waiting.lock());
        for (event, args) in waiting {
            handlers.call(&seen, event, &args, None);
        }
        let result = call(&handlers, &seen);
        tell(handlers.take_log());
        *self.hud.lock() = handlers.hud();
        result
    }
}

/// How the mods' screens are.
pub(crate) struct Screens {
    /// Whether a form is open.
    pub open: bool,
    /// Whether one of them holds the game.
    pub pauses: bool,
}

/// Calls `call` for the mods' screens, with the game when one is in play or edited. None without a mod that shows
/// something.
fn on_screens<R>(world: &World, call: impl FnOnce(&Handlers, Option<&dyn Game>) -> R) -> Option<R> {
    let in_play = world.world_record.game_screen_active || is_edited(world);
    let p = presentation()?;
    Some(p.with(world, |handlers, seen| call(handlers, in_play.then_some(seen as &dyn Game))))
}

/// Tells the scripts which of the game's own forms opened and closed: `open` are the ones that are open now, from the
/// bottom, with which opening of each it is.
pub(crate) fn follow_game_forms(world: &World, open: &[(u32, u64)]) {
    if !super::active().screens.followed.is_empty() {
        on_screens(world, |handlers, game| handlers.follow_game_forms(game, open));
    }
}

/// Lets the scripts hear what their open forms wait for. The window has this size, and `covered` says whether a screen
/// of the game's lies over the forms.
pub(crate) fn run_screens(world: &World, window: (f32, f32), covered: bool) -> Option<Screens> {
    on_screens(world, |handlers, game| {
        handlers.set_window(window, covered);
        handlers.run_screens(game, world.tick_count());
        Screens { open: handlers.has_open_forms(), pauses: handlers.pauses() }
    })
}

/// The player did something to a control of an open form.
pub(crate) fn did(world: &World, control: usize, did: Did) {
    on_screens(world, |handlers, game| handlers.did(game, control, did));
}

/// The player did something to a button that a mod put in the game's panels.
pub(crate) fn did_to_button(world: &World, button: usize, did: &Did) {
    on_screens(world, |handlers, game| handlers.did_to_button(game, button, did));
}

/// What the mods made of the game's panels. None without a mod that shows something.
pub(crate) fn hud() -> Option<Arc<HudNow>> {
    Some(presentation()?.hud.lock().clone())
}

/// The form in front closes.
pub(crate) fn close_front(world: &World) {
    on_screens(world, |handlers, game| handlers.close_front_form(game));
}

/// Every open form closes. What a handler opens meanwhile stays.
pub(crate) fn close_all(world: &World) {
    on_screens(world, |handlers, game| (0..handlers.open_forms()).for_each(|_| handlers.close_front_form(game)));
}

/// The open forms and their revision, when that is not `seen`.
pub(crate) fn shown_forms(seen: Option<u64>) -> Option<(u64, Vec<Shown>)> {
    presentation()?.handlers.lock().shown_forms(seen)
}

/// Tells the handlers of an event of what the screen shows.
pub(crate) fn show(world: &World, event: ViewEvent, args: &[ScriptValue]) {
    if let Some(p) = presentation().filter(|p| p.views.has(event)) {
        p.with(world, |handlers, seen| handlers.show(Some(seen), event, args));
    }
}

/// Asks the handlers a question about what the screen shows -> the last answer.
pub(crate) fn ask(world: &World, event: ViewEvent, args: &[ScriptValue], answer: ScriptValue) -> Answered {
    match presentation().filter(|p| p.views.has(event)) {
        Some(p) => p.with(world, |handlers, seen| handlers.ask(seen, event, args, answer)),
        None => Answered { value: answer, by: None },
    }
}

/// [`ask`] for a yes or no.
pub(crate) fn ask_yes(world: &World, event: ViewEvent, args: &[ScriptValue], answer: bool) -> bool {
    ask(world, event, args, ScriptValue::YesNo(answer)).value == ScriptValue::YesNo(true)
}

/// [`ask`] for a whole number.
pub(crate) fn ask_whole(world: &World, event: ViewEvent, args: &[ScriptValue], answer: i32) -> i32 {
    match ask(world, event, args, ScriptValue::Whole(answer.into())).value {
        ScriptValue::Whole(n) => n as i32,
        _ => answer,
    }
}

/// [`ask`] for a number.
pub(crate) fn ask_number(world: &World, event: ViewEvent, args: &[ScriptValue], answer: f32) -> f32 {
    match ask(world, event, args, ScriptValue::Number(answer.into())).value {
        ScriptValue::Number(n) => n as f32,
        _ => answer,
    }
}

/// The camera's pitch: asked again only when the zoom, the mode or the game's own changed.
pub(crate) fn pitch(world: &World, zoom: f32, mode: i32, pitch: f32) -> f32 {
    let Some(p) = presentation().filter(|p| p.views.has(ViewEvent::CameraPitch)) else { return pitch };
    let asked = (zoom, mode, pitch);
    if let Some((_, answer)) = p.pitch.lock().filter(|(last, _)| *last == asked) {
        return answer;
    }
    let args = [ScriptValue::Number(zoom.into()), ScriptValue::Whole(mode.into())];
    let answer = ask_number(world, ViewEvent::CameraPitch, &args, pitch);
    *p.pitch.lock() = Some((asked, answer));
    answer
}

/// Whether the player's workers gather from the unit that they can gather from.
pub(crate) fn gathers(world: &World, target: impl ee_sim::ids::UnitHandleKey) -> bool {
    if !hears(ViewEvent::CanGather) {
        return true;
    }
    let player = ee_sim::world::WorldView::from_world(world).and_then(|w| w.current_player_handle());
    let player =
        player.and_then(ee_sim::ids::PlayerHandle::from_u64).map_or(ScriptValue::Nil, |p| world.script_player(p));
    let resource = world.units().get_by_handle(target).map_or(0, |u| i64::from(u.unit.resource_type.raw()));
    let args = [player, world.script_unit(target), ScriptValue::Whole(resource)];
    ask_yes(world, ViewEvent::CanGather, &args, true)
}

/// A frame of a game is drawn, this long after the one before it.
pub(crate) fn frame(world: &World, milliseconds: f32) {
    let Some(p) = presentation() else { return };
    let is_loading = ee_sim::world::WorldView::from_world(world).is_some_and(|view| view.loading_saved_game());
    let shows = p.views.has(ViewEvent::FrameShown) && !is_loading;
    if shows || p.game_begins.load(Ordering::Acquire) || !p.waiting.lock().is_empty() {
        p.with(world, |handlers, seen| {
            if shows {
                handlers.show(Some(seen), ViewEvent::FrameShown, &[ScriptValue::Number(milliseconds.into())]);
            }
        });
    }
}

/// A frame of the menus is drawn: no game is there to be asked about.
pub(crate) fn menu_frame(world: &World) {
    let Some(p) = presentation().filter(|p| p.views.has(ViewEvent::FrameShown)) else { return };
    if ee_sim::world::WorldView::from_world(world).is_some_and(|view| view.loading_saved_game()) {
        return;
    }
    let now = Instant::now();
    let before = p.menu_frame.lock().replace(now);
    let milliseconds = before.map_or(0.0, |before| now.duration_since(before).as_secs_f64() * 1000.0);
    p.with(world, |handlers, _| {
        handlers.show(None, ViewEvent::FrameShown, &[ScriptValue::Number(milliseconds)]);
    });
}
