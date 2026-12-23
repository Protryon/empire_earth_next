//! The mods' handlers of the game's events (`ee.on`), for one game: each mod's Lua state as its scripts left it, over
//! the tables as all the mods left them.
//!
//! Every game starts from states of its own ([`Scripts::start`] runs the scripts again): what a script keeps in a
//! local outside a handler never comes from the game before.

use crate::database::{Database, Snapshot, Source};
use crate::game::Game;
use crate::script::{self, Call, GameCall, Session, Sources};
use crate::strings::Strings;
use crate::things::Things;
use crate::{civilizations::Declarations, manifest::Mod, Options};
use ee_data::mod_events::{EventSet, Property, ScriptValue, SimEvent};
use ee_lua::Vm;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How deep events call each other: a handler that researches a technology calls the ones of research_completed.
const DEEPEST: u32 = 10;
/// How many failures of handlers a game's log takes.
const MOST_FAILURES: usize = 200;

/// A function that a mod gave for an event.
#[derive(Clone, Copy, Debug)]
pub struct Handler {
    /// The mod's place among the ones that run.
    pub of: usize,
    pub event: SimEvent,
    /// Its place in the registry of the mod's state.
    pub function: i32,
}

/// The state of a mod that has handlers.
pub struct Kept {
    pub(crate) of: usize,
    pub(crate) vm: RefCell<Vm<()>>,
}

/// The scripts of the mods that have handlers or properties, ready to be run again for each game.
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
}

/// The handlers of one game. One thread calls them at a time; an event that a handler causes comes in again.
pub struct Handlers {
    states: Vec<Kept>,
    handlers: Vec<Handler>,
    session: RefCell<Session>,
    depth: Cell<u32>,
    failures: RefCell<BTreeSet<String>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Scripts {
    /// Which events the mods hear.
    pub fn events(&self) -> EventSet {
        self.events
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

    /// Fresh states for a game.
    pub fn start(&self) -> Result<Handlers, String> {
        let strings = Strings::new(self.options.language, self.options.game_text.clone());
        let things = Things { db: Database::new(&self.base), strings, declared: Declarations::default() };
        let mut session = Session::new(things, self.mods.clone(), self.options.skip_unsupported);
        session.sources = self.sources.clone();
        let mut states = Vec::new();
        for at in 0..session.mods.len() {
            session.current = at;
            let m = session.mods[at].clone();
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
        let handlers = std::mem::take(&mut session.handlers);
        let (depth, failures) = (Cell::new(0), RefCell::default());
        Ok(Handlers { states, handlers, session: RefCell::new(session), depth, failures })
    }
}

impl Handlers {
    /// Calls the event's handlers, in the mods' order and each mod's in the order it asked. `answer` is a question's
    /// first answer: each handler gets the one before it and may give another -> the last one.
    pub fn call(
        &self,
        game: &dyn Game,
        event: SimEvent,
        args: &[ScriptValue],
        answer: Option<ScriptValue>,
    ) -> Option<ScriptValue> {
        let mut answer = answer;
        if self.depth.get() == DEEPEST {
            self.failed(format!("{} is not heard: the handlers cause each other without an end", event.name()));
            return answer;
        }
        self.depth.set(self.depth.get() + 1);
        for handler in self.handlers.iter().filter(|h| h.event == event) {
            let Some(kept) = self.states.iter().find(|s| s.of == handler.of) else { continue };
            let game = GameCall { game, event, changes: !event.interface_asks() };
            let call = Call { function: handler.function, args, answer, game };
            match script::call(kept, &self.session, &call) {
                Ok(given) => answer = given,
                Err(why) => {
                    let folder = self.session.borrow().mods[handler.of].folder.clone();
                    self.failed(format!("{folder}: its handler of {} failed: {why}", event.name()));
                }
            }
        }
        self.depth.set(self.depth.get() - 1);
        answer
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
