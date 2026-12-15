//! Unit class statements use simulation-owned records and the live camera snapshot.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
// a constant not in scope would be a binding pattern: refuse it
#![deny(unreachable_patterns, non_snake_case)]

use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::uc_rest::base_sound;
use crate::world::view::{ClassView, WorldRead};

pub(super) fn erupt_at(unit: u64, position: [f32; 3]) {
    let goal = crate::units::goal_calls::attack_ground(false, position);
    crate::units::goals::ee_units_unit_set_goal(unit, goal, false, 0);
}

/// `EEUGRust::NewUnloadTransport(transport, x, y, false)`
pub(super) fn new_unload(transport: u64, [x, y]: [i32; 2]) -> u64 {
    crate::units::goal_spec::make(&crate::units::goal_spec::GoalPlan {
        kind: K::kGoalUnloadTransport as u8,
        arg: false,
        op: crate::units::rust_goal::GoalAction::NewUnload,
        a: transport,
        b: 0,
        i: [i64::from(x), i64::from(y), 0, 0],
        f: [0.0; 4],
        group_movement: None,
    })
}

/// Runs `f` under a `WorldRead` token (class bodies run on the simulation thread while the world is held).
fn with_read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    crate::units::uu_host::read(f)
}

/// Runs `f` on a live `ClassView` (None when `class == 0`).
fn read_class<R>(class: u64, f: impl FnOnce(&ClassView<'_>) -> R) -> Option<R> {
    if class == 0 {
        return None;
    }
    crate::units::uu_host::class_read(class, |k| Some(f(&k)))
}

/// Runs `f` on a live `PlayerView` (None when `player == 0`).
fn read_player<R>(player: u64, f: impl FnOnce(&crate::world::view::PlayerView<'_>) -> R) -> Option<R> {
    if player == 0 {
        return None;
    }
    crate::units::uu_host::player_read(player, |p| Some(f(&p)))
}

/// `player->mTechnologies->Get(id)`'s answer `f` (None: no player, tree or node)
pub(super) fn farm_type(player: u64) -> u32 {
    let robotic = crate::tech_tree_ids::EETechTreeTechID::kTechRoboticFarmUpgrade as i64;
    match tech_node(player, robotic, |n| n.researched()) {
        Some(true) => 0x33a,
        Some(false) => 0x2a,
        None => 0,
    }
}

pub(super) fn farm_owner(player: u64, class: u64) -> Option<u32> {
    let id = player_id(player).unwrap_or_default();
    let tech = crate::units::host_fwd::with_class(class, |k, _| k.fields.mTechnology)?;
    let ok = crate::units::player_kind::can_produce(player, (tech as i32, 0x20, 1), false, 3, None);
    ok.then_some(id)
}

fn tech_node<R>(player: u64, id: i64, f: impl FnOnce(&crate::world::tech_view::NodeView<'_>) -> R) -> Option<R> {
    read_player(player, |p| p.tech_tree()?.node(id).map(|n| f(&n))).flatten()
}

struct TechnologyClass(i32);
impl crate::units::player::PlayerQuery for TechnologyClass {
    type Output = Option<u64>;
    fn read(self, w: &crate::World, player: u64) -> Self::Output {
        let tree = w.player(w.player_id_of_addr(player as usize)?)?.objects.mTechnologies?;
        let node = w.tech().tree_get(tree, self.0)?;
        let index = w.tech().node_data(node)?.fields.mUnitClass;
        w.unit_classes().handle_at(index as usize)
    }
}

pub(super) fn technology_class(player: u64, tech: i32) -> u64 {
    use crate::units::player::PlayerQuery;
    TechnologyClass(tech).query(player).unwrap_or(0)
}

/// `CreateUnitEffect` ignoring its output handle.
pub(crate) fn unit_effect(unit: u64, effect: u64, keeps_unit: bool) -> i64 {
    use crate::world::effects::{effects, EffectPlace, EffectRequest};
    let place = EffectPlace::Unit { unit, keeps_unit, tag_point: 0, goal_index: 0 };
    i64::from(effects().create(&EffectRequest { graphic_effect: effect, place }).result)
}

/// The class's effect links (`mAttachedEffect` .. : `GetEffects`' array)
pub(super) fn class_links(class: u64) -> Option<crate::world::unit_class_fields::EeUnitsUnitClassLinks> {
    read_class(class, |k| *k.links())
}

/// `player->GetPlayerID()` of a live player
pub(super) fn player_id(player: u64) -> Option<u32> {
    read_player(player, |p| p.id())
}

/// `EEGetConversionCost(unit)`: the world table's conversion cost, at most the unit's power (the CBCC record's)
pub(crate) fn conversion_cost(unit: u64) -> i32 {
    use ee_data::world_constants::EEWorldConstant as W;
    let power = with_read(|t| {
        crate::units::rec::unit_view(t, unit).and_then(|u| u.stats()).map_or(0, |s| s.upgrade().fields.mPower)
    });
    let input = crate::combat::EeCombatConversionCostIn {
        cost: crate::units::host_fwd::world_long(W::kWorldConversionFaithCost as u32) as i32,
        power: power as i32,
    };
    crate::combat::captured::ee_combat_conversion_cost_captured(&input)
}

pub(super) fn air_sound(class: u64, unit: u64, sound: u64, outs: &mut crate::units::uc_rest::SoundOuts<'_>) {
    base_sound(&mut crate::units::uc_body::game::Game::default(), class, unit, sound, outs);
    let cam = crate::units::uu_host::sound_camera(None).map(|(position, _)| position).unwrap_or_default();
    use crate::units::rec::{self, UnitKey};
    let (loc, vel) = rec::with_unit(UnitKey::ComplexOf(unit), |u| (u.physical_model.location.m, u.complex.mVelocity))
        .unwrap_or_default();
    crate::units::uu_ffi::doppler_pitch_unnoted(*outs.volume, vel, &loc, cam, outs.pitch);
}

pub(super) fn ballistic(unit: u64, from: [f32; 3], to: [f32; 3], pitch: &mut f32) -> Option<i64> {
    let (stats, owner) = crate::units::host_fwd::with_unit_and_class(unit, |world, u, _| {
        let launcher = world.class(u.complex.mLauncherClass?)?;
        let player = crate::units::rec::player_handle_in(world, u.rts.mPlayer);
        let stats = world
            .player_by_handle(player)
            .and_then(|p| p.objects.upgrades.get(launcher.fields.mUnitType as usize))
            .copied()
            .unwrap_or(0);
        Some((stats, world.units().handle_of_opt(u.complex.mOwner)))
    })??;
    Some(i64::from(crate::units::uu_fill::game::ee_units_lf_ballistic_pitch(owner, stats, from, to, pitch) != 0))
}
