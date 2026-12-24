//! The mods' handlers of the game's events (`ee.on`), for one game: each mod's Lua state as its scripts left it, over
//! the tables as all the mods left them.
//!
//! Every game starts from states of its own ([`Scripts::start`] runs the scripts again): what a script keeps in a
//! local outside a handler never comes from the game before. Only the presentation's states ([`Part::Presentation`])
//! stay from game to game: they hold what this machine shows, and nothing of a game follows from them.

use crate::database::{Database, Snapshot, Source};
use crate::editor::EditorParts;
use crate::game::{Game, PlayerNumber};
use crate::script::{self, Call, Cause, GameCall, Part, Session, Sources};
use crate::strings::Strings;
use crate::things::Things;
use crate::ui::hud::HudNow;
use crate::ui::ops::{form_event, Asked};
use crate::ui::screens::{Did, Given, Heard, Screens, Shown, Target, Word};
use crate::ui::Made;
use crate::{civilizations::Declarations, manifest::Mod, Options};
use ee_data::mod_commands::{CommandValue, ModCommand};
use ee_data::mod_events::{EventSet, Property, ScriptValue, SimEvent, ViewEvent, ViewSet};
use ee_lua::Vm;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How deep events call each other: a handler that researches a technology calls the ones of research_completed.
const DEEPEST: u32 = 10;
/// How many unit limits the set-up screens list at most.
const MOST_LIMITS: usize = 1000;
/// How many failures of handlers a game's log takes.
const MOST_FAILURES: usize = 200;

/// An event that `ee.on` takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Game(SimEvent),
    View(ViewEvent),
}

impl Event {
    pub fn all() -> impl Iterator<Item = Event> {
        SimEvent::ALL.into_iter().map(Event::Game).chain(ViewEvent::ALL.into_iter().map(Event::View))
    }

    pub fn name(self) -> &'static str {
        match self {
            Event::Game(event) => event.name(),
            Event::View(event) => event.name(),
        }
    }

    pub fn find(name: &str) -> Option<Event> {
        Self::all().find(|e| e.name() == name)
    }
}

/// A question's answer after all its handlers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answered {
    pub value: ScriptValue,
    /// The last handler that gave another answer than the one before it, by its place among the handlers.
    pub by: Option<usize>,
}

/// A function that a mod gave for an event.
#[derive(Clone, Copy, Debug)]
pub struct Handler {
    /// The mod's place among the ones that run.
    pub of: usize,
    pub event: Event,
    /// Its place in the registry of the mod's state.
    pub function: i32,
}

/// A function that a mod gave for a command of its own (`ee.command`).
#[derive(Clone, Debug)]
pub struct CommandHandler {
    pub of: usize,
    pub name: String,
    pub function: i32,
}

/// A function that a mod gave for an event of its screens (`ee.ui.on`).
#[derive(Clone, Copy, Debug)]
struct ScreenHandler {
    of: usize,
    target: Target,
    word: Word,
    function: i32,
}

/// The state of a mod that has handlers.
pub struct Kept {
    pub(crate) of: usize,
    pub(crate) vm: RefCell<Vm<()>>,
}

/// The scripts of the mods that have handlers, commands or properties, ready to be run again for each game.
pub struct Scripts {
    pub(crate) base: Source,
    pub(crate) options: Options,
    pub(crate) mods: Vec<Mod>,
    pub(crate) sources: Arc<Mutex<Sources>>,
    /// The tables as the first run left them, in the order and with the numbers that the game has.
    pub(crate) tables: Snapshot,
    pub(crate) strings: Strings,
    pub(crate) declared: Declarations,
    pub(crate) properties: Vec<Property>,
    pub(crate) events: EventSet,
    pub(crate) watched: EventSet,
    pub(crate) views: ViewSet,
    /// The commands: the mod's id and the name.
    pub(crate) commands: Vec<(String, String)>,
    pub(crate) has_editor_parts: bool,
    /// How many commands of each mod have run on this machine, for its screens.
    pub(crate) commands_ran: Arc<Vec<AtomicU64>>,
    pub(crate) screens: Arc<Made>,
}

/// The handlers of one game. One thread calls them at a time; an event that a handler causes comes in again.
pub struct Handlers {
    states: Vec<Kept>,
    handlers: Vec<Handler>,
    commands: Vec<CommandHandler>,
    commands_ran: Arc<Vec<AtomicU64>>,
    screen_handlers: Vec<ScreenHandler>,
    session: RefCell<Session>,
    /// How far the game was when the handlers of a tick last ran.
    ticks: Cell<u64>,
    depth: Cell<u32>,
    failures: RefCell<BTreeSet<String>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game for a handler of what this machine shows: it reads the game and changes nothing.
fn looking(game: &dyn Game, event: ViewEvent) -> GameCall<'_> {
    GameCall { game, cause: Cause::Event(Event::View(event)), changes: false }
}

/// Whether the mods hear the event in the reverse order, so that what each does around the others nests: the editor's
/// tabs that go, and its actions that are done.
fn unwinds(event: Event, args: &[ScriptValue]) -> bool {
    use ViewEvent::{EditorAction, EditorElevationClosed, EditorMapClosed, EditorTerrainClosed, EditorUnitsClosed};
    match event {
        Event::View(EditorMapClosed | EditorElevationClosed | EditorTerrainClosed | EditorUnitsClosed) => true,
        Event::View(EditorAction) => args.get(1) == Some(&ScriptValue::YesNo(true)),
        _ => false,
    }
}

impl Scripts {
    /// Which events the simulation's handlers hear: those of the mods that are not cosmetic.
    pub fn events(&self) -> EventSet {
        self.events
    }

    /// Which of the simulation's events cosmetic mods hear, in the presentation's states.
    pub fn watched(&self) -> EventSet {
        self.watched
    }

    /// Which events of what this machine shows the mods hear.
    pub fn views(&self) -> ViewSet {
        self.views
    }

    /// Whether a mod gives the scenario editor a row, a control or a key.
    pub fn has_editor_parts(&self) -> bool {
        self.has_editor_parts
    }

    /// Whether a mod has a command.
    pub fn has_commands(&self) -> bool {
        !self.commands.is_empty()
    }

    /// Whether the mod `owner` (its id) has the command.
    pub fn has_command(&self, owner: &str, name: &str) -> bool {
        self.commands.iter().any(|(o, n)| o.eq_ignore_ascii_case(owner) && n == name)
    }

    /// The bytes that tell these scripts from others: the files that ran and what the settings say. Every player of a
    /// game needs the same. A cosmetic mod's are its player's own.
    pub fn identity(&self) -> Vec<u8> {
        let sources = lock(&self.sources);
        let mut bytes = Vec::new();
        for m in self.mods.iter().filter(|m| !m.cosmetic) {
            for ((_, name), text) in sources.files.iter().filter(|((folder, _), _)| *folder == m.folder) {
                bytes.extend([name.as_bytes(), &[0xff], text.as_deref().unwrap_or_default(), &[0xff]].concat());
            }
            for option in &m.options {
                bytes.extend(format!("{}={}\n", option.key, option.value).into_bytes());
            }
        }
        bytes
    }

    /// Fresh states: the simulation's and the questions' for each game, the presentation's once. A cosmetic mod's
    /// scripts run in the presentation's only.
    pub fn start(&self, part: Part) -> Result<Handlers, String> {
        let strings = Strings::new(self.options.language, self.options.game_text.clone());
        let things = Things { db: Database::new(&self.base), strings, declared: Declarations::default() };
        let mut session = Session::new(things, self.mods.clone(), &self.options, Some(part));
        let presents = matches!(session.part, Some(Part::Presentation(_)));
        session.sources = self.sources.clone();
        let mut states = Vec::new();
        for at in 0..session.mods.len() {
            session.current = at;
            let m = session.mods[at].clone();
            if m.cosmetic && !presents {
                session.ran.push(m.id);
                continue;
            }
            session.things.strings.read(&m.directory, &m.folder, m.cosmetic, &mut session.log);
            let (after, result) = script::run(session);
            session = after;
            states.extend(result.map_err(|why| format!("{}: {why}", m.folder))?);
            session.ran.push(m.id);
        }
        session.properties.sort_by(crate::property_order);
        if session.properties != self.properties {
            return Err("the scripts declare other properties than when the game started".to_string());
        }
        session.things.db.restore(self.tables.clone());
        session.things.strings = self.strings.clone();
        session.things.declared = self.declared.clone();
        session.log.clear();
        let mut handlers = std::mem::take(&mut session.handlers);
        // (each event is heard in one part's states: a cosmetic mod's in the presentation's)
        let mods = &session.mods;
        handlers.retain(|h| matches!(h.event, Event::View(_)) == presents || mods[h.of].cosmetic);
        let commands = std::mem::take(&mut session.commands);
        let asked = std::mem::take(&mut session.screen_handlers);
        let asked = asked.into_iter().filter(|_| presents);
        let handler = |h: Asked| {
            let target = h.target(&self.screens, &session.editor, &session.mods).ok()?;
            Some(ScreenHandler { of: h.of, target, word: h.word, function: h.function })
        };
        let screen_handlers = asked.filter_map(handler).collect();
        session.screens = Screens::new(self.screens.clone());
        Ok(Handlers {
            states,
            handlers,
            commands,
            commands_ran: self.commands_ran.clone(),
            screen_handlers,
            session: RefCell::new(session),
            ticks: Cell::new(0),
            depth: Cell::new(0),
            failures: RefCell::default(),
        })
    }
}

impl Handlers {
    /// Calls the handlers of an event of the simulation's -> the last answer to a question.
    pub fn call(
        &self,
        game: &dyn Game,
        event: SimEvent,
        args: &[ScriptValue],
        answer: Option<ScriptValue>,
    ) -> Option<ScriptValue> {
        let presents = matches!(self.session.borrow().part, Some(Part::Presentation(_)));
        let changes = !event.interface_asks() && !presents;
        let event = Event::Game(event);
        self.call_all(Some(GameCall { game, cause: Cause::Event(event), changes }), event, args, answer).0
    }

    /// Tells the handlers of an event of what this machine shows. `game` is None when none runs.
    pub fn show(&self, game: Option<&dyn Game>, event: ViewEvent, args: &[ScriptValue]) {
        self.call_all(game.map(|game| looking(game, event)), Event::View(event), args, None);
    }

    /// Asks the handlers of a question about what this machine shows.
    pub fn ask(&self, game: &dyn Game, event: ViewEvent, args: &[ScriptValue], answer: ScriptValue) -> Answered {
        let (given, by) = self.call_all(Some(looking(game, event)), Event::View(event), args, Some(answer));
        Answered { value: given.unwrap_or(answer), by }
    }

    /// Asks the mods, one after the other from the one after `after`, whether the editor makes the new map -> the
    /// first that holds it back, by its place among the ones that run.
    pub fn holds_map(&self, game: &dyn Game, args: &[ScriptValue], after: Option<usize>) -> Option<usize> {
        let event = Event::View(ViewEvent::EditorCreateMap);
        let create = Some(ScriptValue::YesNo(true));
        let asked = self.handlers.iter().filter(|h| h.event == event && after.is_none_or(|after| h.of > after));
        let game = Some(looking(game, ViewEvent::EditorCreateMap));
        let mut asked = asked.map(|h| (h, self.call_one(h, game, args, create)));
        asked.find(|(_, given)| *given == Some(Some(ScriptValue::YesNo(false)))).map(|(h, _)| h.of)
    }

    /// The rows, controls and keys that the mods give the editor.
    pub fn editor_parts(&self) -> Arc<EditorParts> {
        Arc::new(self.session.borrow().editor.clone())
    }

    /// Calls the function of a key of the editor's, by its place among the keys of [`Handlers::editor_parts`].
    pub fn editor_key(&self, game: &dyn Game, key: usize) {
        let Some(key) = self.session.borrow().editor.keys.get(key).cloned() else { return };
        let Some(kept) = self.states.iter().find(|s| s.of == key.of) else { return };
        let cause = Cause::Key;
        let game = Some(GameCall { game, cause, changes: false });
        let values = [&key.words, key.moment_word()].map(|text| CommandValue::Text(text.as_bytes().to_vec()));
        self.depth.set(self.depth.get() + 1);
        let call = Call { function: key.function, args: &[], values: &values, answer: None, cause, game };
        if let Err(why) = script::call(kept, &self.session, self, &call) {
            let folder = self.session.borrow().mods[key.of].folder.clone();
            self.failed(format!("{folder}: its handler of the editor's key {} failed: {why}", key.words));
        }
        self.depth.set(self.depth.get() - 1);
    }

    /// A string of the game's or of a mod's by its key; a text that is no key as it is.
    pub fn text(&self, key: &str) -> String {
        let session = self.session.borrow();
        let strings = &session.things.strings;
        strings.find(key).and_then(|id| strings.text(id)).unwrap_or_else(|| key.to_string())
    }

    /// A line of the log for a mod, by its place among the ones that run.
    pub fn say(&self, of: usize, line: &str) {
        let mut session = self.session.borrow_mut();
        let line = format!("{}: {line}", session.mods[of].folder);
        session.log.push(line);
    }

    /// The unit limits that the set-up screens list, from the least to the most, with the steps that the handlers of
    /// unit_limit_step answer. No game runs yet.
    pub fn unit_limits(&self, range: RangeInclusive<u32>, step: u32) -> Vec<u32> {
        let mut limits = Vec::new();
        let mut next = Some(*range.start());
        while let Some(limit) = next.filter(|limit| range.contains(limit) && limits.len() < MOST_LIMITS) {
            limits.push(limit);
            let whole = |n: u32| ScriptValue::Whole(n.into());
            let answer =
                self.call_all(None, Event::Game(SimEvent::UnitLimitStep), &[whole(limit)], Some(whole(step))).0;
            let Some(ScriptValue::Whole(step)) = answer else { break };
            next = u32::try_from(step).ok().and_then(|step| limit.checked_add(step));
        }
        limits
    }

    /// Calls the event's handlers, in the mods' order and each mod's in the order it asked. `answer` is a question's
    /// first answer: each handler gets the one before it and may give another -> the last one, and whose it is.
    fn call_all(
        &self,
        game: Option<GameCall<'_>>,
        event: Event,
        args: &[ScriptValue],
        answer: Option<ScriptValue>,
    ) -> (Option<ScriptValue>, Option<usize>) {
        let (mut answer, mut by) = (answer, None);
        let mut heard: Vec<_> = self.handlers.iter().enumerate().filter(|(_, h)| h.event == event).collect();
        if unwinds(event, args) {
            heard.sort_by_key(|(_, h)| std::cmp::Reverse(h.of));
        }
        for (at, handler) in heard {
            match self.call_one(handler, game, args, answer) {
                Some(given) if given != answer => (answer, by) = (given, Some(at)),
                _ => {}
            }
        }
        (answer, by)
    }

    /// Calls one handler of an event -> a question's answer after it; None when it failed.
    fn call_one(
        &self,
        handler: &Handler,
        game: Option<GameCall<'_>>,
        args: &[ScriptValue],
        answer: Option<ScriptValue>,
    ) -> Option<Option<ScriptValue>> {
        let event = handler.event;
        if self.depth.get() == DEEPEST {
            self.failed(format!("{} is not heard: the handlers cause each other without an end", event.name()));
            return None;
        }
        let kept = self.states.iter().find(|s| s.of == handler.of)?;
        self.depth.set(self.depth.get() + 1);
        let (function, cause) = (handler.function, Cause::Event(event));
        let call = Call { function, args, values: &[], answer, cause, game };
        let given = script::call(kept, &self.session, self, &call);
        self.depth.set(self.depth.get() - 1);
        given
            .and_then(|given| match given {
                Some(ScriptValue::Whole(step)) if event == Event::Game(SimEvent::UnitLimitStep) && step < 1 => {
                    Err(format!("it answered the step {step} (1 or more)"))
                }
                given => Ok(given),
            })
            .map_err(|why| {
                let folder = self.session.borrow().mods[handler.of].folder.clone();
                self.failed(format!("{folder}: its handler of {} failed: {why}", event.name()));
            })
            .ok()
    }

    /// Runs the command that a player's machine sent, as its bytes came. Nothing of them is to be trusted; what is no
    /// command of a mod that runs is dropped, on every machine alike.
    pub fn command(&self, game: &dyn Game, player: Option<PlayerNumber>, bytes: &[u8]) {
        let Some(player) = player else {
            return self.failed("a mod's command dropped: no player of the game sent it".to_string());
        };
        let Some(command) = ModCommand::decode(bytes) else {
            return self.failed(format!("a mod's command of player {} dropped: it is not whole", player.0));
        };
        let handler = self.commands.iter().find(|h| {
            h.name == command.name && self.session.borrow().mods[h.of].id.eq_ignore_ascii_case(&command.owner)
        });
        let kept = handler.and_then(|h| Some((h, self.states.iter().find(|s| s.of == h.of)?)));
        let Some((handler, kept)) = kept else {
            return self.failed(format!(
                "player {}'s command {:?} of the mod {:?} dropped: no running simulation mod has it",
                player.0, command.name, command.owner
            ));
        };
        self.depth.set(self.depth.get() + 1);
        let cause = Cause::Command;
        let game = Some(GameCall { game, cause, changes: true });
        let args = [ScriptValue::Whole(player.0.into())];
        let call = Call { function: handler.function, args: &args, values: &command.values, answer: None, cause, game };
        if let Err(why) = script::call(kept, &self.session, self, &call) {
            let folder = self.session.borrow().mods[handler.of].folder.clone();
            self.failed(format!("{folder}: its handler of the command {} failed: {why}", handler.name));
        }
        self.depth.set(self.depth.get() - 1);
        self.commands_ran[handler.of].fetch_add(1, Ordering::Release);
    }

    /// Calls the handlers of what happened on the mods' screens. `game` is None when none runs.
    pub(crate) fn hear(&self, game: Option<&dyn Game>, all: &[Heard]) {
        let game = game.map(|game| GameCall { game, cause: Cause::Screen, changes: false });
        for heard in all {
            let is_it = |h: &&ScreenHandler| (h.target, h.word) == (heard.target, heard.word);
            for handler in self.screen_handlers.iter().filter(is_it) {
                self.hear_one(game, handler, &heard.given);
            }
        }
    }

    fn hear_one(&self, game: Option<GameCall<'_>>, handler: &ScreenHandler, given: &Given) {
        let word = handler.word.name();
        let name = {
            let session = self.session.borrow();
            let made = &session.screens.made;
            match handler.target {
                Target::Form(at) => made.forms[at].name.clone(),
                Target::GameForm(at) => made.followed[at].name.clone(),
                Target::Control(at) => made.controls[at].name.clone(),
                Target::Editor(at) => {
                    let control = &session.editor.controls[at];
                    if control.of == handler.of {
                        control.name.clone()
                    } else {
                        format!("{}:{}", session.mods[control.of].id, control.name)
                    }
                }
                Target::LineButton(at) => made.line_buttons[at].name.clone(),
            }
        };
        if self.depth.get() == DEEPEST {
            return self.failed(format!("{word} of {name} is not heard: the handlers cause each other without an end"));
        }
        let Some(kept) = self.states.iter().find(|s| s.of == handler.of) else { return };
        self.depth.set(self.depth.get() + 1);
        let mut values =
            vec![CommandValue::Text(name.clone().into_bytes()), CommandValue::Text(word.as_bytes().to_vec())];
        match given {
            Given::Nothing => {}
            Given::Whole(n) => values.push(CommandValue::Whole(*n as i32)),
            Given::Text(text) => values.push(CommandValue::Text(text.clone().into_bytes())),
        }
        let cause = Cause::Screen;
        let call = Call { function: handler.function, args: &[], values: &values, answer: None, cause, game };
        if let Err(why) = script::call(kept, &self.session, self, &call) {
            let folder = self.session.borrow().mods[handler.of].folder.clone();
            self.failed(format!("{folder}: its handler of {word} of {name} failed: {why}"));
        }
        self.depth.set(self.depth.get() - 1);
    }

    /// Opens a mod's form over the ones that are open, and calls its handlers of that.
    pub(crate) fn open_form(&self, game: Option<&dyn Game>, form: usize, pauses: bool) {
        let ran = self.count_commands();
        if self.session.borrow_mut().screens.open(form, pauses, ran) {
            self.hear(game, &[form_event(form, Word::Open)]);
        }
    }

    /// How many commands of each mod have run.
    fn count_commands(&self) -> Vec<u64> {
        self.commands_ran.iter().map(|n| n.load(Ordering::Acquire)).collect()
    }

    /// Tells the handlers which of the game's own forms opened and closed: `open` are the ones that are open now, from
    /// the bottom, each by its number and which opening of it this is.
    pub fn follow_game_forms(&self, game: Option<&dyn Game>, open: &[(u32, u64)]) {
        let ran = self.count_commands();
        let heard = self.session.borrow_mut().screens.follow(open, &ran);
        self.hear(game, &heard);
    }

    /// The window that the mods' forms are laid in, and whether a screen of the game's lies over them.
    pub fn set_window(&self, size: (f32, f32), covered: bool) {
        let screens = &mut self.session.borrow_mut().screens;
        (screens.window, screens.covered) = (size, covered);
    }

    /// Calls the handlers of the open forms that wait for a command of their mod's or for the game to go on: `ticks`
    /// is how far it is. Neither happens without a game.
    pub fn run_screens(&self, game: Option<&dyn Game>, ticks: u64) {
        let goes_on = self.ticks.replace(ticks) != ticks && game.is_some();
        let open = self.session.borrow().screens.all_open();
        if open.is_empty() {
            return;
        }
        let game = game.map(|game| GameCall { game, cause: Cause::Screen, changes: false });
        for (of, ran) in self.commands_ran.iter().enumerate() {
            let due = self.session.borrow_mut().screens.commands_due(of, ran.load(Ordering::Acquire));
            let waits = |h: &&ScreenHandler| (h.of, h.word) == (of, Word::Command) && due.contains(&h.target);
            self.screen_handlers.iter().filter(waits).for_each(|h| self.hear_one(game, h, &Given::Nothing));
        }
        for target in open.into_iter().filter(|_| goes_on) {
            // (a handler of the one before may have closed it)
            if self.session.borrow().screens.has(target) {
                self.hear(game.map(|g| g.game), &[Heard { target, word: Word::Tick, given: Given::Nothing }]);
            }
        }
    }

    /// The player did something to a control of an open form.
    pub fn did(&self, game: Option<&dyn Game>, control: usize, did: Did) {
        let heard = self.session.borrow_mut().screens.did(control, did);
        self.hear(game, &heard);
    }

    /// The player did something to a control that a mod gave the scenario editor, by its place among
    /// [`Handlers::editor_parts`]: these are its events.
    pub fn editor_control_did(&self, game: &dyn Game, control: usize, words: &[Word]) {
        let heard = |word: &Word| Heard { target: Target::Editor(control), word: *word, given: Given::Nothing };
        self.hear(Some(game), &words.iter().map(heard).collect::<Vec<_>>());
    }

    /// The player did something to a button that a mod put in the game's panels.
    pub fn did_to_button(&self, game: Option<&dyn Game>, button: usize, did: &Did) {
        let heard = self.session.borrow().screens.did_to_button(button, did);
        self.hear(game, heard.as_slice());
    }

    /// Another game begins: its panels are as the game has them.
    pub fn begin_game(&self) {
        self.session.borrow_mut().screens.begin_game();
    }

    /// What the mods made of the game's panels: another one each time it changed.
    pub fn hud(&self) -> Arc<HudNow> {
        self.session.borrow().screens.hud.clone()
    }

    /// Closes the form in front, as the player or the game does.
    pub fn close_front_form(&self, game: Option<&dyn Game>) {
        let closed = self.session.borrow_mut().screens.close_front();
        if let Some(form) = closed {
            self.hear(game, &[form_event(form, Word::Close)]);
        }
    }

    pub fn has_open_forms(&self) -> bool {
        self.open_forms() > 0
    }

    /// How many forms are open.
    pub fn open_forms(&self) -> usize {
        self.session.borrow().screens.open_forms().len()
    }

    /// Whether an open form holds the game (`ee.ui.open`'s pause).
    pub fn pauses(&self) -> bool {
        self.session.borrow().screens.pauses()
    }

    /// The open forms as they are to be drawn and their revision, when that is not `seen`.
    pub fn shown_forms(&self, seen: Option<u64>) -> Option<(u64, Vec<Shown>)> {
        let screens = &self.session.borrow().screens;
        (Some(screens.revision) != seen).then(|| (screens.revision, screens.shown()))
    }

    /// Each failure is told once: the handler of a tick fails at every one.
    fn failed(&self, line: String) {
        let mut failures = self.failures.borrow_mut();
        if failures.len() < MOST_FAILURES && failures.insert(line.clone()) {
            self.session.borrow_mut().log.push(line);
        }
    }

    /// What the handlers wrote since the last time.
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.session.borrow_mut().log)
    }
}
