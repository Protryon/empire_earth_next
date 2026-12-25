//! Values between Lua and the mods' things: arguments, results and the errors that Lua raises.

use super::*;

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

    pub(super) fn from_words([a, b]: [u64; 2]) -> Handle {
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

pub(crate) struct Args(pub(super) Vec<(Option<Handle>, Arg)>);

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

    pub(super) fn row(&self) -> Done<RowRef> {
        match self.handle(0) {
            Some(Handle::Row(row)) => Ok(row),
            _ => Err("a function of a thing is called on it with a colon, as thing:name()".to_string()),
        }
    }

    pub(super) fn kind(&self) -> Done<KindId> {
        match self.handle(0) {
            Some(Handle::Kind(kind)) => Ok(kind),
            _ => Err("a function of a kind is called on it with a colon, as unit:rows()".to_string()),
        }
    }

    pub(super) fn list(&self) -> Done<(RowRef, FieldId)> {
        match self.handle(0) {
            Some(Handle::List(row, field)) => Ok((row, field)),
            _ => Err("a function of a list is called on it with a colon, as list:append(value)".to_string()),
        }
    }

    pub(super) fn rule(&self, s: &Session) -> Done<RulePath> {
        match self.handle(0) {
            Some(Handle::Rule(at)) => Ok(s.rule_paths[at].clone()),
            _ => Err("a function of a rules' list is called on it with a colon, as list:append(value)".to_string()),
        }
    }

    pub(super) fn civilization_tag(&self) -> Done<TagTrait> {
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
pub(super) fn raised<'a>(l: Context<'a>, message: &str) -> &'a CStr {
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

pub(super) fn push(l: Context<'_>, flat: Flat<'_>) -> i32 {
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
