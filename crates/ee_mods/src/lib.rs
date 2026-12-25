//! Mods in OpenEE64's format (docs/MODS.md): a folder under `Mods` with a `mod.ini`, Lua scripts that change the db
//! tables by the names of their rows, and the texts of its strings.
//!
//! `load` runs the mods that are on and gives back the changed tables as text, which take the place of the game's own
//! in front of `ee_data`'s compiler (`ee_data::content::Reader`). Nothing after that seam knows of mods. With no mod
//! on, nothing is read and nothing changes.
//!
//!   ini, manifest   a mod's files: what it is, its settings, which mods run in which order
//!   strings         the game's strings by key and the mods' texts
//!   table, kinds    a table's rows by row and field name; the words scripts use for the tables
//!   database        the tables as the scripts have left them, and the epochs' chain
//!   things          what a script does to them, by OpenEE64's rules
//!   upgrade_line    the technologies, effects and buttons of a line of upgrades
//!   rules           the rules documents, as scripts change them
//!   roles           a unit's roles
//!   civilizations   the traits, tags and civilizations that scripts declare
//!   script          the Lua state over `things`
//!   handlers        the handlers of a game's events, in states of its own
//!   game, ops       the running game as handlers see it, and what they do with it
//!   editor          what the mods give the scenario editor, and what their handlers ask of it
//!   ui              the mods' own screens
//!   machine         what is this machine's own: the mods' stored values, the sounds that played
//!   emit            the changed tables as text
//!   computers       the computer players it adds
//!   media, texture  its models, pictures and sounds in the forms the game reads
#![forbid(unsafe_code)]

mod civilizations;
pub mod computers;
mod database;
pub mod editor;
mod emit;
mod game;
mod handlers;
pub mod ini;
mod kinds;
mod machine;
pub mod manifest;
pub mod media;
mod ops;
mod roles;
mod rules;
mod script;
pub mod strings;
mod table;
pub mod texture;
mod things;
pub mod ui;
mod upgrade_line;

pub use civilizations::CameraShape;
use civilizations::Declarations;
pub use computers::Computers;
use database::Database;
pub use database::Source;
use ee_data::mod_events::{EventSet, Property, ViewSet};
use ee_data::traits::{CivilizationMods, Retexture, TextureLayer};
use ee_data::unit_roles::SetRoles;
pub use emit::Texts;
pub use game::{Change, Game, GameKind, PlayerFacts, PlayerNumber, Resource, TechnologyFacts};
pub use handlers::{Answered, Event, Handlers, Scripts};
pub use machine::{Machine, SoundCounts, Sounds};
use manifest::Mod;
pub use script::Part;
use script::Session;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use strings::{GameText, ModString, Strings};
use things::Things;

/// What mods may rely on: the names of `ee`, of the kinds and their fields, of rows, strings, rules and events. The
/// second number goes up when something is added, the first when something is taken away or means another thing
/// (`eedata.py modnames` keeps the names of the data; docs/MODS.md "The API's version").
pub const API_VERSION: &str = "1.4";
/// The state of OpenEE64's own API that this one follows: its `develop` branch.
pub const API_FOLLOWS: &str = "OpenEE64 3bbb546d, 2026-12-18";

/// Which mods to run, and for whom.
#[derive(Clone)]
pub struct Options {
    /// The Mods folder.
    pub mods: PathBuf,
    /// The player's order: each mod's folder, and whether it is on. The mods it does not name follow.
    pub order: Vec<(String, bool)>,
    /// The Windows number of the language the game plays in (`strings::language_number`).
    pub language: u16,
    /// The game's own strings in that language.
    pub game_text: GameText,
    /// The folder that gets the mods' media, a folder for each mod (None: they are left alone).
    pub media: Option<PathBuf>,
    /// The game's own `Data/ai`, whose scripts a mod may not replace.
    pub game_ai: Option<PathBuf>,
    /// Goes on past the parts of the format that this game has not yet, as if they did nothing: for trying a mod's
    /// tables, never for play.
    pub skip_unsupported: bool,
}

/// A mod that runs, and the folders it uses on top of its own.
#[derive(Clone, Debug)]
pub struct RunningMod {
    pub info: Mod,
    pub layers: Vec<PathBuf>,
    pub media: Option<media::Media>,
    pub computers: Option<Computers>,
}

/// What the mods made of the game's data.
#[derive(Default)]
pub struct Loaded {
    /// The changed tables' texts by name.
    pub texts: Arc<Texts>,
    /// The strings the mods gave a text.
    pub strings: Vec<ModString>,
    /// What the mods say of civilizations.
    pub civilizations: CivilizationMods,
    /// The roles they gave to unit types.
    pub roles: SetRoles,
    /// The texture layers of every player.
    pub layers: Vec<TextureLayer>,
    /// The textures that every player's units are drawn with; the traits' come before them.
    pub retextures: Vec<Retexture>,
    pub camera: CameraShape,
    /// The mods' own forms and what is on them.
    pub screens: Arc<ui::Made>,
    /// The scripts, for the games to come: None when no mod has a handler, a command, a property or a form.
    pub scripts: Option<Scripts>,
    /// What the mods keep in a game, in the order that a [`Game`] knows them by.
    pub properties: Vec<Property>,
    /// The mods that run, in their order.
    pub running: Vec<RunningMod>,
    /// Every mod found, in the player's order.
    pub found: Vec<Mod>,
    /// The mods that are on and do not run, each with why.
    pub left_out: Vec<(Mod, String)>,
    /// What happened, line by line (`Mods/mods.log`).
    pub log: Vec<String>,
}

impl Loaded {
    /// The game's texts with the mods' in their place.
    pub fn source(&self, base: &Source) -> Source {
        emit::merged(base, self.texts.clone())
    }
}

/// Runs the mods that are on over the game's data. A mod whose script fails is left out with the mods that require
/// it, and nothing of what it did stays. An error is one of the merge itself: the scripts ran, and the tables they
/// left cannot be written or read back.
pub fn load(base: &Source, options: &Options) -> Result<Loaded, String> {
    let mut log = Vec::new();
    let found = manifest::apply_order(manifest::find_mods(&options.mods, &mut log), &options.order);
    log.insert(0, format!("{} mod folder(s) found (mod API {API_VERSION}, after {API_FOLLOWS})", found.len()));
    for m in found.iter().filter(|m| !m.enabled) {
        log.push(format!("  off  {} ({} {})", m.folder, m.id, m.version));
    }
    let (runs, stopped): (Vec<Mod>, Vec<Mod>) =
        manifest::resolve(&found).into_iter().partition(|m| m.problem.is_none());
    let mut left_out = Vec::new();
    for m in stopped {
        let why = m.problem.clone().unwrap_or_default();
        log.push(format!("  NOT RUNNING  {}: {why}", m.folder));
        left_out.push((m, why));
    }
    if runs.is_empty() {
        return Ok(Loaded { found, left_out, log, ..Loaded::default() });
    }
    for m in &runs {
        let kind = if m.cosmetic { "cosmetic" } else { "simulation" };
        log.push(format!("  on   {} ({} {}, {kind})", m.folder, m.id, m.version));
    }
    let strings = Strings::new(options.language, options.game_text.clone());
    let things = Things { db: Database::new(base), strings, declared: Declarations::default() };
    let mut session = Session::new(things, runs, options, None);
    session.log = log;
    let mut running: Vec<RunningMod> = Vec::new();
    let mut ai_scripts = computers::own_scripts(options.game_ai.as_deref());
    for at in 0..session.mods.len() {
        session.current = at;
        let m = session.mods[at].clone();
        let missing = m.requires.iter().find(|r| {
            let there = |id: &String| id.eq_ignore_ascii_case(r);
            !(r.eq_ignore_ascii_case(manifest::AOC) && session.has_aoc()) && !session.ran.iter().any(there)
        });
        let result = if let Some(id) = missing {
            Err(format!("it requires {id}, which is not running"))
        } else {
            let things = &session.things;
            let before = (things.db.snapshot(), things.strings.clone(), things.declared.clone());
            let asked = (session.handlers.len(), session.commands.len(), session.properties.len());
            let screen_handlers = session.screen_handlers.len();
            session.things.strings.read(&m.directory, &m.folder, m.cosmetic, &mut session.log);
            let changed = session.things.db.take_changed();
            let (after, result) = script::run(session);
            session = after;
            let result = result.and_then(|_| check(&session.things.db, &m)).and_then(|()| {
                if m.cosmetic && session.things.declared.roles != before.2.roles {
                    return Err("it is a cosmetic mod and sets a unit's roles".to_string());
                }
                let mut said = Vec::new();
                let rules = media::Rules { cosmetic: m.cosmetic, skip_unsupported: options.skip_unsupported };
                let folders: Vec<_> = std::iter::once(&m.directory).chain(&session.layers[at]).cloned().collect();
                let computers = computers::read(&m.folder, &folders, m.cosmetic, &ai_scripts, &mut said)?;
                let media = options
                    .media
                    .as_ref()
                    .map_or(Ok(None), |into| media::import(&folders, &into.join(&m.folder), &rules, &mut said));
                session.log.extend(said.iter().map(|line| format!("{}: {line}", m.folder)));
                Ok((media?, computers))
            });
            if result.is_err() {
                session.things.db.restore(before.0);
                session.things.strings = before.1;
                session.things.declared = before.2;
                session.handlers.truncate(asked.0);
                session.commands.truncate(asked.1);
                session.properties.truncate(asked.2);
                session.editor.forget(at);
                session.screen_handlers.truncate(screen_handlers);
            }
            session.things.db.add_changed(&changed);
            result
        };
        match result {
            Ok((media, computers)) => {
                ai_scripts.extend(computers.iter().flat_map(|c| c.scripts.keys().cloned()));
                session.log.push(format!("{}: its scripts ran", m.folder));
                session.ran.push(m.id.clone());
                running.push(RunningMod { info: m, layers: std::mem::take(&mut session.layers[at]), media, computers });
            }
            Err(why) => {
                session.log.push(format!("{}: NOT RUNNING, {why}", m.folder));
                left_out.push((m, why));
            }
        }
    }
    let Session { mut things, mods, mut log, sources, handlers, commands, screen_handlers, .. } = session;
    let (mut properties, editor) = (session.properties, session.editor);
    let commands: Vec<_> = commands.into_iter().map(|c| (mods[c.of].id.clone(), c.name)).collect();
    properties.sort_by(property_order);
    let added = things.resolve_civilizations(&mut log)?;
    let Things { mut db, strings, declared } = things;
    let mut screens = ui::resolve(&mut db, &strings, &declared.screens)?;
    ui::follow(&mut db, &mut screens, &screen_handlers)?;
    let screens = Arc::new(screens);
    for h in &screen_handlers {
        if let Err(why) = h.target(&screens, &editor, &mods) {
            let (folder, target, word) = (&mods[h.of].folder, &h.target, h.word.name());
            log.push(format!("{folder}: ee.ui.on(\"{target}\", \"{word}\") is left out: {why}"));
        }
    }
    let screen_rows = db.take_screen_rows();
    let texts = Arc::new(emit::emit(&mut db)?);
    emit::verify(&db, base, &texts)?;
    db.put_screen_rows(screen_rows);
    let (civilizations, retextures) = civilizations::resolve(&db, &declared, added, &mut log);
    let layers = civilizations::resolve_layers(&db, &declared, &mut log);
    for name in texts.keys() {
        log.push(format!("table {name}: written by the mods"));
    }
    // (much of the game takes a unit's type for its place in dbobjects)
    if let Some(units) = db.tables.get(database::UNITS).filter(|t| t.changed) {
        for i in (0..units.rows.len()).filter(|&i| !units.is_hole(i) && units.number(i, "mUnitType") != i as i64) {
            let (name, unit_type) = (units.row_name(i), units.number(i, "mUnitType"));
            log.push(format!("WARNING: unit \"{name}\" is at place {i} and has the unit type {unit_type}"));
        }
    }
    let given = strings.given();
    let roles = declared.roles.by_type.clone();
    let camera = declared.camera;
    let (mut events, mut watched, mut views) = (EventSet::default(), EventSet::default(), ViewSet::default());
    for h in &handlers {
        match h.event {
            Event::View(event) => views.insert(event),
            Event::Game(event) if mods[h.of].cosmetic => watched.insert(event),
            Event::Game(event) => events.insert(event),
        }
    }
    let has_screens = !screens.is_empty() || !editor.is_empty();
    let is_needed = !(handlers.is_empty() && commands.is_empty() && properties.is_empty()) || has_screens;
    let commands_ran = Arc::new(running.iter().map(|_| AtomicU64::new(0)).collect());
    let scripts = is_needed.then(|| Scripts {
        base: base.clone(),
        options: options.clone(),
        mods: running.iter().map(|m| m.info.clone()).collect(),
        sources,
        tables: db.snapshot(),
        strings,
        declared,
        properties: properties.clone(),
        events,
        watched,
        views,
        commands,
        has_editor_parts: !editor.is_empty(),
        commands_ran,
        screens: screens.clone(),
    });
    Ok(Loaded {
        texts,
        strings: given,
        civilizations,
        roles,
        layers,
        retextures,
        camera,
        screens,
        scripts,
        properties,
        running,
        found,
        left_out,
        log,
    })
}

/// The properties' order: the same on every machine, whatever order the scripts declare them in.
fn property_order(a: &Property, b: &Property) -> std::cmp::Ordering {
    (&a.owner, a.of, &a.name).cmp(&(&b.owner, b.of, &b.name))
}

/// What a mod's scripts may not leave behind; the tables marked as changed are the ones they changed.
fn check(db: &Database, m: &Mod) -> Result<(), String> {
    if let Some(tree) = db.tables.get(database::TECH_TREE) {
        Database::chain(tree)?;
    }
    // another player may not run it, so the tables the simulation reads would differ
    match db.tables.values().find(|t| m.cosmetic && t.changed) {
        Some(t) => Err(format!("it is a cosmetic mod and changes the table {}", t.spec.name)),
        None => Ok(()),
    }
}
