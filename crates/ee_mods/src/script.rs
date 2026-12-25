//! A mod's scripts: the Lua state they run in, the global `ee` and the kinds' words, over `things`.
//!
//! What a script leaves in the tables must be the same on every player's machine, so the state is fixed where Lua is
//! not: the string hash seed, `table.sort`'s pivots, no `math.random`. A script has no files, no clock and no way to
//! load other code than its mod's own files.
//!
//! Lua raises errors with longjmp: a function that Lua calls holds no value with a destructor when it raises. Each
//! operation therefore runs to its end in `Op::run` over owned values, and only its result, copied into the state's
//! arena, crosses back (`answer`).

mod set_up;
mod values;
mod words;

use crate::civilizations::{BuilderCategory, Premade, TagTrait};
use crate::editor::{self, EditorParts};
use crate::game::{Game, PlayerNumber};
use crate::handlers::{CommandHandler, Event, Handler, Handlers, Kept};
use crate::ini::Ini;
use crate::kinds::{KindId, KINDS};
use crate::machine::{self, Machine};
use crate::manifest::{self, find_file, find_inside, Mod, OptionKind, AOC};
use crate::ops;
use crate::rules::{self, RulePath};
use crate::table::{FieldId, Serial, Value};
use crate::things::{Arg, Done, Got, Key, Method, RowRef, Things};
use crate::ui::ops::Asked;
use crate::ui::screens::Screens;
use crate::Options;
use ee_data::mod_commands::CommandValue;
use ee_data::mod_events::{Property, PropertyOf, ScriptValue, ViewEvent};
use ee_lua::limits::Meter;
use ee_lua::{
    lua_upvalueindex, Callback, Context, Function, Hook, JobType, Vm, LUA_MASKCOUNT, LUA_OK, LUA_REGISTRYINDEX,
    LUA_TBOOLEAN, LUA_TFUNCTION, LUA_TNIL, LUA_TNUMBER, LUA_TSTRING, LUA_TTABLE, LUA_TUSERDATA,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString};
use std::fs;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use set_up::{run_file, scripts, Budget, RunAll};
pub(crate) use values::{
    answer, answer_job, function, give, push_handle, Args, Cause, Flat, GameCall, Handle, Job, Lent, Native, Op, Out,
};
use values::{push, raised};
use words::*;

/// The string hash seed of every state: `pairs` walks a table in the same order in every run.
const HASH_SEED: u32 = 0x5eed_5eed;
const MEMORY_LIMIT: usize = 256 << 20;
const HOOK_STEP: i32 = 10_000;
/// How many instructions a mod's scripts may take: a second or two.
const INSTRUCTION_LIMIT: u64 = 200_000_000;
/// How many one call of a handler may take, with the handlers called in it.
const HANDLER_LIMIT: u64 = 20_000_000;
const MAIN_SCRIPT: &str = "main.lua";

/// What OpenEE64 has in `ee` and this game has not.
const NOT_YET: &[&str] = &["machine", "net"];

/// What a run of the scripts is for, after the first one, which makes the tables. Each part has Lua states of its own.
#[derive(Clone)]
pub enum Part {
    /// The game's rules, the same on every player's machine. Only its handlers change a game.
    Simulation,
    /// What this machine's interface asks of the rules (a button's price), as often as the screen needs it.
    Questions,
    /// What this machine shows, and everything a cosmetic mod hears. Its states stay while the program runs.
    Presentation(Arc<dyn Machine>),
}

/// What the scripts of a run of mods share.
pub struct Session {
    /// The Mods folder.
    pub folder: PathBuf,
    /// None in the first run.
    pub part: Option<Part>,
    /// The mods' own files (`ee.store`), by their folders, as far as a script asked.
    pub(crate) stores: BTreeMap<String, Ini>,
    pub things: Things,
    pub mods: Vec<Mod>,
    /// The mod whose scripts run.
    pub current: usize,
    /// The mods whose scripts have run without an error.
    pub ran: Vec<String>,
    /// The folders each mod uses on top of its own (`ee.mod.use`).
    pub layers: Vec<Vec<PathBuf>>,
    pub log: Vec<String>,
    /// Goes on past what this game has not yet, as if it did nothing: for trying a mod's tables, not for play.
    pub skip_unsupported: bool,
    /// The Lua files as they were first read, by the mod's folder and the file's name in lower case: a new game's
    /// scripts are the ones every player of it has.
    pub sources: Arc<Mutex<Sources>>,
    /// The handlers and the properties that the scripts asked for.
    pub handlers: Vec<Handler>,
    pub commands: Vec<CommandHandler>,
    /// The handlers of the mods' own screens (`ee.ui.on`).
    pub(crate) screen_handlers: Vec<Asked>,
    /// The mods' forms on this machine's screen; there are some in the presentation's states only.
    pub(crate) screens: Screens,
    pub properties: Vec<Property>,
    pub(crate) editor: EditorParts,
    files_ran: BTreeSet<String>,
    /// The names of things that were named and are not there.
    unmade: Vec<String>,
    /// The places of the rules documents that scripts have a handle of; the first is `ee.rules`.
    rule_paths: Vec<RulePath>,
    instructions: u64,
    /// Whose handler runs; None while the scripts first run.
    pub(crate) cause: Option<Cause>,
}

/// A mod's Lua files, by its folder: the text by the name in lower case, and the names of those that run without a
/// main.lua.
#[derive(Default)]
pub struct Sources {
    pub files: BTreeMap<(String, String), Option<Vec<u8>>>,
    listed: BTreeMap<String, Vec<String>>,
}

impl Session {
    /// Whether The Art of Conquest's content is there: no mod that ran replaces it.
    pub fn has_aoc(&self) -> bool {
        manifest::has_aoc(self.mods.iter().filter(|m| self.ran.contains(&m.id)))
    }

    pub fn new(things: Things, mods: Vec<Mod>, options: &Options, part: Option<Part>) -> Session {
        Session {
            folder: options.mods.clone(),
            part,
            stores: BTreeMap::new(),
            things,
            layers: vec![Vec::new(); mods.len()],
            mods,
            current: 0,
            ran: Vec::new(),
            log: Vec::new(),
            skip_unsupported: options.skip_unsupported,
            sources: Arc::default(),
            handlers: Vec::new(),
            commands: Vec::new(),
            screen_handlers: Vec::new(),
            screens: Screens::default(),
            properties: Vec::new(),
            editor: EditorParts::default(),
            files_ran: BTreeSet::new(),
            unmade: Vec::new(),
            rule_paths: vec![RulePath::default()],
            instructions: 0,
            cause: None,
        }
    }

    pub(crate) fn running(&self) -> &Mod {
        &self.mods[self.current]
    }

    pub(crate) fn say(&mut self, line: &str) {
        let line = format!("{}: {line}", self.running().folder);
        self.log.push(line);
    }

    /// What only the scripts' first run does.
    pub(crate) fn first_run_only(&self) -> Done<()> {
        match self.cause {
            None => Ok(()),
            Some(cause) => Err(format!(
                "the handler of {} cannot do this: a mod changes the data and declares things while its scripts first \
                 run",
                cause.name()
            )),
        }
    }

    /// Whether the event's handler is the one that runs.
    pub(crate) fn hears(&self, event: ViewEvent) -> bool {
        self.cause == Some(Cause::Event(Event::View(event)))
    }

    /// One of the running mod's Lua files, as it was when it was first read.
    fn source(&self, name: &str) -> Option<Vec<u8>> {
        let m = self.running();
        let mut sources = self.sources.lock().unwrap_or_else(PoisonError::into_inner);
        let text = sources.files.entry((m.folder.clone(), name.to_ascii_lowercase()));
        text.or_insert_with(|| find_file(&m.directory, name).and_then(|p| fs::read(p).ok())).clone()
    }

    /// The names of the files that the running mod's scripts start from.
    fn first_files(&self) -> Vec<String> {
        if self.source(MAIN_SCRIPT).is_some() {
            return vec![MAIN_SCRIPT.to_string()];
        }
        let m = self.running();
        let mut sources = self.sources.lock().unwrap_or_else(PoisonError::into_inner);
        sources.listed.entry(m.folder.clone()).or_insert_with(|| scripts(&m.directory)).clone()
    }
}

/// Runs the scripts of the mod `current` -> the error that stopped them, or the state when handlers live in it.
pub fn run(session: Session) -> (Session, Result<Option<Kept>, String>) {
    let mut session = session;
    session.files_ran.clear();
    session.instructions = 0;
    let asked = |s: &Session| s.handlers.len() + s.commands.len() + s.screen_handlers.len() + s.editor.keys.len();
    let (of, before) = (session.current, asked(&session));
    let session = RefCell::new(session);
    let mut vm = Vm::new((), MEMORY_LIMIT, HASH_SEED);
    if !vm.is_open() {
        return (session.into_inner(), Err("no memory for its scripts".to_string()));
    }
    vm.start_job();
    let l = vm.context();
    l.set_hook(Some(Hook::new::<Budget>()), LUA_MASKCOUNT, HOOK_STEP);
    l.push_cfunction(Function::new::<RunAll>());
    let done = protected(&vm, &Job { session: &session, game: None, handlers: None }, 0, 0);
    let session = session.into_inner();
    let result = match done {
        Ok(()) if asked(&session) > before => {
            l.set_top(0);
            Ok(Some(Kept { of, vm: RefCell::new(vm) }))
        }
        done => {
            vm.close();
            done.map(|()| None)
        }
    };
    (session, result)
}

/// Calls the function below its arguments -> the error that stopped it.
fn protected(vm: &Vm<()>, job: &Job<'_>, args: i32, results: i32) -> Result<(), String> {
    if vm.pcall_lending::<Lent>(job, args, results) == LUA_OK {
        return Ok(());
    }
    let l = vm.context();
    let message = (l.type_of(-1) == LUA_TSTRING).then(|| l.to_cstr(-1)).flatten().map(CString::from);
    Err(message.map_or_else(|| "its script failed".to_string(), |m| m.to_string_lossy().into_owned()))
}

fn push_value(l: Context<'_>, value: ScriptValue) {
    match value {
        ScriptValue::Nil => l.push_nil(),
        ScriptValue::Whole(n) => l.push_integer(n),
        ScriptValue::Number(n) => l.push_number(n),
        ScriptValue::YesNo(b) => l.push_boolean(b),
    }
}

fn push_command_value(l: Context<'_>, value: &CommandValue) {
    match value {
        CommandValue::Whole(n) => l.push_integer(i64::from(*n)),
        CommandValue::Number(n) => l.push_number(*n),
        CommandValue::YesNo(b) => l.push_boolean(*b),
        CommandValue::Text(text) => l.push_bytes(text),
    }
}

/// The value at the top of the stack as one like `like`; the error when it is none.
pub(crate) fn like(l: Context<'_>, at: i32, like: ScriptValue) -> Result<ScriptValue, &'static str> {
    let is_number = l.type_of(at) == LUA_TNUMBER;
    match like {
        ScriptValue::Whole(_) => {
            let n = l.to_number(at);
            if !is_number || n.trunc() != n {
                Err("something that is not a whole number")
            } else if n < f64::from(i32::MIN) || n > f64::from(i32::MAX) {
                Err("a whole number outside -2147483648 to 2147483647")
            } else {
                Ok(ScriptValue::Whole(n as i64))
            }
        }
        ScriptValue::Number(_) => {
            let n = l.to_number(at);
            if !is_number {
                Err("something that is not a number")
            } else if n.abs() <= f64::from(f32::MAX) {
                Ok(ScriptValue::Number(n))
            } else {
                Err("a number too large for the game, or not a number")
            }
        }
        ScriptValue::YesNo(_) if l.type_of(at) == LUA_TBOOLEAN => Ok(ScriptValue::YesNo(l.to_boolean(at))),
        ScriptValue::YesNo(_) => Err("something that is not true or false"),
        ScriptValue::Nil => Ok(ScriptValue::Nil),
    }
}

/// One call of a handler: its function's reference in the state's registry, and what it is given.
pub(crate) struct Call<'a> {
    pub function: i32,
    pub args: &'a [ScriptValue],
    /// What a command carries, after them.
    pub values: &'a [CommandValue],
    /// A question's answer so far.
    pub answer: Option<ScriptValue>,
    pub cause: Cause,
    /// None when no game runs.
    pub game: Option<GameCall<'a>>,
}

/// Calls a handler -> a question's answer, as it was when the handler gave none.
pub(crate) fn call(
    kept: &Kept,
    session: &RefCell<Session>,
    handlers: &Handlers,
    call: &Call<'_>,
) -> Result<Option<ScriptValue>, String> {
    // (not while a handler of this state calls the game, which calls this one)
    if let Ok(mut vm) = kept.vm.try_borrow_mut() {
        vm.start_job();
    }
    let vm = kept.vm.borrow();
    let l = vm.context();
    let top = l.get_top();
    if !l.check_stack((call.args.len() + call.values.len()) as i32 + 8) {
        return Err("no room on its stack".to_string());
    }
    let outer = {
        let mut s = session.borrow_mut();
        let instructions = if s.cause.is_none() { 0 } else { s.instructions };
        s.instructions = instructions;
        (std::mem::replace(&mut s.current, kept.of), s.cause.replace(call.cause))
    };
    l.set_hook(Some(Hook::new::<Budget>()), LUA_MASKCOUNT, HOOK_STEP);
    l.raw_geti(LUA_REGISTRYINDEX, i64::from(call.function));
    let given = call.args.iter().copied().chain(call.answer);
    let count = given.clone().count() + call.values.len();
    given.for_each(|value| push_value(l, value));
    call.values.iter().for_each(|value| push_command_value(l, value));
    let job = Job { session, game: call.game, handlers: Some(handlers) };
    let done = protected(&vm, &job, count as i32, i32::from(call.answer.is_some()));
    let done = done.and_then(|()| match call.answer {
        Some(answer) if l.type_of(-1) != LUA_TNIL => {
            like(l, -1, answer).map(Some).map_err(|what| format!("it answered {what}"))
        }
        answer => Ok(answer),
    });
    l.set_top(top);
    let mut s = session.borrow_mut();
    (s.current, s.cause) = outer;
    done
}
