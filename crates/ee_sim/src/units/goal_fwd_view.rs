//! Goal and tree-gathering requests answered by unit, class and map operations.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::audio::{self, Playback};
use crate::units::rust_goal::GoalOp;
use std::ffi::c_void;
use std::ptr::null_mut;

use crate::units::{cu_fwd_view, kinds, rec};
use crate::world::game_hooks;

use crate::units::rust_goal::EeUnitsGoalIo;
use crate::units::uai_fwd_view::class_of;

/// `class->FindAction(key)`
pub(crate) fn find_action(class: u64, key: i64) -> u64 {
    let script = crate::units::host_fwd::with_class(class, |c| c.links.mAIScript.raw() as u64).unwrap_or(0);
    crate::units::script::ee_units_script_find(script, key as i32 as i32)
}

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

fn read_unit<R>(unit: u64, f: impl FnOnce(&crate::world::unit::Unit) -> R) -> Option<R> {
    crate::units::rec::with_unit(unit, f)
}

/// `unit->mWaypoints.size()`
fn waypoint_count(unit: u64) -> usize {
    read_unit(unit, |u| u.waypoints.as_deref().map_or(0, |w| w.len())).unwrap_or(0)
}

/// The answer of the goals' host's statement `op` when its member's body is Rust (None: the C++ host's).
pub(crate) fn goal_fwd(op: GoalOp, a: u64, b: u64, io: &mut EeUnitsGoalIo) -> Option<i64> {
    {
        Some(match op {
            // units round 20 (fork C): the unit's Dereference (its count, cu_fwd_view.rs) and the owner's patrol group
            // (player_body.rs)
            GoalOp::Reference => {
                crate::units::cu_fwd_view::unit_reference(a);
                0
            }
            GoalOp::CalamityPlace => {
                let class = usize::try_from(io.i[2]).map_or(0, crate::units::host_fwd::class_at);
                crate::units::uu_ffi::ee_units_uu_step_aside(
                    0,
                    class,
                    rec::unit_player_handle(b),
                    io.i[0] as i32,
                    io.i[1] as i32,
                    1,
                );
                0
            }
            GoalOp::CreateUnitCalamity | GoalOp::CreateLocationCalamity | GoalOp::CreateGlobalCalamity => {
                use crate::tech::calamity_record::{CastOrder, CastTarget};
                let (target, player) = match op {
                    GoalOp::CreateUnitCalamity => (CastTarget::Unit(io.i[2] as u32), io.i[3]),
                    GoalOp::CreateLocationCalamity => (CastTarget::Location(io.i[2] as i32, io.i[3] as i32), io.i[4]),
                    _ => (CastTarget::Global, io.i[3]),
                };
                let order = CastOrder { class: io.i[0] as u32, caster: io.i[1] as u32, player: player as u32, target };
                i64::from(order.execute())
            }
            GoalOp::ResetSavedGroup => {
                crate::units::player_stats::player_record(rec::unit_player_handle(a), 1, 6, 1);
                0
            }
            GoalOp::CanCastAt => i64::from(
                crate::tech::calamity_cast_world::check([a, b, 0], &[0.0; 3], [io.i[0] as u32, io.i[1] as u32], true)
                    == 0,
            ),
            GoalOp::MiningBeamEffect => {
                crate::units::host_fwd::create_unit_to_point_effect(
                    a,
                    [io.f[0], io.f[1], io.f[2]],
                    crate::units::host_fwd::graphic_effect(
                        crate::game_ids::EEGraphicEffectID::kGraphicEffectSpaceCitizenMiningBeam as u32,
                    ),
                    None,
                    0,
                );
                0
            }
            GoalOp::SpaceWall => {
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_SPACE_ENERGY_WALL,
                    a,
                    0,
                    0,
                    0,
                    0,
                );
                0
            }
            GoalOp::ScaledCost => {
                let player = rec::unit_player_handle(a);
                let node = crate::tech::tree_objects::from_handle(b as i64).expect("a live tech node");
                let cost = crate::tech::pricing::PreparedCost::for_node(node, 0x20).resource(io.i[0] as i32, 1.0);
                crate::units::host_fwd::with_player(player, |pl| {
                    pl.computer.as_deref().map_or(cost, |cp| cp.fields.scale_cost(cost))
                })
                .unwrap_or(cost) as i64
            }
            GoalOp::CpActiveGroup => {
                crate::units::host_fwd::with_player(a, |pl| pl.objects.mActiveGroup.raw() as i64).unwrap_or(0)
            }
            GoalOp::WorkTimeFactor => {
                io.f[0] = crate::units::host_fwd::game_variant_fields().mWorkTimeFactor;
                0
            }
            GoalOp::HighTechTools => {
                let epoch = crate::units::host_fwd::player_epoch(rec::unit_player_handle(a));
                crate::units::host_fwd::epoch_high_tech_tools(epoch)
            }
            GoalOp::PostUnloadClass => {
                let unit_type = rec::with_unit_class(a, |_, c| c.fields.mUnitType as i32).unwrap_or(0);
                crate::units::host_fwd::preload_post(
                    crate::world::preload::MediaPost::UnloadClass,
                    rec::unit_player_handle(a),
                    unit_type,
                );
                0
            }
            GoalOp::SoundGet => crate::world::game_hooks::shared().sounds.handle(io.i[0] as i32 as u32) as i64,
            GoalOp::SoundPlay => {
                audio::one_shot(a as usize, [io.f[0], io.f[1], io.f[2]]);
                0
            }
            GoalOp::SoundPlayPlain => {
                audio::one_shot(a as usize, [1.0, 0.0, 1.0]);
                0
            }
            GoalOp::PlaySample => {
                audio::play(a, Playback::DefaultVolume);
                0
            }
            GoalOp::NotifyGroup => {
                let active_group = read_unit(a, |u| u.complex.mActiveGroup).flatten();
                let at = [io.f[0], io.f[1], io.f[2]];
                crate::units::group_host::ee_units_group_tell(
                    p(active_group.map_or(0, crate::ids::GroupId::to_raw)).cast(),
                    a as usize as *mut _,
                    at,
                );
                0
            }
            GoalOp::Dereference => {
                crate::units::cu_fwd_view::unit_dereference(a);
                0
            }
            GoalOp::PlayerGroup => crate::units::player_body::patrol_group(
                &mut crate::units::group_host::GameGroups,
                crate::units::cu_fwd_view::owner(a),
                b as u32 as u64,
            ) as i64,
            GoalOp::FacesTarget => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_faces_target(class_of(a), a, b, false))
            }
            GoalOp::FacesPoint => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_faces_point(class_of(a), a, io.f[0], io.f[1], false))
            }
            // `gContinentManager.GetPathAreaAt(unit)`
            GoalOp::PathAreaAt => {
                let r = crate::astar::world_view::cm()?;
                r.unit_area_at(crate::astar::cm_queries::CmArea::PathArea, a) as i64
            }
            // `FindUnloadTiles(unit, &tiles[0], &tiles[1], &tiles[2], &tiles[3])` (tiles in `io.i[0..8]`)
            GoalOp::TransportUnloadTiles | GoalOp::AirplaneUnloadTiles => {
                let dest = [io.i[0] as i32, io.i[1] as i32];
                let mut out_unload = [io.i[2] as i32, io.i[3] as i32];
                let mut out_first = [io.i[4] as i32, io.i[5] as i32];
                let mut out_tile = [io.i[6] as i32, io.i[7] as i32];
                crate::units::ucn_noted::ee_units_ucn_unload_tiles(
                    class_of(a),
                    a,
                    dest,
                    &mut out_unload,
                    &mut out_first,
                    &mut out_tile,
                );
                io.i[2] = out_unload[0] as i64;
                io.i[3] = out_unload[1] as i64;
                io.i[4] = out_first[0] as i64;
                io.i[5] = out_first[1] as i64;
                io.i[6] = out_tile[0] as i64;
                io.i[7] = out_tile[1] as i64;
                0
            }
            GoalOp::FindStorage => {
                crate::units::ucn_noted::ee_units_ucn_find_storage(class_of(a), a, io.i[0] != 0) as i64
            }
            GoalOp::FindAction => {
                let script = rec::with_unit_class(a, |_, c| c.links.mAIScript.raw() as u64).unwrap_or(0);
                crate::units::script::ee_units_script_find(script, io.i[0] as i32) as i64
            }
            // units round 21 (fork B): GoalOp's one-call statements and record reads
            GoalOp::FindComplex => {
                game_hooks::world_unit_of_kind(a as u32 as u32, kinds::EE_OBJECT_KIND_COMPLEX_UNIT) as i64
            }
            GoalOp::FindPlain => game_hooks::world_unit(a as u32 as u32) as i64,
            GoalOp::InContactRange => i64::from(crate::combat::cg_query::cgq_in_contact_range(a, b, io.f[0])),
            GoalOp::FindNearbyTarget => {
                let w = crate::units::uu_body::EE_UNITS_UB_DO_FIND_NEARBY_TARGET;
                crate::units::uu_body::game::ee_units_ub_body(w, a, 0, 0, 0, 0)
            }
            GoalOp::IsTransport => i64::from(crate::units::uc_is::ee_units_uc_is(
                class_of(a),
                crate::units::uc_is::EE_UNITS_UC_IS_TRANSPORT,
            )),
            GoalOp::TransportCanUnloadAt => {
                let (x, y) = (io.i[0] as i32 as i32, io.i[1] as i32 as i32);
                i64::from(crate::units::ucn_noted::ee_units_ucn_can_unload_at(class_of(a), a, x, y))
            }
            GoalOp::TileFree => i64::from(crate::units::uc_rest::tile_free(
                &mut crate::units::uc_body::game::Game::default(),
                io.i[0] as u32,
                io.i[1] as u32,
            )),
            // `FindUnloadNear(unit, unit->GetCargo(0), &tiles[0], &tiles[1], &tiles[2])` (tiles in `io.i[0..6]`)
            GoalOp::CanUnloadAtPoint => {
                let t0 = [io.i[0] as i32, io.i[1] as i32];
                let t1 = [io.i[2] as i32, io.i[3] as i32];
                let t2 = [io.i[4] as i32, io.i[5] as i32];
                let cargo = rec::with_unit(a, |u| u.complex.mCargo[0]).map_or(0, rec::unit_handle);
                let ok = crate::units::ucn_noted::ee_units_ucn_can_unload_near(class_of(a), a, cargo, t0, t1, t2);
                i64::from(ok)
            }
            GoalOp::UnloadAt => {
                let row = crate::units::cls_dispatch::EE_UNITS_BODY_UNLOAD_AT;
                let (x, y) = (io.i[0] as i32 as i64, io.i[1] as i32 as i64);
                crate::units::uck_dispatch::game::run_dispatch(row, (class_of(a), a), (0, x, y), None);
                0
            }
            GoalOp::NoWaypoints => i64::from(waypoint_count(a) == 0),
            GoalOp::TransportCanLoad => i64::from(crate::units::ucn_noted::ee_units_ucn_can_load(class_of(a), a, b)),
            GoalOp::GroupNumUnits => crate::units::group_host::ee_units_group_len(a as usize as *mut _) as i64,
            GoalOp::GroupClear => {
                crate::units::group_host::ee_units_group_do(a as usize as *mut _, 2, null_mut());
                0
            }
            GoalOp::CitizenFindStorage => {
                crate::units::ucn_noted::ee_units_ucn_find_storage(class_of(a), a, io.i[0] != 0) as i64
            }
            GoalOp::NextTree => crate::units::uu_gather_tree::game::ee_units_gather_next_tree(a, b) as i64,
            GoalOp::SetAttackGoal => {
                let goal = crate::units::uai_fwd_view::new_attack(a, b, io.i[0] != 0);
                crate::units::goals::ee_units_unit_set_goal(a, goal as u64, true, 0);
                0
            }
            // `mWaypoints.back().mLocation` into `f[0..3]`
            GoalOp::LastWaypoint => {
                let loc = read_unit(a, |u| u.waypoints.as_deref().and_then(|w| w.back().map(|wp| wp.location)))
                    .flatten()
                    .expect("the unit's path has a last waypoint");
                io.f[..3].copy_from_slice(&loc);
                0
            }
            GoalOp::CheckButtons => {
                crate::units::player_rest::media_check(
                    &mut crate::units::player_rest::game::Game,
                    a as u64,
                    io.i[0] as i32,
                    true,
                );
                0
            }
            GoalOp::LoadClassMedia => {
                let kind = rec::with_unit_class(b, |_, c| c.fields.mUnitType as u64).unwrap_or(0);
                crate::units::player_rest::media_check(
                    &mut crate::units::player_rest::game::Game,
                    cu_fwd_view::owner(a),
                    kind as i32,
                    false,
                );
                0
            }
            GoalOp::LoadMedia => {
                crate::units::unit_calls::game::load_media(a, false);
                0
            }
            GoalOp::NearestSite => crate::units::player_body::nearest_construction_site(
                &mut crate::units::group_host::GameGroups,
                cu_fwd_view::owner(a),
                a,
            ) as i64,
            GoalOp::CanProduce => {
                let tech = rec::with_unit_class(b, |_, c| c.fields.mTechnology).unwrap_or(0);
                let owner = p(cu_fwd_view::owner(a));
                let ok =
                    crate::units::player_kind::ee_units_player_can_produce(owner, tech, 0x20, 1, true, 3, null_mut());
                i64::from(ok)
            }
            // units round 21 (fork G): `EEPlayerRefs(a->mPlayer)`'s CAN_AFFORD_REPAIR of target b for unit a
            GoalOp::CanAffordRepair => {
                let Some(refs) = crate::units::player::refs_of(cu_fwd_view::owner(a)) else { return Some(0) };
                let k = crate::units::player_econ::EE_UNITS_ECON_CAN_AFFORD_REPAIR;
                let i = io.i[0] as u32 as i64;
                let r = crate::units::player_econ::game::ee_units_player_econ(
                    &refs,
                    k,
                    p(b),
                    a as i64,
                    i,
                    0,
                    0,
                    0,
                    0.0,
                    null_mut(),
                );
                i64::from(r != 0)
            }
            GoalOp::Pay => {
                crate::units::player_kind::ee_units_player_pay(p(a), p(b), 0x20, io.f[0]);
                0
            }
            GoalOp::AddResource => {
                let (i, n) = (io.i[0] as u32 as i32, io.i[1] as i32);
                crate::units::player_kind::ee_units_player_add_resource(p(cu_fwd_view::owner(a)), i, n);
                0
            }
            // `ee_units_eu_take_hit(a, b, UMFloatToLong(b->mStats->mAttack), 0, 1)`
            GoalOp::TakeHit => {
                let damage =
                    ee_base::math::um::lrintf(rec::with_unit_stats(b, |s| s.mAttack).unwrap_or(0.0)) as i32 as i64;
                crate::units::eu_hit::game::ee_units_eu_take_hit(p(a), p(b), damage, 0, 1);
                0
            }
            GoalOp::InWorkReach => i64::from(crate::combat::cg_query::cgq_in_work_reach(a, b)),
            GoalOp::CanReachTile => {
                let (x, y) = (io.i[0] as i32 as i64, io.i[1] as i32 as i64);
                i64::from(crate::units::cu_world::can_reach_tile(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    x,
                    y,
                ))
            }
            GoalOp::Step => {
                crate::combat::cg_goal::game::ee_units_cg_step(io.i[0] as i32, a, io.i[2] as u64, io.i[1] as u64);
                0
            }
            GoalOp::NoticeForeignUnit => {
                crate::units::uai_fwd_view::notice_foreign(cu_fwd_view::owner(a), b);
                0
            }
            GoalOp::IsHuman => cu_fwd_view::human(cu_fwd_view::owner(a)),
            GoalOp::AreaRandomPoint => {
                let at = crate::cp::town_game::ee_cp_area_random_point(p(a));
                io.i[0] = at.mX as i32 as i64;
                io.i[1] = at.mY as i32 as i64;
                0
            }
            // `gSpaceUnloadSoundID` (0x4c8fa8, the teleporter's unload sound: never written)
            GoalOp::SpaceUnloadSound => 498,
            GoalOp::SoundParameters => {
                let [f0, f1, f2, ..] = &mut io.f;
                crate::units::uck_dispatch::game::ee_units_uck_sound(p(class_of(a)), p(a), p(b), f0, f1, f2);
                0
            }
            // container `b`'s transport class's `FindBoardingLocation(a, b, f[0..3], &f[3..6])`
            GoalOp::BoardingFind => {
                let at = [io.f[0], io.f[1], io.f[2]];
                let mut out = [io.f[3], io.f[4], io.f[5]];
                crate::units::ucn_noted::ee_units_ucn_boarding_location(class_of(b), a, b, &at, &mut out);
                io.f[3..6].copy_from_slice(&out);
                0
            }
            GoalOp::CanHeal => i64::from(crate::units::uu_fill::game::ee_units_lf_can_heal(a, io.i[0] as u64) != 0),
            GoalOp::SelectNextResource | GoalOp::LookupResourceOfKind => {
                let (class, category) =
                    rec::with_unit_class(a, |_, c| (c.as_handle(), c.fields.mCategory)).unwrap_or_default();
                if op == GoalOp::SelectNextResource {
                    crate::units::uc_rest::find_next_resource(
                        &mut crate::units::uc_body::game::Game::default(),
                        class,
                        a,
                        |center, range| {
                            crate::units::ucn_noted::ee_units_ucn_resource_of_kind(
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
                let tiles = crate::units::uu_host::surrounding_tiles_of(class_of(a), a, 1);
                io.tiles.extend(tiles.into_iter().map(|[x, y]| (x, y)));
                0
            }
            GoalOp::FindRendezvous => {
                let mut out_transport = [io.i[0] as i32, io.i[1] as i32];
                let mut out_unit = [io.i[2] as i32, io.i[3] as i32];
                let (class, cat) =
                    rec::with_unit_class(a, |_, c| (c.as_handle(), c.fields.mCategory)).unwrap_or_default();
                let class = if kinds::class_kinds_of(cat) & kinds::EE_CLASS_KIND_TRANSPORT != 0 { class } else { 0 };
                crate::units::ucn_noted::ee_units_ucn_rendezvous_tiles(
                    class,
                    &io.list,
                    a,
                    &mut out_transport,
                    &mut out_unit,
                );
                io.i[0] = out_transport[0] as i64;
                io.i[1] = out_transport[1] as i64;
                io.i[2] = out_unit[0] as i64;
                io.i[3] = out_unit[1] as i64;
                0
            }
            // `gWorld.mMap`'s `GetTile(i[0], i[1])`, `IsEdgeTile(i[0], i[1])`, `mL195614`, `mL195610`
            GoalOp::MapTile => {
                let (x, y) = (io.i[0] as i32 as i64, io.i[1] as i32 as i64);
                crate::units::rec::with_published_map(|m| m.tile(x, y).map_or(0, |t| t.handle())).unwrap_or(0) as i64
            }
            GoalOp::EdgeTile => {
                let (x, y) = (io.i[0] as i32, io.i[1] as i32);
                map_rts().map_or(0, |m| {
                    let h = m.mL195610;
                    i64::from(x + y == m.mL195608 || y - x == h || x + y == m.mL19560C || x - y == h)
                })
            }
            GoalOp::MapL195614 => map_rts().map_or(0, |m| m.mL195614 as i64),
            GoalOp::MapL195610 => map_rts().map_or(0, |m| m.mL195610 as i64),
            GoalOp::GateSidePart => i64::from(crate::combat::cg_context::side_part(a)?),
            GoalOp::Generate => {
                io.f[0] = crate::units::uc_view::physics_generate();
                0
            }
            // area `a`'s `GetHullBounds()`' sides; `GetContinentAt(a)` as an area
            GoalOp::AreaTop => crate::astar::objects::with_area(a, |area, _| area.hull_bounds.top as i64).unwrap_or(0),
            GoalOp::AreaBottom => {
                crate::astar::objects::with_area(a, |area, _| area.hull_bounds.bottom as i64).unwrap_or(0)
            }
            GoalOp::AreaLeft => {
                crate::astar::objects::with_area(a, |area, _| area.hull_bounds.left as i64).unwrap_or(0)
            }
            GoalOp::AreaRight => {
                crate::astar::objects::with_area(a, |area, _| area.hull_bounds.right as i64).unwrap_or(0)
            }
            GoalOp::ContinentAt => crate::units::host_fwd::cm().unit_continent_at(a) as i64,
            GoalOp::TileVisible => i64::from(tile_visible_to(b, crate::units::rec::unit_player_handle(a))),
            GoalOp::SpaceMap => crate::units::host_fwd::is_space_map(),
            // player a's event at unit b's tile, text i[0]
            GoalOp::AddEvent => {
                let (tx, ty) = rec::with_unit(b, |u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or((0, 0));
                crate::units::host_fwd::add_event(a, tx, ty, crate::units::host_fwd::NO_SOURCE, 2, io.i[0] as i32)
            }
            // the calamity manager's class of the enum i[0]
            GoalOp::CalamityClassOf => {
                use crate::tech::calamity_class::{ee_calamity_class_target_kind, ClassKey};
                let Some(class) = crate::tech::calamity_record::class_snapshot(ClassKey::Index(io.i[0] as u32)) else {
                    return Some(0);
                };
                io.i[1] = i64::from(ee_calamity_class_target_kind(class.kind));
                io.i[2] = i64::from(class.cost);
                io.i[3] = i64::from(class.range);
                io.i[4] = i64::from(class.kind == crate::tech::calamity_update::kind::VOLCANO);
                io.i[5] = i64::from(class.unit_class);
                class.handle as i64
            }
            GoalOp::MapWidth => crate::units::host_fwd::map_size(0),
            GoalOp::MapHeight => crate::units::host_fwd::map_size(1),
            GoalOp::FindLoadedGhost => crate::units::host_fwd::find_loaded_ghost(a as u32) as i64,
            GoalOp::FindLoadedGhostUnit => crate::units::world_save::loaded_ghost(a as u32) as i64,
            _ => return None,
        })
    }
}

/// `tile->IsVisibleTo(player)` (EEARust.cpp's body): the player's visibility count of the tile above 0, or the player
/// sees everything.
pub(crate) fn tile_visible_to(tile: u64, player: u64) -> bool {
    crate::units::cu_view::tile_seen(tile, player, 0)
}

/// `gWorld.mMap`'s engine record, copied (None: no map)
fn map_rts() -> Option<crate::world::map_fields::EeUnitsRtsMapFields> {
    crate::units::rec::MapSource::Active(0).read(|m| m.rts)
}

/// The answer of the tree gathering's host's statement `op` when its member's body is Rust (None: the C++ host's).
pub(crate) fn gt_fwd(op: i32, a: u64, b: u64, c: i64, d: i64) -> Option<i64> {
    use crate::units::uu_gather_tree::*;
    Some(match op {
        EE_UNITS_GT_FREE_SPOT => {
            i64::from(crate::units::uu_note::gather_spot(|spot| crate::units::uu_ffi::spot(1, a, b, spot)))
        }
        EE_UNITS_GT_CAN_GATHER => i64::from(crate::units::eu_body::game::run_can_gather(
            (a, b),
            (c as i32 as i64, d as i32 as i64),
            (false, false),
        )),
        EE_UNITS_GT_IS_DROP_SITE => {
            let w = crate::units::uc_is::EE_UNITS_UC_IS_DROP_SITE;
            i64::from(crate::units::uc_is::ee_units_uc_is(class_of(a), w))
        }
        EE_UNITS_GT_HAS_GATHER_POINT => {
            i64::from(crate::units::ucn_noted::ee_units_ucn_has_gather_point(class_of(a), a, b))
        }
        _ => return None,
    })
}
