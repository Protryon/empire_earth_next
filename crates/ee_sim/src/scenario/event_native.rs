//! Live effects on units, player upgrades, technologies and media.
//! Unit and technology mutations may re-enter the event engine.

use crate::ids::{PlayerHandle, StatsHandle, TechNodeId, UnitClassHandle, UnitHandle};
use crate::scenario::event::*;
use crate::units::upgrade_media::MediaSlot;
use crate::world::ui_posts::UiPost;
use crate::world::unit_class_fields::GraphicObjectHandle;
use std::num::NonZeroUsize;

impl super::unit_change::UnitMutation for crate::units::cu_life::GraphicSwap {
    type Output = ();
    fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        self.install(world, unit);
    }
}

impl EventEffects for EeScenarioEvGame<'_> {
    fn loading(&mut self, world: &crate::World) -> bool {
        self.scene.view(world).map_or(self.native_restore, |w| w.loading_saved_game())
    }
    fn published_player(&self, index: i32, world: &crate::World) -> Option<Option<PlayerHandle>> {
        Some(self.scene.view(world)?.player_key(index as usize))
    }
    fn current_player(&mut self, world: &crate::World) -> Option<PlayerHandle> {
        self.scene.view(world).and_then(|v| v.current_player_key())
    }
    fn research(
        &mut self,
        target: TreeTarget<TechNodeId>,
        sim_world: &mut crate::World,
    ) -> crate::tech::tree::ResearchResult {
        target.tree.walk_in(self.scene.owner()).research_node_now(target.technology, sim_world)
    }
    fn make_area_effects(&mut self, complex: UnitHandle, sim_world: &mut crate::World) {
        crate::units::cu_world::make_area_effects(
            &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
            Some(complex),
            sim_world,
        );
    }
    fn sight(&mut self, unit: UnitHandle, on: bool, sim_world: &mut crate::World) {
        crate::units::unit_calls::game::sight_here_in(self.scene.owner(), unit, on, sim_world);
    }
    fn set_flight(&mut self, unit: UnitHandle, value: i32, sim_world: &mut crate::World) {
        self.scene.edit_unit(unit, super::unit_effects::ComplexEdit::Flight(value), sim_world);
    }
    fn set_hit_points(&mut self, unit: UnitHandle, value: i32, sim_world: &mut crate::World) {
        crate::units::eu_body::game::set_hit_points_in(self.scene.owner(), Some(unit), i64::from(value), sim_world);
    }
    fn class_media(
        &mut self,
        upgrade: StatsHandle,
        slot: MediaSlot,
        value: NonZeroUsize,
        sim_world: &mut crate::World,
    ) {
        if let Some(upgrade) = sim_world.upgrade_mut(upgrade) {
            upgrade.links.set_media_slot(slot, value.get() as u64);
        }
    }
    fn refresh_group(&mut self, group: usize, sim_world: &mut crate::World) {
        UiPost::SavedGroup(group as i64).queue(sim_world);
    }
    fn background(&mut self, sim_world: &mut crate::World) {
        UiPost::BackgroundMedia.queue(sim_world);
    }
    fn swap_graphic(
        &mut self,
        progress: crate::units::cu_life::AnimationProgress,
        old: u64,
        model: NonZeroUsize,
        sim_world: &mut crate::World,
    ) {
        let unit = progress.unit;
        let swap = crate::units::cu_life::swap_graphic(
            &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
            progress,
            GraphicObjectHandle::from_raw(old as usize),
            GraphicObjectHandle::from_raw(model.get()),
            sim_world,
        );
        self.scene.edit_unit(unit, swap, sim_world);
    }
    fn obsolete(&mut self, target: TreeTarget<i32>, sim_world: &mut crate::World) {
        target.tree.walk_in(self.scene.owner()).make_obsolete(target.technology, sim_world);
    }
    fn prerequisite(&mut self, target: TreeTarget<i32>, id: i32, sim_world: &mut crate::World) {
        target.tree.walk_in(self.scene.owner()).require(target.technology, id, sim_world);
    }
    fn replace_queued(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
        technology: i32,
        sim_world: &mut crate::World,
    ) {
        crate::units::uu_body::replace_queued_technology(
            &mut crate::units::uu_body::game::Game::for_owner(self.scene.owner()),
            Some(player),
            class,
            i64::from(technology),
            sim_world,
        );
    }
    fn replace_unit(
        &mut self,
        request: crate::units::uu_body::Replacement,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        crate::units::uu_body::game::replace_for_owner(self.scene.owner(), request, sim_world)
    }
}
