//! Live effects on units, player upgrades, technologies and media.
//! Unit and technology mutations may re-enter the event engine.

use crate::ids::{StatsHandle, TechNodeId};
use crate::scenario::event::*;
use crate::tech::tree_objects as to;
use crate::units::player::PlayerQuery;
use crate::units::upgrade_media::MediaSlot;
use std::num::NonZeroUsize;

/// Only suppress events for the tree's simulation. The event host reads
/// the flag during the existing table lookup, before invoking any effects.
pub fn set_events_enabled(enabled: bool) {
    with_table(|table| table.set_events_enabled(enabled));
}

/// Resolve the player's slot or a previously captured handle while reading
/// its live record. Never retain the world borrow through an event effect.
enum UpgradeSource {
    Class(ClassTarget),
    Handle(StatsHandle),
}

impl UpgradeSource {
    fn read<R>(
        self,
        visit: impl FnOnce(&crate::World, StatsHandle, &crate::world::UnitClassUpgrade) -> R,
    ) -> Option<R> {
        crate::scenario::world_views::read_world(|world| {
            let handle = match self {
                Self::Class(target) => {
                    let index = target.unit_type as usize;
                    if target.player == 0 || index >= world.unit_classes().len() {
                        return None;
                    }
                    StatsHandle::from_u64(*world.player_by_handle(target.player)?.objects.upgrades.get(index)?)?
                }
                Self::Handle(handle) => handle,
            };
            Some(visit(world, handle, world.upgrade(handle.raw_u64())?))
        })
    }
}

impl<C: crate::scenario::effect_bindings::EffectBindings> EventEffects for EeScenarioEvGame<'_, C> {
    fn loading(&mut self) -> bool {
        self.scene.view.is_some_and(|w| w.loading_saved_game())
    }
    fn player(&mut self, index: i32) -> u64 {
        self.scene.player(index as usize).unwrap_or_default()
    }
    fn player_id(&mut self, player: u64) -> u32 {
        crate::units::host_fwd::player_id_of(player)
    }
    fn current_player(&mut self) -> u64 {
        self.scene.view.and_then(|v| v.current_player()).map_or(0, |p| p.handle())
    }
    fn class_info(&mut self, index: u32) -> Option<EventClass> {
        crate::scenario::world_views::read_world(|w| w.unit_classes().at(index as usize).map(EventClass::from))
    }
    fn class_upgrade(&mut self, target: ClassTarget) -> Option<StatsHandle> {
        UpgradeSource::Class(target).read(|_, handle, _| handle)
    }
    fn upgrade(&mut self, player: u64, index: usize) -> Option<StatsHandle> {
        StatsHandle::from_u64(crate::units::player_upgrades::at(player, index))
    }
    fn unit_state(&mut self, unit: u64) -> EventUnit {
        crate::scenario::world_views::read_world(|w| EventUnit::read(w, unit))
    }
    fn first_unit(&mut self, player: u64) -> u64 {
        crate::units::rec::with_player(player, |p| p.first_unit().map_or(0, |u| u.handle())).unwrap_or_default()
    }
    fn unit_handles(&mut self, player: u64) -> Vec<u64> {
        crate::scenario::world_views::read_world(|w| {
            let Some(p) = w.player_by_handle(player) else { return Vec::new() };
            crate::world::PlayerView::from_player(p).units_in(w).map(|u| u.handle()).collect()
        })
    }
    fn pending(&mut self, player: u64, index: usize) -> Option<u64> {
        crate::units::rec::with_player(player, |p| {
            (index < p.pending_units_len()).then(|| p.pending_unit_handle(index))
        })
        .flatten()
    }
    fn tree_node(&mut self, player: u64, technology: i32) -> Option<TechNodeId> {
        crate::tech::nodes::PlayerTechnology(technology).query(player)
    }
    fn node_class(&mut self, node: TechNodeId) -> u32 {
        to::with_node_data(node, |d| d.fields.mUnitClass as u32).expect("live node data")
    }
    fn node_kind(&mut self, node: TechNodeId) -> i32 {
        to::with_node_data(node, |d| d.fields.mKind).expect("live node data")
    }
    fn next_conversion(&mut self, walk: &mut ConversionWalk) -> Option<(u64, EventUnit)> {
        if walk.start.is_none() && walk.restore.is_none() {
            return walk.units.next().map(|u| (u, self.unit_state(u)));
        }
        crate::world::game_hooks::with_world_mut(|world| {
            if let Some((source, to, mode)) = walk.start.take() {
                walk.class = prepare_conversion(world, source, to, mode);
            }
            // This write is required even when the last unit has already
            // been replaced. A stale replacement leaves the arena unchanged.
            if let Some(unit) = walk.restore.take() {
                crate::units::uc_body::UnitEdit::RestoreBehavior.apply_in(world, unit);
            }
            walk.units.next().map(|u| (u, EventUnit::read(world, u)))
        })
    }
    fn research(&mut self, node: TechNodeId) -> i32 {
        to::walk_node(node, crate::tech::nodes::EeTechNodeOp::Research, 0, false, 0)
    }
    fn tree_media(&mut self, player: u64, media: i32) {
        to::with_tree_mut(to::player_tree(player as usize), |t| t.mMediaID = media);
    }
    fn media_target(&mut self, player: u64, effect: &EeScenarioEvEffect, id: i32) -> Option<(EventClass, StatsHandle)> {
        crate::world::game_hooks::tech_host()?;
        MediaTarget { effect, id }.query(player)
    }
    fn make_area_effects(&mut self, complex: u64) {
        crate::units::cu_world::make_area_effects(&mut crate::units::cu_body::game::Game::default(), complex);
    }
    fn sight(&mut self, unit: u64, on: bool) {
        if on {
            crate::units::unit_calls::shims::sight_on_here(unit as usize)
        } else {
            crate::units::unit_calls::shims::sight_off_here(unit as usize)
        }
    }
    fn set_flight(&mut self, unit: u64, value: i32) {
        crate::scenario::world_views::mutate_complex(unit, |u| {
            if u.complex.mFlightTime != value {
                u.complex.mFlightTime = value;
            }
        });
    }
    fn set_hit_points(&mut self, unit: u64, value: i32) {
        crate::units::eu_body::game::set_hit_points(unit, i64::from(value));
    }
    fn set_button(&mut self, node: TechNodeId, button: u32) {
        to::set_button(node, button);
    }
    fn button(&mut self, index: u32) -> Option<NonZeroUsize> {
        NonZeroUsize::new(ee_data::db_tables::buttons().at(index as usize))
    }
    fn class_media(&mut self, target: ClassTarget, slot: MediaSlot, value: NonZeroUsize) {
        if let Some(handle) = self.class_upgrade(target) {
            crate::units::upgrade_media::game::set_slot(handle, slot, value.get() as u64);
        }
    }
    fn group_starts_with(&mut self, player: u64, index: usize, class: u64) -> bool {
        crate::scenario::world_views::read_world(|w| {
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
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.saved_group(group as i64);
        }
    }
    fn background(&mut self) {
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.background_media();
        }
    }
    fn model(&mut self, index: u32) -> Option<NonZeroUsize> {
        NonZeroUsize::new(ee_data::db_tables::media().at(index as usize) as usize)
    }
    fn upgrade_model(&mut self, upgrade: StatsHandle) -> u64 {
        UpgradeSource::Handle(upgrade).read(|_, _, u| u.model_handle()).unwrap_or_default()
    }
    fn swap_graphic(&mut self, unit: u64, old: u64, model: NonZeroUsize) {
        crate::units::cu_life::swap_graphic(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            old,
            model.get() as u64,
        );
    }
    fn sound(&mut self, index: i32) -> Option<NonZeroUsize> {
        NonZeroUsize::new(C::scenario_sound(index as u32))
    }
    fn play(&mut self, sound: NonZeroUsize) {
        C::play_scenario_sound(sound.get());
    }
    fn obsolete(&mut self, player: u64, technology: i32) {
        to::walk_tree(
            to::player_tree(player as usize),
            crate::tech::nodes::EeTechTreeOp::MakeObsolete,
            technology,
            0,
            0,
        );
    }
    fn prerequisite(&mut self, player: u64, technology: i32, id: i32) {
        to::walk_tree(
            to::player_tree(player as usize),
            crate::tech::nodes::EeTechTreeOp::SetPrerequisite,
            technology,
            id,
            0,
        );
    }
    fn set_contains(&mut self, set: u32, unit_type: u32) -> bool {
        crate::scenario::world_views::read_world(|w| crate::app::unit_sets::contains_in(w, set as usize, unit_type))
    }
    fn change_max_hp(
        &mut self,
        upgrade: Option<StatsHandle>,
        base: i32,
        values: &crate::tech::effects::EeTechEffectValues,
    ) -> (u32, i32) {
        let handle = StatsHandle::opt_u64(upgrade);
        crate::scenario::world_views::write_world(|world| {
            let unit_type = world
                .upgrade(handle)
                .and_then(|u| u.class_id())
                .and_then(|id| world.class(id))
                .map_or(0, |c| c.fields.mUnitType);
            let factor = crate::units::player_civ::variant_factor(world, unit_type);
            change_max_hp(world.upgrade_mut(handle).map(|u| &mut u.fields), base, factor, values)
        })
    }
    fn convert_levels(&mut self, source: ClassTarget, to: u32) -> (u64, i32) {
        crate::scenario::world_views::write_world(|world| convert_levels(world, source, to))
    }
    fn replace_queued(&mut self, player: u64, class: u64, technology: i32) {
        crate::units::uu_body::replace_queued_technology(
            &mut crate::units::uu_body::game::host(),
            player,
            class,
            i64::from(technology),
        );
    }
    fn replace_unit(&mut self, request: crate::units::uu_body::Replacement) -> u64 {
        crate::units::uu_body::game::replace_for_player(request, &mut C::unit_action)
    }
    fn set_range(&mut self, upgrade: Option<StatsHandle>, value: f32) {
        set_range(StatsHandle::opt_u64(upgrade), value);
    }
    fn set_velocity(&mut self, upgrade: Option<StatsHandle>, value: f32) {
        set_max_velocity(StatsHandle::opt_u64(upgrade), value);
    }
    fn unit_types_in_set(&mut self, set: u32) -> Vec<u32> {
        crate::scenario::world_views::read_world(|world| crate::app::unit_sets::unit_types_in(world, set as usize))
    }
}
/// `upgrade->SetRange(value)`: `ee_units_upgrade_set_range(upgrade, upgrade->mUnitClass,
/// upgrade->mUnitClass->mProjectileClass, value)` on the records (the class attribute's and the event's statement).
pub fn set_range(upgrade: u64, value: f32) {
    crate::world::unit_class_upgrade::with_upgrade_and_classes_mut(upgrade, |u, (own, projectile)| {
        if let Some(own) = own {
            crate::units::improve::ee_units_upgrade_set_range(
                &mut u.fields,
                &own.fields,
                projectile.map(|p| &p.fields),
                value,
            );
        }
    });
}

/// `upgrade->SetMaxVelocity(value)`: `ee_units_upgrade_set_max_velocity(upgrade, upgrade->mUnitClass, value)`.
pub fn set_max_velocity(upgrade: u64, value: f32) {
    crate::world::unit_class_upgrade::with_upgrade_and_classes_mut(upgrade, |u, (own, _)| {
        if let Some(own) = own {
            crate::units::stats::ee_units_upgrade_set_max_velocity(&mut u.fields, &own.fields, value);
        }
    });
}
