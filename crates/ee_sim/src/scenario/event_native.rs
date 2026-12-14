//! The events' statements that were EEEvent.cpp's last C++ host (`ee_scenariocpp_event`; the scenario/RTS lane,
//! round 2): each answered here on the Rust records and exports, or by the one C++ call that does the same work
//! elsewhere (a unit's sight, the button, media and sound tables, the UI's posts, the variant's factor, the class
//! host's behaviour and unit replacement, the upgrade's media slots, level copy and name). The arguments are
//! event.rs's (`a[0..4]`, pointers as integers, a float its bits in the low 32 bits).

// the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, non_upper_case_globals, clippy::unnecessary_cast)]

use std::ffi::c_void;

use crate::scenario::event::*;
use crate::units::upgrade_media::{
    EE_UNITS_MEDIA_ACKNOWLEDGE, EE_UNITS_MEDIA_BUTTON, EE_UNITS_MEDIA_CREATION, EE_UNITS_MEDIA_DEATH,
    EE_UNITS_MEDIA_MODEL, EE_UNITS_MEDIA_SELECTION,
};

/// Only suppress events for the tree's simulation. The event host reads
/// the flag during the existing table lookup, before invoking any effects.
pub fn set_events_enabled(enabled: bool) {
    with_table(|table| table.set_events_enabled(enabled));
}

fn f(bits: i64) -> f32 {
    f32::from_bits(bits as u32)
}

fn ptr(v: i64) -> *mut c_void {
    core::ptr::with_exposed_provenance_mut(v as usize)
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
fn set_class_media(player: i64, class: i64, slot: usize, value: i64) -> i64 {
    let source = UpgradeSource::PlayerClass { player: player as u64, class: class as u32 as usize };
    if let Some(handle) = source.read(|handle, _| handle) {
        crate::units::upgrade_media::game::set_slot(handle, slot, value as u64);
    }
    0
}

/// The answer of event statement `op`, or None for an operation this host does not name (the C++ host answered 0).
pub(super) fn event(op: u32, a: &[i64; 4]) -> Option<i64> {
    Some(match op {
        EE_SCENARIO_EV_MAKE_AREA_EFFECTS => {
            use crate::units::cu_world::EE_UNITS_CU_DO_MAKE_AREA_EFFECTS;
            crate::units::cu_body::game::ee_units_cu_body(
                EE_UNITS_CU_DO_MAKE_AREA_EFFECTS,
                ptr(complex_of(a[0])),
                0,
                0,
                0,
            );
            0
        }
        EE_SCENARIO_EV_SIGHT_OFF => {
            crate::units::unit_calls::shims::sight_off_here(a[0] as usize);
            0
        }
        EE_SCENARIO_EV_SIGHT_ON => {
            crate::units::unit_calls::shims::sight_on_here(a[0] as usize);
            0
        }
        EE_SCENARIO_EV_SET_FLIGHT => {
            // mComplexUnit->SetFlightTime(a1) (inline: the member set when it differs)
            crate::scenario::world_views::mutate_complex(a[0] as u64, |u| {
                if u.complex.mFlightTime != a[1] as i32 {
                    u.complex.mFlightTime = a[1] as i32;
                }
            });
            0
        }
        EE_SCENARIO_EV_SET_HIT_POINTS => {
            use crate::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS;
            crate::units::eu_body::game::ee_units_eu_body(
                EE_UNITS_EU_DO_SET_HIT_POINTS,
                ptr(a[0]),
                a[1] as i32 as i64,
                0,
                0,
            );
            0
        }
        EE_SCENARIO_EV_NODE_SET_BUTTON => {
            let node = crate::tech::tree_objects::from_handle(a[0]).expect("a live tech node");
            crate::tech::tree_objects::set_button(node, a[1] as u32);
            0
        }
        EE_SCENARIO_EV_BUTTON => {
            // `EEButtonObject::Get(index)` (NULL past the table)
            let index = a[0] as u32 as usize;
            ee_data::db_tables::buttons().at(index) as i64
        }
        EE_SCENARIO_EV_SET_CLASS_BUTTON => set_class_media(a[0], a[1], EE_UNITS_MEDIA_BUTTON, a[2]),
        EE_SCENARIO_EV_SET_CLASS_MODEL => set_class_media(a[0], a[1], EE_UNITS_MEDIA_MODEL, a[2]),
        EE_SCENARIO_EV_SET_CREATION => set_class_media(a[0], a[1], EE_UNITS_MEDIA_CREATION, a[2]),
        EE_SCENARIO_EV_SET_DEATH => set_class_media(a[0], a[1], EE_UNITS_MEDIA_DEATH, a[2]),
        EE_SCENARIO_EV_SET_ACKNOWLEDGE => {
            let slot = (EE_UNITS_MEDIA_ACKNOWLEDGE as i32).wrapping_add(a[3] as i32);
            set_class_media(a[0], a[1], slot as usize, a[2])
        }
        EE_SCENARIO_EV_SET_SELECTION => {
            let slot = (EE_UNITS_MEDIA_SELECTION as i32).wrapping_add(a[3] as i32);
            set_class_media(a[0], a[1], slot as usize, a[2])
        }
        EE_SCENARIO_EV_GROUP_FIRST => crate::scenario::world_views::read_world(|w| {
            w.player_id_of_addr(a[0] as usize)
                .and_then(|id| w.player(id))
                .and_then(|player| player.objects.mGroups.get(a[1] as usize))
                .and_then(|handle| w.groups().get_raw(handle.raw() as u64))
                .and_then(|group| group.units.first())
                .copied()
                .unwrap_or(0) as i64
        }),
        EE_SCENARIO_EV_UI_EXISTS => i64::from(crate::world::game_hooks::shared().ui.current().is_some()),
        EE_SCENARIO_EV_POST_REFRESH_GROUP => {
            if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
                ui.saved_group(a[0]);
            }
            0
        }
        EE_SCENARIO_EV_POST_BACKGROUND => {
            if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
                ui.background_media();
            }
            0
        }
        // EEMedia::Get(a0) as an EEGraphicObject* (its first base: the same address)
        EE_SCENARIO_EV_MEDIA => (crate::host::game().ee_screenscpp_aec_media_at)(a[0] as u32 as u64) as i64,
        EE_SCENARIO_EV_UPGRADE_MODEL => {
            UpgradeSource::Handle(a[0] as u64).read(|_, u| u.model_handle() as i64).unwrap_or(0)
        }
        EE_SCENARIO_EV_SWAP_GRAPHIC => {
            use crate::units::cu_life::EE_UNITS_CU_DO_SWAP_GRAPHIC;
            crate::units::cu_body::game::ee_units_cu_body(EE_UNITS_CU_DO_SWAP_GRAPHIC, ptr(a[0]), a[1], a[2], 0);
            0
        }
        // EESoundObject::Get(a0), its Play() (the effect run's same two statements)
        EE_SCENARIO_EV_SOUND => crate::world::game_hooks::scenario_world(
            core::ptr::null_mut(),
            crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_OBJECT,
            a,
        )
        .unwrap_or_else(|| {
            (crate::host::game().ee_scenariocpp_world_y)(
                crate::scenario::entry::EeScenarioYCtx::None,
                crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_OBJECT,
                &[a[0], a[1], a[2], a[3], 0, 0],
            )
        }),
        EE_SCENARIO_EV_PLAY => {
            if crate::world::game_hooks::scenario_world(
                core::ptr::null_mut(),
                crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_PLAY,
                a,
            )
            .is_none()
            {
                (crate::host::game().ee_scenariocpp_world_y)(
                    crate::scenario::entry::EeScenarioYCtx::None,
                    crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_PLAY,
                    &[a[0], a[1], a[2], a[3], 0, 0],
                );
            }
            0
        }
        EE_SCENARIO_EV_MAKE_OBSOLETE => {
            let t = crate::tech::tree_objects::player_tree(a[0] as usize);
            crate::tech::tree_objects::walk_tree(
                t,
                crate::tech::nodes::EeTechTreeOp::MakeObsolete,
                a[1] as i32 as i32,
                0,
                0,
            );
            0
        }
        EE_SCENARIO_EV_SET_PREREQUISITE => {
            let t = crate::tech::tree_objects::player_tree(a[0] as usize);
            let op = crate::tech::nodes::EeTechTreeOp::SetPrerequisite;
            crate::tech::tree_objects::walk_tree(t, op, a[1] as i32 as i32, a[2] as i32 as i32, 0);
            0
        }
        EE_SCENARIO_EV_SET_CONTAINS | EE_SCENARIO_EV_UNIT_SET | EE_SCENARIO_EV_VARIANT_FACTOR => {
            crate::scenario::world_views::read_world(|world| {
                let index = a[0] as u32 as usize;
                if op == EE_SCENARIO_EV_VARIANT_FACTOR {
                    crate::scenario::world_route::ee_scenario_f32_bits(crate::units::player_civ::variant_factor(
                        world,
                        a[0] as u32,
                    ))
                } else if op == EE_SCENARIO_EV_SET_CONTAINS {
                    i64::from(crate::app::unit_sets::contains_in(world, index, a[1] as u32))
                } else {
                    crate::app::unit_sets::set_handle_in(world, index) as i64
                }
            })
        }
        EE_SCENARIO_EV_COPY_LEVELS => {
            use crate::world::unit_class_upgrade::with_upgrade_and_classes_mut;
            if let Some(levels) = UpgradeSource::Handle(a[0] as u64).read(|_, u| u.levels) {
                with_upgrade_and_classes_mut(a[1] as u64, |upgrade, classes| {
                    let mut target = crate::units::improvement::Record { upgrade, classes, file: () };
                    crate::units::improvement::copy_levels_to(&mut target, &levels);
                });
            }
            0
        }
        EE_SCENARIO_EV_REPLACE_QUEUED => {
            use crate::units::uu_body::EE_UNITS_UB_DO_REPLACE_QUEUED_TECHNOLOGY as W;
            crate::units::uu_body::game::ee_units_ub_body(W, a[0] as u64, a[1] as u64, a[2] as i32 as i64, 0, 0);
            0
        }
        EE_SCENARIO_EV_MOVE_QUEUED => {
            crate::world::game_hooks::with_world_mut(|w| {
                if let Some(p) = w.player_id_of_addr(a[0] as usize).and_then(|id| w.player_mut(id)) {
                    crate::units::player::ee_units_queued_op(&mut p.fields.mQueued, 1, a[1] as u32, a[2] as u32);
                }
            });
            0
        }
        EE_SCENARIO_EV_REPLACE_UNIT => {
            // EEReplaceUnit(a0, a1, a2): the class host's statement
            use crate::units::ucb_gate::EE_UNITS_UCB_REPLACE_UNIT;
            let mut f = [0.0f32; 4];
            crate::units::uc_body::game::uc_host(
                EE_UNITS_UCB_REPLACE_UNIT,
                [0, 0, a[0] as u64],
                [a[1] as u32 as i64, a[2]],
                &mut f,
            )
        }
        EE_SCENARIO_EV_SET_BEHAVIOR => {
            crate::units::uc_body::apply_unit_edit(a[0] as u64, crate::units::uc_body::UnitEdit::RestoreBehavior);
            0
        }
        // the upgrade's SetRange and SetMaxVelocity (the class attributes' same statements)
        EE_SCENARIO_EV_SET_RANGE => {
            set_range(a[0] as u64, crate::scenario::world_route::ee_scenario_bits_f32(a[1]));
            0
        }
        EE_SCENARIO_EV_SET_MAX_VELOCITY => {
            set_max_velocity(a[0] as u64, crate::scenario::world_route::ee_scenario_bits_f32(a[1]));
            0
        }
        EE_SCENARIO_EV_PATHFINDING => {
            // set a0's ForEach of the functor (player a1, terrain a2, enabled a3): every unit type in order
            let set = a[0] as u64;
            for unit_type in crate::app::unit_sets::members(set) {
                if !pathfinding(&mut EeScenarioEvGame::default(), a[1], a[2] as i32, a[3] != 0, unit_type as i32) {
                    break;
                }
            }
            0
        }
        EE_SCENARIO_EV_NAME_TEXT => {
            let id = ee_base::random::float_to_long(f(a[0])) as i32;
            if let Some(text) = ee_base::util::strings::resource_string_for_get(id as u16) {
                crate::world::game_hooks::with_world_mut(|w| w.scenario_ev_text = text);
            }
            0
        }
        EE_SCENARIO_EV_SET_NAME_TEXT => {
            crate::world::game_hooks::with_world_mut(|w| {
                let name = w.scenario_ev_text.clone();
                if let Some(upgrade) = w.upgrade_mut(a[0] as u64) {
                    upgrade.name_mut().assign_bytes(&name);
                }
            });
            0
        }
        // the load's file calls (FSFileSpec's virtual Open and GetLength: the tables are memory files)
        EE_SCENARIO_EV_FILE_OPEN => ee_base::fs::CppFile(ptr(a[0])).open(1) as i64,
        EE_SCENARIO_EV_FILE_LENGTH => {
            let mut length = a[1] as u32;
            ee_base::fs::CppFile(ptr(a[0])).length(&mut length);
            i64::from(length)
        }
        EE_SCENARIO_EV_READ_NAME => {
            let mut name = [0u8; 100];
            read(a[0], &mut name)
        }
        _ => return None,
    })
}

/// File `file`'s `Read(char*, length, read)` (its virtual) into `out`: the status.
fn read(file: i64, out: &mut [u8]) -> i64 {
    ee_base::fs::cppfile::CppFile(ptr(file)).read_text(out).0 as i64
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
