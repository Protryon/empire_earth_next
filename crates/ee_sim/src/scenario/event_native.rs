//! Live effects on units, player upgrades, technologies and media.
//! Unit and technology mutations may re-enter the event engine.

// the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, non_upper_case_globals, clippy::unnecessary_cast)]

use crate::scenario::event::*;
use crate::tech::tree_objects as to;
use crate::units::upgrade_media::MediaSlot;

/// Only suppress events for the tree's simulation. The event host reads
/// the flag during the existing table lookup, before invoking any effects.
pub fn set_events_enabled(enabled: bool) {
    with_table(|table| table.set_events_enabled(enabled));
}

/// Unit `u`'s `mComplexUnit` (0: none).
fn complex_of(u: i64) -> i64 {
    crate::scenario::world_views::read_world(|w| {
        crate::scenario::world_views::unit_id_in(w, u as u64)
            .and_then(|id| w.units().get(id))
            .map_or(0, |unit| w.units().handle_of_opt(unit.unit.mComplexUnit) as i64)
    })
}

enum UpgradeSource {
    PlayerClass { player: u64, class: usize },
    Handle(u64),
}

impl UpgradeSource {
    /// Resolve the class bound, player slot and live upgrade under a single borrow.
    /// Release it before changing media or applying levels to a possibly identical target.
    fn read<R>(self, visit: impl FnOnce(crate::ids::StatsHandle, &crate::world::UnitClassUpgrade) -> R) -> Option<R> {
        crate::scenario::world_views::read_world(|w| {
            let handle = match self {
                Self::PlayerClass { player, class } => {
                    if player == 0 || class >= w.unit_classes().len() {
                        return None;
                    }
                    *w.player_by_handle(player)?.objects.upgrades.get(class)?
                }
                Self::Handle(handle) => handle,
            };
            Some(visit(crate::ids::StatsHandle::from_u64(handle)?, w.upgrade(handle)?))
        })
    }
}

/// The player's class setter `slot` (`EEPlayer::SetClass*`: the upgrade's media slot set, when it has one).
fn set_class_media(player: i64, class: u32, slot: MediaSlot, value: i64) {
    let source = UpgradeSource::PlayerClass { player: player as u64, class: class as u32 as usize };
    if let Some(handle) = source.read(|handle, _| handle) {
        crate::units::upgrade_media::game::set_slot(handle, slot, value as u64);
    }
}

impl<C: FnMut(crate::units::uu_body::UnitAction)> EventEffects for EeScenarioEvGame<C> {
    fn loading(&mut self) -> bool {
        crate::units::rec::loading_saved_game()
    }
    fn player(&mut self, index: i32) -> i64 {
        crate::scenario::world_views::player_handle(i64::from(index)).unwrap_or_default() as i64
    }
    fn player_id(&mut self, player: i64) -> u32 {
        crate::units::host_fwd::player_id_of(player as u64)
    }
    fn current_player(&mut self) -> i64 {
        crate::units::cu_view::current_player().unwrap_or_default() as i64
    }
    fn class(&mut self, index: i64) -> i64 {
        crate::world::unit_class::class_handle_at(index as usize).unwrap_or_default() as i64
    }
    fn class_count(&mut self) -> usize {
        crate::world::unit_class::class_table_len()
    }
    fn upgrade(&mut self, player: i64, index: usize) -> i64 {
        crate::units::player_upgrades::at(player as u64, index) as i64
    }
    fn upgrade_class(&mut self, upgrade: i64) -> i64 {
        UpgradeSource::Handle(upgrade as u64).read(|_, u| u.class_handle() as i64).unwrap_or_default()
    }
    fn unit_state(&mut self, unit: i64) -> EventUnit {
        crate::scenario::world_views::read_world(|w| EventUnit::read(w, unit))
    }
    fn first_unit(&mut self, player: i64) -> i64 {
        crate::units::rec::with_player(player as u64, |p| p.first_unit().map_or(0, |u| u.handle() as i64))
            .unwrap_or_default()
    }
    fn pending(&mut self, player: i64, index: usize) -> Option<i64> {
        crate::units::rec::with_player(player as u64, |p| {
            (index < p.pending_units_len()).then(|| p.pending_unit_handle(index) as i64)
        })
        .flatten()
    }
    fn tree_node(&mut self, player: i64, technology: i32) -> i64 {
        to::handle(to::tree_get(to::player_tree(player as usize), technology))
    }
    fn node_class(&mut self, node: i64) -> i64 {
        to::with_node_data(to::from_handle(node).expect("a live tech node"), |d| d.fields.mUnitClass as i64)
            .expect("live node data")
    }
    fn node_kind(&mut self, node: i64) -> i64 {
        to::with_node_data(to::from_handle(node).expect("a live tech node"), |d| d.fields.mKind as i64)
            .expect("live node data")
    }
    fn delay(&mut self, node: i64) {
        to::with_node_mut(to::from_handle(node).expect("a live tech node"), |n| {
            n.mResearchDelay = n.mResearchDelay.wrapping_add(1)
        });
    }
    fn research(&mut self, node: i64) -> i32 {
        to::walk_node(
            to::from_handle(node).expect("a live tech node"),
            crate::tech::nodes::EeTechNodeOp::Research,
            0,
            false,
            0,
        ) as i32
    }
    fn tree_media(&mut self, player: i64, media: i32) {
        to::with_tree_mut(to::player_tree(player as usize), |t| t.mMediaID = media);
    }
    fn latest(&mut self, player: i64, id: i32, unit_type: i32, kind: i32) -> bool {
        let tree = to::player_tree(player as usize);
        let Some(tid) = crate::ids::TechTreeId::from_raw(tree as u64) else { return false };
        let Some(host) = crate::world::game_hooks::tech_host() else { return false };
        crate::tech::nodes::ee_tech_is_latest_effect(crate::tech::nodes::TechCtx(tree), host, tid, id, unit_type, kind)
    }
    fn make_area_effects(&mut self, unit: i64) {
        crate::units::cu_world::make_area_effects(
            &mut crate::units::cu_body::game::Game::default(),
            complex_of(unit) as u64,
        );
    }
    fn sight(&mut self, unit: i64, on: bool) {
        if on {
            crate::units::unit_calls::shims::sight_on_here(unit as usize)
        } else {
            crate::units::unit_calls::shims::sight_off_here(unit as usize)
        }
    }
    fn set_flight(&mut self, unit: i64, value: i32) {
        crate::scenario::world_views::mutate_complex(unit as u64, |u| {
            if u.complex.mFlightTime != value {
                u.complex.mFlightTime = value;
            }
        });
    }
    fn set_hit_points(&mut self, unit: i64, value: i32) {
        crate::units::eu_body::game::set_hit_points(unit as u64, i64::from(value));
    }
    fn set_button(&mut self, node: i64, button: u32) {
        to::set_button(to::from_handle(node).expect("a live tech node"), button);
    }
    fn button(&mut self, index: u32) -> i64 {
        ee_data::db_tables::buttons().at(index as usize) as i64
    }
    fn class_media(&mut self, player: i64, unit_type: u32, slot: MediaSlot, value: i64) {
        set_class_media(player, unit_type, slot, value);
    }
    fn group_first(&mut self, player: i64, index: usize) -> i64 {
        crate::scenario::world_views::read_world(|w| {
            w.player_by_handle(player as u64)
                .and_then(|player| player.objects.mGroups.get(index))
                .and_then(|handle| w.groups().get_raw(handle.raw() as u64))
                .and_then(|group| group.units.first())
                .copied()
                .unwrap_or_default() as i64
        })
    }
    fn refresh_group(&mut self, group: i64) {
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.saved_group(group);
        }
    }
    fn background(&mut self) {
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.background_media();
        }
    }
    fn model(&mut self, index: u32) -> i64 {
        ee_data::db_tables::media().at(index as usize) as usize as i64
    }
    fn upgrade_model(&mut self, upgrade: i64) -> i64 {
        UpgradeSource::Handle(upgrade as u64).read(|_, u| u.model_handle() as i64).unwrap_or_default()
    }
    fn swap_graphic(&mut self, unit: i64, old: i64, model: i64) {
        crate::units::cu_life::swap_graphic(
            &mut crate::units::cu_body::game::Game::default(),
            unit as u64,
            old as u64,
            model as u64,
        );
    }
    fn sound(&mut self, index: i32) -> i64 {
        crate::world::game_hooks::scenario_world(
            core::ptr::null_mut(),
            crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_OBJECT,
            &[i64::from(index), 0, 0, 0],
        )
        .unwrap_or_default()
    }
    fn play(&mut self, sound: i64) {
        crate::world::game_hooks::scenario_world(
            core::ptr::null_mut(),
            crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_PLAY,
            &[sound, 0, 0, 0],
        );
    }
    fn obsolete(&mut self, player: i64, technology: i32) {
        to::walk_tree(
            to::player_tree(player as usize),
            crate::tech::nodes::EeTechTreeOp::MakeObsolete,
            technology,
            0,
            0,
        );
    }
    fn prerequisite(&mut self, player: i64, technology: i32, id: i32) {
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
    fn unit_set(&mut self, set: u32) -> i64 {
        crate::scenario::world_views::read_world(|w| crate::app::unit_sets::set_handle_in(w, set as usize) as i64)
    }
    fn variant_factor(&mut self, unit_type: u32) -> f32 {
        crate::scenario::world_views::read_world(|w| crate::units::player_civ::variant_factor(w, unit_type))
    }
    fn copy_levels(&mut self, from: i64, to: i64) {
        if let Some(levels) = UpgradeSource::Handle(from as u64).read(|_, u| u.levels) {
            crate::world::unit_class_upgrade::with_upgrade_and_classes_mut(to as u64, |upgrade, classes| {
                let mut target = crate::units::improvement::Record { upgrade, classes, file: () };
                crate::units::improvement::copy_levels_to(&mut target, &levels);
            });
        }
    }
    fn replace_queued(&mut self, player: i64, class: i64, technology: i32) {
        crate::units::uu_body::replace_queued_technology(
            &mut crate::units::uu_body::game::host(),
            player as u64,
            class as u64,
            i64::from(technology),
        );
    }
    fn move_queued(&mut self, player: i64, from: u32, to: u32) {
        crate::world::game_hooks::with_world_mut(|w| {
            if let Some(p) = w.player_by_handle_mut(player as u64) {
                crate::units::player::ee_units_queued_op(&mut p.fields.mQueued, 1, from, to);
            }
        });
    }
    fn replace_unit(&mut self, unit: i64, index: i32, class: i64) -> i64 {
        use crate::units::uu_body::{game::replace_for_player, Replacement};
        let request = Replacement { unit: unit as u64, player: i64::from(index as u32), class: class as u64 };
        replace_for_player(request, &mut self.commands) as i64
    }
    fn restore_behavior(&mut self, unit: i64) {
        crate::units::uc_body::apply_unit_edit(unit as u64, crate::units::uc_body::UnitEdit::RestoreBehavior);
    }
    fn set_range(&mut self, upgrade: i64, value: f32) {
        set_range(upgrade as u64, value);
    }
    fn set_velocity(&mut self, upgrade: i64, value: f32) {
        set_max_velocity(upgrade as u64, value);
    }
    fn pathfinding(&mut self, set: i64, player: i64, terrain: i32, enabled: bool) {
        for unit_type in crate::app::unit_sets::members(set as u64) {
            if !pathfinding(self, player, terrain, enabled, unit_type as i32) {
                break;
            }
        }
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
