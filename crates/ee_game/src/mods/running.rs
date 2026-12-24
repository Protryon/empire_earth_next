//! The mods' handlers in a running game: each game gets fresh states of the scripts, joined to its [`World`] through
//! [`ee_sim::mods::Handlers`]. A handler sees the game as [`ee_mods::game::Game`], which [`Seen`] is for one event.
//!
//! There are two sets of states for a game. The simulation's hears every event, the same on every player's machine. The
//! other answers what this machine's interface asks (a button's price), as often as the screen needs it: a script that
//! counts how often it is asked would otherwise differ from the other players'. What cosmetic mods hear goes to a third
//! set ([`super::presentation`]), which is no game's.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use ee_data::mod_commands::{CommandValue, ModCommand};
use ee_data::mod_events::{EventSet, ScriptValue, SimEvent};
use ee_mods::editor::Editor;
use ee_mods::{Change, Game, GameKind, Part, PlayerFacts, PlayerNumber, Resource, TechnologyFacts};
use ee_sim::ids::{PlayerId, TechnologyId};
use ee_sim::mods::PlayerChange;
use ee_sim::tech::traits::ReplacedUnit;
use ee_sim::world::Player;
use ee_sim::World;
use parking_lot::ReentrantMutex;

use crate::gamecpp::mrecord;
use crate::sim_world::WorldCell;

/// The command's message (`EEMModCommand`, ee_sim netmsg).
const MOD_COMMAND: u8 = 0xb0;

thread_local! {
    static SIMULATING: Cell<bool> = const { Cell::new(false) };
}

/// This thread's questions are the simulation's until it is dropped: while a game starts, and in a tick.
#[must_use]
pub(crate) struct Simulating(bool);

impl Simulating {
    pub(crate) fn begin() -> Self {
        Self(SIMULATING.replace(true))
    }

    /// This thread's questions are the interface's until it is dropped.
    pub(super) fn pause() -> Self {
        Self(SIMULATING.replace(false))
    }
}

impl Drop for Simulating {
    fn drop(&mut self) {
        SIMULATING.set(self.0);
    }
}

struct Running {
    owner: &'static WorldCell,
    rules: Option<Rules>,
}

/// The handlers of the mods that are not cosmetic, and which of the simulation's events they hear.
struct Rules {
    events: EventSet,
    simulation: ReentrantMutex<ee_mods::Handlers>,
    interface: ReentrantMutex<ee_mods::Handlers>,
}

impl Rules {
    fn start(scripts: &ee_mods::Scripts) -> Result<Option<Self>, String> {
        let events = scripts.events();
        if events.is_empty() && !scripts.has_commands() {
            return Ok(None);
        }
        let (simulation, interface) = (scripts.start(Part::Simulation)?, scripts.start(Part::Questions)?);
        // (the second run says what the first did)
        interface.take_log();
        tell(simulation.take_log());
        let (simulation, interface) = (ReentrantMutex::new(simulation), ReentrantMutex::new(interface));
        Ok(Some(Self { events, simulation, interface }))
    }
}

/// Gives the game that begins the mods' handlers and properties.
pub(crate) fn install(owner: &'static WorldCell, world: &mut World) {
    super::presentation::forget_game();
    let mods = super::active();
    let Some(scripts) = &mods.scripts else {
        world.mods.install(None, Default::default(), Arc::default());
        return;
    };
    let rules = Rules::start(scripts).unwrap_or_else(|why| {
        tell(vec![format!("the mods' handlers do not run in this game: {why}")]);
        None
    });
    let events = rules.as_ref().map(|rules| rules.events).unwrap_or_default().and(super::presentation::watched());
    let running = Some(Arc::new(Running { owner, rules }) as Arc<dyn ee_sim::mods::Handlers>);
    world.mods.install(running, events, mods.properties.clone());
}

/// The unit limits as the mods' handlers step them; None when no mod hears the question.
#[cfg(not(test))]
pub(super) fn unit_limits(range: std::ops::RangeInclusive<u32>, step: u32) -> Option<Vec<u32>> {
    let scripts = super::active().scripts.as_ref().filter(|s| s.events().has(SimEvent::UnitLimitStep))?;
    // (a failure to start is told as a game starts)
    let handlers = scripts.start(Part::Questions).ok()?;
    handlers.take_log();
    let limits = handlers.unit_limits(range, step);
    tell(handlers.take_log());
    Some(limits)
}

/// Sends a command of the running simulation mod `owner` (its id) as this machine's player: its handler runs in a tick
/// to come, on every player's machine -> false when the game takes no input now (a game with other players is paused,
/// or this one sent too many). The error says what is wrong with the command.
pub(crate) fn send_command(owner: &str, name: &str, values: Vec<CommandValue>, world: &World) -> Result<bool, String> {
    use ee_net::net::ffi_comms::EeNetCommsField::{IsGamePaused, IsMultiplayerSession};
    if !super::active().scripts.as_ref().is_some_and(|scripts| scripts.has_command(owner, name)) {
        return Err(format!("the mod {owner} has no command \"{name}\""));
    }
    let bytes = ModCommand { owner: owner.to_string(), name: name.to_string(), values }.encode()?;
    if !world.world_record.game_screen_active {
        return Err("no game is in play".to_string());
    }
    let net = crate::gamecpp::net::global();
    if net.get(IsMultiplayerSession) != 0 && net.get(IsGamePaused) != 0 {
        return Ok(false);
    }
    let mut message = mrecord::new_record(MOD_COMMAND, &[]);
    mrecord::list_assign_slice(&mut message, &bytes);
    Ok(net.local_input(message, None).is_ok())
}

/// Whether the scenario editor edits the world: a scenario that is tested from it is a game.
pub(super) fn is_edited(world: &World) -> bool {
    crate::ui_runtime::ui_objects::in_scenario_editor() && !world.world_record.game_screen_active
}

/// The game that has begun, once all of it is there. Not one that the scenario editor opens.
pub(crate) fn announce_beginning(loaded: bool, world: &mut World) {
    let _simulating = Simulating::begin();
    if !is_edited(world) {
        world.announce(if loaded { SimEvent::GameLoaded } else { SimEvent::GameStarted }, &[]);
    }
}

/// What the handlers say goes to the end of `mods.log`, and to the debug log.
pub(super) fn tell(lines: Vec<String>) {
    if lines.is_empty() {
        return;
    }
    let text = lines.join("\n") + "\n";
    ee_base::error::debug_out(text.as_bytes());
    if let Some(folder) = super::folder() {
        use std::io::Write;
        let file = std::fs::OpenOptions::new().append(true).create(true).open(folder.join("mods.log"));
        // (as for the first lines: a folder that cannot be written has no log)
        let _ = file.and_then(|mut file| file.write_all(text.as_bytes()));
    }
}

impl ee_sim::mods::Handlers for Running {
    fn call(
        &self,
        world: &mut World,
        event: SimEvent,
        args: &[ScriptValue],
        answer: Option<ScriptValue>,
    ) -> Option<ScriptValue> {
        // (the scenario editor buys what the scenario's author chose)
        if event == SimEvent::CanBuyCivAttribute && is_edited(world) {
            return answer;
        }
        super::presentation::tell_later(event, args);
        let Some(rules) = self.rules.as_ref().filter(|rules| rules.events.has(event)) else { return answer };
        let handlers = rules.simulation.lock();
        let seen = Seen::changing(self.owner, world, event == SimEvent::GameSaving);
        let answer = handlers.call(&seen, event, args, answer);
        tell(handlers.take_log());
        answer
    }

    fn command(&self, world: &mut World, player: Option<PlayerId>, bytes: &[u8]) {
        let _simulating = Simulating::begin();
        // (without them no running mod has a command)
        let Some(rules) = &self.rules else { return };
        let handlers = rules.simulation.lock();
        let seen = Seen::changing(self.owner, world, false);
        handlers.command(&seen, player.map(|p| PlayerNumber(p.raw().into())), bytes);
        tell(handlers.take_log());
    }

    fn ask(&self, world: &World, event: SimEvent, args: &[ScriptValue], answer: ScriptValue) -> ScriptValue {
        let Some(rules) = self.rules.as_ref().filter(|rules| rules.events.has(event)) else { return answer };
        let handlers = if SIMULATING.get() { rules.simulation.lock() } else { rules.interface.lock() };
        let seen = Seen::reading(world);
        let answer = handlers.call(&seen, event, args, Some(answer)).unwrap_or(answer);
        tell(handlers.take_log());
        answer
    }
}

enum Access<'a> {
    /// `saving`: the event is [`SimEvent::GameSaving`].
    Change {
        owner: &'static WorldCell,
        saving: bool,
        world: RefCell<&'a mut World>,
    },
    Read(&'a World),
}

/// The game during one event's handlers.
pub(super) struct Seen<'a> {
    world: Access<'a>,
    /// For the handlers of what this machine shows.
    editor: Option<Box<dyn Editor + 'a>>,
}

impl<'a> Seen<'a> {
    /// The game for a handler of the simulation's.
    fn changing(owner: &'static WorldCell, world: &'a mut World, saving: bool) -> Self {
        Seen { world: Access::Change { owner, saving, world: RefCell::new(world) }, editor: None }
    }

    /// The game for handlers that change nothing.
    pub(super) fn reading(world: &'a World) -> Self {
        Seen { world: Access::Read(world), editor: None }
    }

    /// The same with the scenario editor when it is open, for the handlers of what this machine shows.
    pub(super) fn showing(world: &'a World) -> Self {
        Seen { world: Access::Read(world), editor: super::open_editor(world) }
    }
}

impl Seen<'_> {
    fn read<R>(&self, read: impl FnOnce(&World) -> R) -> R {
        match &self.world {
            Access::Change { world, .. } => read(&world.borrow()),
            Access::Read(world) => read(world),
        }
    }

    fn player<R>(&self, player: PlayerNumber, read: impl FnOnce(&World, &Player) -> R) -> Option<R> {
        self.read(|world| Some(read(world, world.player(id(player)?)?)))
    }
}

fn id(player: PlayerNumber) -> Option<PlayerId> {
    u8::try_from(player.0).ok().and_then(PlayerId::new)
}

/// The player whose game this machine shows.
fn watching(world: &World) -> Option<&ee_sim::world::Player> {
    let player = ee_sim::world::WorldView::from_world(world)?.current_player_handle()?;
    world.player_by_handle(ee_sim::ids::PlayerHandle::from_u64(player)?)
}

impl Game for Seen<'_> {
    fn kind(&self) -> GameKind {
        self.read(|world| {
            let session = &world.shared;
            let options = crate::gamecpp::records::world_options_ptr(crate::gamecpp::records::world_handle(session));
            if !crate::gamecpp::records::options(options).is_scenario_game {
                GameKind::RandomMap
            } else if crate::gamecpp::wstr::len(options + crate::gamecpp::global_objects::OPT_CAMPAIGN_NAME) > 0 {
                GameKind::Campaign
            } else {
                GameKind::Scenario
            }
        })
    }

    fn player(&self, player: PlayerNumber) -> Option<PlayerFacts> {
        self.player(player, |world, p| {
            let civilization = &p.civilization;
            let mods = &world.data().civilizations;
            let premade = mods.premade_of(civilization.purchased_upgrades.as_slice()).map(str::to_string);
            let own = || String::from_utf8_lossy(&civilization.name.bytes_vec()).into_owned();
            let tree = ee_sim::tech::nodes::active_tree(world, p.handle());
            PlayerFacts {
                civilization: premade.clone().unwrap_or_else(own),
                premade,
                computer: p.is_computer(),
                epoch: tree.map_or(-1, |tree| world.tech().tree_fields(tree).current_epoch),
            }
        })
    }

    fn tags(&self, player: PlayerNumber) -> Vec<String> {
        self.player(player, World::mod_tags).unwrap_or_default()
    }

    fn technology(&self, player: PlayerNumber, technology: i32) -> Option<TechnologyFacts> {
        self.player(player, |world, p| {
            let (_, node) = world.technology_node(p.handle(), TechnologyId::new(technology))?;
            let fields = world.tech().fields(node);
            let (researched, shown) = (fields.is_researched, !fields.scen_editor_obsoleted);
            Some(TechnologyFacts { researched, shown, available: world.tech_available(node) })
        })?
    }

    fn resource(&self, player: PlayerNumber, resource: Resource) -> i64 {
        // (the stock's first two places are "none" and "any")
        let stock = |_: &World, p: &Player| p.saved.resource_caps.get(resource as usize + 2).copied();
        self.player(player, stock).flatten().unwrap_or(0).into()
    }

    fn change(&self, player: PlayerNumber, change: Change) -> Result<bool, String> {
        let Access::Change { owner, saving, world } = &self.world else {
            return Err("the interface asks this too: what its handlers change would differ between the players".into());
        };
        if *saving {
            return Err("a game that is being saved is not changed: only one of its players may be saving it".into());
        }
        let world = &mut **world.borrow_mut();
        if is_edited(world) {
            return Err("the players of the scenario editor are the scenario's".into());
        }
        let player = id(player).and_then(|id| world.player_key(id)).ok_or("the game has no such player")?;
        let player = PlayerChange { owner: *owner, player };
        match change {
            Change::ShowTechnology { technology, shown } => {
                player.show_technology(TechnologyId::new(technology), shown, world)?
            }
            Change::Research(technology) => player.research(TechnologyId::new(technology), world)?,
            Change::Spend(amounts) => return Ok(player.spend(amounts, world)),
            Change::ConvertUnits { from, to } => player.convert_units(ReplacedUnit { old: from, new: to }, world)?,
            Change::TextureLayer { name, choice } => player.choose_layer(name, choice, world),
            Change::AddTag(tag) => player.add_tag(tag, world),
            Change::GiveTrait(name) => player.give_trait(name, world),
            Change::ReplaceUnit { from, to } => player.replace_unit(ReplacedUnit { old: from, new: to }, world)?,
        }
        Ok(true)
    }

    fn watching(&self) -> Option<PlayerNumber> {
        self.read(|world| watching(world)?.player_id().map(|id| PlayerNumber(id.raw().into())))
    }

    fn panel_age(&self) -> Option<u32> {
        // (dbgraphics: ingamebackground_01 to _05)
        const MEDIA: [i64; 5] = [365, 366, 490, 634, 637];
        let media = self.read(|world| {
            let tree = ee_sim::tech::nodes::active_tree(world, watching(world)?.handle())?;
            Some(i64::from(world.tech().tree_fields(tree).media_id))
        })?;
        MEDIA.iter().position(|&m| m == media).map(|at| at as u32 + 1)
    }

    fn editor(&self) -> Option<&dyn Editor> {
        self.editor.as_deref()
    }

    fn send(&self, owner: &str, name: &str, values: Vec<CommandValue>) -> Result<bool, String> {
        self.read(|world| send_command(owner, name, values, world))
    }

    fn property(&self, property: usize, owner: i64) -> ScriptValue {
        self.read(|world| world.mods.property(property, owner))
    }

    fn set_property(&self, property: usize, owner: i64, value: ScriptValue) -> Result<(), String> {
        let Access::Change { world, .. } = &self.world else {
            return Err("the interface asks this too: what its handlers keep would differ between the players".into());
        };
        world.borrow_mut().mods.set_property(property, owner, value);
        Ok(())
    }
}
