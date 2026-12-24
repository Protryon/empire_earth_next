//! The running mods' part in a game (docs/MODS.md "Events"): what the simulation announces and asks, the values the
//! mods keep in the game and what they gave its players. The scripts are behind [`Handlers`], which the game installs;
//! without any, each place that announces something costs one test.

#[cfg(not(test))]
mod changes;
#[cfg(not(test))]
pub use changes::PlayerChange;
#[cfg(test)]
mod tests;

use crate::ids::TechnologyId;
use crate::ids::{PlayerId, TechNodeId, TechTreeId, UnitHandle, UnitHandleKey};
use crate::tech::traits::ReplacedUnit;
use crate::units::save_prim::SaveIo;
use crate::world::Player;
use crate::World;
use ee_data::mod_events::{EventSet, Property, PropertyOf, ScriptValue, SimEvent};
use ee_data::traits::{layers_of, ChosenLayer, LayerMode, TextureLayer};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The mods' handlers of a game's events.
pub trait Handlers: Send + Sync {
    /// Calls an event's handlers -> a question's answer after them. They may change the game.
    fn call(
        &self,
        world: &mut World,
        event: SimEvent,
        args: &[ScriptValue],
        answer: Option<ScriptValue>,
    ) -> Option<ScriptValue>;

    /// Asks a question that the interface asks too: its handlers change nothing.
    fn ask(&self, world: &World, event: SimEvent, args: &[ScriptValue], answer: ScriptValue) -> ScriptValue;

    /// Runs a command that a player sent (`ee_data::mod_commands`), as its bytes came from that player's machine.
    /// `player` is None when nobody of the game sent it.
    fn command(&self, world: &mut World, player: Option<PlayerId>, bytes: &[u8]);
}

/// What the mods gave a player in the game (`player:add_tag` and the like), past what its civilization has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub tags: Vec<String>,
    /// Traits, by their names among all mods'.
    pub traits: Vec<String>,
    pub replacements: Vec<ReplacedUnit>,
    /// The texture layers chosen for the player, one for each name. Only the drawing reads them.
    pub layers: Vec<ChosenLayer>,
}

impl Given {
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.traits.is_empty() && self.replacements.is_empty() && self.layers.is_empty()
    }
}

/// A property's place among the running mods' and what the value belongs to: a unit's saved id, a player's number, 0.
type ValueKey = (usize, i64);

/// The mods' values as they were.
#[must_use]
pub struct KeptValues(BTreeMap<ValueKey, ScriptValue>);

/// The mods in a [`World`].
#[derive(Default)]
pub struct ModState {
    handlers: Option<Arc<dyn Handlers>>,
    events: EventSet,
    properties: Arc<[Property]>,
    /// Only the values that are not their property's default.
    values: BTreeMap<ValueKey, ScriptValue>,
    given: BTreeMap<PlayerId, Given>,
    /// What a save brought, until the game that goes on from it begins.
    loaded: Option<SavedMods>,
    /// The units that left the game in this tick. Their values go at its end, once the last handlers have read them.
    left: Vec<i64>,
    /// The converted units whose new unit is not on the map yet, and that unit. It has no id before.
    converted: Vec<(i64, UnitHandle)>,
}

impl std::fmt::Debug for ModState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = (&self.events, &self.properties, &self.values, &self.given);
        f.debug_tuple("ModState").field(&self.handlers.is_some()).field(&state).finish()
    }
}

impl ModState {
    /// The handlers and the properties of the game that begins, and what the mods had kept in it when it was saved.
    pub fn install(&mut self, handlers: Option<Arc<dyn Handlers>>, events: EventSet, properties: Arc<[Property]>) {
        let loaded = self.loaded.take();
        self.clear();
        (self.handlers, self.events, self.properties) = (handlers, events, properties);
        self.restore(loaded.unwrap_or_default());
    }

    /// The values whose property the running mods declare, in the type they declare it with, and the gifts.
    fn restore(&mut self, saved: SavedMods) {
        for saved in saved.values {
            let is_saved = |p: &Property| (&p.owner, p.of, &p.name) == (&saved.owner, saved.of, &saved.name);
            let Some(at) = self.properties.iter().position(is_saved) else { continue };
            for (owner, value) in saved.values {
                self.set_property(at, owner, value);
            }
        }
        self.given = saved.given.into_iter().collect();
    }

    /// A save's part, for the [`Self::install`] that follows.
    pub fn stage(&mut self, saved: SavedMods) {
        self.loaded = Some(saved);
    }

    /// The load failed or was given up.
    pub(crate) fn abandon_load(&mut self) {
        self.loaded = None;
    }

    pub fn property(&self, property: usize, owner: i64) -> ScriptValue {
        let kept = self.values.get(&(property, owner)).copied();
        kept.or_else(|| self.properties.get(property).map(|p| p.default)).unwrap_or(ScriptValue::Nil)
    }

    pub fn set_property(&mut self, property: usize, owner: i64, value: ScriptValue) {
        let Some(declared) = self.properties.get(property).filter(|p| p.takes(value)) else { return };
        if value == declared.default {
            self.values.remove(&(property, owner));
        } else {
            self.values.insert((property, owner), value);
        }
    }

    pub fn given(&self, player: PlayerId) -> Option<&Given> {
        self.given.get(&player)
    }

    pub fn give(&mut self, player: PlayerId) -> &mut Given {
        self.given.entry(player).or_default()
    }

    /// Between games: what the last one's mods kept.
    pub(crate) fn clear(&mut self) {
        self.loaded = None;
        self.values.clear();
        self.given.clear();
        self.left.clear();
        self.converted.clear();
    }

    /// The values before the mods bring them up to date for a save, for [`Self::after_save`].
    pub fn before_save(&self) -> KeptValues {
        KeptValues(self.values.clone())
    }

    pub fn after_save(&mut self, kept: KeptValues) {
        self.values = kept.0;
    }

    fn is_units(&self, property: usize) -> bool {
        self.properties.get(property).is_some_and(|p| p.of == PropertyOf::Unit)
    }

    fn drop_left(&mut self) {
        let is_awaited = |unit: &i64| self.converted.iter().any(|(old, _)| old == unit);
        let (awaited, left): (Vec<_>, Vec<_>) = std::mem::take(&mut self.left).into_iter().partition(is_awaited);
        self.left = awaited;
        if left.is_empty() {
            return;
        }
        for property in (0..self.properties.len()).filter(|&p| self.is_units(p)).collect::<Vec<_>>() {
            for &unit in &left {
                self.values.remove(&(property, unit));
            }
        }
    }

    /// For the players' checks of each other's games; 0 when the mods keep nothing.
    pub fn checksum(&self) -> u32 {
        let values = self.values.iter().map(|(&(property, owner), &value)| {
            let (kind, bits) = saved(value);
            [property as u64, owner as u64, u64::from(kind), bits]
                .iter()
                .fold(FNV, |h, part| add(h, &part.to_le_bytes()))
        });
        let given = self.given.iter().filter(|(_, given)| !given.is_empty()).map(|(player, given)| {
            let mut hash = add(FNV, &[player.raw()]);
            for text in given.tags.iter().chain(&given.traits) {
                hash = add(add(hash, text.as_bytes()), &[0xff]);
            }
            let units = given.replacements.iter().flat_map(|r| [r.old, r.new].map(|unit| i32::from(unit.raw())));
            let hash = units.fold(hash, |h, unit| add(h, &unit.to_le_bytes()));
            given.layers.iter().fold(hash, |h, layer| {
                let words = layer_words(layer).into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
                add(add(h, layer.name.as_bytes()), &words)
            })
        });
        values.chain(given).fold(0, u32::wrapping_add)
    }

    /// A line for each value and gift, for a comparison of two players' games.
    pub fn dump(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (&(at, owner), value) in &self.values {
            if let Some(p) = self.properties.get(at) {
                lines.push(format!("{}: {}[{owner}].{} = {value:?}", p.owner, p.of.word(), p.name));
            }
        }
        lines.extend(self.given.iter().map(|(player, given)| format!("player {}: {given:?}", player.raw())));
        lines
    }
}

const FNV: u32 = 0x811c_9dc5;

fn add(hash: u32, bytes: &[u8]) -> u32 {
    bytes.iter().fold(hash, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// A value's type in a save, and its bits.
fn saved(value: ScriptValue) -> (u32, u64) {
    match value {
        ScriptValue::Nil => (0, 0),
        ScriptValue::Whole(n) => (1, n as u64),
        ScriptValue::Number(n) => (2, n.to_bits()),
        ScriptValue::YesNo(b) => (3, b.into()),
    }
}

/// The value that [`saved`] made this of.
fn read_value((kind, bits): (u32, u64)) -> ScriptValue {
    match kind {
        1 => ScriptValue::Whole(bits as i64),
        2 => ScriptValue::Number(f64::from_bits(bits)),
        3 => ScriptValue::YesNo(bits != 0),
        _ => ScriptValue::Nil,
    }
}

/// No layer of the name, in the place of a mode.
const NO_LAYER: u32 = u32::MAX;
/// In the place of a colour.
const NO_COLOR: u32 = u32::MAX;

/// A chosen layer past its name: the mode, the colour, the units and the epochs, each list after its length.
fn layer_words(chosen: &ChosenLayer) -> Vec<u32> {
    let Some(layer) = &chosen.laid else { return vec![NO_LAYER] };
    let mode = LayerMode::ALL.iter().position(|m| *m == layer.mode).map_or(NO_LAYER, |at| at as u32);
    let color = layer.color.map_or(NO_COLOR, |[red, green, blue]| u32::from_be_bytes([0, red, green, blue]));
    let mut words = vec![mode, color];
    for list in [&layer.units, &layer.epochs] {
        words.push(list.len() as u32);
        words.extend(list.iter().map(|&n| n as u32));
    }
    words
}

fn read_layer<F: SaveIo + ?Sized>(file: &mut F) -> Result<ChosenLayer, i32> {
    let name = read_text(file)?;
    let mode = read_word(file)?;
    if mode == NO_LAYER {
        return Ok(ChosenLayer { name, laid: None });
    }
    let mode = LayerMode::ALL.get(mode as usize).copied().ok_or(BAD)?;
    let color = Some(read_word(file)?).filter(|&word| word != NO_COLOR).map(|word| {
        let [_, red, green, blue] = word.to_be_bytes();
        [red, green, blue]
    });
    let mut lists = [Vec::new(), Vec::new()];
    for list in &mut lists {
        for _ in 0..read_word(file)? {
            list.push(read_word(file)? as i32);
        }
    }
    let [units, epochs] = lists;
    let laid = Some(TextureLayer { name: name.clone(), mode, color, units, epochs });
    Ok(ChosenLayer { name, laid })
}

fn whole(n: impl Into<i64>) -> ScriptValue {
    ScriptValue::Whole(n.into())
}

impl World {
    /// Whether a handler hears the event. A place that needs work for the event's arguments asks first.
    #[inline]
    pub fn hears(&self, event: SimEvent) -> bool {
        self.mods.events.has(event)
    }

    fn handlers(&self, event: SimEvent) -> Option<Arc<dyn Handlers>> {
        self.mods.handlers.clone().filter(|_| self.hears(event))
    }

    /// Tells the mods. A game that is being loaded tells nothing: its units and players are not all there.
    pub fn announce(&mut self, event: SimEvent, args: &[ScriptValue]) {
        let Some(handlers) = self.handlers(event) else { return };
        if crate::world::WorldView::from_world(self).is_some_and(|view| view.loading_saved_game()) {
            return;
        }
        handlers.call(self, event, args, None);
    }

    /// [`Self::announce`] with the unit in front of the arguments. Not one that is still being made: a script could not
    /// tell it from the next.
    pub fn announce_unit(&mut self, event: SimEvent, unit: impl UnitHandleKey, rest: &[ScriptValue]) {
        if self.hears(event) {
            let unit = self.script_unit(unit);
            if unit != ScriptValue::Nil {
                let args: Vec<_> = std::iter::once(unit).chain(rest.iter().copied()).collect();
                self.announce(event, &args);
            }
        }
    }

    /// A unit went over to another player, or became another one: told once the new unit is on the map.
    pub(crate) fn unit_converts(&mut self, unit: impl UnitHandleKey, new: impl UnitHandleKey) {
        if !self.hears(SimEvent::UnitConverted) {
            return;
        }
        match (self.script_unit(unit), self.script_unit(new), new.key()) {
            (ScriptValue::Whole(old), ScriptValue::Nil, Some(new)) => self.mods.converted.push((old, new)),
            (_, new, _) => self.announce_unit(SimEvent::UnitConverted, unit, &[new]),
        }
    }

    /// Asks a question that only the simulation asks: its handlers may change the game.
    pub fn ask_mods(&mut self, event: SimEvent, args: &[ScriptValue], answer: ScriptValue) -> ScriptValue {
        debug_assert!(event.is_question() && !event.interface_asks());
        let Some(handlers) = self.handlers(event) else { return answer };
        handlers.call(self, event, args, Some(answer)).unwrap_or(answer)
    }

    /// Asks a question that the interface asks too.
    pub fn inquire_mods(&self, event: SimEvent, args: &[ScriptValue], answer: ScriptValue) -> ScriptValue {
        debug_assert!(event.interface_asks());
        self.handlers(event).map_or(answer, |handlers| handlers.ask(self, event, args, answer))
    }

    /// [`Self::inquire_mods`] for a yes or no.
    pub fn inquire_yes(&self, event: SimEvent, args: &[ScriptValue], answer: bool) -> bool {
        self.inquire_mods(event, args, ScriptValue::YesNo(answer)) == ScriptValue::YesNo(true)
    }

    /// A mod's command, at its place among the tick's inputs. A game without handlers has no commands.
    pub fn run_mod_command(&mut self, player: Option<PlayerId>, bytes: &[u8]) {
        if let Some(handlers) = self.mods.handlers.clone() {
            handlers.command(self, player, bytes);
        }
    }

    /// A unit as the scripts have it: its saved id, nil for none and for one that has no id yet.
    pub fn script_unit(&self, unit: impl UnitHandleKey) -> ScriptValue {
        let id = self.units().get_by_handle(unit).map(|u| u.rts.unit_id).filter(|&id| id != u32::MAX);
        id.map_or(ScriptValue::Nil, whole)
    }

    /// A player as the scripts have it: its number.
    pub fn script_player(&self, player: impl crate::ids::PlayerKey) -> ScriptValue {
        self.player_by_handle(player).map_or(ScriptValue::Nil, |p| whole(p.raw_id()))
    }

    /// Whether the mods let a player have an upgrade of the civilization builder's. They are asked before it is paid.
    pub(crate) fn may_buy(&mut self, player: impl crate::ids::PlayerKey, upgrade: u32) -> bool {
        if !self.hears(SimEvent::CanBuyCivAttribute) {
            return true;
        }
        let args = [self.script_player(player), whole(upgrade >> crate::tech::civ::LEVEL_BITS)];
        self.ask_mods(SimEvent::CanBuyCivAttribute, &args, ScriptValue::YesNo(true)) == ScriptValue::YesNo(true)
    }

    /// The tags of a player's civilization, and what mods' handlers gave the player.
    pub fn mod_tags(&self, player: &Player) -> Vec<String> {
        crate::tech::traits::tags_of(&self.data.civilizations, player, self.given_to(player))
    }

    /// The texture layers a player has now, in the order they are laid: what handlers chose, its traits', then
    /// `everyone`'s. For the drawing.
    pub fn texture_layers<'a>(&'a self, player: &Player, everyone: &'a [TextureLayer]) -> Vec<&'a TextureLayer> {
        let given = self.given_to(player);
        let traits = crate::tech::traits::traits_of(&self.data.civilizations, player, given);
        let chosen = given.map_or(&[][..], |g| &g.layers);
        let tree = crate::tech::nodes::active_tree(self, player.handle());
        let Some(tree) = tree else { return Vec::new() };
        layers_of(self.tech().tree_fields(tree).current_epoch, chosen, &traits, everyone)
    }

    /// Whether any player may have a texture layer of its own.
    pub fn has_texture_layers(&self) -> bool {
        self.data.civilizations.traits.iter().any(|t| !t.layers.is_empty())
            || self.mods.given.values().any(|given| !given.layers.is_empty())
    }

    /// The node of a player's technology; none for an epoch.
    pub fn technology_node(
        &self,
        player: impl crate::ids::PlayerKey,
        id: TechnologyId,
    ) -> Option<(TechTreeId, TechNodeId)> {
        let tree = crate::tech::nodes::active_tree(self, player)?;
        let node = self.tech().tree_get(tree, id).filter(|_| !self.tech().is_epoch_id(id))?;
        (self.tech().node_data(node)?.fields.id == id).then_some((tree, node))
    }

    /// The unit is about to leave its player's counts: the mods hear of it and what they keep of it goes. Not while
    /// the whole game is torn down.
    pub(crate) fn unit_leaves(&mut self, unit: impl UnitHandleKey) {
        if crate::world::WorldView::from_world(self).is_some_and(|view| view.clearing()) {
            return;
        }
        self.announce_unit(SimEvent::UnitRemoved, unit, &[]);
        if let (false, ScriptValue::Whole(id)) = (self.mods.values.is_empty(), self.script_unit(unit)) {
            self.mods.left.push(id);
        }
    }

    pub(crate) fn unit_arrives(&mut self, unit: impl UnitHandleKey) {
        if let (false, ScriptValue::Whole(id)) = (self.mods.left.is_empty(), self.script_unit(unit)) {
            self.mods.left.retain(|&left| left != id);
        }
        self.announce_unit(SimEvent::UnitPlaced, unit, &[]);
        let new = unit.key();
        if let Some(at) = self.mods.converted.iter().position(|(_, unit)| Some(*unit) == new) {
            let (old, _) = self.mods.converted.remove(at);
            self.announce(SimEvent::UnitConverted, &[whole(old), self.script_unit(unit)]);
        }
    }

    /// Each player in turn, nature too.
    pub fn announce_player_ticks(&mut self) {
        if self.hears(SimEvent::PlayerTick) {
            for id in self.players().map(|(id, _)| id).collect::<Vec<_>>() {
                self.announce(SimEvent::PlayerTick, &[whole(id.raw())]);
            }
        }
    }

    /// The last thing of a tick; `over`: the game has ended.
    pub fn end_mods_tick(&mut self, over: bool) {
        if !over {
            self.announce(SimEvent::TickEnd, &[]);
        }
        if !self.mods.converted.is_empty() {
            // (a new unit that never came to the map)
            let mut converted = std::mem::take(&mut self.mods.converted);
            converted.retain(|(_, new)| self.units().get_by_handle(*new).is_some());
            self.mods.converted = converted;
        }
        self.mods.drop_left();
    }
}

/// What a save has of the mods: the values with their properties' names, since the next run of the game may have
/// other mods, and what the players were given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedMods {
    values: Vec<SavedProperty>,
    given: Vec<(PlayerId, Given)>,
}

#[derive(Clone, Debug, PartialEq)]
struct SavedProperty {
    owner: String,
    of: PropertyOf,
    name: String,
    values: Vec<(i64, ScriptValue)>,
}

impl SavedMods {
    pub(crate) fn capture(world: &World) -> Self {
        let mods = &world.mods;
        let values = mods.properties.iter().enumerate().map(|(at, p)| SavedProperty {
            owner: p.owner.clone(),
            of: p.of,
            name: p.name.clone(),
            values: mods
                .values
                .range((at, i64::MIN)..=(at, i64::MAX))
                .map(|(&(_, owner), &value)| (owner, value))
                .filter(|(owner, _)| p.of != PropertyOf::Unit || !mods.left.contains(owner))
                .collect(),
        });
        let given = mods.given.iter().filter(|(_, given)| !given.is_empty());
        Self {
            values: values.filter(|p| !p.values.is_empty()).collect(),
            given: given.map(|(player, given)| (*player, given.clone())).collect(),
        }
    }

    pub(crate) fn save<F: SaveIo + ?Sized>(&self, file: &mut F) -> i32 {
        self.write(file).err().unwrap_or(0)
    }

    fn write<F: SaveIo + ?Sized>(&self, file: &mut F) -> Result<(), i32> {
        write_count(file, self.values.len())?;
        for p in &self.values {
            write_text(file, &p.owner)?;
            write_text(file, &p.name)?;
            done(file.write_ulong(p.of as u32))?;
            write_count(file, p.values.len())?;
            for &(owner, value) in &p.values {
                let (kind, bits) = saved(value);
                for word in [owner as u32, kind, bits as u32, (bits >> 32) as u32] {
                    done(file.write_ulong(word))?;
                }
            }
        }
        write_count(file, self.given.len())?;
        for (player, given) in &self.given {
            done(file.write_ulong(player.raw().into()))?;
            for texts in [&given.tags, &given.traits] {
                write_count(file, texts.len())?;
                texts.iter().try_for_each(|text| write_text(file, text))?;
            }
            write_count(file, given.replacements.len())?;
            for r in &given.replacements {
                done(file.write_long(r.old.raw().into()))?;
                done(file.write_long(r.new.raw().into()))?;
            }
            write_count(file, given.layers.len())?;
            for layer in &given.layers {
                write_text(file, &layer.name)?;
                layer_words(layer).into_iter().try_for_each(|word| done(file.write_ulong(word)))?;
            }
        }
        Ok(())
    }

    /// `has_layers`: the save's version has the texture layers ([`crate::save_versions::EESaveHasTextureLayers`]).
    pub(crate) fn load<F: SaveIo + ?Sized>(file: &mut F, has_layers: bool) -> Result<Self, i32> {
        let mut state = Self::default();
        for _ in 0..read_word(file)? {
            let (owner, name) = (read_text(file)?, read_text(file)?);
            let of = PropertyOf::ALL.get(read_word(file)? as usize).copied().ok_or(BAD)?;
            let mut values = Vec::new();
            for _ in 0..read_word(file)? {
                let (owner, kind) = (read_word(file)? as i32, read_word(file)?);
                let bits = u64::from(read_word(file)?) | u64::from(read_word(file)?) << 32;
                values.push((owner.into(), read_value((kind, bits))));
            }
            state.values.push(SavedProperty { owner, of, name, values });
        }
        for _ in 0..read_word(file)? {
            let player = u8::try_from(read_word(file)?).ok().and_then(PlayerId::new).ok_or(BAD)?;
            let mut given = Given::default();
            for texts in [&mut given.tags, &mut given.traits] {
                for _ in 0..read_word(file)? {
                    texts.push(read_text(file)?);
                }
            }
            for _ in 0..read_word(file)? {
                let (old, new) = (read_word(file)? as i32, read_word(file)? as i32);
                given.replacements.extend(ReplacedUnit::from_numbers(old, new));
            }
            for _ in 0..if has_layers { read_word(file)? } else { 0 } {
                given.layers.push(read_layer(file)?);
            }
            state.given.push((player, given));
        }
        Ok(state)
    }
}

/// A block that no game wrote.
const BAD: i32 = -1;
/// The longest name a save may hold.
const LONGEST: usize = 4096;

fn done(status: i32) -> Result<(), i32> {
    if status == 0 {
        Ok(())
    } else {
        Err(status)
    }
}

fn write_count<F: SaveIo + ?Sized>(file: &mut F, count: usize) -> Result<(), i32> {
    done(file.write_ulong(count as u32))
}

fn read_word<F: SaveIo + ?Sized>(file: &mut F) -> Result<u32, i32> {
    let mut word = 0;
    done(file.read_ulong(&mut word))?;
    Ok(word)
}

/// The text's length and its bytes, four to a word.
fn write_text<F: SaveIo + ?Sized>(file: &mut F, text: &str) -> Result<(), i32> {
    let text = &text.as_bytes()[..text.len().min(LONGEST)];
    write_count(file, text.len())?;
    text.chunks(4).try_for_each(|chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        done(file.write_ulong(u32::from_le_bytes(word)))
    })
}

fn read_text<F: SaveIo + ?Sized>(file: &mut F) -> Result<String, i32> {
    let length = read_word(file)? as usize;
    if length > LONGEST {
        return Err(BAD);
    }
    let mut bytes = Vec::new();
    while bytes.len() < length {
        bytes.extend(read_word(file)?.to_le_bytes());
    }
    bytes.truncate(length);
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
