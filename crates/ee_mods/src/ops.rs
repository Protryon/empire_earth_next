//! What the scripts do with the running game: `ee.on`, `ee.player`, `ee.properties`, `ee.game`. The rules are
//! OpenEE64's.
//!
//! An operation that asks the game holds no borrow of the session: a change of the game's calls the handlers again.

use crate::civilizations::layer_name;
use crate::database::UNITS;
use crate::game::{Change, PlayerNumber, Resource};
use crate::handlers::{CommandHandler, Event, Handler};
use crate::kinds::{KindId, KINDS};
use crate::script::{answer, answer_job, give, like, Args, Cause, GameCall, Handle, Job, Out, Session};
use crate::table::Value;
use crate::things::{Arg, Done, Key};
use ee_data::mod_commands;
use ee_data::mod_events::{Property, PropertyOf, ScriptValue, ViewEvent};
use ee_data::traits::LayerChoice;
use ee_lua::{
    Callback, Context, Function, LUA_TBOOLEAN, LUA_TFUNCTION, LUA_TNIL, LUA_TNUMBER, LUA_TSTRING, LUA_TTABLE,
};

pub const ON: Function = Function::new::<On>();
pub const COMMAND: Function = Function::new::<Command>();
pub const PLAYER: Function = Function::new::<InGame<Player>>();
pub const PLAYER_GET: Function = Function::new::<InGame<PlayerGet>>();
pub const GAME_GET: Function = Function::new::<InGame<GameGet>>();
pub const DECLARE: Function = Function::new::<Declare>();
pub const PROPERTIES_GET: Function = Function::new::<InGame<PropertiesGet>>();
pub const PROPERTIES_SET: Function = Function::new::<SetProperty>();
pub const PROPERTY_GET: Function = Function::new::<InGame<PropertyGet>>();
pub const PROPERTY_SET: Function = Function::new::<SetProperty>();

/// The events of OpenEE64's that this game does not have: most are the scenario editor's.
const NOT_YET: &[&str] = &[
    "can_buy_civ_attribute",
    "editor_action",
    "editor_can_place",
    "editor_create_map",
    "editor_elevation_closed",
    "editor_elevation_made",
    "editor_game_page_closed",
    "editor_game_page_loaded",
    "editor_game_page_made",
    "editor_game_page_saved",
    "editor_made",
    "editor_map_closed",
    "editor_map_made",
    "editor_paint_tile",
    "editor_right_drag",
    "editor_terrain_closed",
    "editor_terrain_made",
    "editor_unit_listed",
    "editor_units_closed",
    "editor_units_made",
    "editor_units_update",
    "unit_limit_step",
];

/// `ee.on("unit_placed", function(unit) ... end)`
struct On;
impl Callback for On {
    fn invoke(l: Context<'_>) -> i32 {
        let is_function = l.get_top() >= 2 && l.type_of(2) == LUA_TFUNCTION;
        let event = answer(l, |s| {
            s.first_run_only()?;
            let name = Args::read(l).text(0, "ee.on: an event's name")?;
            if !is_function {
                return Err(format!("ee.on(\"{name}\"): the handler is a function"));
            }
            if let Some(event) = Event::find(&name) {
                if matches!(event, Event::Game(e) if e.is_question()) && s.running().cosmetic {
                    return Err(format!(
                        "ee.on(\"{name}\"): a cosmetic mod answers no question of the game's (Kind = simulation in its \
                         mod.ini for a mod that does)"
                    ));
                }
                let never = event == Event::View(ViewEvent::LobbyKeyNeeded);
                let never = if never { ", which this game never needs" } else { "" };
                s.say(&format!("listens for {name}{never}"));
                return Ok(Out::Whole(Event::all().position(|e| e == event).unwrap_or_default() as i64));
            }
            if !NOT_YET.contains(&name.as_str()) {
                let known: Vec<_> = Event::all().map(Event::name).collect();
                return Err(format!("there is no event \"{name}\" (the events: {})", known.join(", ")));
            }
            if !s.skip_unsupported {
                return Err(format!("ee.on(\"{name}\"): this game does not have the event yet"));
            }
            s.say(&format!("SKIPPED ee.on(\"{name}\"): this game does not have the event yet"));
            Ok(Out::Nil)
        });
        give(l, event);
        if l.type_of(-1) == LUA_TNIL {
            return 0;
        }
        let Some(event) = Event::all().nth(l.to_integer(-1) as usize) else { return 0 };
        l.push_value(2);
        let function = l.ref_registry();
        let kept = answer(l, |s| {
            s.handlers.push(Handler { of: s.current, event, function });
            Ok(Out::Nil)
        });
        give(l, kept);
        0
    }
}

/// `ee.command("name", function(player, ...) end)`
struct Command;
impl Callback for Command {
    fn invoke(l: Context<'_>) -> i32 {
        let is_function = l.get_top() >= 2 && l.type_of(2) == LUA_TFUNCTION;
        let checked = answer(l, |s| {
            s.first_run_only()?;
            command_name(s, &Args::read(l), is_function).map(|_| Out::Nil)
        });
        give(l, checked);
        l.push_value(2);
        let function = l.ref_registry();
        let kept = answer(l, |s| {
            let name = command_name(s, &Args::read(l), is_function)?;
            s.say(&format!("has the command {name}"));
            s.commands.push(CommandHandler { of: s.current, name, function });
            Ok(Out::Nil)
        });
        give(l, kept);
        0
    }
}

/// The name of the command that the script declares, if it may.
fn command_name(s: &Session, a: &Args, is_function: bool) -> Done<String> {
    let name = a.text(0, "ee.command: a command's name")?;
    let what = format!("ee.command(\"{name}\")");
    let m = s.running();
    if !is_function {
        return Err(format!("{what}: the handler is a function"));
    }
    if m.cosmetic {
        return Err(format!(
            "{what}: a cosmetic mod has no commands, as not every player of a game may run it (Kind = simulation in its \
             mod.ini for a mod that does)"
        ));
    }
    mod_commands::check_name(&name).map_err(|why| format!("{what}: {why}"))?;
    if m.id.len() > mod_commands::LONGEST_NAME {
        return Err(format!("{what}: a mod with commands has an Id of {} bytes at most", mod_commands::LONGEST_NAME));
    }
    if s.commands.iter().any(|c| c.of == s.current && c.name == name) {
        return Err(format!("{what}: the mod has that command already"));
    }
    Ok(name)
}

/// An operation over the running game.
trait GameOp {
    fn run(job: &Job<'_>, args: &Args) -> Done<Out>;
}

struct InGame<T>(std::marker::PhantomData<T>);
impl<T: GameOp> Callback for InGame<T> {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(16, c"too many values");
        let out = answer_job(l, |job| T::run(job, &Args::read(l)));
        give(l, out)
    }
}

macro_rules! game_ops {
    ($($(#[$doc:meta])* $name:ident($job:ident, $a:ident) $body:block)*) => {
        $(
            $(#[$doc])*
            struct $name;
            impl GameOp for $name {
                fn run($job: &Job<'_>, $a: &Args) -> Done<Out> $body
            }
        )*
    };
}

impl<'a> Job<'a> {
    fn in_game(&self, what: &str) -> Done<GameCall<'a>> {
        self.game.ok_or_else(|| match self.session.borrow().cause {
            None => {
                format!("{what} while the mod's scripts first run: it is a running game's, for the handler of an event")
            }
            Some(cause) => format!("{what} in the handler of {}: no game runs", cause.name()),
        })
    }

    /// The game for a change of it, which only a handler of the simulation's makes.
    fn change(&self, player: PlayerNumber, what: &str, change: Change) -> Done<bool> {
        let game = self.in_game(what)?;
        self.may_change(&game, what)?;
        game.game.change(player, change).map_err(|why| format!("{what}: {why} (the handler of {})", game.cause.name()))
    }

    fn may_change(&self, game: &GameCall<'_>, what: &str) -> Done<()> {
        if self.session.borrow().running().cosmetic {
            return Err(format!(
                "{what}: a cosmetic mod changes nothing of a game (Kind = simulation in its mod.ini for a mod that does)"
            ));
        }
        if game.changes {
            return Ok(());
        }
        let why = match game.cause {
            Cause::Event(Event::View(_)) => "that is of what this machine shows",
            _ => "the interface asks that question too",
        };
        Err(format!(
            "{what} in the handler of {}: {why}, so its handlers change nothing (the players' games would differ)",
            game.cause.name()
        ))
    }

    /// A unit given by its name, as `unit "Name"` or by its unit type -> its unit type.
    fn unit_type(&self, value: &Arg, what: &str) -> Done<i32> {
        if let Arg::Number(n) = value {
            return whole(*n).ok_or_else(|| format!("{what}: a unit's type is a whole number"));
        }
        let units = KindId(KINDS.iter().position(|k| k.table == UNITS).expect("units are a kind"));
        let things = &mut self.session.borrow_mut().things;
        let place = things.named(units, value, what)?;
        Ok(things.table(units)?.number(place, "mUnitType") as i32)
    }
}

fn whole(n: f64) -> Option<i32> {
    (n.trunc() == n && n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX)).then_some(n as i32)
}

fn resource(name: &str, what: &str) -> Done<Resource> {
    let found = Resource::ALL.into_iter().find(|r| r.word() == name);
    found.ok_or_else(|| format!("{what}: no resource \"{name}\" (food, wood, stone, gold, iron)"))
}

fn player_of(a: &Args) -> Done<PlayerNumber> {
    match a.handle(0) {
        Some(Handle::Player(player)) => Ok(player),
        _ => Err("a player's function is called on it with a colon, as player:research(id)".to_string()),
    }
}

const METHODS: [(&str, Function); 14] = [
    ("researched", Function::new::<InGame<Researched>>()),
    ("tech_shown", Function::new::<InGame<TechShown>>()),
    ("available", Function::new::<InGame<Available>>()),
    ("hide_tech", Function::new::<InGame<HideTech>>()),
    ("show_tech", Function::new::<InGame<ShowTech>>()),
    ("research", Function::new::<InGame<Research>>()),
    ("resource", Function::new::<InGame<ResourceOf>>()),
    ("spend", Function::new::<InGame<Spend>>()),
    ("convert_units", Function::new::<InGame<ConvertUnits>>()),
    ("has_tag", Function::new::<InGame<HasTag>>()),
    ("add_tag", Function::new::<InGame<AddTag>>()),
    ("give_trait", Function::new::<InGame<GiveTrait>>()),
    ("replace_unit", Function::new::<InGame<ReplaceUnit>>()),
    ("texture_layer", Function::new::<InGame<PlayerLayer>>()),
];

game_ops! {
    /// `ee.game.kind`
    GameGet(job, a) {
        let name = a.text(1, "a member of ee.game")?;
        if name != "kind" {
            return Err(format!("ee.game has no {name} (kind)"));
        }
        Ok(text(job.in_game("ee.game.kind")?.game.kind().word().to_string()))
    }
    /// `ee.player(n)`
    Player(job, a) {
        let number = a.whole(0, "ee.player(n): a player's number")?;
        let game = job.in_game("ee.player(n)")?;
        let player = u32::try_from(number).ok().map(PlayerNumber).filter(|p| game.game.player(*p).is_some());
        Ok(player.map_or(Out::Nil, |p| Out::Handle(Handle::Player(p))))
    }
    PlayerGet(job, a) {
        let player = player_of(a)?;
        let name = a.text(1, "a player's field")?;
        if let Some((_, method)) = METHODS.iter().find(|(word, _)| *word == name) {
            return Ok(Out::Function(*method));
        }
        let game = job.in_game("a player's field")?.game;
        let facts = || game.player(player).ok_or("the game has no such player any more");
        Ok(match name.as_str() {
            "civilization" => text(facts()?.civilization),
            "premade" => facts()?.premade.map_or(Out::Nil, text),
            "computer" => Out::Bool(facts()?.computer),
            "epoch" => Out::Whole(facts()?.epoch.into()),
            "tags" => Out::Texts(game.tags(player)),
            _ => {
                let methods: Vec<_> = METHODS.iter().map(|(word, _)| *word).collect();
                return Err(format!(
                    "a player has no \"{name}\" (civilization, premade, tags, computer, epoch, {})",
                    methods.join(", ")
                ));
            }
        })
    }
    Researched(job, a) { technology(job, a, "researched").map(|t| Out::Bool(t.researched)) }
    TechShown(job, a) { technology(job, a, "tech_shown").map(|t| Out::Bool(t.shown)) }
    Available(job, a) { technology(job, a, "available").map(|t| Out::Bool(t.available)) }
    HideTech(job, a) { show_technology(job, a, false) }
    ShowTech(job, a) { show_technology(job, a, true) }
    /// `player:research(id)`, `player:research(ee.epochs.iron)`
    Research(job, a) {
        let what = "player:research()";
        let number = match a.value(1) {
            row @ Arg::Row(_) => {
                let number = job.session.borrow_mut().things.epoch_number(row);
                number.ok_or_else(|| format!("{what}: {}", crate::things::EPOCH_GIVEN))? as i32
            }
            _ => id(a, 1, "player:research(id): a technology's id or an epoch's number")?,
        };
        job.change(player_of(a)?, what, Change::Research(number)).map(|_| Out::Nil)
    }
    /// `player:resource("gold")`
    ResourceOf(job, a) {
        let what = "player:resource(name)";
        let resource = resource(&a.text(1, "a resource's name")?, what)?;
        Ok(Out::Whole(job.in_game(what)?.game.resource(player_of(a)?, resource)))
    }
    /// `player:spend { food = 100 }`
    Spend(job, a) {
        let what = "player:spend{...}";
        let Arg::Table(entries) = a.value(1) else { return Err(format!("{what} takes the amounts by resource")) };
        let mut amounts = [0; 5];
        for (key, value) in entries {
            let Key::Name(name) = key else { return Err(format!("{what} takes the amounts by resource")) };
            let amount = if let Arg::Number(n) = value { whole(*n).filter(|n| *n >= 0) } else { None };
            amounts[resource(name, what)? as usize] =
                amount.ok_or_else(|| format!("{what}: an amount is a whole number, 0 or more"))?;
        }
        job.change(player_of(a)?, "player:spend()", Change::Spend(amounts)).map(Out::Bool)
    }
    ConvertUnits(job, a) {
        let what = "player:convert_units(from, to)";
        let (from, to) = (job.unit_type(a.value(1), what)?, job.unit_type(a.value(2), what)?);
        job.change(player_of(a)?, what, Change::ConvertUnits { from, to }).map(|_| Out::Nil)
    }
    HasTag(job, a) {
        let tag = ee_data::traits::tag_key(&a.text(1, "a tag")?);
        let tags = job.in_game("player:has_tag()")?.game.tags(player_of(a)?);
        Ok(Out::Bool(tags.iter().any(|t| ee_data::traits::tag_key(t) == tag)))
    }
    AddTag(job, a) {
        let what = "player:add_tag()";
        let tag = a.text(1, "a tag")?;
        if !tag.contains(|c: char| c.is_alphanumeric()) {
            return Err(format!("{what}: a tag has a letter or a digit"));
        }
        job.change(player_of(a)?, what, Change::AddTag(tag)).map(|_| Out::Nil)
    }
    /// `player:give_trait("cataphracts")`: the mod's own trait, or another's as "mod/trait".
    GiveTrait(job, a) {
        let what = "player:give_trait()";
        let name = a.text(1, "a trait's name")?;
        let key = {
            let s = job.session.borrow();
            s.things.trait_key(&s.running().id, &name).ok_or_else(|| format!("{what}: no trait \"{name}\""))?
        };
        job.change(player_of(a)?, what, Change::GiveTrait(key)).map(|_| Out::Nil)
    }
    ReplaceUnit(job, a) {
        let what = "player:replace_unit(from, to)";
        let (from, to) = (job.unit_type(a.value(1), what)?, job.unit_type(a.value(2), what)?);
        job.change(player_of(a)?, what, Change::ReplaceUnit { from, to }).map(|_| Out::Nil)
    }
    /// `player:texture_layer("skin", { color = "#8d5524" })`; false: the player has none of that name; nil: as
    /// declared again.
    PlayerLayer(job, a) {
        let what = "player:texture_layer(name, { color = ... })";
        let name = layer_name(a.value(1), what)?;
        let choice = match a.value(2) {
            Arg::Nil => LayerChoice::Declared,
            Arg::Bool(false) => LayerChoice::Hidden,
            options @ Arg::Table(_) => {
                let things = &mut job.session.borrow_mut().things;
                let layer = things.layer(a.value(1), options, what)?;
                things.layer_in_numbers(&layer)?.map_or(LayerChoice::Hidden, LayerChoice::Laid)
            }
            _ => return Err(format!("{what} takes a table, false (none) or nil (as the traits say)")),
        };
        job.change(player_of(a)?, what, Change::TextureLayer { name, choice }).map(|_| Out::Nil)
    }

    // ---- the mod's values in the game

    /// `ee.properties.game.wave`, `ee.properties.unit[id]`
    PropertiesGet(job, a) {
        let Some(Handle::Properties(of)) = a.handle(0) else { return Err("not ee.properties".to_string()) };
        if of == PropertyOf::Game {
            return property(job, of, a).and_then(|at| read_property(job, at, 0));
        }
        job.in_game("ee.properties")?;
        let what = if of == PropertyOf::Unit { "a unit's id" } else { "a player's number" };
        let owner = id(a, 1, &format!("ee.properties.{}[...] takes {what}, which", of.word()))?;
        Ok(Out::Handle(Handle::PropertyOwner(of, owner.into())))
    }
    /// `ee.properties.unit[id].charge`
    PropertyGet(job, a) {
        let Some(Handle::PropertyOwner(of, owner)) = a.handle(0) else { return Err("not ee.properties".to_string()) };
        property(job, of, a).and_then(|at| read_property(job, at, owner))
    }
}

fn text(text: String) -> Out {
    Out::Value(Value::Text(text.into_bytes()))
}

fn id(a: &Args, at: usize, what: &str) -> Done<i32> {
    let n = a.whole(at, what)?;
    i32::try_from(n).map_err(|_| format!("{what} is a whole number of the game's"))
}

fn technology(job: &Job<'_>, a: &Args, what: &str) -> Done<crate::game::TechnologyFacts> {
    let technology = id(a, 1, "a technology's id")?;
    let found = job.in_game("a player's technology")?.game.technology(player_of(a)?, technology);
    found.ok_or_else(|| format!("player:{what}({technology}): the player has no technology of that id"))
}

fn show_technology(job: &Job<'_>, a: &Args, shown: bool) -> Done<Out> {
    let what = if shown { "player:show_tech()" } else { "player:hide_tech()" };
    let technology = id(a, 1, "a technology's id")?;
    job.change(player_of(a)?, what, Change::ShowTechnology { technology, shown }).map(|_| Out::Nil)
}

/// The running mod's property that the script names -> its place among all mods'.
fn property(job: &Job<'_>, of: PropertyOf, a: &Args) -> Done<usize> {
    job.in_game("ee.properties")?;
    let name = a.text(1, "a property's name")?;
    let s = job.session.borrow();
    let own = |p: &&Property| p.of == of && p.owner == s.running().id;
    let found = s.properties.iter().position(|p| own(&p) && p.name == name);
    found.ok_or_else(|| {
        let names: Vec<_> = s.properties.iter().filter(own).map(|p| p.name.as_str()).collect();
        format!("the mod declares no property \"{name}\" of a {} (it has: {})", of.word(), names.join(", "))
    })
}

fn read_property(job: &Job<'_>, at: usize, owner: i64) -> Done<Out> {
    Ok(job.in_game("ee.properties")?.game.property(at, owner).into())
}

/// `ee.properties.game.wave = 2`, `ee.properties.unit[id].charge = 3`
struct SetProperty;
impl Callback for SetProperty {
    fn invoke(l: Context<'_>) -> i32 {
        let done = answer_job(l, |job| {
            let a = Args::read(l);
            let (of, owner) = match a.handle(0) {
                Some(Handle::PropertyOwner(of, owner)) => (of, owner),
                Some(Handle::Properties(PropertyOf::Game)) => (PropertyOf::Game, 0),
                Some(Handle::Properties(of)) => {
                    let word = of.word();
                    return Err(format!(
                        "the values of a {word} are set one by one: ee.properties.{word}[n].name = value"
                    ));
                }
                _ => return Err("not ee.properties".to_string()),
            };
            let at = property(job, of, &a)?;
            let game = job.in_game("ee.properties")?;
            job.may_change(&game, "ee.properties")?;
            let default = job.session.borrow().properties[at].default;
            let name = a.text(1, "a property's name")?;
            let value = like(l, 3, default).map_err(|what| format!("the property {name} is given {what}"))?;
            game.game.set_property(at, owner, value).map(|()| Out::Nil)
        });
        give(l, done);
        0
    }
}

/// `ee.properties.unit { charge = 0, blessed = false }`
struct Declare;
impl Callback for Declare {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(8, c"too many values");
        let done = answer(l, |s| {
            s.first_run_only()?;
            let Some(Handle::Properties(of)) = Args::read(l).handle(0) else {
                return Err("not ee.properties".to_string());
            };
            let what = format!("ee.properties.{}", of.word());
            let (owner, cosmetic) = (s.running().id.clone(), s.running().cosmetic);
            if cosmetic {
                return Err(format!("{what}: a cosmetic mod keeps nothing in a game"));
            }
            if l.get_top() < 2 || l.type_of(2) != LUA_TTABLE {
                return Err(format!("{what} takes the properties with their first values, as {{ charge = 0 }}"));
            }
            let mut made = Vec::new();
            l.push_nil();
            while l.next(2) {
                let name = (l.type_of(-2) == LUA_TSTRING).then(|| l.to_bytes(-2)).flatten();
                let name = name.map(|name| String::from_utf8_lossy(name).into_owned());
                let name = name.filter(|n| !n.is_empty()).ok_or_else(|| format!("{what}: a property has a name"))?;
                let default = match l.type_of(-1) {
                    LUA_TBOOLEAN => ScriptValue::YesNo(l.to_boolean(-1)),
                    LUA_TNUMBER if l.is_integer(-1) => ScriptValue::Whole(l.to_integer(-1)),
                    LUA_TNUMBER => ScriptValue::Number(l.to_number(-1)),
                    _ => return Err(format!("{what}: {name} is a number, true or false")),
                };
                let new = Property { owner: owner.clone(), of, name, default };
                if !new.takes(default) {
                    return Err(format!("{what}: the first value of {} is out of range", new.name));
                }
                if s.properties.iter().any(|p| (&p.owner, p.of, &p.name) == (&new.owner, of, &new.name)) {
                    return Err(format!("{what}: {} is declared twice", new.name));
                }
                made.push(new);
                l.pop(1);
            }
            s.properties.extend(made);
            Ok(Out::Nil)
        });
        give(l, done);
        0
    }
}

// ---- the functions of math that the platforms' C libraries give other last bits

macro_rules! math {
    ($($name:ident = $lua:literal: $f:expr;)*) => {
        $(
            struct $name;
            impl Callback for $name {
                fn invoke(l: Context<'_>) -> i32 {
                    let argument = |at: i32| {
                        if l.get_top() < at || l.type_of(at) != LUA_TNUMBER {
                            None
                        } else {
                            Some(l.to_number(at))
                        }
                    };
                    let f: fn(f64, Option<f64>) -> f64 = $f;
                    match argument(1) {
                        Some(x) => l.push_number(f(x, argument(2))),
                        None => return l.error_msg(c"math: a number is expected"),
                    }
                    1
                }
            }
        )*
        pub const MATH: [(&std::ffi::CStr, Function); 8] = [$(($lua, Function::new::<$name>())),*];
    };
}

math! {
    Sin = c"sin": |x, _| libm::sin(x);
    Cos = c"cos": |x, _| libm::cos(x);
    Tan = c"tan": |x, _| libm::tan(x);
    Asin = c"asin": |x, _| libm::asin(x);
    Acos = c"acos": |x, _| libm::acos(x);
    Atan = c"atan": |y, x| libm::atan2(y, x.unwrap_or(1.0));
    Exp = c"exp": |x, _| libm::exp(x);
    Log = c"log": |x, base| match base {
        None => libm::log(x),
        Some(2.0) => libm::log2(x),
        Some(10.0) => libm::log10(x),
        Some(base) => libm::log(x) / libm::log(base),
    };
}
