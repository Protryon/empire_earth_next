//! Native scenario operations executed after the world views. These use
//! the active run, game services, and simulation records. Returning None
//! lets the effect bindings finish a request.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::host::ScenarioRead;
use crate::scenario::world_route::WorldOp;
use std::ffi::c_void;

use crate::scenario::entry::{
    ee_scenario_en_cap_unit_change, ee_scenario_en_effect_create_units, ee_scenario_en_find_placement,
    ee_scenario_en_object_pick_unit_type, ee_scenario_en_round, EeScenarioHostContext, EE_SCENARIO_MN_ADD_PENDING,
    EE_SCENARIO_MN_END_CINEMATIC, EE_SCENARIO_MN_SET_TIMED_HAS_RUN, EE_SCENARIO_MN_START_CINEMATIC,
};
use crate::scenario::lists::EE_SCENARIO_LIST_OBJECTS;
use crate::scenario::unit_change::*;
use crate::scenario::world_route::{ee_scenario_bits_f32 as fb, ee_scenario_f32_bits as bits};
use crate::units::ag_host as ag;
use crate::units::goal_calls as gc;
use crate::units::group_host as go;
use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
use crate::world::view::WorldView;

// the exports the statements called
mod sys {
    pub use crate::ai::next_game::trace::ee_ai_out_of_synch_checksum;
    pub use crate::cp::player_game::{ee_cp_pl_set_active, ee_cp_pl_set_next_attack_time};

    pub use crate::units::player_kind::{detach_unit, unit_taken};
}

fn p(h: u64) -> *mut c_void {
    core::ptr::with_exposed_provenance_mut(h as usize)
}

use crate::scenario::world_views::{
    complex_of_id_in, mutate_complex, mutate_unit, read_world, unit_id_in, write_world,
};

fn complex_in(w: &crate::World, h: u64) -> u64 {
    unit_id_in(w, h).and_then(|id| w.units().get(id)).map_or(0, |u| w.units().handle_of_opt(u.unit.mComplexUnit))
}

fn read_unit<R: Default>(h: u64, f: impl FnOnce(&crate::world::unit::Unit) -> R) -> R {
    crate::scenario::world_views::read_unit(h, f).unwrap_or_default()
}

fn read_complex<R: Default>(h: u64, f: impl FnOnce(&crate::World, u64, &crate::world::unit::Unit) -> R) -> R {
    crate::scenario::world_views::read_complex(h, f).unwrap_or_default()
}

fn complex_of(h: u64) -> u64 {
    read_world(|w| complex_in(w, h))
}

fn player_of(h: u64) -> u64 {
    crate::units::rec::unit_player_handle(h)
}

fn class_of(h: u64) -> u64 {
    crate::units::rec::unit_class_handle(h)
}

fn tile_xy_of(h: u64) -> (i64, i64) {
    read_unit(h, |u| (u.rts.mTileX as i64, u.rts.mTileY as i64))
}

use crate::scenario::world_views::with_read;

/// The answer to world operation `op` (arguments `a`, context `ctx`), or None for the C++ host's. `unit` is
/// `gWorld.GetUnit(id)`'s handle; `manager` is `gWorld.mScenarioManager`.
///
pub fn world<G: crate::scenario::entry::ScenarioGame>(
    ctx: &mut crate::scenario::host::ScenarioHostTarget<'_>,
    op: WorldOp,
    unit: &dyn Fn(i64) -> u64,
    manager: &dyn Fn() -> *mut c_void,
) -> Option<i64> {
    if op == WorldOp::Post424 {
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.icon_bar_once();
        }
        return Some(0);
    }
    let (ctx_host, mut ctx_run) = match ctx {
        crate::scenario::host::ScenarioHostTarget::Host(h) => (&mut **h, None),
        crate::scenario::host::ScenarioHostTarget::Run(r) => (&mut r.ctx, Some(&mut r.state)),
    };

    use crate::tech::calamity_class::ClassKey;
    use crate::tech::calamity_record::{class_snapshot, CastOrder, CastTarget};
    use crate::units::cu_body::game::set_built_with_input;

    use crate::units::uu_body::UnitAction;
    let replant = |unit_id| G::unit_action(UnitAction::Replant { unit_id });
    with_read(|t| {
        let w = WorldView::global(t);
        // `gWorld.GetPlayer((unsigned long)i)`
        let player_at = |i: i64| w.and_then(|w| w.player(i as u32 as usize)).map_or(0, |p| p.handle());
        // `gWorld.mScenarioManager->GetScenarioObject((unsigned long)i)` (NULL past the end)
        let object_at = |i: i64| {
            crate::ids::ScenarioManagerId::from_raw(manager() as usize as u64)
                .and_then(|mid| {
                    crate::scenario::store::with_manager(mid, |mgr| {
                        mgr.lists.list(EE_SCENARIO_LIST_OBJECTS).get(i as u32 as usize).map_or(0, |id| id.to_raw())
                    })
                })
                .unwrap_or(0)
        };
        {
            let effect = || {
                crate::ids::ScenarioElementId::from_raw(ctx_host.effect as usize as u64)
                    .and_then(|id| crate::scenario::store::with_effect(id, |e| e.mFields))
                    .unwrap_or_default()
            };
            let with_cp = |player: u64, f: &dyn Fn(&mut crate::cp::fields::EeCpFields)| {
                write_world(|w| {
                    if let Some(cp) = w
                        .player_id_of_addr(player as usize)
                        .and_then(|id| w.player_mut(id))
                        .and_then(|p| p.computer.as_deref_mut())
                    {
                        f(&mut cp.fields);
                    }
                });
            };
            // `EEUnitClassOfKind<kind>(class)`: the class when its category's kinds have the bit, else NULL
            let class_of_kind = |class: Option<&crate::world::UnitClass>, kind: u64| {
                class
                    .filter(|c| {
                        crate::units::kinds::EE_UNIT_CLASS_KINDS
                            .get(c.fields.mCategory as usize)
                            .is_some_and(|bits| *bits & kind != 0)
                    })
                    .map_or(0, crate::world::UnitClass::as_handle)
            };
            if let WorldOp::CuSet(arg0, arg1) = op {
                // EEChangeUnit's writes of the context's unit (field a0, value a1)
                let u = ctx_host.unit as u64;
                match arg0 {
                    EE_SCENARIO_CU_HIT_POINTS => {
                        crate::units::eu_body::game::set_hit_points(u, arg1 as i32 as i64);
                    }
                    EE_SCENARIO_CU_SCALE => mutate_complex(u, |unit| unit.physical_model.scale = fb(arg1)),
                    EE_SCENARIO_CU_PAUSED => {
                        let (c, anim, frame) = read_complex(u, |_, c, unit| {
                            (c, unit.complex.mAnimation as i64, unit.physical_model.frame as i64)
                        });
                        crate::units::cu_body::set_animation(
                            &mut crate::units::cu_body::game::Game::default(),
                            c,
                            anim,
                            frame,
                            arg1 != 0,
                        );
                    }
                    EE_SCENARIO_CU_GARRISON => {
                        let (c, population) =
                            read_complex(u, |_, c, unit| (c, unit.complex.mGarrisonPopulation as i64));
                        crate::units::cu_cargo::add_garrison(
                            &mut crate::units::cu_body::game::Game::default(),
                            c,
                            arg1 as i32 as i64,
                            population,
                        );
                    }
                    EE_SCENARIO_CU_BUILT => {
                        let c = complex_of(u);
                        set_built_with_input(c, arg1 != 0, true, true, replant);
                    }
                    _ => return None,
                }
                return Some(0);
            }
            Some(match op {
                // a class attribute's and Set AI Variable's (ca_compose.rs, ai_store.rs; on handles)
                WorldOp::Capture(arg0, arg1, arg2, arg3, arg4, arg5) => {
                    // TEST ONLY: SMCU
                    let args: [i32; 7] = [
                        arg0 as u32 as i32,
                        (arg0 >> 32) as i32,
                        arg1 as u32 as i32,
                        (arg1 >> 32) as i32,
                        arg2 as u32 as i32,
                        (arg2 >> 32) as i32,
                        0,
                    ];
                    ee_scenario_en_cap_unit_change::<G>(
                        1,
                        &args,
                        std::ptr::null(),
                        p(arg3 as u64),
                        p(arg4 as u64),
                        arg5 as u32,
                    );
                    0
                }
                WorldOp::SightOff(arg0) => {
                    crate::units::unit_calls::game::sight_here(complex_of(arg0 as u64), false);
                    0
                }
                WorldOp::SightOn(arg0) => {
                    crate::units::unit_calls::game::sight_here(arg0 as u64, true);
                    0
                }
                WorldOp::AiFields(arg0) => {
                    let player = player_at(arg0);
                    if player == 0 {
                        0
                    } else {
                        write_world(|w| {
                            w.player_id_of_addr(player as usize)
                                .and_then(|id| w.player_mut(id))
                                .and_then(|p| p.computer.as_deref_mut())
                                .map_or(0, |cp| core::ptr::from_mut(&mut cp.fields) as usize as i64)
                        })
                    }
                }
                WorldOp::AiNextAttackNow(arg0) => {
                    let time = w.map_or(0, |w| w.game_time());
                    sys::ee_cp_pl_set_next_attack_time(player_at(arg0), time as i32 as u32);
                    0
                }
                // the effect run's single statements (world_compose.rs; units by id, players by index)
                WorldOp::Detach(arg0) => {
                    let u = unit(arg0);
                    let (pl, c) = read_world(|w| {
                        unit_id_in(w, u).and_then(|id| w.units().get(id)).map_or((0, 0), |unit| {
                            (
                                crate::units::rec::player_handle_in(w, unit.rts.mPlayer),
                                w.units().handle_of_opt(unit.unit.mComplexUnit),
                            )
                        })
                    });
                    sys::detach_unit(pl, c);
                    0
                }
                WorldOp::OrderRepair(arg0, arg1) => {
                    let c = complex_of(unit(arg0));
                    crate::units::cu_cargo::order_repair(
                        &mut crate::units::cu_body::game::Game::default(),
                        c,
                        unit(arg1) as u64,
                    );
                    0
                }
                WorldOp::StartAction(arg0, arg1) => {
                    let c = complex_of(unit(arg0));
                    crate::units::cu_body::start_action(
                        &mut crate::units::cu_body::game::Game::default(),
                        c,
                        arg1 as i32 as i64,
                    );
                    0
                }
                WorldOp::ActionChanged(arg0) => {
                    let (c, cls) = read_complex(unit(arg0), |w, c, u| {
                        (c, u.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, crate::world::UnitClass::as_handle))
                    });
                    crate::units::uck_kinds::game::action_changed(cls, c);
                    0
                }
                WorldOp::TakeOffMap(arg0) => {
                    crate::units::cu_misc::take_off_map(
                        &mut crate::units::cu_body::game::Game::default(),
                        complex_of(unit(arg0)),
                    );
                    0
                }
                WorldOp::AiSetActive(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    sys::ee_cp_pl_set_active(player, on);
                    0
                }
                WorldOp::AiSetCheating(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    with_cp(player, &|c| c.mIsCheating = on);
                    0
                }
                WorldOp::AiSetAttack(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    with_cp(player, &|c| c.mCanAttack = on);
                    0
                }
                WorldOp::AiSetDefense(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    with_cp(player, &|c| c.mCanDefend = on);
                    0
                }
                WorldOp::AiSetBuilding(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    with_cp(player, &|c| c.mCanBuild = on);
                    0
                }
                WorldOp::AiSetExploration(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    with_cp(player, &|c| c.mCanExplore = on);
                    0
                }
                WorldOp::AiIgnoreOthers(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    with_cp(player, &|c| c.mIgnoreOthers = on);
                    0
                }
                WorldOp::AiSetGathering(arg0, arg1) => {
                    let player = player_at(arg0);
                    let on = arg1 != 0;
                    with_cp(player, &|c| c.mCanGather = on);
                    0
                }
                WorldOp::AiFavoriteAir(arg0, arg1) => {
                    with_cp(player_at(arg0), &|c| c.mFavoriteAirType = arg1 as u32);
                    0
                }
                WorldOp::AiFavoriteLand(arg0, arg1) => {
                    with_cp(player_at(arg0), &|c| c.mFavoriteLandType = arg1 as u32);
                    0
                }
                WorldOp::AiFavoriteSea(arg0, arg1) => {
                    with_cp(player_at(arg0), &|c| c.mFavoriteSeaType = arg1 as u32);
                    0
                }
                WorldOp::U0DcX(arg0) => bits(read_complex(unit(arg0), |_, _, u| u.complex.mU0DC.x)),
                WorldOp::U0DcY(arg0) => bits(read_complex(unit(arg0), |_, _, u| u.complex.mU0DC.y)),
                WorldOp::LastMapPosition(arg0) => {
                    let m = ctx_run.as_deref_mut().expect("effect run").mTransformation.m;
                    mutate_complex(unit(arg0), |u| {
                        u.complex.mLastMapPosition =
                            ee_base::math::types::Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] };
                    });
                    0
                }
                WorldOp::ClassFliesOver(arg0) => i64::from(
                    crate::world::view::ClassView::by_index(t, arg0 as usize)
                        .is_some_and(|k| crate::units::cls_dispatch::flies_over(k.category() as usize, k.domains())),
                ),
                // the object reads' (object_reads.rs): the context's unit's previous location
                WorldOp::PreviousX => read_complex(ctx_host.unit as u64, |_, _, u| u.complex.mU0DC.x as i32 as i64),
                WorldOp::PreviousY => read_complex(ctx_host.unit as u64, |_, _, u| u.complex.mU0DC.y as i32 as i64),
                // the effect run's texts' Change Unit statements (effect_text.rs) on the context's unit
                WorldOp::CuStartAction(arg0) => {
                    let c = complex_of(ctx_host.unit as u64);
                    crate::units::cu_body::start_action(
                        &mut crate::units::cu_body::game::Game::default(),
                        c,
                        arg0 as i32 as i64,
                    );
                    0
                }
                WorldOp::CuActionChanged => {
                    let (c, cls) = read_complex(ctx_host.unit as u64, |w, c, u| {
                        (c, u.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, crate::world::UnitClass::as_handle))
                    });
                    crate::units::uck_kinds::game::action_changed(cls, c);
                    0
                }
                WorldOp::CuKill => {
                    crate::units::unit_calls::game::kill(ctx_host.unit as usize as u64, false, false, false);
                    0
                }
                WorldOp::CuResourceZero => {
                    // `SetResourceAmount(0)`
                    mutate_unit(ctx_host.unit as u64, |unit| unit.unit.mResourceAmount = 0);
                    0
                }
                WorldOp::CuTaken => {
                    let u = ctx_host.unit as u64;
                    sys::unit_taken(player_of(u), u, false);
                    0
                }
                // the run host's (effect.rs)
                WorldOp::PlayerIsHuman(arg0) => (kind_of(player_at(arg0)) == EeUnitsPlayerKindTag::Human) as i64,
                WorldOp::PlayerIsComputer(arg0) => (kind_of(player_at(arg0)) == EeUnitsPlayerKindTag::Computer) as i64,
                WorldOp::ObjectPick(arg0) => ee_scenario_en_object_pick_unit_type::<G>(p(object_at(arg0))) as i64,
                WorldOp::CreateUnits => {
                    ee_scenario_en_effect_create_units::<G>(ctx_host.effect);
                    0
                }
                WorldOp::ClearGoals(arg0, arg1) => {
                    let c = complex_of(unit(arg0));
                    crate::units::cu_life::clear_goals(
                        &mut crate::units::cu_body::game::Game::default(),
                        c,
                        arg1 as u32 as i32 as i64,
                    );
                    0
                }
                WorldOp::ClearQueue(arg0, arg1) => {
                    let c = complex_of(unit(arg0));
                    crate::units::cu_misc::clear_goal_queue(
                        &mut crate::units::cu_body::game::Game::default(),
                        c,
                        arg1 as u32 as i64,
                    );
                    0
                }
                WorldOp::SetDisabled(arg0, arg1) => {
                    let c = complex_of(unit(arg0));
                    crate::units::cu_misc::set_disabled(
                        &mut crate::units::cu_body::game::Game::default(),
                        c,
                        arg1 != 0,
                        0,
                    );
                    0
                }
                WorldOp::ComputerSetActive(arg0, arg1) => {
                    let player = w.and_then(|w| w.player(arg0 as u32 as usize));
                    sys::ee_cp_pl_set_active(player.map_or(0, |p| p.computer_player_handle()), arg1 != 0);
                    0
                }
                WorldOp::DialogIdle => {
                    // `!mIsShowingDialog && mMessages.size() == 0` (the manager's records)
                    let m = manager();
                    let idle = crate::ids::ScenarioManagerId::from_raw(m as usize as u64)
                        .and_then(|mid| {
                            crate::scenario::store::with_manager(mid, |mgr| {
                                !mgr.fields.mIsShowingDialog && mgr.messages.items.is_empty()
                            })
                        })
                        .unwrap_or(false);
                    idle as i64
                }
                // the upgrade's SetRange and SetMaxVelocity (a class attribute's; on handles)
                WorldOp::SetRange(arg0, arg1) => {
                    crate::scenario::event_native::set_range(
                        arg0 as u64,
                        crate::scenario::world_route::ee_scenario_bits_f32(arg1),
                    );
                    0
                }
                WorldOp::SetVelocity(arg0, arg1) => {
                    crate::scenario::event_native::set_max_velocity(
                        arg0 as u64,
                        crate::scenario::world_route::ee_scenario_bits_f32(arg1),
                    );
                    0
                }
                // EEPlayer::NoticeTargetPlayer: empty, never overridden
                WorldOp::NoticeTarget(..) => 0,
                WorldOp::AddPending => {
                    ee_scenario_en_round::<G>(manager(), EE_SCENARIO_MN_ADD_PENDING, ctx_host.effect, 0, 0);
                    0
                }
                WorldOp::StartCinematic => {
                    ee_scenario_en_round::<G>(manager(), EE_SCENARIO_MN_START_CINEMATIC, std::ptr::null(), 0, 0);
                    0
                }
                WorldOp::EndCinematic => {
                    ee_scenario_en_round::<G>(manager(), EE_SCENARIO_MN_END_CINEMATIC, std::ptr::null(), 0, 0);
                    0
                }
                WorldOp::TimedNotRun => {
                    ee_scenario_en_round::<G>(manager(), EE_SCENARIO_MN_SET_TIMED_HAS_RUN, ctx_host.effect, 0, 0);
                    0
                }
                // the run's group, found units and held unit (run_state.rs: the record's)
                WorldOp::GroupCreate(arg0) => {
                    ctx_run.as_deref_mut().expect("effect run").mGroup =
                        go::ee_units_group_new(2, p(player_at(arg0)), 0);
                    ctx_run.as_deref_mut().expect("effect run").mGroup as i64
                }
                WorldOp::UnitGroupCreate(arg0) => {
                    let pl = read_complex(unit(arg0), |w, _, u| crate::units::rec::player_handle_in(w, u.rts.mPlayer));
                    ctx_run.as_deref_mut().expect("effect run").mGroup = go::ee_units_group_new(2, p(pl), 0);
                    ctx_run.as_deref_mut().expect("effect run").mGroup as i64
                }
                WorldOp::GroupPend(arg0) => {
                    pend(player_at(arg0), ctx_run.as_deref_mut().expect("effect run").mGroup);
                    0
                }
                WorldOp::UnitGroupPend(arg0) => {
                    let pl = read_complex(unit(arg0), |w, _, u| crate::units::rec::player_handle_in(w, u.rts.mPlayer));
                    pend(pl, ctx_run.as_deref_mut().expect("effect run").mGroup);
                    0
                }
                WorldOp::GroupFind | WorldOp::GroupFindNaval => {
                    let (i, kind) = if op == WorldOp::GroupFind {
                        (0, crate::unit_ids::EEUnitKindFlag::kUnitKindCitizen as i64)
                    } else {
                        (1, crate::unit_ids::EEUnitKindFlag::kUnitKindNavalCitizen as i64)
                    };
                    ctx_run.as_deref_mut().expect("effect run").mFound[i] = core::ptr::with_exposed_provenance_mut(
                        go::ee_units_group_get(ctx_run.as_deref_mut().expect("effect run").mGroup, 4, kind) as usize,
                    );
                    ctx_run.as_deref_mut().expect("effect run").mFound[i] as i64
                }
                WorldOp::Found(arg0) => {
                    (!ctx_run.as_deref_mut().expect("effect run").mFound[arg0 as usize].is_null()) as i64
                }
                WorldOp::GroupSpreadAtUnit(arg0) => {
                    let (x, y) = tile_xy_of(unit(arg0));
                    ag::ee_units_ag_spread_around_tile(
                        ctx_run.as_deref_mut().expect("effect run").mGroup as u64,
                        x as i32,
                        y as i32,
                        0,
                    );
                    0
                }
                WorldOp::GroupSpreadAround(arg0) => {
                    let u = unit(arg0);
                    let (x, y) = tile_xy_of(u);
                    ag::ee_units_ag_spread_around_unit(
                        ctx_run.as_deref_mut().expect("effect run").mGroup as u64,
                        u,
                        x as i32,
                        y as i32,
                    );
                    0
                }
                WorldOp::GroupSpread(arg0, arg1) => {
                    ag::ee_units_ag_spread_around_tile(
                        ctx_run.as_deref_mut().expect("effect run").mGroup as u64,
                        arg0 as i32,
                        arg1 as i32,
                        0,
                    );
                    0
                }
                WorldOp::GroupClearGoal => {
                    crate::units::group_obj::clear_goal(
                        &mut crate::units::group_host::GameGroups,
                        ctx_run.as_deref_mut().expect("effect run").mGroup,
                    );
                    0
                }
                WorldOp::GroupFinish => {
                    crate::units::group_obj::finish(
                        &mut crate::units::group_host::GameGroups,
                        ctx_run.as_deref_mut().expect("effect run").mGroup,
                    );
                    0
                }
                WorldOp::GroupAddComplex(arg0) => {
                    crate::units::group_obj::add_member(
                        &mut crate::units::group_host::GameGroups,
                        ctx_run.as_deref_mut().expect("effect run").mGroup,
                        complex_of(unit(arg0)),
                        true,
                    );
                    0
                }
                WorldOp::GroupAdd(arg0) => {
                    crate::units::group_obj::add_member(
                        &mut crate::units::group_host::GameGroups,
                        ctx_run.as_deref_mut().expect("effect run").mGroup,
                        complex_of(unit(arg0)),
                        true,
                    );
                    0
                }
                WorldOp::GroupAction(arg0) => crate::units::group_obj::with_fields_mut(
                    ctx_run.as_deref_mut().expect("effect run").mGroup as usize as u64,
                    |f| {
                        f.mAction = arg0 as i32;
                        f.mAction as i64
                    },
                ),
                WorldOp::GroupPlan => {
                    ag::ee_units_ag_plan(ctx_run.as_deref_mut().expect("effect run").mGroup as u64);
                    0
                }
                WorldOp::GroupKeepMobile => {
                    ag::ee_units_ag_keep_mobile(ctx_run.as_deref_mut().expect("effect run").mGroup as u64);
                    0
                }
                WorldOp::GroupUnitIsNot(arg0, arg1) => {
                    (go::ee_units_group_unit(ctx_run.as_deref_mut().expect("effect run").mGroup, arg0 as u32 as i32)
                        as u64
                        != unit(arg1)) as i64
                }
                WorldOp::FirstTileX | WorldOp::FirstTileY => {
                    let (x, y) = tile_xy_of(go::ee_units_group_unit(
                        ctx_run.as_deref_mut().expect("effect run").mGroup,
                        0,
                    ) as u64);
                    if op == WorldOp::FirstTileX {
                        x
                    } else {
                        y
                    }
                }
                WorldOp::GroupCount => {
                    go::ee_units_group_len(ctx_run.as_deref_mut().expect("effect run").mGroup) as i64
                }
                WorldOp::GroupUnit(..) | WorldOp::GroupFirst => {
                    let i = if let WorldOp::GroupUnit(arg0) = op { arg0 as u32 as i32 } else { 0 };
                    // `SMEID(unit)`: its id as 32 bits, -1 for none
                    let h = go::ee_units_group_unit(ctx_run.as_deref_mut().expect("effect run").mGroup, i) as u64;
                    read_unit(h, |u| Some(u.rts.mUnitID as i64)).unwrap_or(-1)
                }
                WorldOp::Hold(arg0) => {
                    ctx_run.as_deref_mut().expect("effect run").mHeld = p(unit(arg0));
                    ctx_run.as_deref_mut().expect("effect run").mHeld as i64
                }
                WorldOp::HeldKill(arg0) => {
                    crate::units::unit_calls::game::kill(
                        ctx_run.as_deref_mut().expect("effect run").mHeld as usize as u64,
                        arg0 != 0,
                        false,
                        false,
                    );
                    0
                }
                WorldOp::HeldOnNode => {
                    read_unit(ctx_run.as_deref_mut().expect("effect run").mHeld as u64, |u| u.rts.mTileNode.is_some())
                        as i64
                }
                // the calamity's class
                WorldOp::CalHas => i64::from(ctx_run.as_deref_mut().expect("effect run").mCalamity != 0),
                WorldOp::CalKind | WorldOp::TextCalTargetKind => {
                    let class = ctx_run.as_deref_mut().expect("effect run").mCalamity;
                    let kind = crate::tech::calamity_record::class_snapshot(
                        crate::tech::calamity_class::ClassKey::Handle(class),
                    )
                    .map_or(0, |f| f.kind);
                    crate::tech::calamity_class::ee_calamity_class_target_kind(kind) as i32 as i64
                }
                // `unit->GetPlayer()->KillUnit(unit, false)` (ee_game's RTSPlayer, through the game hooks)
                WorldOp::HeldPlayerKill | WorldOp::CuKillUnit => {
                    let u = if op == WorldOp::CuKillUnit {
                        ctx_host.unit
                    } else {
                        ctx_run.as_deref_mut().expect("effect run").mHeld
                    } as u64;
                    if crate::world::game_hooks::is_installed() {
                        crate::units::player_units::kill_unit(player_of(u), u, false);
                    }
                    0
                }
                // the airport's controller: the complex unit's player's `mAirTraffic[class's mAirTrafficType - 1]`
                WorldOp::AirportRemove(arg0) | WorldOp::AirportAdd(arg0) => {
                    let u = unit(arg0);
                    let (c, atc) = read_world(|w| {
                        let Some(uid) = unit_id_in(w, u) else {
                            return (0, None);
                        };
                        let Some(unit_rec) = w.units().get(uid) else {
                            return (0, None);
                        };
                        let kind = unit_rec
                            .unit
                            .mUnitClass
                            .and_then(|cid| w.class(cid))
                            .map_or(0, |k| k.fields.mAirTrafficType as usize);
                        let Some((c, cid)) = complex_of_id_in(w, uid) else {
                            return (0, None);
                        };
                        let pid = w.units().get(cid).and_then(|cu| cu.rts.mPlayer);
                        let atc = pid
                            .and_then(|id| w.player(id))
                            .and_then(|pl| pl.objects.mAirTraffic.get(kind.wrapping_sub(1)).copied().flatten());
                        (c, atc)
                    });
                    if let Some(atc) = atc {
                        if matches!(op, WorldOp::AirportRemove(..)) {
                            crate::units::atc::ee_units_atc_remove_airport(atc, p(c));
                        } else {
                            crate::units::atc::host_add_airport(atc, p(c));
                        }
                    }
                    0
                }
                // the complex unit's off-map record in its player's lists (its reason set to 2)
                WorldOp::OffMapInfo(arg0) | WorldOp::OffMapReason(arg0) => {
                    let handle = unit(arg0);
                    write_world(|w| {
                        let Some((c, cid)) = unit_id_in(w, handle).and_then(|id| complex_of_id_in(w, id)) else {
                            return 0;
                        };
                        let player = w.units().get(cid).and_then(|cu| cu.rts.mPlayer);
                        let Some(lists) = player.and_then(|id| w.player_mut(id)).and_then(|p| p.lists.as_deref_mut())
                        else {
                            return 0;
                        };
                        if matches!(op, WorldOp::OffMapInfo(..)) {
                            i64::from(lists.off_map_find(c).is_some())
                        } else {
                            if let Some(info) = lists.off_map_find(c) {
                                info.mReason = 2;
                            }
                            2
                        }
                    })
                }
                // ---- sim round 1: the run's goals, town patrol and lists (run_state.rs), the units' refits
                // `complex->GetComplexUnit()->SetFlightTime(complex->GetStats()->mFlightTime)` and its ammunition twin
                // (units by id); Create Units' on a unit's handle
                WorldOp::ApplyRefuel(arg0) | WorldOp::CreationRefuel(arg0) | WorldOp::SetPower(arg0) => {
                    let base = if matches!(op, WorldOp::ApplyRefuel(..)) { unit(arg0) } else { arg0 as u64 };
                    let is_wx = matches!(op, WorldOp::ApplyRefuel(..));
                    write_world(|w| {
                        let u = if is_wx { complex_in(w, base) } else { base };
                        let Some(uid) = unit_id_in(w, u) else {
                            return;
                        };
                        let Some((_, cid)) = complex_of_id_in(w, uid) else {
                            return;
                        };
                        let Some(stats_h) = w.units().get(uid).and_then(|unit| unit.unit.mStats) else {
                            return;
                        };
                        let Some(stats) = w.upgrade(stats_h.raw() as u64).map(|u| u.fields) else {
                            return;
                        };
                        if matches!(op, WorldOp::SetPower(..)) {
                            let power = stats.mPower;
                            if let Some(unit) = w.units_mut().get_mut(cid) {
                                unit.complex.mPower = power;
                            }
                        } else {
                            let ft = stats.mFlightTime;
                            if let Some(unit) = w.units_mut().get_mut(cid) {
                                unit.complex.mFlightTime = ft;
                            }
                        }
                    });
                    0
                }
                WorldOp::ApplyRearm(arg0) | WorldOp::CreationRearm(arg0) => {
                    let base = if matches!(op, WorldOp::ApplyRearm(..)) { unit(arg0) } else { arg0 as u64 };
                    let is_wx = matches!(op, WorldOp::ApplyRearm(..));
                    write_world(|w| {
                        let u = if is_wx { complex_in(w, base) } else { base };
                        let Some(uid) = unit_id_in(w, u) else {
                            return;
                        };
                        let Some((_, cid)) = complex_of_id_in(w, uid) else {
                            return;
                        };
                        let class_h = w
                            .units()
                            .get(uid)
                            .and_then(|unit| unit.unit.mUnitClass)
                            .and_then(|cid| w.class(cid))
                            .map_or(0, crate::world::UnitClass::as_handle);
                        let Some(cls) = w.unit_classes().by_handle(class_h) else {
                            return;
                        };
                        let ammo = cls.fields.mAmmunition as u32;
                        if let Some(unit) = w.units_mut().get_mut(cid) {
                            unit.complex.mAmmunition = ammo;
                        }
                    });
                    0
                }
                WorldOp::SetBuilt(arg0) => {
                    set_built_with_input(complex_of(arg0 as u64), true, false, true, replant);
                    0
                }
                WorldOp::FindPlacement(arg0) => {
                    let s = ctx_run.as_deref_mut().expect("effect run");
                    ee_scenario_en_find_placement::<G>(
                        ctx_host.object,
                        arg0 as u32,
                        &mut s.mCreateLocation.x,
                        &mut s.mCreateLocation.y,
                        true,
                    ) as i64
                }
                // `class->CreateUnit(NULL, (long)x, (long)y, player, false)` at the run's location
                WorldOp::Create(arg0, arg1) => {
                    let l = ctx_run.as_deref_mut().expect("effect run").mCreateLocation;
                    crate::units::uck_dispatch::game::create_unit(
                        arg0 as u64,
                        0,
                        [l.x as i32, l.y as i32],
                        arg1 as i32,
                        false,
                    )
                }
                WorldOp::CreationTApply(arg0) | WorldOp::ApplyTApply(arg0) | WorldOp::FaceApply(arg0) => {
                    let s = ctx_run.as_deref_mut().expect("effect run");
                    let (u, t) = match op {
                        WorldOp::CreationTApply(arg0) => (complex_of(arg0 as u64), &s.mCreateTransform),
                        WorldOp::ApplyTApply(arg0) => (complex_of(unit(arg0)), &s.mTransformation),
                        _ => (complex_of(unit(arg0)), &s.mFace),
                    };
                    crate::units::u12a_small::game::ee_units_cu_set_transformation(u, &t.m, true);
                    0
                }
                WorldOp::PushCreated(arg0) => {
                    let id = read_unit(arg0 as u64, |u| u.rts.mUnitID);
                    ctx_run.as_deref_mut().expect("effect run").lists().created.push(id);
                    0
                }
                // the group's new goal
                WorldOp::GoalGather(..)
                | WorldOp::GoalAttack(..)
                | WorldOp::GoalDropoff(..)
                | WorldOp::GoalTile(..)
                | WorldOp::GoalPatrolPoint(..)
                | WorldOp::GoalPatrolNew
                | WorldOp::GoalMove(..)
                | WorldOp::GoalExplore
                | WorldOp::GoalTownPatrol => {
                    let s = ctx_run.as_deref_mut().expect("effect run");
                    let goal = match op {
                        WorldOp::GoalGather(arg0) => crate::units::goal_calls::gather(true, unit(arg0), 0),
                        WorldOp::GoalAttack(arg0) => crate::units::goal_calls::attack(
                            true,
                            go::ee_units_group_unit(s.mGroup, 0) as u64,
                            unit(arg0),
                            false,
                        ),
                        WorldOp::GoalDropoff(arg0) => crate::units::goal_calls::gather(true, 0, complex_of(unit(arg0))),
                        WorldOp::GoalTile(arg0, arg1) => gc::ee_units_goal_new_location(
                            true,
                            arg0 as i32 as f32,
                            arg1 as i32 as f32,
                            0.0,
                            true,
                            false,
                            0.0,
                            false,
                            0,
                        ),
                        WorldOp::GoalPatrolPoint(arg0) => {
                            let (c, patrol) = read_complex(unit(arg0), |_, c, u| {
                                (c, u.complex.mPatrolGroup.map_or(0, crate::ids::PatrolGroupId::to_raw))
                            });
                            crate::units::goal_calls::patrol(true, patrol, c)
                        }
                        WorldOp::GoalPatrolNew => crate::units::goal_calls::empty_patrol(true),
                        WorldOp::GoalMove(arg0, arg1, arg2) => gc::ee_units_goal_new_location(
                            true,
                            fb(arg0),
                            fb(arg1),
                            0.0,
                            arg2 != 0,
                            false,
                            0.0,
                            false,
                            0,
                        ),
                        WorldOp::GoalExplore => crate::units::goal_calls::explore(true),
                        _ => crate::units::goal_calls::patrol(
                            true,
                            s.mPatrol.map_or(0, crate::ids::PatrolGroupId::to_raw),
                            s.mPatrolTarget as u64,
                        ),
                    };
                    s.mGroupGoal = goal;
                    goal as i64
                }
                WorldOp::GroupSetGoal => {
                    go::ee_units_group_set_goal(
                        ctx_run.as_deref_mut().expect("effect run").mGroup,
                        ctx_run.as_deref_mut().expect("effect run").mGroupGoal,
                        false,
                    );
                    0
                }
                // a unit's new goal
                WorldOp::UgoalHeal(..)
                | WorldOp::UgoalLocation(..)
                | WorldOp::UgoalUnload(..)
                | WorldOp::UgoalPoint(..) => {
                    let goal = match op {
                        WorldOp::UgoalHeal(arg0) => crate::units::goal_calls::heal(true, complex_of(unit(arg0))),
                        WorldOp::UgoalLocation(arg0, arg1, arg2) => gc::ee_units_goal_new_location(
                            true,
                            fb(arg0),
                            fb(arg1),
                            0.0,
                            arg2 != 0,
                            false,
                            0.0,
                            false,
                            0,
                        ),
                        WorldOp::UgoalUnload(arg0, arg1, arg2) => crate::units::goal_calls::unload(
                            true,
                            complex_of(unit(arg0)),
                            [fb(arg1) as i32, fb(arg2) as i32],
                        ),
                        WorldOp::UgoalPoint(arg0, arg1) => {
                            gc::ee_units_goal_new_location(true, fb(arg0), fb(arg1), 0.0, true, false, 0.0, false, 0)
                        }
                        _ => unreachable!(),
                    };
                    ctx_run.as_deref_mut().expect("effect run").mUnitGoal = goal;
                    goal as i64
                }
                WorldOp::UnitSetGoal(arg0) => {
                    crate::units::goals::ee_units_unit_set_goal(
                        complex_of(unit(arg0)),
                        ctx_run.as_deref_mut().expect("effect run").mUnitGoal,
                        false,
                        0,
                    );
                    0
                }
                WorldOp::UgoalCanUnload => {
                    let goal = ctx_run.as_deref().expect("effect run").mUnitGoal;
                    let can = crate::units::goal_obj::invoke(
                        goal,
                        crate::units::rust_goal::GoalAction::UnloadCanUnload,
                        (0, 0),
                    );
                    (can != 0) as i64
                }
                // `delete goal`
                WorldOp::UgoalDelete | WorldOp::GoalDelete => {
                    let goal = if op == WorldOp::UgoalDelete {
                        ctx_run.as_deref_mut().expect("effect run").mUnitGoal
                    } else {
                        ctx_run.as_deref_mut().expect("effect run").mGoal
                    };
                    crate::units::goal_obj::delete_goal(goal);
                    0
                }
                // the load goal: `EELoadGarrisonGoalCast(complex->GetGoal())` and the transport's
                WorldOp::GoalCastGarrison(arg0) | WorldOp::GoalCastTransport(arg0) => {
                    let kind = if matches!(op, WorldOp::GoalCastGarrison(..)) {
                        crate::unit_ids::EEUnitGoalKind::kGoalLoadGarrison
                    } else {
                        crate::unit_ids::EEUnitGoalKind::kGoalLoadTransport
                    } as u8;
                    let handle = unit(arg0);
                    let goal = read_world(|w| {
                        let id = unit_id_in(w, handle)?;
                        let (_, complex) = complex_of_id_in(w, id)?;
                        let key = w.units().get(complex)?.complex.mGoalState?;
                        (w.goals().get(key)?.kind == kind).then_some(key.to_raw())
                    })
                    .unwrap_or(0);
                    ctx_run.as_deref_mut().expect("effect run").mGoal = goal;
                    goal as i64
                }
                WorldOp::SetRunGoal(arg0) => {
                    crate::units::goals::ee_units_unit_set_goal(
                        complex_of(unit(arg0)),
                        ctx_run.as_deref_mut().expect("effect run").mGoal,
                        false,
                        0,
                    );
                    0
                }
                WorldOp::SetRunGoalClone(arg0) => {
                    let goal = ctx_run.as_deref_mut().expect("effect run").mGoal;
                    let clone = crate::units::goal_obj::clone_goal(goal);
                    crate::units::goals::ee_units_unit_set_goal(complex_of(unit(arg0)), clone, false, 0);
                    0
                }
                WorldOp::GoalValid => {
                    let goal = ctx_run.as_deref().expect("effect run").mGoal;
                    i64::from(crate::units::load::is_valid(goal))
                }
                WorldOp::GoalLoadTile => {
                    let goal = ctx_run.as_deref().expect("effect run").mGoal;
                    let [x, y] = crate::units::load::load_unit_tile(goal);
                    crate::scenario::world_route::ee_scenario_pack_xy(x, y)
                }
                // the patrol goal's group: its points, the first unit's player's patrol list
                WorldOp::PatrolAddFirst(..) | WorldOp::PatrolAdd(..) | WorldOp::FirstAddPatrol => {
                    let s = ctx_run.as_deref_mut().expect("effect run");
                    // the goal's group crosses its integer answer (the id's `to_raw`)
                    let group = crate::units::goal_obj::invoke(
                        s.mGroupGoal,
                        crate::units::rust_goal::GoalAction::PatrolGroup,
                        (0, 0),
                    ) as u64;
                    let first = go::ee_units_group_unit(s.mGroup, 0) as u64;
                    match op {
                        WorldOp::PatrolAddFirst(arg0) => {
                            let (x, y) = tile_xy_of(first);
                            crate::units::patrol_group::game_add_point(
                                group,
                                x as i32 as f32,
                                y as i32 as f32,
                                arg0 as u32,
                            );
                        }
                        WorldOp::PatrolAdd(arg0, arg1, arg2) => {
                            crate::units::patrol_group::game_add_point(group, fb(arg1), fb(arg2), arg0 as u32);
                        }
                        _ => {
                            crate::units::player_lists::player_op(
                                player_of(first),
                                crate::units::player_lists::PlayerList::Patrols,
                                crate::units::player_lists::ListOp::Add(group as u64),
                            );
                        }
                    }
                    0
                }
                WorldOp::QueueLocation(arg0, arg1, arg2, arg3, arg4) => {
                    let goal =
                        gc::ee_units_goal_new_location(true, fb(arg1), fb(arg2), 0.0, arg3 != 0, false, 0.0, false, 0);
                    crate::units::goals::ee_units_unit_queue_goal(complex_of(unit(arg0)), goal, arg4 as u32 as u32);
                    0
                }
                WorldOp::ApplyObjectEvaluate(arg0) => {
                    crate::scenario::entry::ee_scenario_en_object_evaluate::<G>(p(object_at(arg0)), false) as i64
                }
                WorldOp::ApplyPlaceOnGround(arg0) => {
                    let f = ctx_run.as_deref_mut().expect("effect run").mFacePoint;
                    crate::units::cu_more::place_on_ground(
                        &mut crate::units::cu_body::game::Game::default(),
                        complex_of(unit(arg0)),
                        [f.x, f.y, f.z],
                    );
                    0
                }
                WorldOp::UnloadCargo(arg0) => {
                    let (id, container) = read_complex(unit(arg0), |w, _, u| {
                        (u.rts.mUnitID as i64, w.units().handle_of_opt(u.complex.mContainer))
                    });
                    let t = ctx_run.as_deref_mut().expect("effect run").mTransformation.m;
                    crate::units::cu_body::game::unload_cargo_by_id_matrix(container, id, &t);
                    0
                }
                // the town patrol: the complex unit's nearest town, its patrol group, the group's nearest unit
                WorldOp::TownFind(arg0) => {
                    let town = crate::units::cu_world::find_nearest_town(
                        &mut crate::units::cu_body::game::Game::default(),
                        complex_of(unit(arg0)),
                    );
                    ctx_run.as_deref_mut().expect("effect run").mTown =
                        core::ptr::with_exposed_provenance_mut(town as usize);
                    ctx_run.as_deref_mut().expect("effect run").mTown as i64
                }
                WorldOp::TownPatrol => {
                    let town = ctx_run.as_deref_mut().expect("effect run").mTown as u64;
                    let pg = crate::astar::objects::with_town_fields(town, |t| t.mPatrolGroup).flatten();
                    ctx_run.as_deref_mut().expect("effect run").mPatrol = pg;
                    // the group crosses the answer as its id (`to_raw`, 0 none)
                    pg.map_or(0, crate::ids::PatrolGroupId::to_raw) as i64
                }
                WorldOp::PatrolNearest(arg0) => {
                    let (x, y) = read_complex(unit(arg0), |_, _, u| (u.rts.mTileX as i64, u.rts.mTileY as i64));
                    let group =
                        ctx_run.as_deref().expect("effect run").mPatrol.map_or(0, crate::ids::PatrolGroupId::to_raw);
                    let target = crate::units::patrol_group::ee_units_pg_nearest(group, (x as i32, y as i32));
                    // the point's unit (an `EEComplexUnit*`, as the run keeps it)
                    ctx_run.as_deref_mut().expect("effect run").mPatrolTarget =
                        core::ptr::with_exposed_provenance_mut(target as usize);
                    ctx_run.as_deref_mut().expect("effect run").mPatrolTarget as i64
                }
                WorldOp::TaskFindPlacement(arg0) => {
                    let u = unit(arg0);
                    let kind = read_world(|w| {
                        unit_id_in(w, u)
                            .and_then(|id| w.units().get(id))
                            .and_then(|u| u.unit.mUnitClass)
                            .and_then(|cid| w.class(cid))
                            .map_or(0, |k| k.fields.mUnitType)
                    });
                    let s = ctx_run.as_deref_mut().expect("effect run");
                    ee_scenario_en_find_placement::<G>(
                        p(object_at(effect().mObject as i64)),
                        kind,
                        &mut s.mPlace.x,
                        &mut s.mPlace.y,
                        true,
                    ) as i64
                }
                // `SetIsDeletable` / `SetIsCommandable` (each writes only a changed value: the same)
                WorldOp::SetDeletable(arg0, arg1) => {
                    mutate_complex(unit(arg0), |u| u.complex.mIsDeletable = arg1 != 0);
                    0
                }
                WorldOp::SetCommandable(arg0, arg1) => {
                    mutate_complex(unit(arg0), |u| u.complex.mIsCommandable = arg1 != 0);
                    0
                }
                // the object reads' (on handles)
                WorldOp::GroupContains(arg0, arg1) => {
                    let group = crate::units::player_lists::active_group(arg0 as u64);
                    let complex = complex_of(arg1 as u64);
                    i64::from(go::ee_units_group_contains(group.cast(), p(complex)))
                }
                WorldOp::FootprintDistance(arg0, arg1, arg2) => {
                    let (mut x, mut y) = (0, 0);
                    bits(crate::units::uu_adapt::ee_units_uu_footprint_distance(
                        arg0 as u64,
                        arg1 as i32,
                        arg2 as i32,
                        &mut x,
                        &mut y,
                    ))
                }
                WorldOp::Area(arg0) => crate::ids::ScenarioManagerId::from_raw(manager() as usize as u64)
                    .and_then(|mid| {
                        crate::scenario::store::with_manager(mid, |mgr| {
                            mgr.lists
                                .list(crate::scenario::lists::EE_SCENARIO_LIST_AREAS)
                                .get(arg0 as u32 as usize)
                                .map_or(0, |e| e.to_raw() as i64)
                        })
                    })
                    .unwrap_or(0),
                WorldOp::AreaContainsUnit(arg0, arg1) => {
                    crate::scenario::entry::ee_scenario_en_area_contains_unit::<G>(p(arg0 as u64), p(arg1 as u64))
                        as i64
                }
                WorldOp::NearestTile(arg0, arg1) => {
                    let (mut tx, mut ty) = (0i32, 0i32);
                    crate::units::eu_body::game::ee_units_eu_nearest_footprint_tile(
                        arg0 as u64,
                        arg1 as u64,
                        &mut tx,
                        &mut ty,
                    );
                    crate::scenario::object_reads::pack(tx, ty)
                }
                // ---- the load goal's units and the units its transport refused (the run's lists)
                WorldOp::LoadClear => {
                    ctx_run.as_deref_mut().expect("effect run").lists().load.clear();
                    0
                }
                WorldOp::LoadPush(arg0) => {
                    let c = complex_of(unit(arg0));
                    ctx_run.as_deref_mut().expect("effect run").lists().load.push(c);
                    0
                }
                WorldOp::LoadPushGroupUnit(arg0) => {
                    let u =
                        go::ee_units_group_unit(ctx_run.as_deref_mut().expect("effect run").mGroup, arg0 as u32 as i32)
                            as u64;
                    ctx_run.as_deref_mut().expect("effect run").lists().load.push(u);
                    0
                }
                WorldOp::LoadCount => ctx_run.as_deref_mut().expect("effect run").lists().load.len() as i64,
                // `SMEID(unit)`: its id as 32 bits, -1 for none
                WorldOp::LoadAt(arg0) => {
                    let h = ctx_run.as_deref_mut().expect("effect run").lists().load[arg0 as usize];
                    read_unit(h, |u| Some(u.rts.mUnitID as i64)).unwrap_or(-1)
                }
                WorldOp::RejectedCount => ctx_run.as_deref_mut().expect("effect run").lists().rejected.len() as i64,
                WorldOp::GroupAddRejected(arg0) => {
                    let u = ctx_run.as_deref_mut().expect("effect run").lists().rejected[arg0 as usize];
                    crate::units::group_obj::add_member(
                        &mut crate::units::group_host::GameGroups,
                        ctx_run.as_deref_mut().expect("effect run").mGroup,
                        u,
                        true,
                    );
                    0
                }
                // `goal->AddUnits(load)`
                WorldOp::GoalAddLoad => {
                    let goal = ctx_run.as_deref_mut().expect("effect run").mGoal;
                    for u in ctx_run.as_deref_mut().expect("effect run").lists().load.clone() {
                        crate::units::goal_obj::invoke(goal, crate::units::rust_goal::GoalAction::LoadAddUnit, (u, 0));
                    }
                    0
                }
                // `EEUGRust::NewLoad(kind, true, container, load)` (it sorts the list by id and drops the repeats)
                WorldOp::GoalNewLoad(arg0, arg1) => {
                    let container = complex_of(unit(arg1));
                    let mut load = std::mem::take(&mut ctx_run.as_deref_mut().expect("effect run").lists().load);
                    gc::sort_load_units(&mut load);
                    let goal = gc::new_load(arg0 as u8, true, container, &load);
                    ctx_run.as_deref_mut().expect("effect run").lists().load = load;
                    ctx_run.as_deref_mut().expect("effect run").mGoal = goal;
                    goal as i64
                }
                // the transport's class's FilterLoadable (NULL for a class of another kind, as the C++ cast's)
                WorldOp::FilterLoadable(arg0) => {
                    let u = unit(arg0);
                    let (class, transport) = read_world(|w| {
                        unit_id_in(w, u).and_then(|id| w.units().get(id)).map_or((0, 0), |unit| {
                            let class = unit.unit.mUnitClass.and_then(|cid| w.class(cid));
                            (
                                class_of_kind(class, crate::units::kinds::EE_CLASS_KIND_TRANSPORT),
                                w.units().handle_of_opt(unit.unit.mComplexUnit),
                            )
                        })
                    });
                    let lists = ctx_run.expect("effect run").lists();
                    let (mut load, mut rejected) =
                        (std::mem::take(&mut lists.load), std::mem::take(&mut lists.rejected));
                    crate::units::ucn_noted::filter_loadable_list(class, &mut load, transport, &mut rejected);
                    lists.load = load;
                    lists.rejected = rejected;
                    0
                }
                WorldOp::CanHeal(arg0, arg1) => {
                    let (u0, u1) = (unit(arg0), unit(arg1));
                    let (c, target) = read_world(|w| (complex_in(w, u0), complex_in(w, u1)));
                    (crate::units::uu_fill::game::ee_units_lf_can_heal(c, target) != 0) as i64
                }
                // The linked parts are resolved directly from the gate unit.
                WorldOp::GateSecond(arg0) | WorldOp::GateFourth(arg0) => {
                    let c = read_complex(unit(arg0), |_, c, _| c);
                    if matches!(op, WorldOp::GateSecond(..)) {
                        crate::units::uc_rest::game::second_part(c) as i64
                    } else {
                        crate::units::uc_rest::game::fourth_part(c) as i64
                    }
                }
                // Create Units' object's unit's class
                WorldOp::ObjectUnitClass(arg0) => {
                    use crate::world::unit_arrays::VecMember;
                    let id = crate::ids::ScenarioElementId::from_raw(ctx_host.object as usize as u64)
                        .and_then(|oid| {
                            crate::scenario::store::with_object(oid, |o| o.mUnits.as_slice()[arg0 as u32 as usize])
                        })
                        .unwrap_or(0);
                    class_of(unit(id as i64)) as i64
                }
                WorldOp::TerrainPitch | WorldOp::TerrainRoll => {
                    use crate::terrain::ground::{terrain_tilt, SlopeAxis};
                    let s = ctx_run.as_deref_mut()?;
                    let (field, axis) = if op == WorldOp::TerrainPitch {
                        (&mut s.mPitch, SlopeAxis::Pitch)
                    } else {
                        (&mut s.mRoll, SlopeAxis::Roll)
                    };
                    *field = terrain_tilt(crate::units::rec::MapSource::Active(0), &s.mGround, axis);
                    bits(*field)
                }
                WorldOp::RemovePlayer(arg0, arg1) => {
                    G::remove_player(arg0 != 0, arg1 as u32);
                    0
                }
                WorldOp::CalIsValidTarget(arg0, arg1) => {
                    let class = ctx_run.as_deref_mut()?.mCalamity;
                    i64::from(crate::tech::calamity_cast_world::target(class, complex_of(unit(arg0)), unit(arg1)))
                }
                WorldOp::CalIsValidLocation(arg0, arg1, arg2) => {
                    let class = ctx_run.as_deref_mut()?.mCalamity;
                    i64::from(crate::tech::calamity_cast_world::location(
                        class,
                        complex_of(unit(arg0)),
                        arg1 as u32,
                        arg2 as u32,
                    ))
                }
                WorldOp::CalTryUnit(arg0, arg1) => {
                    let handle = arg1 as u64;
                    let Some((tile, id)) = crate::scenario::world_views::read_unit(handle, |unit| {
                        ([unit.rts.mTileX as u32, unit.rts.mTileY as u32], unit.rts.mUnitID)
                    }) else {
                        return Some(0);
                    };
                    let s = ctx_run.as_deref_mut()?;
                    let p = s.mPoint;
                    if crate::tech::calamity_cast_world::check([s.mCalamity, 0, handle], &[p.x, p.y, p.z], tile, true)
                        != 0
                    {
                        return Some(0);
                    }
                    CastOrder { class: arg0 as u32, caster: u32::MAX, player: 0, target: CastTarget::Unit(id) }
                        .execute();
                    1
                }
                WorldOp::CalCanCast(arg0, arg1, arg2) => {
                    let s = ctx_run.as_deref_mut()?;
                    let point = s.mPoint;
                    let target = if arg2 < 0 { 0 } else { unit(arg2) };
                    let refused = crate::tech::calamity_cast_world::check(
                        [s.mCalamity, 0, target],
                        &[point.x, point.y, point.z],
                        [arg0 as u32, arg1 as u32],
                        true,
                    );
                    i64::from(refused == 0)
                }
                WorldOp::CalGlobal(arg0) | WorldOp::CalLocation(arg0, ..) | WorldOp::CalUnit(arg0, _) => {
                    let (caster, target) = match op {
                        WorldOp::CalGlobal(..) => (0, CastTarget::Global),
                        WorldOp::CalLocation(_, arg1, arg2) => {
                            (u32::MAX, CastTarget::Location(arg1 as i32, arg2 as i32))
                        }
                        WorldOp::CalUnit(_, arg1) => (u32::MAX, CastTarget::Unit(arg1 as u32)),
                        _ => unreachable!(),
                    };
                    CastOrder { class: arg0 as u32, caster, player: 0, target }.execute();
                    0
                }
                WorldOp::TextCalClass(arg0) => {
                    let class = class_snapshot(ClassKey::Index(arg0 as u32)).map_or(0, |c| c.handle);
                    ctx_run.as_deref_mut()?.mCalamity = class;
                    i64::from(class != 0)
                }
                WorldOp::TextCalType(arg0) => class_snapshot(ClassKey::Index(arg0 as u32))
                    .map_or(-1, |c| crate::tech::calamity_class::ee_calamity_class_target_kind(c.kind) as i32 as i64),
                WorldOp::CameraStart => {
                    G::start_camera_path();
                    0
                }
                WorldOp::KeyNew => {
                    ctx_run.as_deref_mut()?.lists().camera_key = Some(Default::default());
                    1
                }
                WorldOp::KeyOffset(..)
                | WorldOp::KeyFocus(..)
                | WorldOp::KeyTurn(..)
                | WorldOp::KeyWait(..)
                | WorldOp::KeyChanged(..)
                | WorldOp::KeyRate(..)
                | WorldOp::KeyAdd(..) => {
                    let key = ctx_run.as_deref_mut()?.lists().camera_key.as_mut()?;
                    match op {
                        WorldOp::KeyOffset(..) => key.offset = G::camera_offset(),
                        WorldOp::KeyFocus(_, arg1) => key.focus = G::unit_focus(arg1 as usize),
                        WorldOp::KeyTurn(_, arg1) => key.offset_turn = G::unit_turn(arg1 as usize),
                        WorldOp::KeyWait(_, arg1) => key.wait = fb(arg1),
                        WorldOp::KeyChanged(_, arg1) => {
                            key.changed = arg1 != 0;
                            return Some(i64::from(key.changed));
                        }
                        WorldOp::KeyRate(_, arg1) => key.rate = fb(arg1),
                        _ => G::append_camera_key(*key),
                    }
                    0
                }
                WorldOp::KeyFree(..) => {
                    ctx_run.as_deref_mut()?.lists().camera_key = None;
                    0
                }
                WorldOp::Flush => {
                    crate::units::placement::flush();
                    0
                }
                WorldOp::CreationPlaceOnGround(arg0) => {
                    crate::units::cu_more::game::place_unit_on_ground(arg0 as u64);
                    0
                }
                WorldOp::MinimapRedraw => {
                    G::redraw_minimap();
                    0
                }
                WorldOp::CivBlink => {
                    G::blink_civilization();
                    0
                }
                WorldOp::EnvSet(arg0) => {
                    G::enable_environment(arg0 != 0);
                    0
                }
                WorldOp::UpdateActive => {
                    G::update_active_units();
                    0
                }
                WorldOp::SetStance(arg0, arg1, arg2) => {
                    crate::units::player_diplomacy::set_world_stance(
                        [arg0 as u32, arg1 as u32],
                        [player_at(arg0), player_at(arg1)],
                        arg2 as u32,
                        w.is_some_and(|view| view.map().is_some()),
                    );
                    0
                }
                WorldOp::SetTimeOfDay(arg0) => {
                    G::set_time_of_day(fb(arg0));
                    0
                }
                WorldOp::SetGameSpeed(arg0) => {
                    G::set_game_speed(fb(arg0));
                    0
                }
                WorldOp::CameraMove(arg0, arg1, arg2, arg3, arg4) => {
                    let s = ctx_run.as_deref_mut()?;
                    let units = [arg0, arg1].map(|id| if id < 0 { 0 } else { unit(id) as usize });
                    G::move_camera(
                        units,
                        [s.mEnd, s.mStart],
                        [arg2 & 1 != 0, arg2 & 2 != 0],
                        arg3 as i32 as f32,
                        fb(arg4),
                    );
                    0
                }
                WorldOp::TOrient(arg0) => {
                    ctx_run.as_deref_mut()?.mCreateTransform.set_orientation(
                        ee_base::math::transform::RotationOrder::Ypr,
                        fb(arg0),
                        0.,
                        0.,
                    );
                    0
                }
                WorldOp::FaceOrient(arg0, arg1, arg2) => {
                    ctx_run?.mFace.set_orientation(
                        ee_base::math::transform::RotationOrder::Ypr,
                        fb(arg0),
                        fb(arg1),
                        fb(arg2),
                    );
                    0
                }
                WorldOp::MainForm => i64::from(G::has_main_form()),
                WorldOp::RefreshGroup => {
                    G::refresh_group();
                    1
                }
                WorldOp::CivAdd(arg0, arg1) => {
                    G::add_civilization_points(arg0 as u32, arg1 as i32);
                    0
                }
                WorldOp::Trumpets | WorldOp::TrumpetsPlay => {
                    let sound = G::scenario_sound(crate::game_ids::EESoundID::kSoundTrumpets as u32);
                    if op == WorldOp::Trumpets {
                        i64::from(sound != 0)
                    } else {
                        G::play_scenario_sound(sound);
                        0
                    }
                }
                WorldOp::FadeIn | WorldOp::FadeOut => {
                    G::fade_screen(op == WorldOp::FadeIn);
                    0
                }
                WorldOp::SoundRegister(arg0, arg1) => {
                    G::register_sound(arg0 as u32, arg1 as u32);
                    0
                }
                WorldOp::SciForm => G::scenario_form() as i64,
                WorldOp::SectionClear(arg0) => {
                    if let Some(mid) = crate::ids::ScenarioManagerId::from_raw(manager() as usize as u64) {
                        crate::scenario::store::with_manager_mut(mid, |mgr| {
                            mgr.media_strings.section(arg0 as usize).assign_str("")
                        });
                    }
                    0
                }
                WorldOp::SoundObject(arg0) => G::scenario_sound(arg0 as u32) as i64,
                WorldOp::SoundPlay(arg0) => {
                    G::play_scenario_sound(arg0 as usize);
                    0
                }
                WorldOp::FormBlink(..) => {
                    G::blink_scenario();
                    0
                }
                _ => return None,
            })
        }
    })
}

/// Queue a group to start with the next pending units.
fn pend(player: u64, group: *mut crate::units::group_obj::EeUnitsGroup) {
    crate::units::group_host::with_lists(player, |lists| lists.pending.push(group as u64));
}

/// Remaining reads after scenario composition and world queries.
#[allow(clippy::too_many_arguments)]
pub fn read<G: crate::scenario::entry::ScenarioGame>(
    ctx: &EeScenarioHostContext,
    op: ScenarioRead,
    unit: &dyn Fn(i64) -> u64,
    manager: &dyn Fn() -> *mut c_void,
) -> i64 {
    use crate::scenario::entry::{
        ee_scenario_en_area_contains_tile, ee_scenario_en_object_evaluate, ee_scenario_en_unit_attribute,
    };
    use crate::scenario::host::*;
    use crate::scenario::lists::EE_SCENARIO_LIST_AREAS;

    // `gWorld.GetUnit((unsigned long)(uint32_t)id)`
    let by_id = |id: i32| unit(id as u32 as i64);
    // `gWorld.mScenarioManager->Get*((unsigned long)a)` (NULL past the end)
    let entry = |list: u32, a: i32| {
        crate::ids::ScenarioManagerId::from_raw(manager() as usize as u64)
            .and_then(|mid| {
                crate::scenario::store::with_manager(mid, |mgr| {
                    mgr.lists.list(list).get(a as u32 as usize).map_or(0, |e| e.to_raw())
                })
            })
            .unwrap_or(0)
    };
    match op {
        ScenarioRead::Difficulty => ctx.difficulty as i64,
        ScenarioRead::Random(a, b) => crate::units::uc_view::physics_random_range(a, b) as i64,
        ScenarioRead::Population(a) | ScenarioRead::PopulationLimit(a) => {
            use crate::units::player;
            let Some(refs) = crate::scenario::world_views::player_handle(a as i64).and_then(player::refs_of) else {
                return 0;
            };
            let value = if matches!(op, ScenarioRead::Population(_)) {
                i64::from(refs.economy(|e| e.total_population(false, false)))
            } else {
                i64::from(refs.population_limit(0))
            };
            value as i32 as i64
        }
        ScenarioRead::Continent(a, b) => crate::astar::world_view::registered().continent_id_at(a, b) as i64,
        ScenarioRead::TownContains(a, b, c, d) => {
            let pt = crate::astar::hull::EeHullPoint { x: c, y: d };
            let inside = crate::scenario::world_views::player_handle(a as i64).and_then(|player| {
                crate::units::player_lists::with_player_town(player, b as usize, |area| {
                    crate::astar::area_ops::ee_astar_area_hull_contains(area, pt)
                })
            });
            i64::from(inside.unwrap_or(false))
        }
        ScenarioRead::UnitSeenBy(a, b) => {
            let u = by_id(a);
            let player = crate::scenario::world_views::player_handle(b as i64).unwrap_or(0);
            crate::combat::cg_query::ee_units_cgq_is_seen_by(u, player, false) as i64
        }
        ScenarioRead::ChatContains => {
            let mid = crate::ids::ScenarioManagerId::from_raw(manager() as usize as u64);
            let cond = crate::ids::ScenarioElementId::from_raw(ctx.condition as usize as u64);
            let (needle, haystack) = crate::scenario::store::with(|s| {
                let needle = cond
                    .and_then(|id| s.element(id)?.as_condition())
                    .map(|c| c.mChatText.bytes_vec())
                    .unwrap_or_default();
                let haystack =
                    mid.and_then(|id| s.manager(id)).map(|m| m.data.mLastChatText.bytes_vec()).unwrap_or_default();
                (needle, haystack)
            });
            i64::from(crate::scenario::object_reads::chat_contains(needle, haystack))
        }
        ScenarioRead::ContinentCenter(a) => {
            let center = crate::astar::world_view::registered().continent_center(a as u16);
            crate::scenario::object_reads::pack(center.x, center.y)
        }
        ScenarioRead::TownCenter(a, b) => {
            let center = {
                crate::scenario::world_views::player_handle(a as i64)
                    .and_then(|player| {
                        crate::units::player_lists::with_player_town(player, b as u32 as usize, |town| town.hull_center)
                    })
                    .unwrap_or_default()
            };
            crate::scenario::object_reads::pack(center.x, center.y)
        }
        ScenarioRead::ContextUnit => ctx.unit as i64,
        ScenarioRead::Time => {
            let m = manager();
            let time = crate::ids::ScenarioManagerId::from_raw(m as usize as u64)
                .and_then(|mid| crate::scenario::store::with_manager(mid, |mgr| mgr.fields.mTime))
                .unwrap_or(0.0);
            bits(time)
        }
        ScenarioRead::ObjectPick(a) => {
            ee_scenario_en_object_pick_unit_type::<G>(p(entry(EE_SCENARIO_LIST_OBJECTS, a))) as i64
        }
        ScenarioRead::EvaluateObject(a, b) => {
            ee_scenario_en_object_evaluate::<G>(p(entry(EE_SCENARIO_LIST_OBJECTS, a)), b != 0) as i64
        }
        ScenarioRead::UnitAttribute(a, b, c) => ee_scenario_en_unit_attribute(b as u32, c != 0, p(by_id(a))) as i64,
        ScenarioRead::AreaContainsTile(a, b, c) => {
            ee_scenario_en_area_contains_tile::<G>(p(entry(EE_SCENARIO_LIST_AREAS, a)), b as i32, c as i32) as i64
        }
        ScenarioRead::BlockTakes(a, b, c, d) => {
            crate::units::uu_ffi::ee_units_uu_block_takes(0, a, b, c, d, d, 0) as i64
        }
        ScenarioRead::UnitCanReachTile(a, b, c) => {
            let cu = complex_of(by_id(a));
            (cu != 0
                && crate::units::cu_world::can_reach_tile(
                    &mut crate::units::cu_body::game::Game::default(),
                    cu,
                    b as i64,
                    c as i64,
                )) as i64
        }
        ScenarioRead::UnitInReach(a, b) => {
            let cu = complex_of(by_id(a));
            (cu != 0
                && crate::units::u12a_small::is_in_reach(
                    Default::default(),
                    &mut crate::units::cu_body::game::Game::default(),
                    cu,
                    by_id(b),
                )) as i64
        }
        _ => 0,
    }
}

/// The round operation `op` (`EE_SCENARIO_ROUND_*` on the manager `m`) made in Rust, or None for the C++ host's.
///
pub(super) fn round<G: crate::scenario::entry::ScenarioGame>(
    view: Option<WorldView<'_>>,
    mid: crate::ids::ScenarioManagerId,
    op: u32,
    a: i64,
    b: i64,
) -> Option<i64> {
    let m: *mut c_void = core::ptr::without_provenance_mut(mid.to_raw() as usize);
    use crate::scenario::cinematic::*;
    use crate::scenario::entry::{ee_scenario_en_cap_update, EE_SCENARIO_MN_MOVE_CAMERA};
    use crate::scenario::manager_compose::{
        EE_SCENARIO_ROUND_CAPTURE_RECORD, EE_SCENARIO_ROUND_TIMED_FORGET, EE_SCENARIO_ROUND_TIMED_FREE,
    };
    use crate::scenario::round::EE_SCENARIO_ROUND_MOVE_CAMERA;
    // `gWorld.GetPlayer((unsigned long)a)`
    let player = || view.and_then(|w| w.player(a as u32 as usize));
    let handle = || player().map_or(0, |p| p.handle());
    // `mSelectedGroup`, `mActiveGroup`
    let groups = || {
        player().map(|pl| {
            let o = &pl.player().objects;
            (o.mSelectedGroup.cast::<c_void>(), o.mActiveGroup.cast::<c_void>())
        })
    };
    let cam_result = crate::scenario::store::with_manager_mut(mid, |mgr| {
        round_camera(mgr.fields.mSavedZoom, &mut mgr.camera_key, op)
    })
    .flatten();
    if let Some(v) = cam_result {
        return Some(v);
    }
    match op {
        EE_SCENARIO_ROUND_TIMED_FREE => {
            crate::scenario::store::with_manager_mut(mid, |mgr| mgr.timed.entries.clear());
            return Some(0);
        }
        EE_SCENARIO_ROUND_TIMED_FORGET => return Some(0),
        _ => {}
    }
    Some(match op {
        EE_SCENARIO_ROUND_MOVE_CAMERA => {
            ee_scenario_en_round::<G>(m, EE_SCENARIO_MN_MOVE_CAMERA, std::ptr::null(), 0, 0);
            0
        }
        EE_SCENARIO_ROUND_CAPTURE_RECORD => {
            // TEST ONLY (SMUP)
            ee_scenario_en_cap_update::<G>(m, a != 0);
            0
        }
        EE_SCENARIO_ROUND_DELAY_WONDERS => {
            crate::units::player_rest::delay_wonder_timers(
                &mut crate::units::player_rest::game::Game,
                handle(),
                b as i32,
            );
            0
        }
        EE_SCENARIO_ROUND_PLAYER_HUMAN => (kind_of(handle()) == EeUnitsPlayerKindTag::Human) as i64,
        EE_SCENARIO_ROUND_UNSELECT => {
            crate::units::player_body::unselect_all_units(&mut crate::units::group_host::GameGroups, handle());
            0
        }
        EE_SCENARIO_ROUND_COPY_SELECTION => {
            let (selected, active) = groups()?;
            go::ee_units_group_with(selected.cast(), 2, active.cast());
            0
        }
        _ => return None,
    })
}

/// The capture read `op` (`EE_SCENARIO_CAP_*` on `object`) answered from a record or a Rust export, or None for the
/// C++ host's. TEST ONLY.
pub fn capture(op: u32, object: u64) -> Option<i64> {
    use crate::scenario::sm_capture::*;
    with_read(|t| {
        let objects = || crate::world::view::PlayerView::of(t, object).map(|pl| &pl.player().objects);
        let computer = || objects().map_or(0, |o| o.mComputerPlayer.raw() as i64);
        Some(match op {
            EE_SCENARIO_CAP_MESSAGES => crate::ids::ScenarioManagerId::from_raw(object)
                .and_then(|mid| crate::scenario::store::with_manager(mid, |mgr| mgr.messages.items.len() as i64))
                .unwrap_or(0),
            EE_SCENARIO_CAP_TIMED => object as i64,
            EE_SCENARIO_CAP_PLAYER_COMPUTER => computer(),
            EE_SCENARIO_CAP_PLAYER_PENDING_GROUPS | EE_SCENARIO_CAP_PLAYER_RUNNING_GROUPS => {
                crate::units::group_host::with_lists(object, |gl| {
                    if op == EE_SCENARIO_CAP_PLAYER_PENDING_GROUPS {
                        gl.pending.len() as i64
                    } else {
                        gl.running.len() as i64
                    }
                })
            }
            EE_SCENARIO_CAP_UNIT_CHECKSUM => crate::units::unit_calls::game::checksum(object, 3) as i32 as i64,
            EE_SCENARIO_CAP_CP_SUM => sys::ee_ai_out_of_synch_checksum() as i64,
            _ => return None,
        })
    })
}

/// The round's statements between the world's camera and the manager's saved key, None for another operation.
fn round_camera(zoom: f32, key: &mut crate::scenario::store::ScenarioCameraKey, op: u32) -> Option<i64> {
    use crate::scenario::world_views as v;
    v::camera_command(v::key_command(zoom, key, op)?).map(|_| 0)
}
