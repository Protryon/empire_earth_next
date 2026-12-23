//! A mod's scripts: the Lua state they run in, the global `ee` and the kinds' words, over `things`.
//!
//! What a script leaves in the tables must be the same on every player's machine, so the state is fixed where Lua is
//! not: the string hash seed, `table.sort`'s pivots, no `math.random`. A script has no files, no clock and no way to
//! load other code than its mod's own files.
//!
//! Lua raises errors with longjmp: a function that Lua calls holds no value with a destructor when it raises. Each
//! operation therefore runs to its end in `Op::run` over owned values, and only its result, copied into the state's
//! arena, crosses back (`answer`).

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

/// What a protected call lends to the functions that the scripts call.
pub(crate) struct Job<'a> {
    pub session: &'a RefCell<Session>,
    /// The game, in a handler.
    pub game: Option<GameCall<'a>>,
    /// The handlers that it is one of: a form that it opens calls others.
    pub handlers: Option<&'a Handlers>,
}

/// What a handler is called for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    Event(Event),
    Command,
    /// A key of the scenario editor's.
    Key,
    /// A control or a form of a mod's.
    Screen,
}

impl Cause {
    pub fn name(self) -> &'static str {
        match self {
            Cause::Event(event) => event.name(),
            Cause::Command => "a command",
            Cause::Key => "a key of the scenario editor",
            Cause::Screen => "a mod's screen",
        }
    }
}

/// The game that a handler runs in.
#[derive(Clone, Copy)]
pub(crate) struct GameCall<'a> {
    pub game: &'a dyn Game,
    pub cause: Cause,
    /// Whether the handler is the simulation's: only that one changes the game.
    pub changes: bool,
}

pub(crate) struct Lent;
impl JobType for Lent {
    type Of<'a> = Job<'a>;
}

// ---- values across the border

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Handle {
    Kind(KindId),
    /// A name its table has no thing of, ready for a block that makes it.
    Unmade(KindId, usize),
    Row(RowRef),
    /// A field of several values.
    List(RowRef, FieldId),
    Civilization(Premade),
    CivilizationTag(TagTrait),
    /// `ee.civ_builder.category(name)`
    BuilderCategory(BuilderCategory),
    /// `ee.player(n)`
    Player(PlayerNumber),
    /// `ee.properties.unit`
    Properties(PropertyOf),
    /// `ee.properties.unit[id]`
    PropertyOwner(PropertyOf, i64),
    /// `ee.rules.combat`, by its place among the session's.
    Rule(usize),
}

impl Handle {
    fn words(self) -> [u64; 2] {
        let pack = |tag: u64, kind: KindId, field: usize| tag | (kind.0 as u64) << 8 | (field as u64) << 32;
        match self {
            Handle::Kind(kind) => [pack(0, kind, 0), 0],
            Handle::Unmade(kind, name) => [pack(1, kind, 0), name as u64],
            Handle::Row(row) => [pack(2, row.kind, 0), row.serial.0],
            Handle::List(row, field) => [pack(3, row.kind, field.0), row.serial.0],
            Handle::Civilization(Premade(at)) => [4, at as u64],
            Handle::CivilizationTag(TagTrait(at)) => [5, at as u64],
            Handle::Player(PlayerNumber(n)) => [6, u64::from(n)],
            Handle::Properties(of) => [7 | (of as u64) << 8, 0],
            Handle::PropertyOwner(of, owner) => [8 | (of as u64) << 8, owner as u64],
            Handle::Rule(at) => [9, at as u64],
            Handle::BuilderCategory(BuilderCategory(at)) => [10, at as u64],
        }
    }

    fn from_words([a, b]: [u64; 2]) -> Handle {
        let kind = KindId((a >> 8) as usize & 0xff_ffff);
        let row = RowRef { kind, serial: Serial(b) };
        let of = PropertyOf::ALL[(a >> 8) as usize % PropertyOf::ALL.len()];
        match a & 0xff {
            0 => Handle::Kind(kind),
            1 => Handle::Unmade(kind, b as usize),
            2 => Handle::Row(row),
            3 => Handle::List(row, FieldId((a >> 32) as usize)),
            4 => Handle::Civilization(Premade(b as usize)),
            5 => Handle::CivilizationTag(TagTrait(b as usize)),
            6 => Handle::Player(PlayerNumber(b as u32)),
            7 => Handle::Properties(of),
            9 => Handle::Rule(b as usize),
            10 => Handle::BuilderCategory(BuilderCategory(b as usize)),
            _ => Handle::PropertyOwner(of, b as i64),
        }
    }

    /// The registry's name for the handle's metatable.
    fn metatable(self) -> &'static CStr {
        match self {
            Handle::Kind(_) => c"ee.kind",
            Handle::Unmade(..) => c"ee.unmade",
            Handle::Row(_) => c"ee.row",
            Handle::List(..) => c"ee.list",
            Handle::Civilization(_) => c"ee.civilization",
            Handle::CivilizationTag(_) => c"ee.civilization_tag",
            Handle::Player(_) => c"ee.player",
            Handle::Properties(_) => c"ee.properties",
            Handle::PropertyOwner(..) => c"ee.property_owner",
            Handle::Rule(_) => c"ee.rule",
            Handle::BuilderCategory(_) => c"ee.builder_category",
        }
    }
}

pub(crate) enum Out {
    Nil,
    Bool(bool),
    Whole(i64),
    Value(Value),
    Numbers(Vec<i64>),
    Texts(Vec<String>),
    Handle(Handle),
    Method(Method),
    /// A number that stays one with a fraction (2.0).
    Fraction(f64),
    Function(Function),
    /// Two numbers, one after the other.
    Pair(f64, f64),
}

impl From<ScriptValue> for Out {
    fn from(value: ScriptValue) -> Out {
        match value {
            ScriptValue::Nil => Out::Nil,
            ScriptValue::Whole(n) => Out::Whole(n),
            ScriptValue::Number(n) => Out::Fraction(n),
            ScriptValue::YesNo(b) => Out::Bool(b),
        }
    }
}

/// `Out` with its bytes in the state's arena: nothing left to drop.
#[derive(Clone, Copy)]
pub(crate) enum Flat<'a> {
    Nil,
    Bool(bool),
    Whole(i64),
    Number(f64),
    Fraction(f64),
    Text(&'a [u8]),
    Numbers(&'a [u8]),
    /// Texts, each with a NUL after it.
    Texts(&'a [u8]),
    Handle(Handle),
    Method(Method),
    Function(Function),
    Pair(f64, f64),
}

pub(crate) struct Args(Vec<(Option<Handle>, Arg)>);

/// How deep a table's tables are read: a trait's looks, each with its list of epochs.
const DEEPEST_TABLE: usize = 4;

fn read_arg(l: Context<'_>, at: i32, depth: usize) -> Arg {
    match l.type_of(at) {
        LUA_TNIL => Arg::Nil,
        LUA_TBOOLEAN => Arg::Bool(l.to_boolean(at)),
        LUA_TNUMBER => Arg::Number(l.to_number(at)),
        LUA_TSTRING => Arg::Text(l.to_bytes(at).unwrap_or_default().to_vec()),
        LUA_TUSERDATA => match l.to_handle(at).map(Handle::from_words) {
            Some(Handle::Row(row)) => Arg::Row(row),
            _ => Arg::Other("userdata"),
        },
        LUA_TTABLE if depth > 0 => {
            let at = l.abs_index(at);
            let mut entries = Vec::new();
            l.push_nil();
            while l.next(at) {
                let key = match l.type_of(-2) {
                    LUA_TSTRING => Key::Name(String::from_utf8_lossy(l.to_bytes(-2).unwrap_or_default()).into_owned()),
                    LUA_TNUMBER if l.is_integer(-2) => Key::Place(l.to_integer(-2)),
                    _ => Key::Other,
                };
                entries.push((key, read_arg(l, -1, depth - 1)));
                l.pop(1);
            }
            Arg::Table(entries)
        }
        LUA_TTABLE => Arg::Other("table"),
        LUA_TFUNCTION => Arg::Other("function"),
        _ => Arg::Other("value"),
    }
}

impl Args {
    pub(crate) fn read(l: Context<'_>) -> Args {
        Args(
            (1..=l.get_top())
                .map(|i| (l.to_handle(i).map(Handle::from_words), read_arg(l, i, DEEPEST_TABLE)))
                .collect(),
        )
    }

    pub(crate) fn value(&self, at: usize) -> &Arg {
        self.0.get(at).map_or(&Arg::Nil, |(_, v)| v)
    }

    /// The arguments from this one on.
    pub(crate) fn after(&self, at: usize) -> impl Iterator<Item = &Arg> {
        self.0.iter().skip(at).map(|(_, value)| value)
    }

    pub(crate) fn handle(&self, at: usize) -> Option<Handle> {
        self.0.get(at)?.0
    }

    fn row(&self) -> Done<RowRef> {
        match self.handle(0) {
            Some(Handle::Row(row)) => Ok(row),
            _ => Err("a function of a thing is called on it with a colon, as thing:name()".to_string()),
        }
    }

    fn kind(&self) -> Done<KindId> {
        match self.handle(0) {
            Some(Handle::Kind(kind)) => Ok(kind),
            _ => Err("a function of a kind is called on it with a colon, as unit:rows()".to_string()),
        }
    }

    fn list(&self) -> Done<(RowRef, FieldId)> {
        match self.handle(0) {
            Some(Handle::List(row, field)) => Ok((row, field)),
            _ => Err("a function of a list is called on it with a colon, as list:append(value)".to_string()),
        }
    }

    fn rule(&self, s: &Session) -> Done<RulePath> {
        match self.handle(0) {
            Some(Handle::Rule(at)) => Ok(s.rule_paths[at].clone()),
            _ => Err("a function of a rules' list is called on it with a colon, as list:append(value)".to_string()),
        }
    }

    fn civilization_tag(&self) -> Done<TagTrait> {
        match self.handle(0) {
            Some(Handle::CivilizationTag(tag)) => Ok(tag),
            _ => Err("a tag's function is called on it with a colon, as tag:replace_unit(old, new)".to_string()),
        }
    }

    pub(crate) fn text(&self, at: usize, what: &str) -> Done<String> {
        self.value(at).text().ok_or_else(|| format!("{what} is a text"))
    }

    pub(crate) fn number(&self, at: usize, what: &str) -> Done<f64> {
        if let Arg::Number(n) = self.value(at) {
            Ok(*n)
        } else {
            Err(format!("{what} is a number"))
        }
    }

    pub(crate) fn whole(&self, at: usize, what: &str) -> Done<i64> {
        self.number(at, what)
            .ok()
            .filter(|n| n.trunc() == *n)
            .map(|n| n as i64)
            .ok_or(format!("{what} is a whole number"))
    }
}

/// What a function of a script does, apart from Lua.
pub(crate) trait Op {
    /// Whether only the scripts' first run does it.
    const DECLARES: bool;
    fn run(s: &mut Session, args: &Args) -> Done<Out>;
}

pub(crate) struct Native<T>(PhantomData<T>);

impl<T: Op> Callback for Native<T> {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(16, c"too many values");
        let out = answer(l, |s| {
            if T::DECLARES {
                s.first_run_only()?;
            }
            T::run(s, &Args::read(l))
        });
        give(l, out)
    }
}

/// Leaves an operation's result on the stack, or raises its error.
pub(crate) fn give(l: Context<'_>, out: Result<Flat<'_>, &CStr>) -> i32 {
    match out {
        Ok(flat) => push(l, flat),
        Err(message) => l.error_msg(message),
    }
}

/// An error's text for Lua: in the state's arena, up to a NUL.
fn raised<'a>(l: Context<'a>, message: &str) -> &'a CStr {
    let mut bytes: Vec<u8> = message.bytes().filter(|&b| b != 0).collect();
    bytes.push(0);
    CStr::from_bytes_until_nul(l.copy_bytes(&bytes)).unwrap_or_default()
}

/// Runs an operation on the session; its result or its error's text is in the state's arena.
pub(crate) fn answer<'a>(l: Context<'a>, run: impl FnOnce(&mut Session) -> Done<Out>) -> Result<Flat<'a>, &'a CStr> {
    answer_job(l, |job| run(&mut job.session.borrow_mut()))
}

/// The same for an operation that needs the game.
pub(crate) fn answer_job<'a>(
    l: Context<'a>,
    run: impl for<'x> FnOnce(&Job<'x>) -> Done<Out>,
) -> Result<Flat<'a>, &'a CStr> {
    match l.with_lent_job::<Lent, _>(run) {
        Ok(out) => Ok(match out {
            Out::Nil => Flat::Nil,
            Out::Bool(b) => Flat::Bool(b),
            Out::Whole(n) => Flat::Whole(n),
            Out::Value(Value::Number(n)) => Flat::Number(n),
            Out::Value(Value::Text(t)) => Flat::Text(l.copy_bytes(&t)),
            Out::Numbers(list) => {
                Flat::Numbers(l.copy_bytes(&list.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>()))
            }
            Out::Texts(list) => {
                Flat::Texts(l.copy_bytes(&list.iter().flat_map(|t| t.bytes().chain([0])).collect::<Vec<u8>>()))
            }
            Out::Handle(h) => Flat::Handle(h),
            Out::Method(m) => Flat::Method(m),
            Out::Fraction(n) => Flat::Fraction(n),
            Out::Function(f) => Flat::Function(f),
            Out::Pair(a, b) => Flat::Pair(a, b),
        }),
        Err(message) => Err(raised(l, &message)),
    }
}

pub(crate) fn push_handle(l: Context<'_>, handle: Handle) {
    l.push_handle(handle.words());
    l.get_field(LUA_REGISTRYINDEX, handle.metatable());
    l.set_metatable(-2);
}

fn push(l: Context<'_>, flat: Flat<'_>) -> i32 {
    match flat {
        Flat::Nil => l.push_nil(),
        Flat::Bool(b) => l.push_boolean(b),
        Flat::Whole(n) => l.push_integer(n),
        Flat::Number(n) if n == (n as i64) as f64 => l.push_integer(n as i64),
        Flat::Number(n) => l.push_number(n),
        Flat::Fraction(n) => l.push_number(n),
        Flat::Pair(a, b) => {
            l.push_number(a);
            l.push_number(b);
            return 2;
        }
        Flat::Text(t) => l.push_bytes(t),
        Flat::Function(f) => l.push_cfunction(f),
        Flat::Texts(bytes) => {
            l.new_table();
            for (i, text) in bytes.split_inclusive(|&b| b == 0).enumerate() {
                l.push_bytes(&text[..text.len() - 1]);
                l.raw_seti(-2, i as i64 + 1);
            }
        }
        Flat::Numbers(bytes) => {
            l.create_table((bytes.len() / 8) as i32, 0);
            for (i, n) in bytes.as_chunks::<8>().0.iter().enumerate() {
                l.push_integer(i64::from_le_bytes(*n));
                l.raw_seti(-2, i as i64 + 1);
            }
        }
        Flat::Handle(handle) => push_handle(l, handle),
        Flat::Method(method) => l.push_cfunction(match method {
            Method::Name => function::<RowName>(),
            Method::Index => function::<RowIndex>(),
            Method::Remove => function::<RowRemove>(),
            Method::EpochAfter => function::<EpochAfter>(),
            Method::EpochBefore => function::<EpochBefore>(),
            Method::EpochRemove => function::<EpochRemove>(),
        }),
    }
    1
}

pub(crate) const fn function<T: Op>() -> Function {
    Function::new::<Native<T>>()
}

/// Defines a script's function: its operation over the session and the arguments.
macro_rules! ops {
    ($declares:literal; $($(#[$doc:meta])* $name:ident($s:ident, $a:ident) $body:block)*) => {
        $(
            $(#[$doc])*
            struct $name;
            impl Op for $name {
                const DECLARES: bool = $declares;
                fn run($s: &mut Session, $a: &Args) -> Done<Out> $body
            }
        )*
    };
}

// What the handlers of events may do too.
ops! {
    false;
    /// `unit "Battleship"`
    KindCall(s, a) {
        let kind = a.kind()?;
        let word = kind.get().word;
        let name = a.value(1).text().ok_or_else(|| format!("a {word} is named by its name: {word} \"Name\""))?;
        if let Some(row) = s.things.find(kind, &name)? {
            return Ok(Out::Handle(Handle::Row(row)));
        }
        let at = s.unmade.iter().position(|n| *n == name).unwrap_or_else(|| {
            s.unmade.push(name);
            s.unmade.len() - 1
        });
        Ok(Out::Handle(Handle::Unmade(kind, at)))
    }
    KindFind(s, a) {
        let found = s.things.find(a.kind()?, &a.text(1, "a thing's name")?)?;
        Ok(found.map_or(Out::Nil, |row| Out::Handle(Handle::Row(row))))
    }
    KindCount(s, a) { Ok(Out::Whole(s.things.table(a.kind()?)?.rows.len() as i64)) }
    UnmadeUse(s, a) {
        let Some(Handle::Unmade(kind, name)) = a.handle(0) else { return Err("not a thing".to_string()) };
        // (made since it was named)
        match (s.things.find(kind, &s.unmade[name])?, a.0.len()) {
            (Some(row), 2) => row_get(s, row, a),
            (Some(row), _) => {
                s.first_run_only()?;
                s.things.set(row, &a.text(1, "a field's name")?, a.value(2)).map(|()| Out::Nil)
            }
            (None, _) => Err(format!("there is no {} \"{}\"", kind.get().word, s.unmade[name])),
        }
    }
    RowGet(s, a) { row_get(s, a.row()?, a) }
    RowName(s, a) { s.things.row_name(a.row()?).map(|name| Out::Value(Value::Text(name.into_bytes()))) }
    RowIndex(s, a) { s.things.row_index(a.row()?).map(|at| Out::Whole(at as i64)) }
    ListGet(s, a) {
        let (row, field) = a.list()?;
        s.things.list_get(row, field, a.whole(1, "a value's place")?).map(Out::Value)
    }
    ListLen(s, a) {
        let (row, field) = a.list()?;
        s.things.list_len(row, field).map(|n| Out::Whole(n as i64))
    }
    ListFind(s, a) {
        let (row, field) = a.list()?;
        Ok(s.things.list_find(row, field, a.value(1))?.map_or(Out::Nil, |at| Out::Whole(at as i64)))
    }
    RuleGet(s, a) {
        let path = a.rule(s)?;
        Ok(match s.things.rule_get(&path, a.value(1))? {
            rules::Got::Nil => Out::Nil,
            rules::Got::Bool(b) => Out::Bool(b),
            rules::Got::Value(v) => Out::Value(v),
            rules::Got::Path(path) => {
                let at = s.rule_paths.iter().position(|p| *p == path).unwrap_or_else(|| {
                    s.rule_paths.push(path);
                    s.rule_paths.len() - 1
                });
                Out::Handle(Handle::Rule(at))
            }
        })
    }
    RuleLen(s, a) {
        let path = a.rule(s)?;
        s.things.rule_len(&path).map(|n| Out::Whole(n as i64))
    }
    EpochFind(s, a) {
        s.things.find_epoch(&a.text(1, "an epoch's name")?).map(|row| Out::Handle(Handle::Row(row)))
    }
    Setting(s, a) {
        let key = a.text(0, "a setting's key")?;
        let option = s.running().option(&key).filter(|o| !matches!(o.kind, OptionKind::Header { .. }));
        let option = option.ok_or_else(|| format!("the mod's config.ini has no setting \"{key}\""))?;
        if !option.startup && s.cause.is_none() {
            return Err(format!(
                "the setting \"{key}\" is read while the data loads: give it Startup = 1 in config.ini, or read it in a \
                 handler"
            ));
        }
        Ok(match option.kind {
            OptionKind::Toggle => Out::Bool(option.value == "1"),
            OptionKind::Slider { .. } => Out::Value(Value::Number(option.value.parse().unwrap_or_default())),
            _ => Out::Value(Value::Text(option.value.clone().into_bytes())),
        })
    }
    ModsActive(s, a) {
        let id = a.text(0, "a mod's id")?;
        Ok(Out::Bool((s.has_aoc() && id.eq_ignore_ascii_case(AOC)) || s.ran.iter().any(|m| m.eq_ignore_ascii_case(&id))))
    }
    /// `ee.<name>` that `ee` does not hold.
    NoMember(s, a) { no_member(s, &a.text(1, "a member of ee")?, "ee", NOT_YET) }
    /// `ee.ui.<name>` that `ee.ui` does not hold.
    NoScreenMember(s, a) {
        no_member(s, &a.text(1, "a member of ee.ui")?, "ee.ui", &[])
    }
    FrozenGlobal(_s, a) {
        let name = a.value(1).text().unwrap_or_default();
        Err(format!(
            "a handler sets the global {name}: what is to stay in the game goes into ee.properties, the rest into a \
             local"
        ))
    }
    NoGlobal(_s, a) {
        Err(match a.value(1).text() {
            Some(name) => format!("{name}: there is no such name (no global, no kind, nothing the script set)"),
            None => "a global that the script has not set".to_string(),
        })
    }
}

// What the scripts do only while they first run.
ops! {
    true;
    /// `unit "Space Fighter" { based_on = ... }`
    UnmadeCall(s, a) {
        let Some(Handle::Unmade(kind, name)) = a.handle(0) else { return Err("not a thing".to_string()) };
        let name = s.unmade[name].clone();
        s.things.make(kind, &name, a.value(1)).map(|row| Out::Handle(Handle::Row(row)))
    }
    RowCall(s, a) {
        let row = a.row()?;
        s.things.change(row, a.value(1)).map(|()| Out::Handle(Handle::Row(row)))
    }
    RowSet(s, a) { s.things.set(a.row()?, &a.text(1, "a field's name")?, a.value(2)).map(|()| Out::Nil) }
    RowRemove(s, a) { s.things.remove(a.row()?).map(|()| Out::Nil) }
    ListSet(s, a) {
        let (row, field) = a.list()?;
        s.things.list_set(row, field, a.whole(1, "a value's place")?, a.value(2)).map(|()| Out::Nil)
    }
    ListAppend(s, a) {
        let (row, field) = a.list()?;
        s.things.list_change(row, field, a.value(1), true).map(|()| Out::Nil)
    }
    ListRemove(s, a) {
        let (row, field) = a.list()?;
        s.things.list_change(row, field, a.value(1), false).map(|()| Out::Nil)
    }
    /// `ee.rules.combat.damage { minimum = 2 }`
    RuleCall(s, a) {
        let (path, m) = (a.rule(s)?, s.running().clone());
        s.things.rule_change(&m, &path, a.value(1)).map(|()| Out::Nil)
    }
    RuleSet(s, a) {
        let (path, m) = (a.rule(s)?, s.running().clone());
        s.things.rule_set(&m, &path, a.value(1), a.value(2)).map(|()| Out::Nil)
    }
    RuleAppend(s, a) {
        let (path, m) = (a.rule(s)?, s.running().clone());
        s.things.rule_append(&m, &path, a.value(1)).map(|()| Out::Nil)
    }
    RuleRemove(s, a) {
        let (path, m) = (a.rule(s)?, s.running().clone());
        s.things.rule_remove(&m, &path, a.value(1)).map(|()| Out::Nil)
    }
    EpochAdd(s, a) {
        let (name, title) = (a.text(0, "an epoch's internal name")?, a.text(1, "an epoch's title")?);
        s.things.add_epoch(&name, &title, a.value(2)).map(|row| Out::Handle(Handle::Row(row)))
    }
    EpochAfter(s, a) { place_epoch(s, a, true) }
    EpochBefore(s, a) { place_epoch(s, a, false) }
    EpochRemove(s, a) { s.things.db.unlink_epoch(a.row()?.serial).map(|()| Out::Nil) }
    Civilization(s, a) {
        let file = a.text(0, "a premade civilization's file")?;
        let m = s.running().clone();
        s.things.civilization(&m, &file).map(|c| Out::Handle(Handle::Civilization(c)))
    }
    HasCivilization(s, a) { s.things.has_civilization(&a.text(0, "a premade civilization's file")?).map(Out::Bool) }
    AddCivilization(s, a) {
        let file = a.text(0, "a civilization's file")?;
        let m = s.running().clone();
        let made = s.things.add_civilization(&m, &file, a.value(1), &mut s.log);
        made.map(|c| Out::Handle(Handle::Civilization(c)))
    }
    LeaveOutMaps(s, a) {
        let m = s.running().clone();
        s.things.leave_out_maps(&m, a.value(0)).map(|()| Out::Nil)
    }
    MapSize(s, a) {
        let name = a.text(0, "a map size's name")?;
        let m = s.running().clone();
        s.things.map_size(&m, &name, a.value(1)).map(|()| Out::Nil)
    }
    /// `civilization:tag("england")`
    CivilizationTagged(s, a) {
        let Some(Handle::Civilization(c)) = a.handle(0) else {
            return Err("a civilization's function is called on it with a colon, as civilization:tag(tag)".to_string());
        };
        s.things.add_tag(c, a.value(1)).map(|()| Out::Handle(Handle::Civilization(c)))
    }
    CivilizationTag(s, a) {
        let m = s.running().clone();
        s.things.tag_trait(&m, a.value(0)).map(|t| Out::Handle(Handle::CivilizationTag(t)))
    }
    TagReplaceUnit(s, a) {
        let tag = a.civilization_tag()?;
        s.things.tag_replace(tag, a.value(1), a.value(2)).map(|()| Out::Handle(Handle::CivilizationTag(tag)))
    }
    TagLookOf(s, a) {
        let tag = a.civilization_tag()?;
        let done = s.things.tag_look(tag, a.value(1), a.value(2), a.value(3));
        done.map(|()| Out::Handle(Handle::CivilizationTag(tag)))
    }
    /// `ee.civ_builder.category("Elite Infantry")`
    CivBuilderCategory(s, a) {
        let (name, m) = (a.text(0, "a category's name")?, s.running().clone());
        s.things.builder_category(&m, &name).map(|c| Out::Handle(Handle::BuilderCategory(c)))
    }
    /// `category:power("British Infantry", { cost = 4, replace_unit = { "Grenadier", "British Infantry" } })`
    BuilderPower(s, a) {
        let Some(Handle::BuilderCategory(category)) = a.handle(0) else {
            return Err("a category's function is called on it with a colon, as category:power(name, what)".to_string());
        };
        let (name, m) = (a.text(1, "a power's name")?, s.running().clone());
        let made = s.things.builder_power(&m, category, &name, a.value(2));
        made.map(|()| Out::Handle(Handle::BuilderCategory(category)))
    }
    TagLayer(s, a) {
        let tag = a.civilization_tag()?;
        s.things.tag_layer(tag, a.value(1), a.value(2)).map(|()| Out::Handle(Handle::CivilizationTag(tag)))
    }
    TextureLayer(s, a) {
        let m = s.running().clone();
        s.things.everyones_layer(&m, a.value(0), a.value(1)).map(|()| Out::Nil)
    }
    TagRetexture(s, a) {
        let tag = a.civilization_tag()?;
        let done = s.things.tag_retexture(tag, a.value(1), a.value(2), a.value(3));
        done.map(|()| Out::Handle(Handle::CivilizationTag(tag)))
    }
    /// `ee.retexture("Inf02 - Spearman", "textures\\men_egypt", { from = ee.epochs.bronze })`
    Retexture(s, a) { s.things.retexture(a.value(0), a.value(1), a.value(2)).map(|()| Out::Nil) }
    /// `ee.camera_shape { field_of_view = 50 }`
    CameraShape(s, a) {
        let shape = s.things.camera_shape(a.value(0))?;
        let fields = [
            ("field_of_view", shape.field_of_view),
            ("view_distance", shape.view_distance),
            ("fog_start", shape.fog_start),
        ];
        let said: Vec<_> = fields.iter().filter_map(|(name, n)| n.map(|n| format!("{name} {n}"))).collect();
        s.say(&format!("the camera's shape: {}", said.join(", ")));
        Ok(Out::Nil)
    }
    Trait(s, a) {
        let name = a.text(0, "a trait's name")?;
        let m = s.running().clone();
        s.things.add_trait(&m, &name, a.value(1)).map(|()| Out::Nil)
    }
    UpgradeLine(s, a) {
        let folder = s.running().folder.clone();
        let mut said = Vec::new();
        let made = s.things.upgrade_line(a.value(0), a.value(1), a.value(2), &mut said);
        s.log.extend(said.iter().map(|line| format!("{folder}: {line}")));
        made.map(|row| Out::Handle(Handle::Row(row)))
    }
    Text(s, a) {
        let key = a.text(0, "ee.text: a string's key (\"next_graph\")")?;
        let text = a.text(1, "ee.text: a string's text")?;
        let is_new = s.things.strings.find(&key).is_none();
        let cosmetic = s.running().cosmetic;
        let id = s.things.strings.set(&key, &text, cosmetic);
        let id = id.ok_or_else(|| format!("ee.text: no number is left for the new string \"{key}\""))?;
        if is_new {
            s.say(&format!("ee.text: \"{key}\" is a new string ({id}): no string had that key"));
        }
        Ok(Out::Nil)
    }
    ModUse(s, a) {
        let name = a.text(0, "a folder of the mod")?;
        let folder = s.running().directory.clone();
        let found = find_inside(&folder, &name).filter(|p| p.is_dir() && *p != folder);
        let found = found.ok_or_else(|| format!("the mod has no folder \"{name}\""))?;
        let at = s.current;
        if !s.layers[at].contains(&found) {
            let title = format!("{}/{name}", s.running().folder);
            let cosmetic = s.running().cosmetic;
            s.say(&format!("its folder {name} is used too"));
            s.things.strings.read(&found, &title, cosmetic, &mut s.log);
            s.layers[at].push(found);
        }
        Ok(Out::Nil)
    }
}

/// The error for a member that a table of the scripts' does not hold; nil for one to go on past.
fn no_member(s: &mut Session, name: &str, of: &str, not_yet: &[&str]) -> Done<Out> {
    if !not_yet.contains(&name) {
        return Err(format!("there is no {of}.{name}"));
    }
    if !s.skip_unsupported {
        return Err(format!("{of}.{name}: this game does not have it yet"));
    }
    s.say(&format!("SKIPPED {of}.{name}: this game does not have it yet"));
    Ok(Out::Nil)
}

fn row_get(s: &mut Session, row: RowRef, a: &Args) -> Done<Out> {
    Ok(match s.things.get(row, &a.text(1, "a field's name")?)? {
        Got::Nil => Out::Nil,
        Got::Value(v) => Out::Value(v),
        Got::Numbers(list) => Out::Numbers(list),
        Got::Texts(list) => Out::Texts(list),
        Got::Row(row) => Out::Handle(Handle::Row(row)),
        Got::List(field) => Out::Handle(Handle::List(row, field)),
        Got::Method(m) => Out::Method(m),
    })
}

fn place_epoch(s: &mut Session, a: &Args, after: bool) -> Done<Out> {
    let row = a.row()?;
    let Arg::Row(other) = a.value(1) else {
        return Err("an epoch is given as itself, as ee.epochs.bronze".to_string());
    };
    let is_epoch = s.things.get(*other, "next").is_ok();
    if other.kind != row.kind || !is_epoch {
        return Err("an epoch is given as itself, as ee.epochs.bronze".to_string());
    }
    s.things.db.place_epoch(row.serial, other.serial, after).map(|()| Out::Handle(Handle::Row(row)))
}

// ---- functions that call Lua themselves

/// `unit:rows()`: the rows as they stand when the loop reaches each. The step's upvalues: the kind, the next place
/// and the row it gave last (none: nil).
struct Rows;
impl Callback for Rows {
    fn invoke(l: Context<'_>) -> i32 {
        if let Err(message) = answer(l, |_| Args::read(l).kind().map(|_| Out::Nil)) {
            return l.error_msg(message);
        }
        l.push_value(1);
        l.push_integer(0);
        l.push_nil();
        l.push_cclosure(Function::new::<RowsNext>(), 3);
        1
    }
}

struct RowsNext;
impl Callback for RowsNext {
    fn invoke(l: Context<'_>) -> i32 {
        let place = l.to_integer(lua_upvalueindex(2)) as usize;
        let last = (l.type_of(lua_upvalueindex(3)) == LUA_TNUMBER).then(|| l.to_integer(lua_upvalueindex(3)) as u64);
        let mut given = (place, 0);
        let Some(Handle::Kind(kind)) = l.to_handle(lua_upvalueindex(1)).map(Handle::from_words) else { return 0 };
        let row = answer(l, |s| {
            let next = s.things.row_at(kind, place, last.map(Serial))?;
            Ok(next.map_or(Out::Nil, |(place, row)| {
                given = (place, row.serial.0);
                Out::Handle(Handle::Row(row))
            }))
        });
        match row {
            Ok(flat) => {
                l.push_integer(given.0 as i64 + 1);
                l.replace(lua_upvalueindex(2));
                l.push_integer(given.1 as i64);
                l.replace(lua_upvalueindex(3));
                push(l, flat)
            }
            Err(message) => l.error_msg(message),
        }
    }
}

/// The members of a kind and of a list are found by name: the functions, then the metatable's `values` for a list's
/// places.
struct KindGet;
impl Callback for KindGet {
    fn invoke(l: Context<'_>) -> i32 {
        for (name, f) in
            [(c"rows", Function::new::<Rows>()), (c"count", function::<KindCount>()), (c"find", function::<KindFind>())]
        {
            if l.type_of(2) == LUA_TSTRING && l.str_eq(2, name) {
                l.push_cfunction(f);
                return 1;
            }
        }
        l.error_msg(c"a kind has rows(), count() and find(name)")
    }
}

struct ListMember<Get, Append, Remove>(PhantomData<(Get, Append, Remove)>);
impl<Get: Op, Append: Op, Remove: Op> Callback for ListMember<Get, Append, Remove> {
    fn invoke(l: Context<'_>) -> i32 {
        for (name, f) in [(c"append", function::<Append>()), (c"remove", function::<Remove>())] {
            if l.type_of(2) == LUA_TSTRING && l.str_eq(2, name) {
                l.push_cfunction(f);
                return 1;
            }
        }
        Native::<Get>::invoke(l)
    }
}

/// A list of a table's row has `find` too.
struct TableListMember;
impl Callback for TableListMember {
    fn invoke(l: Context<'_>) -> i32 {
        if l.type_of(2) == LUA_TSTRING && l.str_eq(2, c"find") {
            l.push_cfunction(function::<ListFind>());
            return 1;
        }
        ListMember::<ListGet, ListAppend, ListRemove>::invoke(l)
    }
}

/// `ee.log(...)` and `print(...)`: a line of the log, the values with tabs between them.
struct Log;
impl Callback for Log {
    fn invoke(l: Context<'_>) -> i32 {
        let count = l.get_top();
        l.check_stack_msg(count + 2, c"too many values");
        for i in 1..=count {
            l.tolstring_aux(i);
            l.replace(i);
        }
        l.join_tabs(count);
        let line = l.to_bytes(-1).unwrap_or_default();
        l.with_lent_job::<Lent, _>(|job| job.session.borrow_mut().say(&String::from_utf8_lossy(line)));
        0
    }
}

/// `ee.include("units/tank.lua")`: runs another file of the mod, unless it has run.
struct Include;
impl Callback for Include {
    fn invoke(l: Context<'_>) -> i32 {
        let name = l.check_bytes(1);
        run_file(l, name);
        0
    }
}

/// Runs a file of the running mod's folder, unless it has run; an error of the script's when it cannot.
fn run_file(l: Context<'_>, name: &[u8]) {
    let mut chunk = c"";
    let source = answer(l, |s| {
        s.first_run_only()?;
        let name = String::from_utf8_lossy(name).replace('\\', "/");
        if !s.files_ran.insert(name.to_ascii_lowercase()) {
            return Ok(Out::Nil);
        }
        let text = s.source(&name);
        chunk = raised(l, &format!("@{}/{name}", s.running().folder));
        text.map(|t| Out::Value(Value::Text(t))).ok_or_else(|| format!("the mod has no file \"{name}\""))
    });
    match source {
        Ok(Flat::Text(source)) => {
            let source = source.strip_prefix(b"\xef\xbb\xbf").unwrap_or(source);
            if l.load_buffer_text(source, chunk) != LUA_OK {
                l.error();
            }
            l.call(0, 0);
        }
        Ok(_) => {}
        Err(message) => {
            l.error_msg(message);
        }
    }
}

struct Budget;
impl Callback for Budget {
    fn invoke(l: Context<'_>) -> i32 {
        Budget::charge(l, HOOK_STEP as u64);
        0
    }
}
impl ee_lua::limits::Meter for Budget {
    fn charge(l: Context<'_>, instructions: u64) {
        let over = l.with_lent_job::<Lent, _>(|job| {
            let mut s = job.session.borrow_mut();
            s.instructions += instructions;
            s.instructions > if s.cause.is_some() { HANDLER_LIMIT } else { INSTRUCTION_LIMIT }
        });
        if over {
            // (at every instruction from here on, so that no pcall of the script's goes on after it)
            l.set_hook(Some(Hook::new::<Budget>()), LUA_MASKCOUNT, 1);
            l.error_msg(c"the mod's script does not end: it was stopped");
        }
    }
}

struct Sort;
impl Callback for Sort {
    fn invoke(l: Context<'_>) -> i32 {
        ee_lua::sort::table_sort(l)
    }
}

// ---- the state

fn set_function(l: Context<'_>, name: &CStr, f: Function) {
    l.push_cfunction(f);
    l.set_field(-2, name);
}

fn set_nil(l: Context<'_>, name: &CStr) {
    l.push_nil();
    l.set_field(-2, name);
}

/// The state a mod's scripts run in: the libraries they may have, `ee` and the kinds' words.
fn set_up(l: Context<'_>) {
    for (name, open) in [
        (c"_G", Function::BASE),
        (c"table", Function::TABLE),
        (c"string", Function::STRING),
        (c"math", Function::MATH),
        (c"utf8", Function::UTF8),
    ] {
        l.requiref(name, open, true);
        l.pop(1);
    }
    let call = c"__call";
    let (get, set) = (c"__index", c"__newindex");
    let metatables: [(&CStr, &[(&CStr, Function)]); 11] = [
        (c"ee.kind", &[(call, function::<KindCall>()), (get, Function::new::<KindGet>())]),
        (
            c"ee.unmade",
            &[(call, function::<UnmadeCall>()), (get, function::<UnmadeUse>()), (set, function::<UnmadeUse>())],
        ),
        (c"ee.row", &[(call, function::<RowCall>()), (get, function::<RowGet>()), (set, function::<RowSet>())]),
        (
            c"ee.list",
            &[
                (get, Function::new::<TableListMember>()),
                (set, function::<ListSet>()),
                (c"__len", function::<ListLen>()),
            ],
        ),
        (
            c"ee.rule",
            &[
                (call, function::<RuleCall>()),
                (get, Function::new::<ListMember<RuleGet, RuleAppend, RuleRemove>>()),
                (set, function::<RuleSet>()),
                (c"__len", function::<RuleLen>()),
            ],
        ),
        (c"ee.civilization", &[(c"tag", function::<CivilizationTagged>())]),
        (
            c"ee.civilization_tag",
            &[
                (c"replace_unit", function::<TagReplaceUnit>()),
                (c"look_of", function::<TagLookOf>()),
                (c"texture_layer", function::<TagLayer>()),
                (c"retexture", function::<TagRetexture>()),
            ],
        ),
        (c"ee.builder_category", &[(c"power", function::<BuilderPower>())]),
        (c"ee.player", &[(get, ops::PLAYER_GET)]),
        (c"ee.properties", &[(call, ops::DECLARE), (get, ops::PROPERTIES_GET), (set, ops::PROPERTIES_SET)]),
        (c"ee.property_owner", &[(get, ops::PROPERTY_GET), (set, ops::PROPERTY_SET)]),
    ];
    for (name, functions) in metatables {
        l.new_table();
        for (key, f) in functions {
            set_function(l, key, *f);
        }
        // (a handle whose functions are its metatable's own)
        if matches!(name.to_bytes(), b"ee.civilization" | b"ee.civilization_tag" | b"ee.builder_category") {
            l.push_value(-1);
            l.set_field(-2, get);
        }
        l.push_boolean(false);
        l.set_field(-2, c"__metatable");
        l.set_field(LUA_REGISTRYINDEX, name);
    }

    l.push_global_table();
    for name in [c"dofile", c"loadfile", c"load", c"collectgarbage"] {
        set_nil(l, name);
    }
    set_function(l, c"print", Function::new::<Log>());
    l.get_field(-1, c"math");
    set_nil(l, c"random");
    set_nil(l, c"randomseed");
    for (name, f) in ops::MATH {
        set_function(l, name, f);
    }
    l.pop(1);
    l.get_field(-1, c"table");
    set_function(l, c"sort", Function::new::<Sort>());
    l.pop(1);
    ee_lua::limits::limit_library::<Budget>(l);
    for (i, kind) in KINDS.iter().enumerate() {
        l.push_bytes(kind.word.as_bytes());
        push_handle(l, Handle::Kind(KindId(i)));
        l.raw_set(-3);
    }

    l.new_table();
    set_function(l, c"log", Function::new::<Log>());
    set_function(l, c"include", Function::new::<Include>());
    set_function(l, c"text", function::<Text>());
    set_function(l, c"setting", function::<Setting>());
    set_function(l, c"upgrade_line", function::<UpgradeLine>());
    set_function(l, c"civilization", function::<Civilization>());
    set_function(l, c"has_civilization", function::<HasCivilization>());
    set_function(l, c"add_civilization", function::<AddCivilization>());
    set_function(l, c"leave_out_maps", function::<LeaveOutMaps>());
    set_function(l, c"map_size", function::<MapSize>());
    push_handle(l, Handle::Rule(0));
    l.set_field(-2, c"rules");
    set_function(l, c"civilization_tag", function::<CivilizationTag>());
    set_function(l, c"trait", function::<Trait>());
    set_function(l, c"texture_layer", function::<TextureLayer>());
    set_function(l, c"retexture", function::<Retexture>());
    set_function(l, c"camera_shape", function::<CameraShape>());
    set_function(l, c"on", ops::ON);
    set_function(l, c"command", ops::COMMAND);
    set_function(l, c"player", ops::PLAYER);
    l.new_table();
    for of in PropertyOf::ALL {
        l.push_bytes(of.word().as_bytes());
        push_handle(l, Handle::Properties(of));
        l.raw_set(-3);
    }
    l.set_field(-2, c"properties");
    l.new_table();
    l.new_table();
    set_function(l, get, ops::GAME_GET);
    l.set_metatable(-2);
    l.set_field(-2, c"game");
    l.new_table();
    for (key, part) in [(c"id", 0), (c"name", 1), (c"version", 2), (c"folder", 3)] {
        let text = answer(l, |s| {
            let m = s.running();
            let text = [&m.id, &m.name, &m.version, &m.folder][part].clone();
            Ok(Out::Value(Value::Text(text.into_bytes())))
        });
        push(l, text.unwrap_or(Flat::Nil));
        l.set_field(-2, key);
    }
    set_function(l, c"use", function::<ModUse>());
    l.set_field(-2, c"mod");
    l.new_table();
    set_function(l, c"get", machine::STORE_GET);
    set_function(l, c"set", machine::STORE_SET);
    l.set_field(-2, c"store");
    l.new_table();
    set_function(l, c"statistics", machine::SOUND_STATISTICS);
    l.set_field(-2, c"sound");
    l.new_table();
    for (name, f) in crate::ui::ops::FUNCTIONS.into_iter().chain(editor::FUNCTIONS) {
        set_function(l, name, f);
    }
    l.new_table();
    set_function(l, get, Function::new::<Member<NoScreenMember>>());
    l.set_metatable(-2);
    l.set_field(-2, c"ui");
    l.new_table();
    set_function(l, c"active", function::<ModsActive>());
    l.set_field(-2, c"mods");
    editor::set_up_actions(l);
    l.new_table();
    set_function(l, c"category", function::<CivBuilderCategory>());
    l.set_field(-2, c"civ_builder");
    l.new_table();
    set_function(l, c"add", function::<EpochAdd>());
    l.new_table();
    set_function(l, get, function::<EpochFind>());
    l.set_metatable(-2);
    l.set_field(-2, c"epochs");
    l.new_table();
    set_function(l, get, Function::new::<Member<NoMember>>());
    l.set_metatable(-2);
    l.set_field(-2, c"ee");

    // a word written wrong is an error, never a nil that a block drops without a word
    l.new_table();
    set_function(l, get, function::<NoGlobal>());
    l.set_metatable(-2);
    l.pop(1);
}

/// `ee.<name>` that `ee` does not hold: an error, or a value that takes every use and does nothing.
struct Member<Missing>(PhantomData<Missing>);
impl<Missing: Op> Callback for Member<Missing> {
    fn invoke(l: Context<'_>) -> i32 {
        const NOTHING: &[u8] = b"local s, set = {}, ...
            return set(s, { __index = function() return s end, __call = function() return s end,
                            __newindex = function() end })";
        if let Err(message) = answer(l, |s| Missing::run(s, &Args::read(l))) {
            return l.error_msg(message);
        }
        if l.load_buffer_text(NOTHING, c"=ee") != LUA_OK {
            return l.error();
        }
        l.push_global_table();
        l.get_field(-1, c"setmetatable");
        l.insert(-2);
        l.pop(1);
        l.call(1, 1);
        1
    }
}

/// The mod's Lua files, in one order on every machine. The Data and Config folders hold the game's kind of files.
fn scripts(folder: &Path) -> Vec<String> {
    fn walk(folder: &Path, inside: &str, files: &mut Vec<String>) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let lower = name.to_ascii_lowercase();
            if name.starts_with('.') || (inside.is_empty() && matches!(lower.as_str(), "data" | "config")) {
                continue;
            }
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{inside}{name}/"), files);
            } else if lower.ends_with(".lua") {
                files.push(format!("{inside}{name}"));
            }
        }
    }
    let mut files = Vec::new();
    walk(folder, "", &mut files);
    files.sort_by_key(|f| f.to_ascii_lowercase());
    files
}

/// (in the protected call) sets the state up and runs the mod's main.lua, or every Lua file of it when it has none.
struct RunAll;
impl Callback for RunAll {
    fn invoke(l: Context<'_>) -> i32 {
        set_up(l);
        let files = l.with_lent_job::<Lent, _>(|job| {
            let files = job.session.borrow().first_files();
            l.copy_bytes(files.join("\n").as_bytes())
        });
        for name in files.split(|&b| b == b'\n').filter(|name| !name.is_empty()) {
            run_file(l, name);
        }
        freeze(l);
        0
    }
}

/// Closes the globals once the scripts have run: the handlers read them, and a name that one of them sets is an error.
/// What a global held would be in no saved game.
fn freeze(l: Context<'_>) {
    l.push_global_table();
    l.new_table();
    l.push_nil();
    while l.next(-3) {
        l.push_value(-2);
        l.push_value(-2);
        l.raw_set(-5);
        l.pop(1);
        // (a name that is there may be taken out on the way)
        l.push_value(-1);
        l.push_nil();
        l.raw_set(-5);
    }
    // the hidden table takes the globals' metatable, and the globals read through it
    if l.get_metatable(-2) {
        l.set_metatable(-2);
    }
    l.new_table();
    l.insert(-2);
    l.set_field(-2, c"__index");
    set_function(l, c"__newindex", function::<FrozenGlobal>());
    l.push_boolean(false);
    l.set_field(-2, c"__metatable");
    l.set_metatable(-2);
    l.pop(1);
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
