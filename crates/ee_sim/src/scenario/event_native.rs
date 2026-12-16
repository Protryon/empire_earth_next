//! Live effects on units, player upgrades, technologies and media.
//! Unit and technology mutations may re-enter the event engine.

use crate::ids::{StatsHandle, TechNodeId};
use crate::scenario::event::*;
use crate::tech::{nodes::ActiveTree, tree_objects as to};
use crate::units::player::PlayerQuery;
use crate::units::upgrade_media::MediaSlot;
use std::num::NonZeroUsize;

impl EventEffects for EeScenarioEvGame<'_> {
    fn loading(&mut self) -> bool {
        self.scene.view.is_some_and(|w| w.loading_saved_game())
    }
    fn player(&mut self, index: i32) -> u64 {
        self.scene.player(index as usize).unwrap_or_default()
    }
    fn current_player(&mut self) -> u64 {
        self.scene.view.and_then(|v| v.current_player()).map_or(0, |p| p.handle())
    }
    fn unit_state(&mut self, unit: u64) -> EventUnit {
        self.scene.owner().inspect(|w| EventUnit::read(w, unit))
    }
    fn first_unit(&mut self, player: u64) -> u64 {
        self.scene.owner().inspect(|w| {
            w.player_by_handle(player)
                .and_then(|p| crate::world::PlayerView::from_player(p).first_unit_in(w))
                .map_or(0, |u| u.handle())
        })
    }
    fn unit_handles(&mut self, player: u64) -> Vec<u64> {
        self.scene.owner().inspect(|w| {
            let Some(p) = w.player_by_handle(player) else { return Vec::new() };
            crate::world::PlayerView::from_player(p).units_in(w).map(|u| u.handle()).collect()
        })
    }
    fn pending(&mut self, player: u64, index: usize) -> Option<u64> {
        self.scene.owner().inspect(|world| {
            let p = crate::world::PlayerView::from_player(world.player_by_handle(player)?);
            (index < p.pending_units_len()).then(|| p.pending_unit_handle(index))
        })
    }
    fn tree_node(&mut self, player: u64, technology: i32) -> Option<TechNodeId> {
        self.scene.owner().inspect(|w| crate::tech::nodes::PlayerTechnology(technology).read(w, player))
    }
    fn button_class(&mut self, player: u64, node: TechNodeId) -> Option<ClassMedia> {
        self.scene.owner().inspect(|world| {
            let id = world.tech().node_data(node).expect("live node data").fields.mUnitClass as u32;
            let class = EventClass::from(world.unit_classes().at(id as usize)?);
            Some(ClassMedia::read(world, player, class))
        })
    }
    fn conversion_source(&mut self, player: u64, source: ConversionSource) -> Option<(u32, bool)> {
        self.scene.owner().inspect(|w| source.read(w, player))
    }
    fn research(&mut self, player: u64, technology: i32) -> i32 {
        let owner = self.scene.owner();
        let target = owner.inspect(|world| {
            let node = crate::tech::nodes::PlayerTechnology(technology).read(world, player)?;
            Some((crate::tech::nodes::BoundTree::of_node(world, node)?, node))
        });
        target.map_or(0, |(tree, node)| tree.walk_in(owner).research_node_now(node))
    }
    fn tree_media(&mut self, player: u64, media: i32) {
        self.scene.owner().update(|world| {
            let tree = world
                .player_id_of_addr(player as usize)
                .and_then(|slot| world.player(slot))
                .and_then(|p| p.objects.mTechnologies)
                .expect("live tech tree");
            world.tech_mut().tree_fields_mut(tree).mMediaID = media;
        });
    }
    fn media_target(&mut self, player: u64, effect: &EeScenarioEvEffect, id: i32) -> Option<EventMedia> {
        self.scene.owner().inspect(|w| MediaTarget { effect, id }.read(w, player))
    }
    fn make_area_effects(&mut self, complex: u64) {
        crate::units::cu_world::make_area_effects(
            &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
            complex,
        );
    }
    fn sight(&mut self, unit: u64, on: bool) {
        crate::units::unit_calls::game::sight_here_in(self.scene.owner(), unit, on);
    }
    fn set_flight(&mut self, unit: u64, value: i32) {
        self.scene.edit_complex(unit, |u| {
            if u.complex.mFlightTime != value {
                u.complex.mFlightTime = value;
            }
        });
    }
    fn set_hit_points(&mut self, unit: u64, value: i32) {
        crate::units::eu_body::game::set_hit_points_in(self.scene.owner(), unit, i64::from(value));
    }
    fn set_button(&mut self, node: TechNodeId, button: u32) {
        to::set_button(self.scene.owner(), node, button);
    }
    fn button(&mut self, index: u32) -> Option<NonZeroUsize> {
        NonZeroUsize::new(self.owner.data().button_handle(index as usize))
    }
    fn class_media(&mut self, upgrade: StatsHandle, slot: MediaSlot, value: NonZeroUsize) {
        crate::units::upgrade_media::game::set_slot(self.scene.owner(), upgrade, slot, value.get() as u64);
    }
    fn group_starts_with(&mut self, player: u64, index: usize, class: u64) -> bool {
        self.scene.owner().inspect(|w| {
            w.player_by_handle(player)
                .and_then(|player| player.objects.mGroups.get(index))
                .and_then(|handle| w.groups().get_raw(handle.raw() as u64))
                .and_then(|group| group.units.first())
                .is_some_and(|&first| {
                    first != 0
                        && crate::world::UnitView::from_world_handle(w, first)
                            .and_then(|unit| unit.class_in(w))
                            .is_some_and(|c| c.handle() == class)
                })
        })
    }
    fn refresh_group(&mut self, group: usize) {
        if let Some(ui) = self.owner.ui.current() {
            ui.saved_group(group as i64);
        }
    }
    fn background(&mut self) {
        if let Some(ui) = self.owner.ui.current() {
            ui.background_media();
        }
    }
    fn model(&mut self, index: u32) -> Option<NonZeroUsize> {
        NonZeroUsize::new(self.owner.data().media_handle(index as usize))
    }
    fn swap_graphic(&mut self, unit: u64, old: u64, model: NonZeroUsize) {
        crate::units::cu_life::swap_graphic(
            &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
            unit,
            old,
            model.get() as u64,
        );
    }
    fn sound(&mut self, index: i32) -> Option<NonZeroUsize> {
        NonZeroUsize::new(self.owner.sounds.handle(index as u32))
    }
    fn play(&mut self, sound: NonZeroUsize) {
        self.scene.owner().update(|world| world.scenario_sound(sound));
    }
    fn obsolete(&mut self, player: u64, technology: i32) {
        let owner = self.scene.owner();
        if let Some(tree) = owner.inspect(|w| ActiveTree.read(w, player)) {
            tree.walk_in(owner).make_obsolete(technology);
        }
    }
    fn prerequisite(&mut self, player: u64, technology: i32, id: i32) {
        let owner = self.scene.owner();
        if let Some(tree) = owner.inspect(|w| ActiveTree.read(w, player)) {
            tree.walk_in(owner).require(technology, id);
        }
    }
    fn replace_queued(&mut self, player: u64, class: u64, technology: i32) {
        crate::units::uu_body::replace_queued_technology(
            &mut crate::units::uu_body::game::Game::for_owner(self.scene.owner()),
            player,
            class,
            i64::from(technology),
        );
    }
    fn replace_unit(&mut self, request: crate::units::uu_body::Replacement) -> u64 {
        crate::units::uu_body::game::replace_for_owner(self.scene.owner(), request)
    }
}
