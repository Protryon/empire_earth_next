//! What a mod's handler does to a player (docs/MODS.md "Players"). Each change goes the way the game's own scenario
//! effects and orders go, so that whatever follows from it follows here as well.

use crate::game_ids::ResourceType;
use crate::ids::TechnologyId;
use crate::ids::{PlayerHandle, TechNodeId, TechTreeId};
use crate::tech::nodes::{active_tree, BoundTree};
use crate::tech::traits::ReplacedUnit;
use crate::tech_tree_ids::EETechKind;
use crate::world::game_hooks::GameWorld;
use crate::World;
use ee_data::traits::{ChosenLayer, LayerChoice};

/// A technology of a player.
#[derive(Clone, Copy)]
struct Owned {
    tree: TechTreeId,
    node: TechNodeId,
}

/// The player whose game a handler changes.
#[derive(Clone, Copy)]
pub struct PlayerChange<'a> {
    pub owner: &'a dyn GameWorld,
    pub player: PlayerHandle,
}

impl PlayerChange<'_> {
    fn technology(self, id: TechnologyId, world: &World) -> Result<Owned, String> {
        let owned = world.technology_node(self.player, id).map(|(tree, node)| Owned { tree, node });
        owned.ok_or_else(|| "the player has no technology of that id".into())
    }

    fn tree(self, owned: Owned, world: &World) -> BoundTree {
        BoundTree::live(&world.shared, owned.tree)
    }

    /// Whether the technology is that of a unit the player has in place of another, which the other's makes.
    fn is_replacing(self, technology: TechnologyId, world: &World) -> bool {
        let class = |unit: i32| world.class(crate::ids::ClassId::new(u16::try_from(unit).ok()?));
        let mut made = world.replaced_units(self.player).iter().filter_map(|r| class(r.new));
        made.any(|class| class.fields.technology == Some(technology))
    }

    /// Hides a technology from the player, with those that need it, or shows it again, with those it needs.
    pub fn show_technology(self, id: TechnologyId, shown: bool, world: &mut World) -> Result<(), String> {
        let owned = self.technology(id, world)?;
        if shown && self.is_replacing(id, world) {
            return Err("the technology of a unit the player has in place of another, which that one's makes".into());
        }
        let hidden = |world: &World, node| world.tech().fields(node).scen_editor_obsoleted;
        let store = world.tech();
        let nodes = store.node_keys(owned.tree, None).filter_map(|id| Some((id, store.tree_get(owned.tree, id)?)));
        let turned: Vec<_> = nodes.filter(|&(_, node)| hidden(world, node) == shown).collect();
        let tree = self.tree(owned, world);
        tree.walk_in(self.owner).set_editor_obsoleted(owned.node, !shown, true, world);
        for (id, node) in turned {
            if hidden(world, node) == shown {
                continue;
            }
            if !shown {
                self.leave_queues(node, world);
            } else if self.is_replacing(id, world) {
                tree.walk_in(self.owner).set_editor_obsoleted(node, true, false, world);
            } else {
                for prerequisite in world.researched_prerequisites(owned.tree, node) {
                    tree.walk_in(self.owner).require(id, prerequisite, world);
                }
            }
        }
        world.update_tech_interface(owned.tree, false);
        Ok(())
    }

    /// Takes the units that a technology makes out of the player's queues.
    fn leave_queues(self, node: TechNodeId, world: &mut World) {
        let made = world.tech().node_data(node).map(|d| &d.fields).filter(|d| d.makes_unit);
        let class = made.and_then(|d| world.unit_classes().handle_at(usize::try_from(d.unit_class).ok()?));
        if class.is_some() {
            let mut game = crate::units::uu_body::game::Game::for_owner(self.owner);
            crate::units::uu_body::replace_queued_technology(&mut game, Some(self.player), class, None, world);
        }
    }

    /// Researches a technology, whatever it needs, or every epoch up to the one of that number.
    pub fn research(self, id: TechnologyId, world: &mut World) -> Result<(), String> {
        if world.tech().is_epoch_id(id) {
            return self.research_epoch(id.raw(), world);
        }
        let owned = self.technology(id, world)?;
        let (fields, data) = (world.tech().fields(owned.node), world.tech().node_data(owned.node));
        if fields.is_researched {
            return Ok(());
        }
        let refused = if data
            .is_some_and(|d| d.fields.makes_unit || d.fields.kind() == Some(EETechKind::kTechKindRepeatable))
        {
            Some("a unit's technology is built, not researched (the event age_gate makes one available before its age)")
        } else if fields.scen_editor_obsoleted {
            Some("the technology is hidden (player:show_tech shows it)")
        } else {
            world.tech().is_obsolete(owned.node).then_some("the technology is obsolete")
        };
        if let Some(why) = refused {
            return Err(why.into());
        }
        let tree = self.tree(owned, world);
        tree.walk_in(self.owner).make_available(owned.node, world);
        tree.walk_in(self.owner).research(id, None, world);
        let done = world.tech().fields(owned.node).is_researched;
        done.then_some(()).ok_or_else(|| "the game did not research it".into())
    }

    fn research_epoch(self, epoch: i32, world: &mut World) -> Result<(), String> {
        let tree = active_tree(world, self.player).ok_or("the player has no technologies")?;
        let fields = world.tech().tree_fields(tree);
        if epoch > fields.end_epoch {
            return Err("the epoch is past the game's last".into());
        }
        for next in fields.current_epoch + 1..=epoch {
            let Some(node) = world.tech().tree_fields(tree).epoch(next.into()) else { break };
            world.tech_mut().fields_mut(node).is_available = true;
            BoundTree::live(&world.shared, tree).walk_in(self.owner).research(
                TechnologyId::of_epoch(next),
                None,
                world,
            );
            if world.tech().tree_fields(tree).current_epoch != next {
                return Err("the game did not research an epoch on the way".into());
            }
        }
        Ok(())
    }

    /// Takes all the amounts (food, wood, stone, gold, iron) or, when the player has too little of one, none.
    pub fn spend(self, amounts: [i32; 5], world: &mut World) -> bool {
        let Some(player) = world.player_by_handle(self.player) else { return false };
        let stock = &player.saved.resource_caps;
        if ResourceType::STOCKED
            .into_iter()
            .zip(amounts)
            .any(|(resource, amount)| stock.get(resource.index()).is_none_or(|&has| has < amount))
        {
            return false;
        }
        for (resource, amount) in ResourceType::STOCKED.into_iter().zip(amounts).filter(|(_, amount)| *amount > 0) {
            crate::units::player_kind::add_resource_in(world, self.player, resource, -amount);
        }
        true
    }

    /// Makes the player's units of one type units of another.
    pub fn convert_units(self, units: ReplacedUnit, world: &mut World) -> Result<(), String> {
        self.has_class(units.old, world)?;
        self.has_class(units.new, world)?;
        if units.old != units.new {
            crate::tech::traits::convert_units(self.owner, self.player, units, world);
        }
        Ok(())
    }

    fn has_class(self, unit: i32, world: &World) -> Result<(), String> {
        let upgrades = world.player_by_handle(self.player).map(|p| &p.objects.upgrades);
        let known = usize::try_from(unit).ok().zip(upgrades).and_then(|(at, upgrades)| upgrades.get(at));
        let known = known.is_some_and(|stats| stats.is_some()) && world.unit_classes().at(unit as usize).is_some();
        known.then_some(()).ok_or_else(|| format!("there is no unit {unit}"))
    }

    pub fn add_tag(self, tag: String, world: &mut World) {
        self.give(world, |given| {
            if !given.tags.contains(&tag) {
                given.tags.push(tag);
            }
        });
    }

    /// A declared trait, by its name among all mods'.
    pub fn give_trait(self, name: String, world: &mut World) {
        self.give(world, |given| {
            if !given.traits.contains(&name) {
                given.traits.push(name);
            }
        });
    }

    /// The player makes one unit in place of another from now on, and its units of that type become the new one.
    pub fn replace_unit(self, units: ReplacedUnit, world: &mut World) -> Result<(), String> {
        self.has_class(units.old, world)?;
        self.has_class(units.new, world)?;
        if world.replaced_units(self.player).iter().any(|r| r.old == units.old && r.new != units.new) {
            return Err("the player has another unit in its place already".into());
        }
        self.give(world, |given| {
            if !given.replacements.contains(&units) {
                given.replacements.push(units);
            }
        });
        Ok(())
    }

    /// Lays a texture layer on the player's units, hides those of a name or forgets the choice. Only the looks change.
    pub fn choose_layer(self, name: String, choice: LayerChoice, world: &mut World) {
        let Some(id) = world.player_id_of_addr(self.player) else { return };
        let layers = &mut world.mods.give(id).layers;
        layers.retain(|chosen| chosen.name != name);
        match choice {
            LayerChoice::Laid(layer) => layers.push(ChosenLayer { name, laid: Some(layer) }),
            LayerChoice::Hidden => layers.push(ChosenLayer { name, laid: None }),
            LayerChoice::Declared => {}
        }
    }

    fn give(self, world: &mut World, gift: impl FnOnce(&mut super::Given)) {
        if let Some(id) = world.player_id_of_addr(self.player) {
            gift(world.mods.give(id));
            crate::tech::traits::apply(self.owner, self.player, true, world);
        }
    }
}
