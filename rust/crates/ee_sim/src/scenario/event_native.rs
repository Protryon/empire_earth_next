//! The events' statements that were EEEvent.cpp's last C++ host (`ee_scenariocpp_event`; the scenario/RTS lane,
//! round 2): each answered here on the Rust records and exports, or by the one C++ call that does the same work
//! elsewhere (a unit's sight, the button, media and sound tables, the UI's posts, the variant's factor, the class
//! host's behaviour and unit replacement, the upgrade's media slots, level copy and name). The arguments are
//! event.rs's (`a[0..4]`, pointers as integers, a float its bits in the low 32 bits).

// the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, non_upper_case_globals, clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};
use std::sync::Mutex;

use crate::scenario::event::*;
use crate::units::upgrade_media::{
    EE_UNITS_MEDIA_ACKNOWLEDGE, EE_UNITS_MEDIA_BUTTON, EE_UNITS_MEDIA_CREATION, EE_UNITS_MEDIA_DEATH,
    EE_UNITS_MEDIA_MODEL, EE_UNITS_MEDIA_SELECTION,
};
use crate::world::view::{ClassView, UnitView, WorldRead};

/// `gEventsEnabled` (ee/EEEvent.h; .data 0x4c5a84 = 1): the events run (EETechTree clears it while it changes the
/// tree: EEPlayer.cpp's `O::TkEventsEnabled`). Exported under the C++ symbol, as gamecpp globals.rs does.
#[cfg_attr(windows, export_name = "?gEventsEnabled@@3_NA")]
#[cfg_attr(not(windows), no_mangle)]
pub static mut gEventsEnabled: bool = true;

/// The upgrade calls of `ee_units_upgrade_call` (EEUnitClass.cpp).
const UPGRADE_MEDIA_SET: i32 = 0;
const UPGRADE_COPY_LEVELS: i32 = 1;
const UPGRADE_SET_NAME: i32 = 2;

/// cbindgen:ignore
mod sys {
    use std::ffi::c_void;
    use std::os::raw::{c_long, c_ulong};

    extern "C" {
        pub fn ee_screenscpp_aec_media_at(index: u64) -> usize;
        pub fn ee_screenscpp_civh_variant_factor(kind: i64) -> f32;
        pub fn ee_screenscpp_civl_open(spec: usize) -> i32;
        pub fn ee_screenscpp_civl_length(spec: usize, out: *mut c_ulong) -> i32;
        pub fn ee_gamecpp_tech_node_set_button(node: *mut c_void, button: c_ulong);
        pub fn ee_screens_ui_post(ui: *const c_void, message: u32, p1: *mut c_void, p2: *mut c_void) -> c_long;
        pub fn ee_units_upgrade_call(op: i32, upgrade: *mut c_void, arg: c_long, value: *mut c_void) -> u64;
        pub fn ee_scenariocpp_world_y(ctx: *mut c_void, op: u32, args: *const i64) -> i64;
        /// `gUserInterface` (ee_game gamecpp globals.rs stores it)
        #[cfg_attr(windows, link_name = "?gUserInterface@@3PEAVEEUserInterface@@EA")]
        pub static gUserInterface: *mut c_void;
    }
}

/// `UMFloatToLong(f(bits))`'s string (`EE_SCENARIO_EV_NAME_TEXT`, kept as the original's `sEvText`: a missing string
/// leaves the last one).
static EV_TEXT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn f(bits: i64) -> f32 {
    f32::from_bits(bits as u32)
}

fn ptr(v: i64) -> *mut c_void {
    v as usize as *mut c_void
}

/// Unit `u`'s `mComplexUnit` (0: none).
unsafe fn complex_of(u: i64) -> i64 {
    // SAFETY: the caller's contract
    unsafe { crate::scenario::world_views::event(EE_SCENARIO_EV_UNIT_COMPLEX, &[u, 0, 0, 0]) }.unwrap_or(0)
}

/// `EEPlayerClassStats(player, class)`: the player's upgrade of class `class` (0 past the classes or without one).
unsafe fn class_stats(player: i64, class: i64) -> u64 {
    // SAFETY: the caller's contract (on the simulation thread)
    let count = unsafe { ClassView::count(&WorldRead::begin()) } as c_ulong;
    if (class as c_ulong) < count {
        crate::units::player_upgrades::at(player as u64, class as c_ulong as usize)
    } else {
        0
    }
}

/// The player's class setter `slot` (`EEPlayer::SetClass*`: the upgrade's media slot set, when it has one).
unsafe fn set_class_media(player: i64, class: i64, slot: usize, value: i64) -> i64 {
    // SAFETY: the caller's contract
    unsafe {
        let up = class_stats(player, class);
        if up != 0 {
            sys::ee_units_upgrade_call(UPGRADE_MEDIA_SET, up as usize as *mut c_void, slot as c_long, ptr(value));
        }
    }
    0
}

/// `gUserInterface->Post(message, p1)`.
unsafe fn ui_post(message: u32, p1: i64) {
    // SAFETY: the live interface (the callers test it, as the C++ did)
    unsafe { sys::ee_screens_ui_post(sys::gUserInterface, message, ptr(p1), core::ptr::null_mut()) };
}

/// The answer of event statement `op`, or None for an operation this host does not name (the C++ host answered 0).
///
/// # Safety
/// The handles in `a` are the operation's live objects (event.rs's contract), on the simulation thread.
pub unsafe fn event(op: u32, a: &[i64; 4]) -> Option<i64> {
    // SAFETY (every statement): the caller's contract
    unsafe {
        Some(match op {
            EE_SCENARIO_EV_EVENTS_ENABLED => gEventsEnabled as i64,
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
                crate::units::unit_calls::shims::sight_off_here(ptr(a[0]) as usize);
                0
            }
            EE_SCENARIO_EV_SIGHT_ON => {
                crate::units::unit_calls::shims::sight_on_here(ptr(a[0]) as usize);
                0
            }
            EE_SCENARIO_EV_SET_FLIGHT => {
                // mComplexUnit->SetFlightTime(a1) (inline: the member set when it differs)
                let t = WorldRead::begin();
                if let Some(u) = UnitView::of(&t, complex_of(a[0]) as u64) {
                    let c = u.complex().ptr() as *mut crate::world::unit_fields::EeUnitsComplexUnitFields;
                    if (*c).mFlightTime != a[1] as c_long {
                        (*c).mFlightTime = a[1] as c_long;
                    }
                }
                0
            }
            EE_SCENARIO_EV_SET_HIT_POINTS => {
                use crate::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS;
                crate::units::eu_body::game::ee_units_eu_body(
                    EE_UNITS_EU_DO_SET_HIT_POINTS,
                    ptr(a[0]),
                    a[1] as c_long as i64,
                    0,
                    0,
                );
                0
            }
            EE_SCENARIO_EV_NODE_SET_BUTTON => {
                sys::ee_gamecpp_tech_node_set_button(ptr(a[0]), a[1] as c_ulong);
                0
            }
            EE_SCENARIO_EV_BUTTON => {
                // `EEButtonObject::Get(index)` (NULL past the table)
                let (t, index) = (ee_data::db_tables::buttons(), a[0] as c_ulong as u32 as usize);
                if index < t.mSize {
                    *t.mData.add(index) as i64
                } else {
                    0
                }
            }
            EE_SCENARIO_EV_SET_CLASS_BUTTON => set_class_media(a[0], a[1], EE_UNITS_MEDIA_BUTTON, a[2]),
            EE_SCENARIO_EV_SET_CLASS_MODEL => set_class_media(a[0], a[1], EE_UNITS_MEDIA_MODEL, a[2]),
            EE_SCENARIO_EV_SET_CREATION => set_class_media(a[0], a[1], EE_UNITS_MEDIA_CREATION, a[2]),
            EE_SCENARIO_EV_SET_DEATH => set_class_media(a[0], a[1], EE_UNITS_MEDIA_DEATH, a[2]),
            EE_SCENARIO_EV_SET_ACKNOWLEDGE => {
                let slot = (EE_UNITS_MEDIA_ACKNOWLEDGE as c_long).wrapping_add(a[3] as c_long);
                set_class_media(a[0], a[1], slot as usize, a[2])
            }
            EE_SCENARIO_EV_SET_SELECTION => {
                let slot = (EE_UNITS_MEDIA_SELECTION as c_long).wrapping_add(a[3] as c_long);
                set_class_media(a[0], a[1], slot as usize, a[2])
            }
            EE_SCENARIO_EV_GROUP_FIRST => {
                // mGroups[a1]->GetFirstUnit()
                let o = crate::world::player_fields::objects_of(a[0] as u64);
                let g = (*o).mGroups[a[1] as usize];
                crate::units::group_host::ee_units_group_unit(g as *mut _, 0) as usize as i64
            }
            EE_SCENARIO_EV_UI_EXISTS => (!sys::gUserInterface.is_null()) as i64,
            EE_SCENARIO_EV_POST_REFRESH_GROUP => {
                ui_post(0x435, a[0]);
                0
            }
            EE_SCENARIO_EV_POST_BACKGROUND => {
                ui_post(0x403, 0);
                0
            }
            // EEMedia::Get(a0) as an EEGraphicObject* (its first base: the same address)
            EE_SCENARIO_EV_MEDIA => sys::ee_screenscpp_aec_media_at(a[0] as c_ulong as u64) as i64,
            EE_SCENARIO_EV_UPGRADE_MODEL => {
                // the upgrade's mModel (its links record, at the layout's offset)
                let Some(l) = crate::world::layout::get() else { return Some(0) };
                let links =
                    (a[0] as u64 + l.stats_links) as *const crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks;
                (*links).mModel as usize as i64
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
                sys::ee_scenariocpp_world_y(
                    core::ptr::null_mut(),
                    crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_OBJECT,
                    a.as_ptr(),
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
                    sys::ee_scenariocpp_world_y(
                        core::ptr::null_mut(),
                        crate::scenario::effect_text::EE_SCENARIO_WY_SOUND_PLAY,
                        a.as_ptr(),
                    );
                }
                0
            }
            EE_SCENARIO_EV_MAKE_OBSOLETE => {
                let t = crate::tech::tree_objects::player_tree(a[0] as usize);
                crate::tech::tree_objects::walk_tree(
                    t,
                    crate::tech::nodes::EeTechTreeOp::MakeObsolete,
                    a[1] as c_long as i32,
                    0,
                    0,
                );
                0
            }
            EE_SCENARIO_EV_SET_PREREQUISITE => {
                let t = crate::tech::tree_objects::player_tree(a[0] as usize);
                let op = crate::tech::nodes::EeTechTreeOp::SetPrerequisite;
                crate::tech::tree_objects::walk_tree(t, op, a[1] as c_long as i32, a[2] as c_long as i32, 0);
                0
            }
            EE_SCENARIO_EV_SET_CONTAINS => {
                crate::app::unit_sets::ee_unit_sets_contains(a[0] as c_ulong as usize, a[1] as c_ulong as u32) as i64
            }
            EE_SCENARIO_EV_UNIT_SET => {
                crate::app::unit_sets::ee_unit_sets_get(a[0] as c_ulong as usize) as usize as i64
            }
            EE_SCENARIO_EV_COPY_LEVELS => {
                sys::ee_units_upgrade_call(UPGRADE_COPY_LEVELS, ptr(a[0]), 0, ptr(a[1]));
                0
            }
            EE_SCENARIO_EV_REPLACE_QUEUED => {
                use crate::units::uu_body::EE_UNITS_UB_DO_REPLACE_QUEUED_TECHNOLOGY as W;
                crate::units::uu_body::game::ee_units_ub_body(W, a[0] as u64, a[1] as u64, a[2] as c_long as i64, 0, 0);
                0
            }
            EE_SCENARIO_EV_MOVE_QUEUED => {
                let q = (*crate::world::player_fields::fields_of(a[0] as u64)).mQueued;
                crate::units::player::ee_units_queued_op(q, 1, a[1] as c_ulong, a[2] as c_ulong);
                0
            }
            EE_SCENARIO_EV_REPLACE_UNIT => {
                // EEReplaceUnit(a0, a1, a2): the class host's statement
                use crate::units::ucb_gate::EE_UNITS_UCB_REPLACE_UNIT;
                let mut f = [0.0f32; 4];
                let null = core::ptr::null_mut();
                crate::units::uc_body::game::ee_units_uc_host(
                    EE_UNITS_UCB_REPLACE_UNIT,
                    null,
                    null,
                    a[0] as u64,
                    a[1] as c_ulong as i64,
                    a[2],
                    &mut f,
                )
            }
            EE_SCENARIO_EV_SET_BEHAVIOR => {
                // SetBehavior(GetClass()->mBehavior): the class host's statement on the unit and its class
                use crate::units::uc_create::EE_UNITS_UC_SET_BEHAVIOR;
                let class =
                    crate::scenario::world_views::event(EE_SCENARIO_EV_COMPLEX_CLASS, &[a[0], 0, 0, 0]).unwrap_or(0);
                let mut f = [0.0f32; 4];
                crate::units::uc_body::game::ee_units_uc_host(
                    EE_UNITS_UC_SET_BEHAVIOR,
                    ptr(class),
                    ptr(a[0]),
                    0,
                    0,
                    0,
                    &mut f,
                );
                0
            }
            EE_SCENARIO_EV_VARIANT_FACTOR => crate::scenario::world_route::ee_scenario_f32_bits(
                sys::ee_screenscpp_civh_variant_factor(a[0] as c_long as i64),
            ),
            // the class lists (`new std::vector<EEUnitClass*>` .. `delete`): a Rust list
            EE_SCENARIO_EV_CLASSES_NEW => Box::into_raw(Box::<Vec<i64>>::default()) as usize as i64,
            EE_SCENARIO_EV_CLASSES_IN_SET => {
                // EEUnitClass::GetClassesInSet(a1, *a0): each class whose unit type the set holds (uc_anim.rs)
                let list = &mut *(a[0] as usize as *mut Vec<i64>);
                list.clear();
                let t = WorldRead::begin();
                for i in 0..ClassView::count(&t) {
                    if let Some(k) = ClassView::by_index(&t, i) {
                        if crate::app::unit_sets::ee_unit_sets_contains(a[1] as c_ulong as usize, k.unit_type() as u32)
                        {
                            list.push(k.handle() as i64);
                        }
                    }
                }
                0
            }
            EE_SCENARIO_EV_CLASSES_SIZE => (&*(a[0] as usize as *const Vec<i64>)).len() as i64,
            EE_SCENARIO_EV_CLASSES_AT => (&*(a[0] as usize as *const Vec<i64>))[a[1] as usize],
            EE_SCENARIO_EV_CLASSES_FREE => {
                drop(Box::from_raw(a[0] as usize as *mut Vec<i64>));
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
                let set = a[0] as usize as *const crate::app::unit_sets::EeUnitSet;
                let mut unit_type = crate::app::unit_sets::ee_unit_set_next(set, 0);
                while unit_type != 0
                    && pathfinding(&mut EeScenarioEvGame, a[1], a[2] as c_long, a[3] != 0, unit_type as c_long)
                {
                    unit_type = crate::app::unit_sets::ee_unit_set_next(set, unit_type);
                }
                0
            }
            EE_SCENARIO_EV_NAME_TEXT => {
                let id = ee_base::random::float_to_long(f(a[0])) as c_long;
                if let Some(text) = ee_base::util::strings::resource_string_for_get(id as u16) {
                    let mut kept = EV_TEXT.lock().unwrap_or_else(|e| e.into_inner());
                    *kept = text;
                }
                0
            }
            EE_SCENARIO_EV_SET_NAME_TEXT => {
                let kept = EV_TEXT.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let mut name = ee_base::ustring::EeUWideStringObj::from_bytes(&kept);
                sys::ee_units_upgrade_call(UPGRADE_SET_NAME, ptr(a[0]), 0, &mut name as *mut _ as *mut c_void);
                name.free();
                0
            }
            // the load's file calls (FSFileSpec's virtual Open and GetLength: the tables are memory files)
            EE_SCENARIO_EV_FILE_OPEN => sys::ee_screenscpp_civl_open(a[0] as usize) as i64,
            EE_SCENARIO_EV_FILE_LENGTH_INTO => {
                sys::ee_screenscpp_civl_length(a[0] as usize, a[1] as usize as *mut c_ulong) as i64
            }
            EE_SCENARIO_EV_EFFECTS_READ => read(a[0], a[1] as usize as *mut u8, a[2] as c_ulong),
            EE_SCENARIO_EV_READ_NAME => {
                let mut name = [0u8; 100];
                read(a[0], name.as_mut_ptr(), 100)
            }
            EE_SCENARIO_EV_READ_EFFECTS => {
                let e = &*(a[1] as usize as *const EeScenarioEvent);
                read(a[0], e.mEffects as *mut u8, e.mNumEffects.wrapping_mul(4))
            }
            _ => return None,
        })
    }
}

/// File `file`'s `Read(char*, length, read)` (its virtual) into `out`: the status.
///
/// # Safety
/// `file` a live `FSFile`, `out` `length` bytes.
unsafe fn read(file: i64, out: *mut u8, length: c_ulong) -> i64 {
    let n = length as usize;
    let mut buf = vec![0u8; n];
    let (status, got) = ee_base::fs::cppfile::CppFile(ptr(file)).read_text(&mut buf);
    // SAFETY: the caller's contract
    unsafe { core::ptr::copy_nonoverlapping(buf.as_ptr(), out, (got as usize).min(n)) };
    status as i64
}

/// `upgrade->SetRange(value)`: `ee_units_upgrade_set_range(upgrade, upgrade->mUnitClass,
/// upgrade->mUnitClass->mProjectileClass, value)` on the records (the class attribute's and the event's statement).
pub fn set_range(upgrade: u64, value: f32) {
    use crate::world::view::{ClassView, StatsView};
    // SAFETY: a live upgrade (the C++ statement's), its class and projectile class
    unsafe {
        let t = crate::world::view::WorldRead::begin();
        let Some(s) = StatsView::of(&t, upgrade) else { return };
        let class = s.class();
        let own = class.map_or(std::ptr::null(), |k| k.fields().ptr());
        let projectile = class
            .and_then(|k| ClassView::of(&t, k.projectile_class_handle()))
            .map_or(std::ptr::null(), |k| k.fields().ptr());
        crate::units::improve::ee_units_upgrade_set_range(s.fields().ptr() as *mut _, own, projectile, value);
    }
}

/// `upgrade->SetMaxVelocity(value)`: `ee_units_upgrade_set_max_velocity(upgrade, upgrade->mUnitClass, value)`.
pub fn set_max_velocity(upgrade: u64, value: f32) {
    use crate::world::view::StatsView;
    // SAFETY: a live upgrade (the C++ statement's) and its class
    unsafe {
        let t = crate::world::view::WorldRead::begin();
        let Some(s) = StatsView::of(&t, upgrade) else { return };
        let own = s.class().map_or(std::ptr::null(), |k| k.fields().ptr());
        crate::units::stats::ee_units_upgrade_set_max_velocity(s.fields().ptr() as *mut _, own, value);
    }
}
