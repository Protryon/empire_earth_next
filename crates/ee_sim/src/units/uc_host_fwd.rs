//! Unit class statements use simulation-owned records and the live camera snapshot.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
// a constant not in scope would be a binding pattern: refuse it
#![deny(unreachable_patterns, non_snake_case)]

use crate::combat::captured::FormulaTrace;
use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::uc_rest::base_sound;

pub(super) fn erupt_at(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, position: [f32; 3]) {
    let goal = crate::units::goal_calls::attack_ground_in(owner, false, position);
    crate::units::goals::unit_set_goal_in(owner, unit, crate::units::goals::QueueEntry { index: 0, goal }, false);
}

/// `EEUGRust::NewUnloadTransport(transport, x, y, false)`
pub(super) fn new_unload(owner: &dyn crate::world::game_hooks::GameWorld, transport: u64, [x, y]: [i32; 2]) -> u64 {
    crate::units::goal_spec::make_in(
        owner,
        &crate::units::goal_spec::GoalPlan {
            kind: K::kGoalUnloadTransport as u8,
            arg: false,
            op: crate::units::rust_goal::GoalAction::NewUnload,
            a: transport,
            b: 0,
            i: [i64::from(x), i64::from(y), 0, 0],
            f: [0.0; 4],
            group_movement: None,
        },
    )
}

/// Resolve the robotic farm upgrade in the session that owns the placement.
pub(super) fn farm_type(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) -> u32 {
    let robotic = crate::tech_tree_ids::EETechTreeTechID::kTechRoboticFarmUpgrade as i32;
    match owner.inspect(|world| {
        let tree = world.player_by_handle(player)?.objects.mTechnologies?;
        let node = world.tech().tree_get(tree, robotic)?;
        Some(world.tech().fields(node).mIsResearched)
    }) {
        Some(true) => 0x33a,
        Some(false) => 0x2a,
        None => 0,
    }
}

pub(super) fn farm_owner(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, class: u64) -> Option<u32> {
    let (id, tech) = owner.inspect(|world| {
        let id = crate::world::PlayerView::from_world_handle(world, player).map_or(0, |p| p.id());
        let tech = crate::units::rec::ClassRef::Handle(class).resolve(world).map(|k| k.fields.mTechnology);
        (id, tech)
    });
    let ok = crate::units::player_kind::can_produce(owner, player, (tech? as i32, 0x20, 1), false, 3, None);
    ok.then_some(id)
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

pub(super) fn technology_class(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, tech: i32) -> u64 {
    use crate::units::player::PlayerQuery;
    owner.inspect(|w| TechnologyClass(tech).read(w, player)).unwrap_or(0)
}

/// `EEGetConversionCost(unit)`: the world table's conversion cost, at most the unit's power (the CBCC record's)
pub(super) fn conversion_cost_and_trace(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
) -> (i32, FormulaTrace) {
    use ee_data::world_constants::EEWorldConstant as W;
    let (input, trace) = (crate::units::unit_queries::UnitQueries { unit, class: 0 }).inspect_target_for(owner, |t| {
        let input = crate::combat::EeCombatConversionCostIn {
            cost: t.world.data.entry(W::kWorldConversionFaithCost as u32).mLongValue,
            power: t.stats().map_or(0, |s| s.mPower),
        };
        (input, FormulaTrace::for_session(&t.world.shared))
    });
    (trace.conversion_cost(&input), trace)
}

pub(super) fn air_sound(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    sound: u64,
    outs: &mut crate::units::uc_rest::SoundOuts<'_>,
) {
    base_sound(&mut crate::units::uc_body::game::Game::for_owner(owner), class, unit, sound, outs);
    crate::units::uu_ffi::doppler_pitch_in(owner, unit, *outs.volume, outs.pitch, false);
}

pub(super) fn ballistic(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    from: [f32; 3],
    to: [f32; 3],
) -> Option<(bool, f32)> {
    let (stats, source) = crate::units::rec::with_unit_and_class_in(owner, unit, |world, u, _| {
        let launcher = world.class(u.complex.mLauncherClass?)?;
        let player = crate::units::rec::player_handle_in(world, u.rts.mPlayer);
        let stats = world
            .player_by_handle(player)
            .and_then(|p| p.objects.upgrades.get(launcher.fields.mUnitType as usize))
            .copied()
            .unwrap_or(0);
        Some((stats, world.units().handle_of_opt(u.complex.mOwner)))
    })??;
    Some(crate::units::uu_fill::ballistic_pitch(
        &mut crate::units::uu_line::game::Game::for_owner(owner),
        source,
        stats,
        from,
        to,
    ))
}
