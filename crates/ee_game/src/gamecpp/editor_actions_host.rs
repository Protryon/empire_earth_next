//! `EESEARust.cpp` host (`ee_screenscpp_seax`) answered directly in Rust (sim round 4).
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use core::cell::RefCell;
use core::ffi::c_void;

use crate::gamecpp::records::{self as rec};
use crate::gamecpp::P;

#[derive(Default)]
struct SeaxScratch {
    longs: [i32; 4],
    walls: Vec<u64>,
}

thread_local! {
    static SEAX: RefCell<SeaxScratch> = RefCell::new(SeaxScratch::default());
}

fn kept_long(index: usize) -> i32 {
    SEAX.with(|s| s.borrow().longs[index])
}

use crate::editor::editor_whole::SewKind;

/// Allocate the action and transfer the initial reference to the caller.
pub(crate) fn sea_new(kind: SewKind, sim_world: &mut ee_sim::World) -> usize {
    #[cfg(not(test))]
    {
        sea_new_with_payload(kind, sim_world).0.into_handle()
    }
    #[cfg(test)]
    {
        0
    }
}

#[cfg(not(test))]
pub(crate) fn sea_new_with_payload(
    kind: SewKind,
    sim_world: &mut ee_sim::World,
) -> (crate::gamecpp::game_actions_cpp_host::GameAction, crate::editor::editor_whole::SewActionRef) {
    let mut payload = None;
    let action = crate::gamecpp::game_actions_cpp_host::GameAction::new_with(
        crate::commands::game_actions::ActionKind::EditorWhole,
        |owner| {
            let value = crate::editor::editor_whole::SewActionRef::new(owner.data.owner, kind, sim_world);
            owner.mAction = Some(value.clone());
            payload = Some(value);
        },
    );
    let payload = payload.expect("game action initialized its payload");
    payload.begin(sim_world);
    (action, payload)
}

/// The unit under the mouse, referenced.
pub(crate) fn pick_at_mouse(
    owner: &crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::UnitId> {
    let mouse = crate::gamecpp::msg_direct::mouse_position();
    let unit = crate::gamecpp::picker::pick_default_at(owner, [mouse.x, mouse.y], 0, true, sim_world);
    sim_world.units().id_of_handle(unit as u64)
}

/// `ee_screenscpp_seax` (was `EESEARust.cpp`).
/// cbindgen:ignore
#[allow(unused_variables)]
pub(crate) fn seax(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: *mut c_void,
    q: *mut c_void,
    i: &[i32],
    f: &[f32],
    sim_world: &mut ee_sim::World,
) -> isize {
    use crate::editor::editor_actions::{PaintRef, SePaintKind};
    use crate::editor::editor_seax::*;
    use crate::editor::editor_whole::*;
    let iv = |idx: usize| i[idx];
    let fv = |idx: usize| f[idx];

    match op {
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_INFLUENCE => {
            sim_world.create_influence_table();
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
        EE_SCREENS_SEAX_NEW_SCENARIO_MANAGER => {
            let old = rec::world_fields(&sim_world.shared).mScenarioManager as P;
            let manager = crate::gamecpp::new_scenario_manager(
                match owner {
                    Some(owner) => owner,
                    None => return 0,
                },
                sim_world,
            );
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
            rec::with_world_fields_mut(&sim_world.shared, |f| f.mEnvironmentManager = manager);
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
        EE_SCREENS_SEAX_LONG_GET => kept_long(iv(0) as usize) as isize,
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
        EE_SCREENS_SEAX_MINIMAP_UPDATE => {
            #[cfg(not(test))]
            crate::hud::mini_map_calls::ffi::ee_screens_mm_update(sim_world);
            0
        }
        EE_SCREENS_SEAX_SCREEN_EVENT_NEW => crate::ui_runtime::cpp_events::screen_event(iv(0) as u32, 0, 0) as isize,
        EE_SCREENS_SEAX_MAP_NEW => {
            let Some(map_owner) = owner else { return 0 };
            crate::gamecpp::map_more::map_new(
                map_owner,
                ee_sim::units::map_save::GridHeader {
                    width: iv(0) as i32,
                    height: iv(1) as i32,
                    players: iv(2) as u32,
                },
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
                    crate::commands::game_actions::ActionKind::EditorPaint,
                    |action| {
                        action.mPaint =
                            Some(PaintRef::new(SePaintKind::Terrain { terrain: iv(0), texture: color_type }));
                        crate::commands::game_actions_ffi::paint_set_area(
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
