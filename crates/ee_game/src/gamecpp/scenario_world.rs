//! Game services for scenario operations that require presentation,
//! calamity data or other game-owned state.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::c_void;
use ee_sim::scenario::world_route::WorldOp;

use super::P;
use ee_sim::tech::calamity_record::{CastOrder, CastTarget};

use ee_sim::scenario::run_state::EeScenarioRunState;
use ee_sim::scenario::world_route::{ee_scenario_bits_f32 as fb, ee_scenario_f32_bits as bits};

use ee_base::math::transform::RotationOrder;

use crate::app::camera::EeAppCameraKey;
use crate::gamecpp::calamity_objects as cal;
use crate::gamecpp::records::{g_fields, g_player, g_rts, g_world};

/// The answer to world operation `op` (arguments `a`; `ctx` its context: an effect run's `EESMEffectRun*` for the
/// run's statements), None for the C++ host's.
pub(crate) fn answer(ctx: *mut c_void, op: WorldOp, a: &[i64]) -> Option<i64> {
    let world = g_world() as *mut c_void;
    // SAFETY: `ctx` is a live `EeScenarioRun` for effect-run ops, and all handles in `a` are live game objects for `op`.
    unsafe {
        let run = || &mut (*(ctx as *mut ee_sim::scenario::run_state::EeScenarioRun)).state;
        // `gWorld.GetUnit((unsigned long)id)`, its complex unit, and the unit or NULL for a negative id
        let unit = |id: i64| ee_sim::world::game_hooks::world_unit(id as u32) as usize;
        let complex = |id: i64| crate::gamecpp::records::complex_ptr(unit(id));
        let unit_or_null = |id: i64| if id < 0 { 0 } else { unit(id) } as *mut c_void;
        // `USingleton<EECalamityManager>::GetInstance()`: handed over by the classes' load at start-up (as
        // calamity_hosts.rs reads it)
        let manager = cal::calamity_manager() as *mut c_void;
        let point = |s: &EeScenarioRunState| &s.mPoint as *const ee_base::math::types::Ge3DPoint as *const [f32; 3];
        match op {
            // the terrain under the run's ground transformation
            WorldOp::TerrainPitch => {
                let s = run();
                s.mPitch = super::map::ee_gamecpp_map_terrain_pitch(g_rts().mMap as *mut c_void, &s.mGround);
                return Some(bits(s.mPitch));
            }
            WorldOp::TerrainRoll => {
                let s = run();
                s.mRoll = super::map::ee_gamecpp_map_terrain_roll(g_rts().mMap as *mut c_void, &s.mGround);
                return Some(bits(s.mRoll));
            }
            WorldOp::RemovePlayer => super::world::ee_gamecpp_world_remove_player(world, a[0] != 0, a[1] as u32),
            // the run's calamity class (units by id)
            WorldOp::CalIsValidTarget => {
                let class = run().mCalamity as P;
                return Some(ee_sim::tech::calamity_cast_world::target(
                    class as u64,
                    complex(a[0]) as u64,
                    unit(a[1]) as u64,
                ) as i64);
            }
            WorldOp::CalIsValidLocation => {
                let class = run().mCalamity as P;
                let (x, y) = (a[1] as i32 as u32, a[2] as i32 as u32);
                return Some(
                    ee_sim::tech::calamity_cast_world::location(class as u64, complex(a[0]) as u64, x, y) as i64
                );
            }
            WorldOp::CalTryUnit => {
                let handle = a[1] as usize;
                let Some((tile, id)) = super::records::try_with_unit(handle, |unit| {
                    ([unit.rts.mTileX as u32, unit.rts.mTileY as u32], unit.rts.mUnitID)
                }) else {
                    return Some(0);
                };
                let state = run();
                let class = state.mCalamity as u64;
                let p = state.mPoint;
                if ee_sim::tech::calamity_cast_world::check([class, 0, handle as u64], &[p.x, p.y, p.z], tile, true)
                    != 0
                {
                    return Some(0);
                }
                CastOrder { class: a[0] as u32, caster: u32::MAX, player: 0, target: CastTarget::Unit(id) }.execute();
                return Some(1);
            }
            WorldOp::CalCanCast => {
                let s = run();
                let (x, y) = (a[0] as i32 as u32, a[1] as i32 as u32);
                let refused = ee_sim::tech::calamity_cast_world::check(
                    [s.mCalamity as u64, 0, unit_or_null(a[2]) as usize as u64],
                    &*point(s),
                    [x, y],
                    true,
                );
                return Some((refused == 0) as i64);
            }
            WorldOp::CalGlobal | WorldOp::CalLocation | WorldOp::CalUnit => {
                let (caster, target) = match op {
                    WorldOp::CalGlobal => (0, CastTarget::Global),
                    WorldOp::CalLocation => (u32::MAX, CastTarget::Location(a[1] as i32, a[2] as i32)),
                    _ => (u32::MAX, CastTarget::Unit(a[1] as u32)),
                };
                CastOrder { class: a[0] as u32, caster, player: 0, target }.execute();
            }
            WorldOp::TextCalClass => {
                let class = cal::ee_gamecpp_calamity_class_of(manager, a[0] as i32 as u32);
                run().mCalamity = class as *mut _;
                return Some(!class.is_null() as i64);
            }
            WorldOp::TextCalType => {
                return Some(cal::calamity_type(manager as P, a[0] as i32 as u32).map_or(-1, i64::from));
            }
            WorldOp::CameraStart => super::camera_io::start_path(),
            // the cinematic's camera key (a0 the key, a Rust allocation: `new EECameraKey` .. `delete`)
            WorldOp::KeyNew => return Some(Box::into_raw(Box::<EeAppCameraKey>::default()) as i64),
            WorldOp::KeyOffset
            | WorldOp::KeyFocus
            | WorldOp::KeyTurn
            | WorldOp::KeyWait
            | WorldOp::KeyChanged
            | WorldOp::KeyRate
            | WorldOp::KeyAdd => {
                let key = &mut *(core::ptr::with_exposed_provenance_mut::<EeAppCameraKey>(a[0] as usize));
                let f = ee_sim::scenario::world_route::ee_scenario_bits_f32;
                match op {
                    // `gWorld.mCameraControl.GetEndOffset()`
                    WorldOp::KeyOffset => key.mOffset = (*super::camera_io::fields()).mEndOffset,
                    WorldOp::KeyFocus => {
                        key.mFocus = super::camera_host::unit_point(super::records::UnitKey::Handle(a[1] as usize));
                    }
                    WorldOp::KeyTurn => {
                        let id = if a[1] != 0 {
                            crate::rts::units::unit_handle_id(crate::gamecpp::records::rts(a[1] as usize))
                        } else {
                            crate::app::camera::EE_APP_CAMERA_NO_UNIT
                        };
                        super::camera_io::unit_turn(id, &mut key.mT40);
                    }
                    WorldOp::KeyWait => key.mWait = f(a[1]),
                    WorldOp::KeyChanged => {
                        key.mChanged = a[1] != 0;
                        return Some(key.mChanged as i64);
                    }
                    WorldOp::KeyRate => key.mRate = f(a[1]),
                    _ => {
                        super::camera_io::ee_gamecpp_camera_add_key(
                            core::ptr::null_mut(),
                            key as *const EeAppCameraKey as *const c_void,
                        );
                    }
                }
            }
            WorldOp::KeyFree => {
                drop(Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAppCameraKey>(a[0] as usize)))
            }
            WorldOp::Flush => {
                ee_sim::units::placement::flush();
            }
            // `gWorld.mMap->PlaceUnitOnGround(unit)` (a0 the unit)
            WorldOp::CreationPlaceOnGround => ee_sim::units::cu_more::game::place_unit_on_ground(a[0] as u64),
            WorldOp::MinimapRedraw => super::minimap::ee_gamecpp_minimap_redraw(),
            WorldOp::CivBlink => {
                crate::screens::civ_whole_ffi::ee_screens_cb_set_blinking(true);
            }
            WorldOp::EnvSet => {
                super::weather::ee_gamecpp_env_set_enabled(g_fields().mEnvironmentManager as *mut c_void, a[0] != 0)
            }
            WorldOp::UpdateActive => super::world::ee_gamecpp_world_update_active(),
            WorldOp::SetStance => {
                super::world::ee_gamecpp_world_set_stance(world, a[0] as i32 as u32, a[1] as i32, a[2] as u32 as i32)
            }
            WorldOp::SetTimeOfDay => super::world::ee_gamecpp_world_set_time_of_day(
                world,
                ee_sim::scenario::world_route::ee_scenario_bits_f32(a[0]),
            ),
            WorldOp::SetGameSpeed => super::app_direct::set_game_speed(g_world(), fb(a[0])),
            WorldOp::CameraMove => {
                let s = run();
                super::scenario_host::camera_move_to(
                    unit_or_null(a[0]) as usize,
                    s.mEnd,
                    (a[2] & 1) != 0,
                    (a[3] as i32) as f32,
                    unit_or_null(a[1]) as usize,
                    s.mStart,
                    (a[2] & 2) != 0,
                    fb(a[4]),
                    0.0,
                    0.0,
                );
            }
            WorldOp::TOrient => {
                run().mCreateTransform.set_orientation(RotationOrder::Ypr, fb(a[0]), 0.0, 0.0);
            }
            WorldOp::FaceOrient => {
                run().mFace.set_orientation(RotationOrder::Ypr, fb(a[0]), fb(a[1]), fb(a[2]));
            }
            WorldOp::MainForm => return Some((!crate::screens::ui_objects::main_game_form().is_null()) as i64),
            WorldOp::RefreshGroup => {
                crate::gamecpp::records::with_main_form(|r| r.mRefreshGroup = true);
                return Some(1);
            }
            WorldOp::CivAdd => {
                let pl = g_player(a[0] as u32 as usize);
                crate::civilization::ee_gamecpp_civ_add_points(pl as u64, a[1] as i32);
            }
            WorldOp::Trumpets => {
                let s = crate::preload_media::sound_get(ee_sim::game_ids::EESoundID::kSoundTrumpets as u32);
                return Some((s != 0) as i64);
            }
            WorldOp::TrumpetsPlay => {
                let s = crate::preload_media::sound_get(ee_sim::game_ids::EESoundID::kSoundTrumpets as u32);
                crate::preload_media::play_sound(s, 1.0, 0.0, 1.0);
            }
            WorldOp::FadeIn => super::scenario_host::graphics_post(0x506, 3000),
            WorldOp::FadeOut => super::scenario_host::graphics_post(0x507, 3000),
            WorldOp::SoundRegister => {
                let sm = super::globals::get!(gSoundManager) as usize;
                ee_audio::sound::managerobj::ee_sound_manager_register_one_shot(sm, a[0] as u32, a[1] as u32);
            }
            WorldOp::SciForm => {
                #[cfg(not(test))]
                return Some(crate::screens::sci_calls::ffi::ee_screens_sci_get() as i64);
                #[cfg(test)]
                return Some(0);
            }
            WorldOp::SectionClear => {
                if let Some(mid) = ee_sim::ids::ScenarioManagerId::from_raw(g_fields().mScenarioManager as usize as u64)
                {
                    ee_sim::scenario::store::with_manager_mut(mid, |mgr| {
                        mgr.media_strings.section(a[0] as usize).assign_str("");
                    });
                }
            }
            WorldOp::SoundObject => {
                return Some(crate::preload_media::sound_get(a[0] as u32) as usize as i64);
            }
            WorldOp::SoundPlay => {
                crate::preload_media::play_sound(a[0] as usize, 1.0, 0.0, 1.0);
            }
            WorldOp::FormBlink => {
                #[cfg(not(test))]
                crate::screens::sci_calls::ffi::ee_screens_sci_set_blinking(true);
            }
            _ => return None,
        }
        Some(0)
    }
}
