//! The mods' handlers of the game's events (`ee.on`), for one game: each mod's Lua state as its scripts left it, over
//! the tables as all the mods left them.
//!
//! Every game starts from states of its own ([`Scripts::start`] runs the scripts again): what a script keeps in a
//! local outside a handler never comes from the game before. Only the presentation's states ([`Part::Presentation`])
//! stay from game to game: they hold what this machine shows, and nothing of a game follows from them.

use crate::database::{Database, Snapshot, Source};
use crate::game::{Game, PlayerNumber};
use crate::script::{self, Call, Cause, GameCall, Part, Session, Sources};
use crate::strings::Strings;
use crate::things::Things;
use crate::{civilizations::Declarations, manifest::Mod, Options};
use ee_data::mod_commands::ModCommand;
use ee_data::mod_events::{EventSet, Property, ScriptValue, SimEvent, ViewEvent, ViewSet};
use ee_lua::Vm;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How deep events call each other: a handler that researches a technology calls the ones of research_completed.
const DEEPEST: u32 = 10;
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
}

/// The handlers of one game. One thread calls them at a time; an event that a handler causes comes in again.
pub struct Handlers {
    states: Vec<Kept>,
    handlers: Vec<Handler>,
    commands: Vec<CommandHandler>,
    session: RefCell<Session>,
    depth: Cell<u32>,
    failures: RefCell<BTreeSet<String>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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

    /// Fresh states: the simulation's and the questions' for each game, the presentation's once. A cosmetic mod's scripts
    /// run in the presentation's only.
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
        let (depth, failures) = (Cell::new(0), RefCell::default());
        Ok(Handlers { states, handlers, commands, session: RefCell::new(session), depth, failures })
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
        let event = Event::View(event);
        self.call_all(
            game.map(|game| GameCall { game, cause: Cause::Event(event), changes: false }),
            event,
            args,
            None,
        );
    }

    /// Asks the handlers of a question about what this machine shows.
    pub fn ask(&self, game: &dyn Game, event: ViewEvent, args: &[ScriptValue], answer: ScriptValue) -> Answered {
        let event = Event::View(event);
        let call = GameCall { game, cause: Cause::Event(event), changes: false };
        let (given, by) = self.call_all(Some(call), event, args, Some(answer));
        Answered { value: given.unwrap_or(answer), by }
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
        if self.depth.get() == DEEPEST {
            self.failed(format!("{} is not heard: the handlers cause each other without an end", event.name()));
            return (answer, by);
        }
        self.depth.set(self.depth.get() + 1);
        for (at, handler) in self.handlers.iter().enumerate().filter(|(_, h)| h.event == event) {
            let Some(kept) = self.states.iter().find(|s| s.of == handler.of) else { continue };
            let call = Call { function: handler.function, args, values: &[], answer, cause: Cause::Event(event), game };
            match script::call(kept, &self.session, &call) {
                Ok(given) if given == answer => {}
                Ok(given) => (answer, by) = (given, Some(at)),
                Err(why) => {
                    let folder = self.session.borrow().mods[handler.of].folder.clone();
                    self.failed(format!("{folder}: its handler of {} failed: {why}", event.name()));
                }
            }
        }
        self.depth.set(self.depth.get() - 1);
        (answer, by)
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
        if let Err(why) = script::call(kept, &self.session, &call) {
            let folder = self.session.borrow().mods[handler.of].folder.clone();
            self.failed(format!("{folder}: its handler of the command {} failed: {why}", handler.name));
        }
        self.depth.set(self.depth.get() - 1);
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
