//! `EESEARust.cpp` host (`ee_screenscpp_seax`) answered directly in Rust (sim round 4).
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use core::cell::RefCell;
use core::ffi::c_void;

use ee_base::math::types::GeTransformation;

use crate::gamecpp::records::{self as rec};
use crate::gamecpp::P;

#[derive(Default)]
struct SeaxScratch {
    longs: [i32; 4],
    walls: Vec<u64>,
    t: GeTransformation,
}

thread_local! {
    static SEAX: RefCell<SeaxScratch> = RefCell::new(SeaxScratch::default());
}

fn kept_long(index: usize) -> i32 {
    SEAX.with(|s| s.borrow().longs[index])
}

#[cfg(not(test))]
fn sep_unit(owner: Option<&crate::sim_world::WorldCell>, id: i32, sim_world: &ee_sim::World) -> usize {
    owner.map_or(0, |_owner| {
        let w = &*sim_world;
        ee_sim::units::ffi::UnitLookup::Live.resolve_in(w, id as u32)
    })
}

/// Wraps an optional [`SeeEventRef`] in a Rust-allocated `UIEvent`.
pub fn see_wrap(event: Option<crate::screens::editor_events::SeeEventRef>) -> usize {
    crate::screens::game_event::event_new(4, 0, crate::screens::cpp_events::ScenarioEvent(event))
}

/// `ee_screenscpp_sea_new`: allocates an `EESEARust` (`EE_SCREENS_GA_EDITOR_WHOLE`) and begins its `SewAction`.
/// cbindgen:ignore
#[allow(unused_variables)]
pub(crate) fn sea_new(kind: u32, obj: usize, args: [i32; 4], sim_world: &mut ee_sim::World) -> usize {
    #[cfg(not(test))]
    {
        sea_new_with_payload(kind, obj, args, sim_world).0.into_handle()
    }
    #[cfg(test)]
    0
}

/// The Units page also retains the typed payload while dispatching a gesture.
#[cfg(not(test))]
pub(crate) fn sea_new_with_payload(
    kind: u32,
    obj: usize,
    args: [i32; 4],
    sim_world: &mut ee_sim::World,
) -> (crate::gamecpp::game_actions_cpp_host::GameAction, Option<crate::screens::editor_whole::SewActionRef>) {
    let mut sew = None;
    let action = crate::gamecpp::game_actions_cpp_host::GameAction::new_with(
        crate::screens::game_actions::EE_SCREENS_GA_EDITOR_WHOLE,
        |owner| {
            let [a, b, c, d] = args;
            sew = crate::screens::editor_whole_ffi::ee_screens_sew_new(
                owner.data.owner,
                kind,
                obj,
                a,
                b,
                c,
                d,
                sim_world,
            );
            owner.mAction = sew.clone();
        },
    );
    if let Some(s) = &sew {
        crate::screens::editor_whole_ffi::ee_screens_sew_begin(s, sim_world);
    }
    (action, sew)
}

/// `ee_screenscpp_seax` (was `EESEARust.cpp`).
/// cbindgen:ignore
#[allow(unused_variables)]
pub(crate) fn seax(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: *mut c_void,
    q: *mut c_void,
    t: Option<&mut GeTransformation>,
    i: &[i32],
    f: &[f32],
    sim_world: &mut ee_sim::World,
) -> isize {
    use crate::screens::editor_actions::*;
    use crate::screens::editor_place::*;
    use crate::screens::editor_seax::*;
    use crate::screens::editor_whole::*;
    let iv = |idx: usize| i[idx];
    let fv = |idx: usize| f[idx];

    match op {
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_INFLUENCE => {
            crate::gamecpp::app_direct_ops::w_create_influence_table(
                rec::world_rts(&sim_world.shared).mMap as usize,
                sim_world,
            );
            0
        }
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_LOAD_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = rec::player_at(&sim_world.shared, iv(0) as usize);
                let node = crate::tech_tree::objects::get(
                    crate::tech_tree::objects::global_tree(sim_world),
                    iv(1) as i32,
                    sim_world,
                )
                .expect("the database tree's node");
                crate::gamecpp::player_class_media(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    pl,
                    crate::tech_tree::objects::nd(node, sim_world).mUnitClass,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                    sim_world,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_UNLOAD_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = rec::player_at(&sim_world.shared, iv(0) as usize);
                let node = crate::tech_tree::objects::get(
                    crate::tech_tree::objects::global_tree(sim_world),
                    iv(1) as i32,
                    sim_world,
                )
                .expect("the database tree's node");
                crate::gamecpp::player_class_media(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    pl,
                    crate::tech_tree::objects::nd(node, sim_world).mUnitClass,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                    sim_world,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_LOAD_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = rec::player_at(&sim_world.shared, iv(0) as usize);
                crate::gamecpp::player_class_media(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    pl,
                    iv(1) as i32,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                    sim_world,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_LIFT => {
            #[cfg(not(test))]
            {
                let u = sep_unit(owner, iv(0), sim_world);
                ee_sim::units::eu_body::game::move_to_in(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    u as u64,
                    (-10000, -10000),
                    true,
                    sim_world,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_SET_LOCATION => {
            let unit = ee_sim::units::uc_body::EditTarget::EditorUnit(iv(0) as u32);
            let val = *t.expect("placement transformation");
            unit.set_transform_in(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                val.m,
                sim_world,
            )
            .expect("live editor unit");
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_DELETE => {
            #[cfg(not(test))]
            {
                let args = [iv(0), 0, 0, 0];
                // Begin either posted its own reference or declined a stale unit.
                let action = sea_new(EE_SCREENS_SEW_DELETE_UNIT, 0, args, sim_world);
                super::game_actions_cpp_host::release(action, sim_world);
            }
            0
        }
        EE_SCREENS_SEAX_NEW_SCENARIO_MANAGER => {
            let old = rec::world_fields(&sim_world.shared).mScenarioManager as P;
            let manager = (crate::gamecpp::new_scenario_manager(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                sim_world,
            ) as *mut c_void)
                .cast();
            rec::with_world_fields_mut(&sim_world.shared, |f| f.mScenarioManager = manager);
            if old != 0 {
                crate::gamecpp::app_direct_ops::st_delete_scenario(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    old,
                    sim_world,
                );
            }
            0
        }
        EE_SCREENS_SEAX_NEW_ENVIRONMENT_MANAGER => {
            let Some(effects) = super::fx_world::current(sim_world) else { return 0 };
            let environment = effects.environment();
            let old = rec::world_fields(&sim_world.shared).mEnvironmentManager as P;
            let manager = super::weather::new_manager(environment);
            rec::with_world_fields_mut(&sim_world.shared, |f| f.mEnvironmentManager = manager as *mut _);
            super::weather::install_manager(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                manager as P,
                sim_world,
            );
            if old != 0 {
                crate::gamecpp::delete_environment(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    old,
                    sim_world,
                );
            }
            0
        }
        EE_SCREENS_SEAX_MAP_SET => {
            let Some(map_owner) = owner else { return 0 };
            crate::gamecpp::world_set_map(map_owner, rec::world_handle(&sim_world.shared), p as usize, sim_world);
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_TYPE => crate::lle::nemsg::message_type(p as P) as isize,
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_UNIT => {
            crate::gamecpp::mrecord::word(p as P, 1) as usize as isize
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_RELEASE => {
            crate::lle::nemsg::release(p as P);
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_UNIT_TYPE => {
            crate::gamecpp::mrecord::word(p as P, 4) as i32 as isize
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_PICK_AT_MOUSE => {
            #[cfg(not(test))]
            {
                let mouse = crate::gamecpp::msg_direct::mouse_position();
                let pt = [mouse.x, mouse.y];
                crate::gamecpp::picker::pick_default_at(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    pt,
                    0,
                    false,
                    sim_world,
                ) as usize as isize
            }
            #[cfg(test)]
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_UNIT_RELEASE => {
            crate::gamecpp::unit_dereference(
                owner.expect("editor unit operation requires a world"),
                p as usize,
                sim_world,
            );
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_NEW_TOGGLE => {
            let uid = rec::with_unit_in(p as usize, |unit| unit.rts.mUnitID, sim_world);
            crate::gamecpp::mrecord::new_record(
                ee_sim::message_ids::EEMessageID::kMessageAddUnitToSelectedGroup as u8,
                &[crate::gamecpp::mrecord::EeGamecppMrValue::integer(uid as i64)],
            ) as isize
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_NEW_UNSELECT_ALL => {
            crate::gamecpp::mrecord::new_record(ee_sim::message_ids::EEMessageID::kMessageUnselectAllUnits as u8, &[])
                as isize
        }
        EE_SCREENS_SEAX_LONG_SET => {
            SEAX.with(|s| s.borrow_mut().longs[iv(0) as usize] = iv(1) as i32);
            0
        }
        EE_SCREENS_SEAX_LONG_GET => kept_long(iv(0) as usize) as isize,
        EE_SCREENS_SEAX_RAISE => {
            let mut l = SEAX.with(|s| s.borrow().longs);
            crate::gamecpp::map_more::ee_gamecpp_map_raise(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                crate::gamecpp::records::world_rts(&sim_world.shared).mMap.cast(),
                &mut l[0],
                &mut l[1],
                &mut l[2],
                &mut l[3],
                fv(0),
                fv(1),
                fv(2),
                fv(3),
                iv(0) != 0,
                sim_world,
            );
            SEAX.with(|s| s.borrow_mut().longs = l);
            0
        }
        EE_SCREENS_SEAX_UNIT_REFERENCE | EE_SCREENS_SEAX_COMPLEX_REFERENCE => {
            crate::gamecpp::unit_reference(
                owner.expect("editor unit operation requires a world"),
                p as usize,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_UNIT_DEREFERENCE | EE_SCREENS_SEAX_COMPLEX_DEREFERENCE => {
            crate::gamecpp::unit_dereference(
                owner.expect("editor unit operation requires a world"),
                p as usize,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_OPTIONS_DIMENSIONS => {
            let (w, h) = crate::gamecpp::options::map_dimensions(iv(0) as u32);
            SEAX.with(|s| {
                let mut b = s.borrow_mut();
                b.longs[0] = w;
                b.longs[1] = h;
            });
            0
        }
        EE_SCREENS_SEAX_PLAYER_LOAD_BUTTONS => {
            #[cfg(not(test))]
            {
                let ut = rec::try_with_unit_class_in(q as usize, |class| class.fields.mUnitType, sim_world);
                let Some(ut) = ut else { return 0 };
                crate::gamecpp::player_class_media(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    p as usize,
                    ut as i32,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                    sim_world,
                );
            }
            0
        }
        EE_SCREENS_SEAX_WALLS_CLEAR => {
            SEAX.with(|s| s.borrow_mut().walls.clear());
            0
        }
        EE_SCREENS_SEAX_PLAN_WALL => {
            #[cfg(not(test))]
            {
                let pl = rec::player_at(&sim_world.shared, iv(0) as usize);
                let tech = super::records::with_player(pl, |p| p.objects.mTechnologies, sim_world);
                let node =
                    crate::tech_tree::objects::get(ee_sim::tech::tree_objects::tree_raw(tech), iv(1) as i32, sim_world)
                        .expect("the tree's tech node");
                let cls_index = crate::tech_tree::objects::nd(node, sim_world).mUnitClass as usize;
                let owner = owner.expect("planning editor wall");
                let cls = rec::uc_at_in(sim_world, cls_index);
                let mut walls = SEAX.with(|s| core::mem::take(&mut s.borrow_mut().walls));
                ee_sim::units::uu_ffi::plan_wall_in(
                    owner,
                    ([fv(0), fv(1)], [fv(2), fv(3)]),
                    (cls as u64, pl as u64),
                    ee_sim::units::uu_world::WallPlacement::Complete(&mut |unit, sim_world| {
                        ee_sim::units::cu_body::game::set_built(owner, unit, true, false, true, sim_world);
                    }),
                    true,
                    &mut walls,
                    sim_world,
                );
                SEAX.with(|s| s.borrow_mut().walls = walls);
            }
            0
        }
        EE_SCREENS_SEAX_PLAYER_UNLOAD_MEDIA => {
            #[cfg(not(test))]
            crate::gamecpp::player_class_media(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                p as usize,
                iv(0) as i32,
                ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_UNIT_SET_POWER => {
            rec::edit_unit_in(p as usize, power_target, |target, power| target.complex.mPower = power, sim_world);
            0
        }
        EE_SCREENS_SEAX_PLAYER_ADD_PENDING => {
            crate::gamecpp::app_direct_ops::pl_add_pending_units(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                p as usize,
                false,
                true,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_COMPLEX_LOCATION => {
            *t.expect("placement transformation") =
                rec::with_unit_in(p as usize, |unit| unit.physical_model.location, sim_world);
            0
        }
        EE_SCREENS_SEAX_COMPLEX_MOVE_TO | EE_SCREENS_SEAX_UNIT_MOVE_TO => {
            #[cfg(not(test))]
            ee_sim::units::eu_body::game::move_to_in(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                p as usize as u64,
                (iv(0) as i64, iv(1) as i64),
                true,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_T_FROM_LOCATION => {
            let loc = rec::complex_location_in(p as usize, sim_world);
            SEAX.with(|s| s.borrow_mut().t = loc);
            0
        }
        EE_SCREENS_SEAX_T_YPR => {
            SEAX.with(|s| {
                let mut b = s.borrow_mut();
                b.t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, fv(0), 0.0, 0.0);
            });
            0
        }
        EE_SCREENS_SEAX_T_APPLY => {
            #[cfg(not(test))]
            {
                let cx = rec::complex_of_in(p as usize, sim_world);
                let tr = SEAX.with(|s| s.borrow().t);
                ee_sim::units::u12a_small::game::set_transformation_of(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    cx as u64,
                    &tr.m,
                    true,
                    sim_world,
                );
            }
            0
        }
        EE_SCREENS_SEAX_COMPLEX_UNLOAD => {
            #[cfg(not(test))]
            {
                let loc = rec::with_unit_in(p as usize, |u| u.physical_model.location, sim_world);
                ee_sim::units::cu_body::game::unload_cargo_at_matrix(
                    match owner {
                        Some(owner) => owner,
                        None => return 0,
                    },
                    p as usize as u64,
                    q as usize as u32 as i64,
                    &loc.m,
                    sim_world,
                );
            }
            0
        }
        EE_SCREENS_SEAX_MINIMAP_UPDATE => {
            #[cfg(not(test))]
            crate::screens::mini_map_calls::ffi::ee_screens_mm_update(sim_world);
            0
        }
        EE_SCREENS_SEAX_SCREEN_EVENT_NEW => crate::screens::cpp_events::screen_event(iv(0) as u32, 0, 0) as isize,
        EE_SCREENS_SEAX_MAP_NEW => {
            let Some(map_owner) = owner else { return 0 };
            crate::gamecpp::map_more::map_new(
                map_owner,
                iv(0) as i32,
                iv(1) as i32,
                iv(2) as u32,
                iv(3) as i32,
                sim_world,
            )
            .0 as isize
        }
        EE_SCREENS_SEAX_PAINT_NEW => {
            #[cfg(not(test))]
            {
                let terrain = crate::gamecpp::db_media::terrain_slot(iv(0) as usize);
                let color_type = terrain.map_or(0, |terrain| rec::terrain_record(terrain).mColorType);
                crate::gamecpp::game_actions_cpp_host::ga_new_with(
                    crate::screens::game_actions::EE_SCREENS_GA_EDITOR_PAINT,
                    |action| {
                        action.mPaint = Some(crate::screens::editor_actions_ffi::ee_screens_sea_paint_new(
                            EE_SCREENS_SEA_PAINT_TERRAIN,
                            iv(0),
                            color_type,
                        ));
                        crate::screens::game_actions_ffi::ee_screens_ga_paint_set_area(
                            action,
                            iv(1),
                            iv(2),
                            iv(3),
                            iv(4),
                            sim_world,
                        );
                    },
                ) as isize
            }
            #[cfg(test)]
            0
        }
        _ => 0,
    }
}

/// A linked part can carry its own stats. Restore the power on the complex
/// unit from the selected part's stats, even when the two units differ.
fn power_target(world: &ee_sim::World, source: ee_sim::ids::UnitId) -> Option<(ee_sim::ids::UnitId, i32)> {
    let unit = &world.units().get(source)?.unit;
    let stats = world.upgrade(ee_sim::ids::StatsHandle::opt_u64(unit.mStats))?;
    Some((unit.mComplexUnit?, stats.fields.mPower))
}

#[test]
fn power_comes_from_the_selected_part_and_goes_to_its_complex_unit() {
    use ee_sim::world::{unit::Unit, UnitClassUpgrade};
    let mut world = ee_sim::World::new();
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.mPower = 37;
    let handle = world.register_upgrade(stats);
    let (target, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut part = Box::new(Unit::new(false));
    part.unit.mComplexUnit = Some(target);
    part.unit.mStats = ee_sim::ids::StatsHandle::from_u64(handle);
    let (source, _) = world.units_mut().insert(part, false);
    assert_eq!(power_target(&world, source), Some((target, 37)));
    world.remove_upgrade(handle);
    assert_eq!(power_target(&world, source), None);
}
