//! Goal and tree-gathering requests answered by unit, class and map operations.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::cu_records::RecordQuery;
use crate::units::rust_goal::GoalOp;
use std::ffi::c_void;

use crate::units::{cu_fwd_view, rec};

use crate::units::rust_goal::EeUnitsGoalIo;

/// Keep pricing and the owner's optional computer modifier from the same
/// world. Emit the cost trace outside the borrow, before applying the modifier.
#[derive(Clone, Copy)]
struct GoalCost(crate::ids::TechNodeId);

impl RecordQuery for GoalCost {
    type Value = (crate::tech::pricing::PreparedCost, Option<crate::cp::player::CostScale>);
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        let cost = crate::tech::pricing::PreparedCost::in_world(world, self.0, 0x20);
        let scale = rec::unit_in(world, unit)
            .and_then(|u| world.player_by_handle(rec::player_handle_in(world, u.rts.mPlayer)))
            .and_then(|p| p.computer.as_deref())
            .map(|cp| cp.fields.cost_scale());
        (cost, scale)
    }
}

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

fn read_unit<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    f: impl FnOnce(&crate::world::unit::Unit) -> R,
) -> Option<R> {
    crate::units::rec::with_unit_in(owner, unit, f)
}

/// The answer of the goals' host's statement `op` when its member's body is Rust (None: the C++ host's).
pub(crate) fn goal_fwd(
    world_owner: &dyn crate::world::game_hooks::GameWorld,
    op: GoalOp,
    a: u64,
    b: u64,
    io: &mut EeUnitsGoalIo,
) -> Option<i64> {
    let class_of = |unit| crate::units::cu_fwd_view::class_for(world_owner, unit);
    {
        Some(match op {
            // units round 20 (fork C): the unit's Dereference (its count, cu_fwd_view.rs) and the owner's patrol group
            // (player_body.rs)
            GoalOp::Reference => {
                crate::units::cu_fwd_view::add_unit_ref_in(world_owner, a);
                0
            }
            GoalOp::CalamityPlace => {
                let (class, player) = world_owner.inspect(|w| {
                    let class =
                        usize::try_from(io.i[2]).ok().and_then(|index| w.unit_classes().handle_at(index)).unwrap_or(0);
                    let owner = w.units().get_by_handle(b).and_then(|u| u.rts.mPlayer);
                    (class, rec::player_handle_in(w, owner))
                });
                crate::units::uu_ffi::step_aside_in(
                    world_owner,
                    0,
                    class,
                    player,
                    [io.i[0] as i32, io.i[1] as i32],
                    true,
                );
                0
            }
            GoalOp::ResetSavedGroup => {
                crate::units::player_stats::series(crate::units::player_units::Roster::OwnerOf(a), 6)
                    .raise(world_owner, 1);
                0
            }
            GoalOp::CanCastAt => {
                use crate::tech::calamity_cast_world::Cast;
                let cast = world_owner.inspect(|world| Cast::prepare(world_owner, world, [a, b, 0]));
                let tile = [io.i[0] as u32, io.i[1] as u32];
                i64::from(cast.is_some_and(|cast| cast.check(&[0.; 3], tile, true) == 0))
            }
            GoalOp::SpaceWall => {
                crate::units::uu_body::space_energy_wall(
                    &mut crate::units::uu_body::game::Game::for_owner(world_owner),
                    a,
                    false,
                );
                0
            }
            GoalOp::ScaledCost => {
                let node = crate::tech::tree_objects::from_handle(b as i64).expect("a live tech node");
                let (pricing, computer) = GoalCost(node).live_in(world_owner, a);
                let cost = pricing.resource(io.i[0] as i32, 1.0);
                i64::from(computer.map_or(cost, |scale| scale.apply(cost)))
            }
            GoalOp::HighTechTools => {
                i64::from(world_owner.inspect(|world| crate::units::host_fwd::high_tech_tools(world, a)))
            }
            GoalOp::PostUnloadClass => {
                crate::units::host_fwd::unit_media(world_owner, a, false, true);
                0
            }
            GoalOp::NotifyGroup => {
                crate::units::group_host::notify_group(world_owner, a, [io.f[0], io.f[1], io.f[2]]);
                0
            }
            GoalOp::Dereference => {
                crate::units::cu_fwd_view::release_unit_ref_in(world_owner, a);
                0
            }
            GoalOp::FacesTarget => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_faces_target(world_owner, class_of(a), a, b, false))
            }
            GoalOp::FacesPoint => i64::from(crate::units::ucn_noted::ee_units_ucn_faces_point(
                world_owner,
                class_of(a),
                a,
                io.f[0],
                io.f[1],
                false,
            )),
            GoalOp::FindStorage => {
                crate::units::ucn_noted::ee_units_ucn_find_storage(world_owner, class_of(a), a, io.i[0] != 0) as i64
            }
            GoalOp::InContactRange => {
                i64::from(crate::combat::cg_query::in_contact_range_for(world_owner, a, b, io.f[0]))
            }
            GoalOp::FindNearbyTarget => {
                crate::units::uu_body::find_nearby_target(&mut crate::units::uu_body::game::Search(world_owner), a)
                    as i64
            }
            GoalOp::NextTree => crate::units::uu_gather_tree::game::ee_units_gather_next_tree(world_owner, a, b) as i64,
            GoalOp::SetAttackGoal => {
                use crate::units::goals::{unit_set_goal_in, QueueEntry};
                let goal = crate::units::goal_calls::attack_in(world_owner, io.i[0] != 0, a, b, false);
                unit_set_goal_in(world_owner, a, QueueEntry { index: 0, goal }, true);
                0
            }
            // `mWaypoints.back().mLocation` into `f[0..3]`
            GoalOp::LastWaypoint => {
                let loc = read_unit(world_owner, a, |u| {
                    u.waypoints.as_deref().and_then(|wps| wps.back().map(|wp| wp.location))
                })
                .flatten()
                .expect("the unit's path has a last waypoint");
                io.f[..3].copy_from_slice(&loc);
                0
            }
            GoalOp::CheckButtons => {
                world_owner
                    .update(|world| crate::units::player_rest::media_check(world, a as u64, io.i[0] as i32, true));
                0
            }
            GoalOp::LoadClassMedia => {
                let kind =
                    rec::with_unit_and_class_in(world_owner, b, |_, _, c| c.map_or(0, |c| c.fields.mUnitType as u64))
                        .unwrap_or(0);
                let player = cu_fwd_view::owner_in(world_owner, a);
                world_owner.update(|world| crate::units::player_rest::media_check(world, player, kind as i32, false));
                0
            }
            GoalOp::LoadMedia => {
                crate::units::unit_calls::game::load_media(world_owner, a, false);
                0
            }
            GoalOp::NearestSite => crate::units::player_body::nearest_construction_site(
                &mut crate::units::group_host::GameGroups::for_owner(world_owner),
                cu_fwd_view::owner_in(world_owner, a),
                a,
            ) as i64,
            GoalOp::CanProduce => {
                let tech = rec::with_unit_and_class_in(world_owner, b, |_, _, c| c.map_or(0, |c| c.fields.mTechnology))
                    .unwrap_or(0);
                let owner = p(cu_fwd_view::owner_in(world_owner, a));
                let ok =
                    crate::units::player_kind::can_produce(world_owner, owner as u64, (tech, 0x20, 1), true, 3, None);
                i64::from(ok)
            }
            // units round 21 (fork G): `EEPlayerRefs(a->mPlayer)`'s CAN_AFFORD_REPAIR of target b for unit a
            GoalOp::CanAffordRepair => {
                let Some(refs) = crate::units::player::refs_of(world_owner, cu_fwd_view::owner_in(world_owner, a))
                else {
                    return Some(0);
                };
                i64::from(refs.economy(|e| e.can_repair((b, a), io.i[0] as u32)))
            }
            GoalOp::Pay => {
                crate::units::player_kind::pay(world_owner, a, b, 0x20, io.f[0]);
                0
            }
            GoalOp::AddResource => {
                let (i, n) = (io.i[0] as u32 as i32, io.i[1] as i32);
                crate::units::player_kind::add_resource(world_owner, cu_fwd_view::owner_in(world_owner, a), i, n);
                0
            }
            // `ee_units_eu_take_hit(a, b, UMFloatToLong(b->mStats->mAttack), 0, 1)`
            GoalOp::TakeHit => {
                let damage =
                    ee_base::math::um::lrintf(crate::units::cu_records::FloatField::Attack.live_in(world_owner, b))
                        as i64;
                crate::units::eu_hit::game::run_take_hit(world_owner, (a, b), damage, 0, 1);
                0
            }
            GoalOp::InWorkReach => i64::from(crate::combat::cg_query::cgq_in_work_reach(world_owner, a, b)),
            GoalOp::NoticeForeignUnit => {
                crate::units::uai_fwd_view::notice_foreign(world_owner, cu_fwd_view::owner_in(world_owner, a), b);
                0
            }
            GoalOp::SelectNextResource | GoalOp::LookupResourceOfKind => {
                let (class, category) = rec::with_unit_and_class_in(world_owner, a, |_, _, c| {
                    c.map(|c| (c.as_handle(), c.fields.mCategory))
                })
                .flatten()
                .unwrap_or_default();
                if op == GoalOp::SelectNextResource {
                    crate::units::uc_rest::find_next_resource(
                        &mut crate::units::uc_body::game::Game::for_owner(world_owner),
                        class,
                        a,
                        |center, range| {
                            crate::units::ucn_noted::ee_units_ucn_resource_of_kind(
                                world_owner,
                                class,
                                category,
                                a,
                                center,
                                b,
                                range,
                                io.i[0] as u32,
                                &io.list,
                                true,
                            )
                        },
                    ) as i64
                } else {
                    crate::units::ucn_noted::ee_units_ucn_resource_of_kind(
                        world_owner,
                        class,
                        category,
                        a,
                        b,
                        io.i[3] as u64,
                        io.i[0] as i32,
                        io.i[1] as u32,
                        &io.list,
                        io.i[2] != 0,
                    ) as i64
                }
            }
            GoalOp::SurroundingFill => {
                let tiles = crate::units::uu_host::surrounding_tiles_of(world_owner, class_of(a), a, 1);
                io.tiles.extend(tiles.into_iter().map(|[x, y]| (x, y)));
                0
            }
            GoalOp::GateSidePart => i64::from(crate::combat::cg_context::side_part_for(world_owner, a)?),
            // player a's event at unit b's tile, text i[0]
            GoalOp::AddEvent => {
                let (tx, ty) = read_unit(world_owner, b, |u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or((0, 0));
                crate::units::host_fwd::add_event(
                    world_owner,
                    a,
                    tx,
                    ty,
                    crate::units::host_fwd::NO_SOURCE,
                    2,
                    io.i[0] as i32,
                );
                0
            }
            GoalOp::RestoreTarget { complex } => {
                crate::units::world_save::restore_goal_target(world_owner, a as u32, complex) as i64
            }
            _ => return None,
        })
    }
}
