//! The graphics that players are about to see: the preloader loads them, so that few graphics load at their first
//! drawing. This only reads the World, and nothing in the simulation depends on the result.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::geom::graphic_store::GraphicRow;
use crate::ids::{ClassId, PlayerId};
use crate::tech::calamity_class::{ClassAsset, ClassKey};
use crate::world::unit_class_fields::EE_UNIT_CLASS_EFFECTS;
use crate::world::Player;
use crate::World;

/// The technology kind that casts a calamity.
const KIND_CALAMITY: i32 = 5;
/// The event effects that show something new.
const EFFECT_ATTRIBUTE: i32 = 2;
const EFFECT_UNIT_MODEL: i32 = 6;
const EFFECT_CONVERT_UNITS: i32 = 0x13;
/// The attribute that gives a class an area effect.
const ATTRIBUTE_AREA_EFFECT: i32 = 0x28;
/// An airport's rally flags.
const RALLY_FLAGS: [u32; 4] = [0xd4, 0xd5, 0xd6, 0xf5];

/// The marks of orders and selections, rain and snow, and the three effects that every player had loaded: any match
/// can show them.
const SHARED_EFFECTS: [u32; 13] = [0xb8, 0xb9, 0xba, 0xbc, 0x56, 0x60, 0x62, 0xd2, 0x54, 0xac, 271, 274, 275];

/// Collects graphics, each once, in the order found.
pub struct GraphicsNeeded<'w> {
    world: &'w World,
    seen: BTreeSet<usize>,
    /// A class looks different to each player, by the player's upgrades.
    classes: BTreeSet<(PlayerId, i32)>,
    rows: Vec<Arc<GraphicRow>>,
}

impl<'w> GraphicsNeeded<'w> {
    pub fn new(world: &'w World) -> Self {
        Self { world, seen: BTreeSet::new(), classes: BTreeSet::new(), rows: Vec::new() }
    }

    pub fn finish(self) -> Vec<Arc<GraphicRow>> {
        self.rows
    }

    /// Everything on the map, and everything the players can build in their present epoch.
    pub fn match_start(&mut self) {
        let world = self.world;
        SHARED_EFFECTS.into_iter().for_each(|effect| self.effect_id(effect));
        for (_, media) in &world.data().animals {
            self.media(*media);
        }
        for (_, unit) in world.units().iter() {
            let Some(owner) = unit.rts.mPlayer else { continue };
            let Some(class) = unit.unit.mUnitClass.and_then(|class| world.class(class)) else { continue };
            self.class(owner, class.fields.mUnitType as i32);
            self.object(super::uu_body::linked_graphic(world, unit, Some(class)).raw());
        }
        for (id, player) in world.players() {
            self.civilization(player);
            let Some(tree) = player.objects.mTechnologies else { continue };
            let fields = world.tech().tree_fields(tree);
            for epoch in fields.mStartEpoch..=fields.mCurrentEpoch {
                if let Some(epoch) = world.tech().tree(tree).and_then(|tree| tree.epoch(i64::from(epoch))) {
                    self.epoch(id, epoch);
                }
            }
        }
    }

    /// What the powers of the player's civilization show.
    fn civilization(&mut self, player: &Player) {
        use crate::tech::civ::{find_power_rule, level_powers, LEVEL_MASK, POWER_FIRST};
        let rules = &self.world.data().rules;
        for upgrade in player.civilization.mPurchasedUpgrades.as_slice() {
            for power in level_powers(rules, upgrade & LEVEL_MASK) {
                for effect in find_power_rule(rules, power - POWER_FIRST).into_iter().flat_map(|rule| &rule.effects) {
                    if effect.action == ee_data::generated::rules_gen::K_POWER_LOAD_EFFECT {
                        self.effect_id(effect.effect as u32);
                    }
                }
            }
        }
    }

    /// What a technology shows once it is researched; for an epoch, everything it offers.
    pub fn technology(&mut self, owner: PlayerId, technology: i32) {
        let world = self.world;
        let Some(tree) = world.player(owner).and_then(|player| player.objects.mTechnologies) else { return };
        let Some(node) = world.tech().tree_get(tree, technology) else { return };
        if world.tech().lists(node).is_some() {
            self.epoch(owner, node);
        } else {
            self.node(owner, node);
        }
    }

    fn epoch(&mut self, owner: PlayerId, epoch: crate::ids::TechNodeId) {
        let tech = self.world.tech();
        for node in tech.epoch_nodes(epoch) {
            // Nobody can have what the scenario editor hides, such as the campaigns' heroes in any other game.
            if !tech.is_obsolete(node) && !tech.fields(node).mScenEditorObsoleted {
                self.node(owner, node);
            }
        }
    }

    fn node(&mut self, owner: PlayerId, node: crate::ids::TechNodeId) {
        let world = self.world;
        let Some(data) = world.tech().node_data(node).map(|data| data.fields) else { return };
        if data.mMakesUnit {
            self.class(owner, data.mUnitClass);
        }
        if data.mKind == KIND_CALAMITY {
            self.calamity(owner, data.mCalamity);
        }
        let count = world.tech().research_step(node, None, None).0;
        for index in 0..count {
            let step = world.tech().research_step(node, Some(index), None).1;
            let Some(effect) = step.and_then(|step| step.effect) else { continue };
            match effect.mKind {
                EFFECT_ATTRIBUTE if effect.mAttribute == ATTRIBUTE_AREA_EFFECT => {
                    self.area_template(effect.mAreaEffect as u32);
                }
                EFFECT_UNIT_MODEL => {
                    if let Some(row) = world.graphics().at_index(effect.mMediaIndex as u32) {
                        self.row(row.clone());
                    }
                }
                EFFECT_CONVERT_UNITS => self.class(owner, effect.mNewUnitClass),
                _ => {}
            }
        }
    }

    fn calamity(&mut self, owner: PlayerId, id: u32) {
        let Some(class) = self.world.calamity_classes.class(ClassKey::Index(id)) else { return };
        for asset in class.assets() {
            match asset {
                ClassAsset::Effect(effect) => self.effect(Some(effect)),
                ClassAsset::Unit(class) => self.class(owner, class),
                ClassAsset::Sound(_) | ClassAsset::Buttons(_) => {}
            }
        }
    }

    /// A unit type as `owner` sees it, with what it builds up from, fires, leaves behind and brings along.
    pub fn class(&mut self, owner: PlayerId, unit_type: i32) {
        use ee_data::known::unit::{B_AIRPORT, B_AIRPORT_RUNWAY, B_FARM, B_GRANARY, B_GRANARY_IMPROVED};
        if !self.classes.insert((owner, unit_type)) {
            return;
        }
        let world = self.world;
        let class = u16::try_from(unit_type).ok().and_then(|id| world.class(ClassId::new(id)));
        let Some(class) = class else { return };
        self.object(super::uu_body::foundation_graphic(world, Some(owner), Some(class)).raw());
        match world.player(owner).and_then(|player| upgrade(world, player, unit_type)) {
            Some(upgrade) => {
                self.object(upgrade.links.mModel.raw());
                for template in upgrade.fields.mAreaEffectTemplates {
                    self.area_template(template as u32);
                }
            }
            None => self.object(class.links.mModel.raw()),
        }
        if super::uck_dispatch::priest_media(super::kinds::class_kinds_of(class.fields.mCategory)) {
            self.effect_id(crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32);
        }
        for index in 0..EE_UNIT_CLASS_EFFECTS {
            self.effect(class.links.effect_member(index));
        }
        // Projectile, scaffolding, death, death spawn and remains. A packed class is a unit type of its own.
        for related in [0, 1, 2, 3, 5].into_iter().filter_map(|index| class.links.related_class(index)) {
            if let Some(related) = world.class(related) {
                self.class(owner, related.fields.mUnitType as i32);
            }
        }
        if unit_type == B_AIRPORT {
            self.class(owner, B_AIRPORT_RUNWAY);
            RALLY_FLAGS.into_iter().for_each(|flag| self.effect_id(flag));
        } else if unit_type == B_GRANARY || unit_type == B_GRANARY_IMPROVED {
            self.class(owner, B_FARM);
        }
    }

    fn area_template(&mut self, index: u32) {
        let Some(links) = self.world.area_template(index).map(|template| template.links) else { return };
        for effect in [links.mGraphicEffect, links.mGraphicEffect18].into_iter().flatten() {
            self.effect(Some(effect));
        }
        if let Some(media) = links.mMedia {
            self.media(media.raw());
        }
    }

    /// A graphic or a graphic effect.
    fn media(&mut self, handle: usize) {
        self.object(handle);
        self.effect(crate::world::graphic_effects::GraphicEffectId::from_handle(handle));
    }

    /// A graphic effect by its number in the database, with the effects linked to it.
    pub fn effect_id(&mut self, id: u32) {
        self.effect(self.world.shared.graphic_effects.id(id));
    }

    fn effect(&mut self, effect: Option<crate::world::graphic_effects::GraphicEffectId>) {
        let Some(effect) = effect else { return };
        let world = self.world;
        for row in world.shared.graphic_effects.media_rows(world.graphics(), effect) {
            self.row(row);
        }
    }

    fn object(&mut self, handle: usize) {
        if let Some(row) = self.world.graphics().lookup(handle) {
            self.row(row.clone());
        }
    }

    fn row(&mut self, row: Arc<GraphicRow>) {
        if self.seen.insert(Arc::as_ptr(&row) as usize) {
            self.rows.push(row);
        }
    }
}

fn upgrade<'w>(world: &'w World, player: &Player, unit_type: i32) -> Option<&'w crate::world::UnitClassUpgrade> {
    world.upgrade(*player.objects.upgrades.get(usize::try_from(unit_type).ok()?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::graphic_store::{GraphicDefinition, GraphicTable};
    use crate::world::unit_class_fields::GraphicObjectHandle;

    #[test]
    fn a_match_start_lists_what_an_epoch_offers_but_nothing_hidden_that_is_not_on_the_map() {
        let mut world = World::new();
        let mut table = GraphicTable::default();
        let models = [(); 3].map(|()| table.push(GraphicDefinition::default()));
        world.install_graphics(table);
        for (id, model) in (1_u16..).zip(models) {
            let mut class = crate::world::UnitClass::new();
            class.fields.mUnitType = id.into();
            class.links.mModel = GraphicObjectHandle::from_raw(model);
            world.unit_classes_mut().insert(ClassId::new(id), class);
        }

        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.prepare_epoch(tree, 0);
        for (id, class) in (1000..).zip(1..=3) {
            let node = store.prepare_node(epoch);
            let (fields, data) = store.node_and_data_mut(node).unwrap();
            (data.fields.mID, data.fields.mMakesUnit, data.fields.mUnitClass) = (id, true, class);
            // Hidden by the scenario editor, and obsolete.
            (fields.mScenEditorObsoleted, fields.mIsObsolete) = (class == 2, class == 3);
            store.index_database_node(epoch, 0, node);
        }
        let mut player = Box::new(Player::new());
        player.objects.mTechnologies = Some(tree);
        world.set_player(PlayerId::new(1).unwrap(), player);

        let listed = |world: &World| {
            let mut needed = GraphicsNeeded::new(world);
            needed.match_start();
            needed
                .finish()
                .iter()
                .map(|row| world.graphics().rows().position(|r| Arc::ptr_eq(r, row)))
                .collect::<Vec<_>>()
        };
        assert_eq!(listed(&world), [Some(0)]);

        // A scenario, or the editor's Test game, that places the hidden one shows it from the start.
        let mut hero = Box::new(crate::world::Unit::new(false));
        hero.rts.mPlayer = PlayerId::new(1);
        hero.unit.mUnitClass = Some(ClassId::new(2));
        world.units_mut().insert(hero, false);
        assert_eq!(listed(&world), [Some(1), Some(0)]);
    }
}
