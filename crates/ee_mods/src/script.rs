//! A mod's scripts: the Lua state they run in, the global `ee` and the kinds' words, over `things`.
//!
//! What a script leaves in the tables must be the same on every player's machine, so the state is fixed where Lua is
//! not: the string hash seed, `table.sort`'s pivots, no `math.random`. A script has no files, no clock and no way to
//! load other code than its mod's own files.
//!
//! Lua raises errors with longjmp: a function that Lua calls holds no value with a destructor when it raises. Each
//! operation therefore runs to its end in `Op::run` over owned values, and only its result, copied into the state's
//! arena, crosses back (`answer`).

use crate::civilizations::{Premade, TagTrait};
use crate::kinds::{KindId, KINDS};
use crate::manifest::{find_file, find_inside, Mod, OptionKind, AOC};
use crate::table::{FieldId, Serial, Value};
use crate::things::{Arg, Done, Got, Key, Method, RowRef, Things};
use ee_lua::{
    lua_upvalueindex, Callback, Context, Function, Hook, Vm, LUA_MASKCOUNT, LUA_OK, LUA_REGISTRYINDEX, LUA_TBOOLEAN,
    LUA_TFUNCTION, LUA_TNIL, LUA_TNUMBER, LUA_TSTRING, LUA_TTABLE, LUA_TUSERDATA,
};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ffi::{CStr, CString};
use std::fs;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

/// The string hash seed of every state: `pairs` walks a table in the same order in every run.
const HASH_SEED: u32 = 0x5eed_5eed;
const MEMORY_LIMIT: usize = 256 << 20;
const HOOK_STEP: i32 = 10_000;
/// How many instructions a mod's scripts may take: a second or two.
const INSTRUCTION_LIMIT: u64 = 200_000_000;
const MAIN_SCRIPT: &str = "main.lua";

/// What OpenEE64 has in `ee` and this game has not.
const NOT_YET: &[&str] = &[
    "camera_shape",
    "civ_builder",
    "command",
    "editor_actions",
    "game",
    "machine",
    "map_size",
    "net",
    "on",
    "player",
    "properties",
    "retexture",
    "sound",
    "store",
    "texture_layer",
    "ui",
];

/// What the scripts of a run of mods share.
pub struct Session {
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
    files_ran: BTreeSet<String>,
    /// The names of things that were named and are not there.
    unmade: Vec<String>,
    instructions: u64,
}

impl Session {
    pub fn new(things: Things, mods: Vec<Mod>, skip_unsupported: bool) -> Session {
        Session {
            things,
            layers: vec![Vec::new(); mods.len()],
            mods,
            current: 0,
            ran: Vec::new(),
            log: Vec::new(),
            skip_unsupported,
            files_ran: BTreeSet::new(),
            unmade: Vec::new(),
            instructions: 0,
        }
    }

    fn running(&self) -> &Mod {
        &self.mods[self.current]
    }

    fn say(&mut self, line: &str) {
        let line = format!("{}: {line}", self.running().folder);
        self.log.push(line);
    }
}

type Job = RefCell<Session>;

// ---- values across the border

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handle {
    Kind(KindId),
    /// A name its table has no thing of, ready for a block that makes it.
    Unmade(KindId, usize),
    Row(RowRef),
    /// A field of several values.
    List(RowRef, FieldId),
    Civilization(Premade),
    CivilizationTag(TagTrait),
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
        }
    }

    fn from_words([a, b]: [u64; 2]) -> Handle {
        let kind = KindId((a >> 8) as usize & 0xff_ffff);
        let row = RowRef { kind, serial: Serial(b) };
        match a & 0xff {
            0 => Handle::Kind(kind),
            1 => Handle::Unmade(kind, b as usize),
            2 => Handle::Row(row),
            3 => Handle::List(row, FieldId((a >> 32) as usize)),
            4 => Handle::Civilization(Premade(b as usize)),
            _ => Handle::CivilizationTag(TagTrait(b as usize)),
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
        }
    }
}

enum Out {
    Nil,
    Bool(bool),
    Whole(i64),
    Value(Value),
    Numbers(Vec<i64>),
    Handle(Handle),
    Method(Method),
}

/// `Out` with its bytes in the state's arena: nothing left to drop.
#[derive(Clone, Copy)]
enum Flat<'a> {
    Nil,
    Bool(bool),
    Whole(i64),
    Number(f64),
    Text(&'a [u8]),
    Numbers(&'a [u8]),
    Handle(Handle),
    Method(Method),
}

struct Args(Vec<(Option<Handle>, Arg)>);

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
    fn read(l: Context<'_>) -> Args {
        Args(
            (1..=l.get_top())
                .map(|i| (l.to_handle(i).map(Handle::from_words), read_arg(l, i, DEEPEST_TABLE)))
                .collect(),
        )
    }

    fn value(&self, at: usize) -> &Arg {
        self.0.get(at).map_or(&Arg::Nil, |(_, v)| v)
    }

    fn handle(&self, at: usize) -> Option<Handle> {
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

    fn civilization_tag(&self) -> Done<TagTrait> {
        match self.handle(0) {
            Some(Handle::CivilizationTag(tag)) => Ok(tag),
            _ => Err("a tag's function is called on it with a colon, as tag:replace_unit(old, new)".to_string()),
        }
    }

    fn text(&self, at: usize, what: &str) -> Done<String> {
        self.value(at).text().ok_or_else(|| format!("{what} is a text"))
    }

    fn number(&self, at: usize, what: &str) -> Done<f64> {
        if let Arg::Number(n) = self.value(at) {
            Ok(*n)
        } else {
            Err(format!("{what} is a number"))
        }
    }

    fn whole(&self, at: usize, what: &str) -> Done<i64> {
        self.number(at, what)
            .ok()
            .filter(|n| n.trunc() == *n)
            .map(|n| n as i64)
            .ok_or(format!("{what} is a whole number"))
    }
}

/// What a function of a script does, apart from Lua.
trait Op {
    fn run(s: &mut Session, args: &Args) -> Done<Out>;
}

struct Native<T>(PhantomData<T>);

impl<T: Op> Callback for Native<T> {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(16, c"too many values");
        let out = answer(l, |s| T::run(s, &Args::read(l)));
        match out {
            Ok(flat) => push(l, flat),
            Err(message) => l.error_msg(message),
        }
    }
}

/// An error's text for Lua: in the state's arena, up to a NUL.
fn raised<'a>(l: Context<'a>, message: &str) -> &'a CStr {
    let mut bytes: Vec<u8> = message.bytes().filter(|&b| b != 0).collect();
    bytes.push(0);
    CStr::from_bytes_until_nul(l.copy_bytes(&bytes)).unwrap_or_default()
}

/// Runs an operation on the session; its result or its error's text is in the state's arena.
fn answer<'a>(l: Context<'a>, run: impl FnOnce(&mut Session) -> Done<Out>) -> Result<Flat<'a>, &'a CStr> {
    match l.with_job_data::<Job, _>(|job| run(&mut job.borrow_mut())) {
        Ok(out) => Ok(match out {
            Out::Nil => Flat::Nil,
            Out::Bool(b) => Flat::Bool(b),
            Out::Whole(n) => Flat::Whole(n),
            Out::Value(Value::Number(n)) => Flat::Number(n),
            Out::Value(Value::Text(t)) => Flat::Text(l.copy_bytes(&t)),
            Out::Numbers(list) => {
                Flat::Numbers(l.copy_bytes(&list.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>()))
            }
            Out::Handle(h) => Flat::Handle(h),
            Out::Method(m) => Flat::Method(m),
        }),
        Err(message) => Err(raised(l, &message)),
    }
}

fn push_handle(l: Context<'_>, handle: Handle) {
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
        Flat::Text(t) => l.push_bytes(t),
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

const fn function<T: Op>() -> Function {
    Function::new::<Native<T>>()
}

/// Defines a script's function: its operation over the session and the arguments.
macro_rules! ops {
    ($($(#[$doc:meta])* $name:ident($s:ident, $a:ident) $body:block)*) => {
        $(
            $(#[$doc])*
            struct $name;
            impl Op for $name {
                fn run($s: &mut Session, $a: &Args) -> Done<Out> $body
            }
        )*
    };
}

ops! {
    // ---- a kind

    /// `unit "Battleship"`
    KindCall(s, a) {
        let kind = a.kind()?;
        let word = kind.get().word;
        let name = a.value(1).text().ok_or_else(|| format!("a {word} is named by its name: {word} \"Name\""))?;
        if let Some(row) = s.things.find(kind, &name)? {
            return Ok(Out::Handle(Handle::Row(row)));
        }
        s.unmade.push(name);
        Ok(Out::Handle(Handle::Unmade(kind, s.unmade.len() - 1)))
    }
    KindFind(s, a) {
        let found = s.things.find(a.kind()?, &a.text(1, "a thing's name")?)?;
        Ok(found.map_or(Out::Nil, |row| Out::Handle(Handle::Row(row))))
    }
    KindCount(s, a) { Ok(Out::Whole(s.things.table(a.kind()?)?.rows.len() as i64)) }

    // ---- a name that is not there

    /// `unit "Space Fighter" { based_on = ... }`
    UnmadeCall(s, a) {
        let Some(Handle::Unmade(kind, name)) = a.handle(0) else { return Err("not a thing".to_string()) };
        let name = s.unmade[name].clone();
        s.things.make(kind, &name, a.value(1)).map(|row| Out::Handle(Handle::Row(row)))
    }
    UnmadeUse(s, a) {
        let Some(Handle::Unmade(kind, name)) = a.handle(0) else { return Err("not a thing".to_string()) };
        // (made since it was named)
        match (s.things.find(kind, &s.unmade[name])?, a.0.len()) {
            (Some(row), 2) => row_get(s, row, a),
            (Some(row), _) => s.things.set(row, &a.text(1, "a field's name")?, a.value(2)).map(|()| Out::Nil),
            (None, _) => Err(format!("there is no {} \"{}\"", kind.get().word, s.unmade[name])),
        }
    }

    // ---- a thing

    RowCall(s, a) {
        let row = a.row()?;
        s.things.change(row, a.value(1)).map(|()| Out::Handle(Handle::Row(row)))
    }
    RowGet(s, a) { row_get(s, a.row()?, a) }
    RowSet(s, a) { s.things.set(a.row()?, &a.text(1, "a field's name")?, a.value(2)).map(|()| Out::Nil) }
    RowName(s, a) { s.things.row_name(a.row()?).map(|name| Out::Value(Value::Text(name.into_bytes()))) }
    RowIndex(s, a) { s.things.row_index(a.row()?).map(|at| Out::Whole(at as i64)) }
    RowRemove(s, a) { s.things.remove(a.row()?).map(|()| Out::Nil) }

    // ---- a field of several values

    ListGet(s, a) {
        let (row, field) = a.list()?;
        s.things.list_get(row, field, a.whole(1, "a value's place")?).map(Out::Value)
    }
    ListSet(s, a) {
        let (row, field) = a.list()?;
        s.things.list_set(row, field, a.whole(1, "a value's place")?, a.value(2)).map(|()| Out::Nil)
    }
    ListLen(s, a) {
        let (row, field) = a.list()?;
        s.things.list_len(row, field).map(|n| Out::Whole(n as i64))
    }
    ListAppend(s, a) {
        let (row, field) = a.list()?;
        s.things.list_change(row, field, a.number(1, "a list's value")?, true).map(|()| Out::Nil)
    }
    ListRemove(s, a) {
        let (row, field) = a.list()?;
        s.things.list_change(row, field, a.number(1, "a list's value")?, false).map(|()| Out::Nil)
    }

    // ---- epochs

    EpochFind(s, a) {
        s.things.find_epoch(&a.text(1, "an epoch's name")?).map(|row| Out::Handle(Handle::Row(row)))
    }
    EpochAdd(s, a) {
        let (name, title) = (a.text(0, "an epoch's internal name")?, a.text(1, "an epoch's title")?);
        s.things.add_epoch(&name, &title, a.value(2)).map(|row| Out::Handle(Handle::Row(row)))
    }
    EpochAfter(s, a) { place_epoch(s, a, true) }
    EpochBefore(s, a) { place_epoch(s, a, false) }
    EpochRemove(s, a) { s.things.db.unlink_epoch(a.row()?.serial).map(|()| Out::Nil) }

    // ---- civilizations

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
    Trait(s, a) {
        let name = a.text(0, "a trait's name")?;
        let m = s.running().clone();
        s.things.add_trait(&m, &name, a.value(1)).map(|()| Out::Nil)
    }

    // ---- ee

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
    Setting(s, a) {
        let key = a.text(0, "a setting's key")?;
        let option = s.running().option(&key).filter(|o| !matches!(o.kind, OptionKind::Header { .. }));
        let option = option.ok_or_else(|| format!("the mod's config.ini has no setting \"{key}\""))?;
        if !option.startup {
            return Err(format!(
                "the setting \"{key}\" is read while the data loads: give it Startup = 1 in config.ini"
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
        Ok(Out::Bool(id.eq_ignore_ascii_case(AOC) || s.ran.iter().any(|m| m.eq_ignore_ascii_case(&id))))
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
    /// `ee.<name>` that `ee` does not hold.
    NoMember(s, a) {
        let name = a.text(1, "a member of ee")?;
        if !NOT_YET.contains(&name.as_str()) {
            return Err(format!("there is no ee.{name}"));
        }
        if !s.skip_unsupported {
            return Err(format!("ee.{name}: this game does not have it yet"));
        }
        s.say(&format!("SKIPPED ee.{name}: this game does not have it yet"));
        Ok(Out::Nil)
    }
    NoGlobal(_s, a) {
        Err(match a.value(1).text() {
            Some(name) => format!("{name}: there is no such name (no global, no kind, nothing the script set)"),
            None => "a global that the script has not set".to_string(),
        })
    }
}

fn row_get(s: &mut Session, row: RowRef, a: &Args) -> Done<Out> {
    Ok(match s.things.get(row, &a.text(1, "a field's name")?)? {
        Got::Nil => Out::Nil,
        Got::Value(v) => Out::Value(v),
        Got::Numbers(list) => Out::Numbers(list),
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

/// `unit:rows()`: the rows as they stand when the loop reaches each. The step's upvalues: the kind, the next place.
struct Rows;
impl Callback for Rows {
    fn invoke(l: Context<'_>) -> i32 {
        if let Err(message) = answer(l, |_| Args::read(l).kind().map(|_| Out::Nil)) {
            return l.error_msg(message);
        }
        l.push_value(1);
        l.push_integer(0);
        l.push_cclosure(Function::new::<RowsNext>(), 2);
        1
    }
}

struct RowsNext;
impl Callback for RowsNext {
    fn invoke(l: Context<'_>) -> i32 {
        let place = l.to_integer(lua_upvalueindex(2));
        let Some(Handle::Kind(kind)) = l.to_handle(lua_upvalueindex(1)).map(Handle::from_words) else { return 0 };
        let row = answer(l, |s| {
            Ok(s.things.row_at(kind, place as usize)?.map_or(Out::Nil, |row| Out::Handle(Handle::Row(row))))
        });
        match row {
            Ok(flat) => {
                l.push_integer(place + 1);
                l.replace(lua_upvalueindex(2));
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

struct ListMember;
impl Callback for ListMember {
    fn invoke(l: Context<'_>) -> i32 {
        for (name, f) in [(c"append", function::<ListAppend>()), (c"remove", function::<ListRemove>())] {
            if l.type_of(2) == LUA_TSTRING && l.str_eq(2, name) {
                l.push_cfunction(f);
                return 1;
            }
        }
        Native::<ListGet>::invoke(l)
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
        l.with_job_data::<Job, _>(|job| job.borrow_mut().say(&String::from_utf8_lossy(line)));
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
        let name = String::from_utf8_lossy(name).replace('\\', "/");
        if !s.files_ran.insert(name.to_ascii_lowercase()) {
            return Ok(Out::Nil);
        }
        let text = find_file(&s.running().directory, &name).and_then(|p| fs::read(p).ok());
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
        let over = l.with_job_data::<Job, _>(|job| {
            let mut s = job.borrow_mut();
            s.instructions += HOOK_STEP as u64;
            s.instructions > INSTRUCTION_LIMIT
        });
        if over {
            // (at every instruction from here on, so that no pcall of the script's goes on after it)
            l.set_hook(Some(Hook::new::<Budget>()), LUA_MASKCOUNT, 1);
            l.error_msg(c"the mod's scripts do not end: they were stopped");
        }
        0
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
    let metatables: [(&CStr, &[(&CStr, Function)]); 6] = [
        (c"ee.kind", &[(call, function::<KindCall>()), (get, Function::new::<KindGet>())]),
        (
            c"ee.unmade",
            &[(call, function::<UnmadeCall>()), (get, function::<UnmadeUse>()), (set, function::<UnmadeUse>())],
        ),
        (c"ee.row", &[(call, function::<RowCall>()), (get, function::<RowGet>()), (set, function::<RowSet>())]),
        (
            c"ee.list",
            &[(get, Function::new::<ListMember>()), (set, function::<ListSet>()), (c"__len", function::<ListLen>())],
        ),
        (c"ee.civilization", &[(c"tag", function::<CivilizationTagged>())]),
        (
            c"ee.civilization_tag",
            &[(c"replace_unit", function::<TagReplaceUnit>()), (c"look_of", function::<TagLookOf>())],
        ),
    ];
    for (name, functions) in metatables {
        l.new_table();
        for (key, f) in functions {
            set_function(l, key, *f);
        }
        // (a handle whose functions are its metatable's own)
        if matches!(name.to_bytes(), b"ee.civilization" | b"ee.civilization_tag") {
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
    l.pop(1);
    l.get_field(-1, c"table");
    set_function(l, c"sort", Function::new::<Sort>());
    l.pop(1);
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
    set_function(l, c"civilization_tag", function::<CivilizationTag>());
    set_function(l, c"trait", function::<Trait>());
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
    set_function(l, c"active", function::<ModsActive>());
    l.set_field(-2, c"mods");
    l.new_table();
    set_function(l, c"add", function::<EpochAdd>());
    l.new_table();
    set_function(l, get, function::<EpochFind>());
    l.set_metatable(-2);
    l.set_field(-2, c"epochs");
    l.new_table();
    set_function(l, get, Function::new::<Member>());
    l.set_metatable(-2);
    l.set_field(-2, c"ee");

    // a word written wrong is an error, never a nil that a block drops without a word
    l.new_table();
    set_function(l, get, function::<NoGlobal>());
    l.set_metatable(-2);
    l.pop(1);
}

/// `ee.<name>` that `ee` does not hold: an error, or a value that takes every use and does nothing.
struct Member;
impl Callback for Member {
    fn invoke(l: Context<'_>) -> i32 {
        const NOTHING: &[u8] = b"local s, set = {}, ...
            return set(s, { __index = function() return s end, __call = function() return s end,
                            __newindex = function() end })";
        if let Err(message) = answer(l, |s| NoMember::run(s, &Args::read(l))) {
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
        let files = l.with_job_data::<Job, _>(|job| {
            let s = job.borrow();
            let folder = &s.running().directory;
            let files =
                if find_file(folder, MAIN_SCRIPT).is_some() { vec![MAIN_SCRIPT.to_string()] } else { scripts(folder) };
            l.copy_bytes(files.join("\n").as_bytes())
        });
        for name in files.split(|&b| b == b'\n').filter(|name| !name.is_empty()) {
            run_file(l, name);
        }
        0
    }
}

/// Runs the scripts of the mod `current` -> the error that stopped them.
pub fn run(session: Session) -> (Session, Result<(), String>) {
    let mut session = session;
    session.files_ran.clear();
    session.unmade.clear();
    session.instructions = 0;
    let job: Job = RefCell::new(session);
    let mut vm = Vm::new((), MEMORY_LIMIT, HASH_SEED);
    if !vm.is_open() {
        return (job.into_inner(), Err("no memory for its scripts".to_string()));
    }
    vm.start_job();
    let l = vm.context();
    l.set_hook(Some(Hook::new::<Budget>()), LUA_MASKCOUNT, HOOK_STEP);
    l.push_cfunction(Function::new::<RunAll>());
    let result = if vm.pcall_with(&job, 0, 0, 0) == LUA_OK {
        Ok(())
    } else {
        let message = (l.type_of(-1) == LUA_TSTRING).then(|| l.to_cstr(-1)).flatten().map(CString::from);
        Err(message.map_or_else(|| "its script failed".to_string(), |m| m.to_string_lossy().into_owned()))
    };
    vm.close();
    (job.into_inner(), result)
}
