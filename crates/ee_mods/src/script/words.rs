//! The words that a script may use, each an operation.

use super::*;

/// Defines a script's function: its operation over the session and the arguments.
macro_rules! ops {
    ($declares:literal; $($(#[$doc:meta])* $name:ident($s:ident, $a:ident) $body:block)*) => {
        $(
            $(#[$doc])*
            pub(super) struct $name;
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
pub(super) struct KindGet;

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

pub(super) struct ListMember<Get, Append, Remove>(PhantomData<(Get, Append, Remove)>);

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
pub(super) struct TableListMember;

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
pub(super) struct Log;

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
pub(super) struct Include;

impl Callback for Include {
    fn invoke(l: Context<'_>) -> i32 {
        let name = l.check_bytes(1);
        run_file(l, name);
        0
    }
}
