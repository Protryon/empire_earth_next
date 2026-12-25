//! What a player's civilization has from the running mods' traits (docs/MODS.md "Civilizations"): units in the place
//! of others, and units drawn as others.
//!
//! The traits follow from the purchased upgrades: they say which premade civilization the player has, and that one's
//! tags say which traits. Only the replacements that were made are state (`EeGameCivFields::replaced_units`), since
//! the player's technologies and units have changed with them. The changes to buttons, models and units go through the
//! event engine, as the game's own technologies make them.
//!
//! A mod's handler can give a player tags, traits and replacements in the game too ([`crate::mods::Given`]).

use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{GraphicObjectHandle, TechNodeId, TechTreeId};
use crate::mods::Given;
use crate::tech::civ::LEVEL_MASK;
use crate::tech::store::{TechNodeData, TechStore};
use crate::tech_tree_ids::EETechEffectKind;
use crate::world::{Player, UnitClass};
use ee_data::traits::{CivilizationMods, Look, LookModel, Replacement, Trait};

/// A unit type that a player has in the place of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplacedUnit {
    pub old: ClassId,
    pub new: ClassId,
}

impl ReplacedUnit {
    /// From the numbers of a save or a mod.
    pub fn from_numbers(old: i32, new: i32) -> Result<Self, String> {
        let class = |unit| ClassId::from_record(unit).ok_or_else(|| format!("there is no unit {unit}"));
        Ok(Self { old: class(old)?, new: class(new)? })
    }
}

/// How a player's trait draws a unit in an epoch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Drawn {
    /// The model (`None`: the unit's own).
    pub model: Option<GraphicObjectHandle>,
    pub scale: f32,
}

/// The tags of a player: its premade civilization's, then what mods' handlers gave it.
pub(crate) fn tags_of(mods: &CivilizationMods, player: &Player, given: Option<&Given>) -> Vec<String> {
    let premade = mods.premade_of(player.civilization.purchased_upgrades.as_slice());
    let own = premade.map_or_else(Vec::new, |file| mods.tags_of(file));
    own.into_iter().chain(given.into_iter().flat_map(|g| &g.tags).cloned()).collect()
}

/// The traits of a player, in the order the mods declared them: by its tags, by the upgrades it has bought, and those
/// given to it.
pub(crate) fn traits_of<'a>(mods: &'a CivilizationMods, player: &Player, given: Option<&Given>) -> Vec<&'a Trait> {
    if mods.traits.is_empty() {
        return Vec::new();
    }
    let tags = tags_of(mods, player, given);
    let bought = |level: i32| {
        let mut upgrades = player.civilization.purchased_upgrades.as_slice().iter();
        upgrades.any(|upgrade| (upgrade & LEVEL_MASK) as i32 == level)
    };
    let has = |t: &&Trait| {
        t.tags.iter().any(|tag| tags.contains(tag))
            || t.level.is_some_and(bought)
            || given.is_some_and(|given| given.traits.contains(&t.name))
    };
    mods.traits.iter().filter(has).collect()
}

/// The replacements that the player's traits and gifts ask for and that are not made: of each unit the first.
fn wanted(mods: &CivilizationMods, player: &Player, given: Option<&Given>) -> Vec<ReplacedUnit> {
    let done = &player.civilization.replaced_units;
    let of_traits = traits_of(mods, player, given).into_iter().flat_map(|t| &t.replacements);
    let of_traits = of_traits.map(|r| ReplacedUnit { old: r.old, new: r.new });
    let mut out: Vec<ReplacedUnit> = Vec::new();
    for r in of_traits.chain(given.into_iter().flat_map(|g| g.replacements.iter().copied())) {
        if !done.iter().any(|d| d.old == r.old) && !out.iter().any(|o| o.old == r.old) {
            out.push(r);
        }
    }
    out
}

/// The looks that the player's traits give a unit, in any epoch.
fn looks_of<'a>(
    mods: &'a CivilizationMods,
    player: &Player,
    given: Option<&Given>,
    unit_type: ClassId,
) -> Vec<&'a Look> {
    traits_of(mods, player, given).into_iter().flat_map(|t| &t.looks).filter(|l| l.unit == unit_type).collect()
}

/// What the traits say of a replacement: its button and its upgrades' name.
fn declared(mods: &CivilizationMods, made: ReplacedUnit) -> Option<&Replacement> {
    mods.traits.iter().flat_map(|t| &t.replacements).find(|r| (r.old, r.new) == (made.old, made.new))
}

impl crate::World {
    /// What mods' handlers gave the player.
    pub(crate) fn given_to(&self, player: &Player) -> Option<&Given> {
        self.mods.given(u8::try_from(player.raw_id()).ok().and_then(crate::ids::PlayerId::new)?)
    }

    /// The traits a player has, in the order the mods declared them.
    pub fn player_traits(&self, player: &Player) -> Vec<&Trait> {
        traits_of(&self.data.civilizations, player, self.given_to(player))
    }

    /// The units the player has in the place of others, in the order they were replaced.
    pub(crate) fn replaced_units(&self, player: impl crate::ids::PlayerKey) -> &[ReplacedUnit] {
        self.player_by_handle(player).map_or(&[], |p| &p.civilization.replaced_units)
    }

    /// The technology that makes a unit class for a player: that of the unit it stands in for, else its own.
    pub fn technology_of(&self, player: Option<&Player>, class: &UnitClass) -> Option<TechnologyId> {
        let made = player.and_then(|p| p.civilization.replaced_units.iter().find(|r| r.new == class.fields.unit_type));
        made.and_then(|r| self.class(r.old)).unwrap_or(class).fields.technology
    }

    /// The classes a player's `tree` can make now with the node that makes each, by class. A class's node is the one
    /// the tree has for its technology. The walk starts from the nodes: few of them pass, and a class is only looked
    /// at then.
    pub(crate) fn available_units(&self, player: &Player, tree: TechTreeId) -> Vec<(ClassId, TechNodeId)> {
        let store = self.tech();
        let mut units = Vec::new();
        for &epoch in store.tree_fields(tree).epochs() {
            let nodes = store.lists(epoch).into_iter().flat_map(|lists| lists.nodes.values());
            for &node in std::iter::once(&epoch).chain(nodes) {
                // most nodes fail on their own flag, before their data is read
                if !store.node(node).is_some_and(|n| n.fields.is_available) {
                    continue;
                }
                let Some(data) = store.node_data(node).map(|d| &d.fields).filter(|d| d.makes_unit) else { continue };
                if !self.tech_available(node) || store.is_obsolete(node) {
                    continue;
                }
                let Some(made) = data.unit_class else { continue };
                let technology = self.class(made).and_then(|c| self.technology_of(Some(player), c));
                if technology.is_some_and(|technology| store.tree_get(tree, technology) == Some(node)) {
                    units.push((made, node));
                }
            }
        }
        units.sort_by_key(|&(class, _)| class);
        units.dedup();
        units
    }

    /// How the player's traits draw a unit in an epoch; None when no look of theirs is of that unit in any.
    pub(crate) fn drawn_as(&self, player: &Player, unit_type: ClassId, epoch: i32) -> Option<Drawn> {
        let looks = looks_of(&self.data.civilizations, player, self.given_to(player), unit_type);
        if looks.is_empty() {
            return None;
        }
        let own = self.class(unit_type)?.fields.scale;
        let (model, scale) = match looks.into_iter().find(|l| l.epochs.contains(&epoch)).map(|l| l.model) {
            Some(LookModel::Unit(other)) => {
                let class = self.class(other)?;
                (class.links.model, class.fields.scale)
            }
            Some(LookModel::Graphic(row)) => (GraphicObjectHandle::from_media_index(&self.data, row as u32), own),
            None => (None, own),
        };
        Some(Drawn { model, scale })
    }

    /// The button that the player's traits give the technology that makes a unit type, in an epoch.
    pub(crate) fn shown_button(&self, player: &Player, unit_type: ClassId, epoch: i32) -> Option<i32> {
        let mods = &self.data.civilizations;
        if let Some(made) = player.civilization.replaced_units.iter().find(|r| r.new == unit_type) {
            return declared(mods, *made)?.button;
        }
        looks_of(mods, player, self.given_to(player), unit_type).into_iter().find(|l| l.epochs.contains(&epoch))?.button
    }

    /// The player's technology that makes the old unit makes the new one: its data a copy of its own, with the new
    /// unit's name and price, and the new unit's own technology hidden from the player. The upgrades into the old unit
    /// are named after the new one -> false when no
    /// technology of the player's makes the old unit.
    fn replace_technology(&mut self, tree: TechTreeId, made: ReplacedUnit) -> bool {
        self.make_instead(tree, made).is_some()
    }

    fn make_instead(&mut self, tree: TechTreeId, made: ReplacedUnit) -> Option<()> {
        let (maker, own) = (self.class(made.old)?.fields.technology, self.class(made.new)?.fields.technology);
        let upgrade_name = declared(&self.data.civilizations, made).and_then(|r| r.upgrade_name);
        let node = self.tech().tree_get(tree, maker?)?;
        let data = self.tech().node_data(node)?;
        if !data.fields.makes_unit || data.fields.unit_class != Some(made.old) {
            return None;
        }
        let own = own.and_then(|own| self.tech().tree_get(tree, own)).filter(|&own| own != node);
        let price = own.and_then(|own| self.tech().node_data(own)).cloned();
        let store = self.tech_mut();
        let data = store.own_data(node);
        data.fields.unit_class = Some(made.new);
        if let Some(TechNodeData { fields, classes, .. }) = price {
            data.fields.costs = fields.costs;
            data.fields.cost_resource = fields.cost_resource;
            data.fields.build_time = fields.build_time;
            data.fields.name_id = fields.name_id;
            data.classes.costs = classes.costs;
        }
        if let Some(own) = own {
            store.fields_mut(own).scen_editor_obsoleted = true;
        }
        if let Some(name) = upgrade_name {
            for upgrade in store.upgrades_into(tree, made.old) {
                store.own_data(upgrade).fields.name_id = name;
            }
        }
        Some(())
    }
}

impl TechStore {
    /// The technologies whose research turns units into this type and into nothing else.
    fn upgrades_into(&self, tree: TechTreeId, unit_type: ClassId) -> Vec<TechNodeId> {
        let is_upgrade = |node: &TechNodeId| {
            let event = self.node_data(*node).map_or(0, |data| data.fields.researched_event);
            let Some(row) = self.events.event_by_id(event).filter(|_| event > 0) else { return false };
            let effects = row.effects.iter().filter_map(|&i| self.events.effect_by_index(i as u32));
            let mut into = effects
                .filter(|e| e.kind() == Some(EETechEffectKind::kTechEffectConvertUnits))
                .map(|e| e.new_unit_class)
                .peekable();
            into.peek().is_some() && into.all(|new| new == Some(unit_type))
        };
        self.node_keys(tree, None).filter_map(|id| self.tree_get(tree, id)).filter(is_upgrade).collect()
    }
}

#[cfg(not(test))]
mod live {
    use super::{traits_of, wanted, ReplacedUnit};
    use crate::ids::{AreaEffectId, ButtonHandle, ClassId, PlayerHandle, TechnologyId};
    use crate::scenario::event::{run_trait_effect, set_model, EeScenarioEvEffect};
    use crate::tech::nodes::active_tree;
    use crate::tech_tree_ids::EETechEffectKind;
    use crate::world::game_hooks::GameWorld;
    use crate::World;

    /// An effect that names nothing.
    fn effect() -> EeScenarioEvEffect {
        EeScenarioEvEffect {
            unit_set: -1,
            media_index: -1,
            technology: -1,
            attribute: -1,
            sound_id: -1,
            button: -1,
            area_effect: AreaEffectId::new(-1),
            run_on_load: 1,
            ..Default::default()
        }
    }

    /// The button that the player's traits give the technology of a unit, unless it has none or has that one.
    fn show_button(owner: &dyn GameWorld, player: PlayerHandle, unit_type: ClassId, epoch: i32, world: &mut World) {
        let Some((p, class)) = world.player_by_handle(player).zip(world.class(unit_type)) else { return };
        let technology = world.technology_of(Some(p), class);
        let Some(button) = world.shown_button(p, unit_type, epoch) else { return };
        let shown = active_tree(world, player)
            .and_then(|tree| world.tech().tree_get(tree, technology?))
            .and_then(|node| world.tech().fields(node).button);
        if shown.is_some() && shown != ButtonHandle::from_index(&world.data, button) {
            let e = EeScenarioEvEffect {
                technology: TechnologyId::to_record(technology),
                button,
                kind: EETechEffectKind::kTechEffectButton as i32,
                ..effect()
            };
            run_trait_effect(owner, player, e, TechnologyId::of_epoch(epoch), world);
        }
    }

    fn epoch_of(world: &World, player: PlayerHandle) -> Option<i32> {
        Some(world.tech().tree_fields(active_tree(world, player)?).current_epoch)
    }

    /// The technology and its button, for a replacement that the player has (in `replaced_units`) or has got now.
    fn replace(owner: &dyn GameWorld, player: PlayerHandle, made: ReplacedUnit, world: &mut World) -> bool {
        let Some((tree, epoch)) = active_tree(world, player).zip(epoch_of(world, player)) else {
            return false;
        };
        let has = world.replace_technology(tree, made);
        if has {
            show_button(owner, player, made.new, epoch, world);
        }
        has
    }

    /// The player's units of the old type become units of the new one.
    pub(crate) fn convert_units(owner: &dyn GameWorld, player: PlayerHandle, units: ReplacedUnit, world: &mut World) {
        let e = EeScenarioEvEffect {
            unit_class: Some(units.old),
            new_unit_class: Some(units.new),
            kind: EETechEffectKind::kTechEffectConvertUnits as i32,
            ..effect()
        };
        run_trait_effect(owner, player, e, TechnologyId::of_epoch(0), world);
    }

    /// The player's traits applied: every unit replaced that is not yet, then the looks of the epoch. `convert`: the
    /// player's units become the new ones; without it they stay, as a saved game or a scenario has them.
    pub fn apply(owner: &dyn GameWorld, player: PlayerHandle, convert: bool, world: &mut World) {
        let mods = world.data.civilizations.clone();
        let Some(p) = world.player_by_handle(player) else { return };
        let (index, wanted) = (p.raw_id(), wanted(&mods, p, world.given_to(p)));
        for made in wanted {
            let r = made;
            if world.class(r.old).is_none() || world.class(r.new).is_none() {
                continue;
            }
            if let Some(p) = world.player_by_handle_mut(player) {
                p.civilization.replaced_units.push(made);
            }
            let has = replace(owner, player, made, world);
            let why = if has { "" } else { " (no technology of the player makes it)" };
            let line = format!("mods: player {index} has unit {} in place of unit {}{why}\n", r.new.raw(), r.old.raw());
            ee_base::error::debug_out(line.as_bytes());
            if convert {
                convert_units(owner, player, r, world);
            }
        }
        if let Some(epoch) = epoch_of(world, player) {
            show_epoch(owner, player, epoch, world);
        }
    }

    /// The technologies of the replaced units made again, in a tree that was copied from the database: before the
    /// saved research runs in it.
    pub(crate) fn restore(owner: &dyn GameWorld, player: PlayerHandle, world: &mut World) {
        for made in world.replaced_units(player).to_vec() {
            replace(owner, player, made, world);
        }
    }

    /// The looks that the player's traits give in an epoch. The epoch's own events have run.
    pub(crate) fn show_epoch(owner: &dyn GameWorld, player: PlayerHandle, epoch: i32, world: &mut World) {
        let mods = world.data.civilizations.clone();
        let Some(p) = world.player_by_handle(player) else { return };
        let mut units: Vec<ClassId> = Vec::new();
        for look in traits_of(&mods, p, world.given_to(p)).into_iter().flat_map(|t| &t.looks) {
            if !units.contains(&look.unit) {
                units.push(look.unit);
            }
        }
        for unit_type in units {
            show_button(owner, player, unit_type, epoch, world);
            let drawn = world.player_by_handle(player).and_then(|p| world.drawn_as(p, unit_type, epoch));
            if drawn.is_some_and(|drawn| drawn.model.is_some()) {
                set_model(owner, player, unit_type, epoch, world);
            }
        }
    }
}
#[cfg(not(test))]
pub use live::apply;
#[cfg(not(test))]
pub(crate) use live::{convert_units, restore, show_epoch};

#[cfg(test)]
#[path = "traits_tests.rs"]
mod tests;
