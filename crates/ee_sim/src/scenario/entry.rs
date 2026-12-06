//! The scenario manager's C++ methods whose bodies were glue around a Rust call, whole in Rust: the capture records'
//! wrappers (`Evaluate`, `Execute`, `SetPlayerAttribute`, `ExpandTokens`, `FindPlacement`, the area queries,
//! `EEChangeUnit`, the manager's `Load`), the host contexts and stream tables each built (`EESMHostContext`,
//! `EESMStream`, the list and round hosts), the elements' `Load`/`Save`, `Copy`, `ReplaceUnit`, `SetName`,
//! `SetParent`, the area's methods and the manager's list entries. Each C++ method is now one statement calling an
//! `ee_scenario_en_*` function; the C++ answers the members and the single statements by operation
//! (`ee_scenariocpp_entry`, `EE_SCENARIO_EN_*`, Scenario Manager/EEScenarioHost.cpp) and its host callbacks are
//! `extern "C"` (`ee_scenariocpp_host_*`, `ee_scenariocpp_stream_io`, `ee_scenariocpp_list_op`,
//! `ee_scenariocpp_round_op`).
//!
//! Each composition keeps the C++'s order of calls (the capture's seed before the run, the record after it).

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

use crate::scenario::area_fields::EeScenarioAreaFields;

/// The host context's record (`EESMHostContext`, ee/EEScenarioHost.h: the same pointers, C++-typed there).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeScenarioHostContext {
    pub condition: *mut c_void,
    pub unit: *mut c_void,
    pub effect: *mut c_void,
    pub object: *mut c_void,
    pub cursor: *mut c_void,
    pub tiles: *mut c_void,
}

impl Default for EeScenarioHostContext {
    fn default() -> Self {
        let n = std::ptr::null_mut();
        EeScenarioHostContext { condition: n, unit: n, effect: n, object: n, cursor: n, tiles: n }
    }
}

/// The stream's context record (`EESMStream`, ee/EEScenarioHost.h).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeScenarioStreamContext {
    pub file: *mut c_void,
    pub strings: *const *mut c_void,
    pub list: *mut c_void,
    pub trigger: *mut c_void,
    pub manager: *mut c_void,
    pub major: u32,
    pub minor: u32,
}

/// A name list out (`Get*Names`, `EE_SCENARIO_LS_NAMES`): the names' bytes, Rust-owned (was a C++
/// `std::vector<UWideString>`).
///
/// cbindgen:ignore
pub type EeScenarioNames = Vec<Vec<u8>>;

/// The list host's context record (`EESMListContext`, EEScenarioManager.cpp): the manager, the name list out (an
/// [`EeScenarioNames`]).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeScenarioListContext {
    pub manager: *mut c_void,
    pub names: *mut c_void,
}

// ------------------------------------------------------------------------------------------- the C++ answers
// the members (`ee_scenariocpp_entry(op, object, a, 0)`: an address, a the slot of a string)
/// `static_cast<EeScenarioEffectFields*>(effect)`.
pub const EE_SCENARIO_EN_EFFECT_FIELDS: u32 = 0;
// (1 and 2, an effect's strings and objects, went: the effect is a Rust record, elements.rs)
pub const EE_SCENARIO_EN_CONDITION_FIELDS: u32 = 3;
// (4, a condition's string, went: the condition is a Rust record, elements.rs)
pub const EE_SCENARIO_EN_OBJECT_FIELDS: u32 = 5;
// (6 and 7, an object's name and units, went: the object is a Rust record, elements.rs)
pub const EE_SCENARIO_EN_TRIGGER_FIELDS: u32 = 8;
// (9, a trigger's string, went: the trigger is a Rust record, elements.rs)
/// The media strings' string `a` (aftermath, hints, history, movie file, sound file, instructions, map file).
pub const EE_SCENARIO_EN_MEDIA_STRING: u32 = 10;
pub const EE_SCENARIO_EN_MANAGER_FIELDS: u32 = 11;
/// `manager->mTimedEffects` (its record's, scenario/RTS round 5).
pub const EE_SCENARIO_EN_MANAGER_TIMED: u32 = 12;
/// `&manager->mData` (its strings and lists, a Rust record: elements.rs `EeScenarioManagerData`).
pub const EE_SCENARIO_EN_MANAGER_DATA: u32 = 13;
/// `&manager->mMediaStrings`.
pub const EE_SCENARIO_EN_MANAGER_MEDIA: u32 = 14;
pub const EE_SCENARIO_EN_MESSAGE_FIELDS: u32 = 15;
/// `&manager->mMessages` (the dialog messages, a Rust array: elements.rs `EeScenarioMessages`).
pub const EE_SCENARIO_EN_MANAGER_MESSAGES: u32 = 16;
pub const EE_SCENARIO_EN_AREA_FIELDS: u32 = 17;
// (18 and 19, an area's strings and tiles, went: the area is a Rust record, elements.rs)
// the single statements
/// `gWorld.mScenarioManager`.
pub const EE_SCENARIO_EN_MANAGER: u32 = 20;
/// `manager->Reset()`.
pub const EE_SCENARIO_EN_MANAGER_RESET: u32 = 21;
// (22, `effect->ExecuteUncaptured(a)`, went: the Rust makes the run, world_route.rs EE_SCENARIO_WORLD_RUN_*)
/// The save's version (major << 32 | minor), the capture's.
pub const EE_SCENARIO_EN_SAVE_VERSION: u32 = 23;
/// `unit->mUnitID`.
pub const EE_SCENARIO_EN_UNIT_ID: u32 = 24;
/// `gWorld.GetUnit(a)`.
pub const EE_SCENARIO_EN_UNIT_BY_ID: u32 = 25;
/// `gWorld.mScenarioManager->GetArea(a)`.
pub const EE_SCENARIO_EN_AREA_AT: u32 = 26;
/// `manager->mAreas.size()`.
pub const EE_SCENARIO_EN_AREA_COUNT: u32 = 27;
/// `manager->mAreas[a]`.
pub const EE_SCENARIO_EN_AREA_INDEX: u32 = 28;
/// A string's text (`(const char*)*string`).
pub const EE_SCENARIO_EN_STRING_TEXT: u32 = 29;
/// `*string = (const char*)a`.
pub const EE_SCENARIO_EN_STRING_SET_TEXT: u32 = 30;
/// `*string = *(const UWideString*)a`.
pub const EE_SCENARIO_EN_STRING_ASSIGN: u32 = 31;
// (32 .. 35, an id list's size, element, set and assignment, went with the object's list)
/// `gPhysics->mCurrentTick`.
pub const EE_SCENARIO_EN_PHYSICS_TICK: u32 = 36;
/// A tile list (`std::vector<U2DPoint<long>>`) assigned the `b` tiles at `a` (x and y of each, as longs).
pub const EE_SCENARIO_EN_TILES_ASSIGN: u32 = 37;

/// `manager->mPendingEffects.clear()`.
pub const EE_SCENARIO_EN_PENDING_CLEAR: u32 = 41;
/// The physics random stream's seed (the capture's `EE_SCENARIO_CAP_SEED` read).
pub const EE_SCENARIO_EN_CAPTURE_SEED: u32 = 42;
/// `gDataPath->FindFile(UWideString((const char*)a))` (0 when found).
pub const EE_SCENARIO_EN_DATA_FIND: u32 = 43;
/// The campaign's file prefix (`gU52A280`), its text.
pub const EE_SCENARIO_EN_CAMPAIGN_PREFIX: u32 = 44;
/// A string list (`std::vector<UWideString>`) appended `(const char*)a`.
pub const EE_SCENARIO_EN_STRINGS_PUSH_TEXT: u32 = 45;
/// `*string += (const char*)a`.
pub const EE_SCENARIO_EN_STRING_APPEND_TEXT: u32 = 46;
/// `ESVerify((const char*)p, a, (const char*)b)`: a failed check's report.
pub const EE_SCENARIO_EN_VERIFY: u32 = 47;

/// `IDS_SE_MAP_NONE` ("<NONE>"): a media name meaning no file.
pub const EE_SCENARIO_IDS_SE_MAP_NONE: u16 = 20009;

/// A media kind's folder and its two extensions (`GetMediaFile`: 0 movie, 1 sound, 2 map picture).
pub fn media_folder(kind: usize) -> (&'static str, [&'static str; 2]) {
    [("Movies\\", [".bik", ".bik"]), ("Sounds\\", [".wav", ".mp3"]), ("Scenarios\\", [".jpg", ".jpg"])][kind]
}

/// `GetMediaFile`'s search: no file for a name of `none` or empty; else the first of the two names found in the
/// folder (`find(path)` true when found), as found or, with `prefix`, with the campaign's prefix before its name;
/// `Err(first name)` when neither is found.
pub fn media_file(
    name: &str,
    none: &str,
    kind: usize,
    prefix: Option<&str>,
    find: &mut dyn FnMut(&str) -> bool,
) -> Result<Option<String>, String> {
    if name == none || name.is_empty() {
        return Ok(None);
    }
    let (folder, extensions) = media_folder(kind);
    let files = [format!("{name}{}", extensions[0]), format!("{name}{}", extensions[1])];
    for f in &files {
        let path = format!("{folder}{f}");
        if find(&path) {
            return Ok(Some(match prefix {
                Some(p) => format!("{folder}{p}{f}"),
                None => path,
            }));
        }
    }
    Err(files[0].clone())
}

/// The manager's list entries (`ee_scenario_en_list`).
pub const EE_SCENARIO_LS_RESET: u32 = 0;
pub const EE_SCENARIO_LS_SORT: u32 = 1;
pub const EE_SCENARIO_LS_NEW: u32 = 2;
/// `a` the index, `b` up.
pub const EE_SCENARIO_LS_MOVE: u32 = 3;
pub const EE_SCENARIO_LS_DELETE: u32 = 4;
pub const EE_SCENARIO_LS_DUPLICATE: u32 = 5;
/// `list` which, `p` the names out.
pub const EE_SCENARIO_LS_NAMES: u32 = 6;
/// `a` the id.
pub const EE_SCENARIO_LS_FIND: u32 = 7;
/// `p` the element.
pub const EE_SCENARIO_LS_INDEX_OF: u32 = 8;
/// `p` the object, `a` parent, `b` the value.
pub const EE_SCENARIO_LS_OBJECT_CHANGED: u32 = 9;

/// The manager's round entries (`ee_scenario_en_manager`).
pub const EE_SCENARIO_MN_UPDATE: u32 = 0;
pub const EE_SCENARIO_MN_SHOW_DIALOG: u32 = 1;
/// `Prepare`: the media unloaded, then the players' media prepared.
pub const EE_SCENARIO_MN_PREPARE: u32 = 2;
/// `Reset`: the numbers and the timed effects, the lists and their built-ins, the pending effects cleared.
pub const EE_SCENARIO_MN_RESET: u32 = 3;
// the manager's methods over its round host (`ee_scenario_en_round`; once each built the host in C++, EESMRoundHost)
/// The destructor's body (manager_compose.rs destroy).
pub const EE_SCENARIO_MN_DESTROY: u32 = 3000;
/// `EndCinematic`, `ExitCinematic`, `StartCinematic`, `ApplyPendingEffects` (cinematic.rs).
pub const EE_SCENARIO_MN_END_CINEMATIC: u32 = 3001;
pub const EE_SCENARIO_MN_EXIT_CINEMATIC: u32 = 3002;
pub const EE_SCENARIO_MN_START_CINEMATIC: u32 = 3003;
pub const EE_SCENARIO_MN_APPLY_PENDING: u32 = 3004;
/// `MoveCameraToStart` (manager_compose.rs).
pub const EE_SCENARIO_MN_MOVE_CAMERA: u32 = 3005;
/// `AddV134Effect(*effect)`, `SetTimedEffectHasRun(effect, a != 0)` (manager_compose.rs).
pub const EE_SCENARIO_MN_ADD_PENDING: u32 = 3006;
pub const EE_SCENARIO_MN_SET_TIMED_HAS_RUN: u32 = 3007;
/// `ReplaceUnit(a, b)` (cinematic.rs).
pub const EE_SCENARIO_MN_REPLACE_UNIT: u32 = 3008;

/// The text file host's context record (`EESMTextContext`, EEScenarioManager.cpp): the manager, the file.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeScenarioTextContext {
    pub manager: *mut c_void,
    pub file: *mut c_void,
}

/// The capture's wrapper of a run (the C++'s `if (!Active()) return run(); seed; r = run(); record(r, seed)`).
pub fn captured<R: Copy>(
    active: bool,
    seed: &mut dyn FnMut() -> u32,
    run: &mut dyn FnMut() -> R,
    record: &mut dyn FnMut(R, u32),
) -> R {
    if !active {
        return run();
    }
    let s = seed();
    let r = run();
    record(r, s);
    r
}

/// `ReplaceUnit`'s loop: each element equal to `old` (as the unsigned id) becomes `new`, by the list's statements.
pub fn replace_ids(
    count: usize,
    at: &mut dyn FnMut(usize) -> u64,
    set: &mut dyn FnMut(usize, u64),
    old: u64,
    new: u64,
) {
    for i in 0..count {
        if at(i) == old {
            set(i, new);
        }
    }
}

/// `EESMArea::IsUnset`.
///
/// # Safety
/// The pointer arguments are live (the caller's contract).
pub unsafe fn ee_scenario_area_is_unset(f: *const EeScenarioAreaFields) -> bool {
    // SAFETY: live area record
    unsafe { (*f).is_unset() }
}

/// `EESMArea::IsOffMap`.
///
/// # Safety
/// The pointer arguments are live (the caller's contract).
pub unsafe fn ee_scenario_area_is_off_map(f: *const EeScenarioAreaFields) -> bool {
    // SAFETY: live area record
    unsafe { (*f).is_off_map() }
}

#[cfg(not(test))]
pub use game::*;

#[cfg(not(test))]
// the entries take the C++ member's own pointers (see the SAFETY note below): their callers are the C++ methods
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub mod game {
    use std::ffi::{c_char, c_void};

    use super::*;
    use crate::scenario::area;
    use crate::scenario::area_fields::{self, EeScenarioAreaRect};
    use crate::scenario::elements::{
        self, EESMArea, EESMCondition, EESMDialogMessage, EESMEffect, EESMObject, EESMTrigger, EeScenarioManagerData,
        EeScenarioMessages, EeScenarioObjectUnits,
    };
    use crate::scenario::fields::{
        EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioObjectFields, EeScenarioTriggerFields,
    };
    use crate::scenario::host::EeScenarioHost;
    use crate::scenario::lists::{self, EeScenarioListHost};
    use crate::scenario::manager::{EeScenarioLists, EeScenarioManagerFields, EeScenarioTimedQueue};
    use crate::scenario::round::EeScenarioRoundHost;
    use crate::scenario::sm_capture::EeScenarioCapVersion;
    use crate::scenario::sm_capture_game as cap;
    use crate::scenario::stream::EeScenarioStream;
    use crate::scenario::{cinematic, objeval, placement, save, text, trigger_members};
    use crate::world::unit_arrays::RawArray;
    use ee_base::ustring::EeUWideStringObj;
    use ee_base::ustring::{ee_uwstring_assign, ee_uwstring_assign_text};

    mod sys {

        // the tile list is opaque to the C++ (it hands it back to ee_scenario_tiles_push)
    }

    thread_local! {
        /// GetUnits' list (`EE_SCENARIO_RX_OBJECT_GET_UNITS`, `_IDS_*`: the original's local, once the C++
        /// host's `sSMReadIDs`)
        static READ_IDS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// One statement or member.
    fn en(op: u32, p: *mut c_void, a: i64, b: i64) -> i64 {
        use crate::world::view::{WorldRead, WorldView};
        if op == EE_SCENARIO_EN_UNIT_ID {
            return crate::scenario::world_views::read_world(|w| {
                w.units()
                    .id_of_handle(p as usize as u64)
                    .and_then(|id| w.units().get(id))
                    .map_or(0, |u| u.rts.mUnitID as i64)
            });
        }
        // the physics' tick from the world views
        if op == EE_SCENARIO_EN_PHYSICS_TICK {
            // SAFETY: inside the simulation-thread host call
            let t = unsafe { WorldRead::begin() };
            return WorldView::global(&t)
                .and_then(|w| w.physics())
                // SAFETY: `physics()` points to the live `EeUnitsPhysicsSaved` block while `t` lives
                .map_or(0, |r| unsafe { (*r.ptr()).mCurrentTick } as i64);
        }
        // an element's numbers: the EESM* classes have no vtable (scenario/RTS round 3), so each record is its
        // class's first base, at the object's own address
        if matches!(
            op,
            EE_SCENARIO_EN_EFFECT_FIELDS
                | EE_SCENARIO_EN_CONDITION_FIELDS
                | EE_SCENARIO_EN_OBJECT_FIELDS
                | EE_SCENARIO_EN_TRIGGER_FIELDS
                | EE_SCENARIO_EN_MESSAGE_FIELDS
                | EE_SCENARIO_EN_AREA_FIELDS
        ) {
            return p as usize as i64;
        }
        // the manager's record: its first base (no vtable, scenario/RTS round 4), its timed effects there
        match op {
            EE_SCENARIO_EN_MANAGER_FIELDS => return p as usize as i64,
            EE_SCENARIO_EN_MANAGER_TIMED => {
                // SAFETY: `p` the live manager the op names
                return unsafe { (*p.cast::<EeScenarioManagerFields>()).mTimedEffects } as usize as i64;
            }
            _ => {}
        }
        // the manager's areas and pending effects: its lists are Rust's
        match op {
            EE_SCENARIO_EN_AREA_AT => {
                let m = en_ptr(EE_SCENARIO_EN_MANAGER, std::ptr::null_mut(), 0);
                return manager_lists(m).list(lists::EE_SCENARIO_LIST_AREAS).get(a as usize).map_or(0, |&e| e as i64);
            }
            EE_SCENARIO_EN_AREA_COUNT => return manager_lists(p).list(lists::EE_SCENARIO_LIST_AREAS).len() as i64,
            EE_SCENARIO_EN_AREA_INDEX => {
                return manager_lists(p).list(lists::EE_SCENARIO_LIST_AREAS)[a as usize] as i64
            }
            EE_SCENARIO_EN_PENDING_CLEAR => {
                manager_lists(p).list_mut(lists::EE_SCENARIO_LIST_PENDING).clear();
                return 0;
            }
            // the media strings' string `a` in the save's order (a Rust record)
            EE_SCENARIO_EN_MEDIA_STRING => {
                // SAFETY: `p` the live media strings the op names
                let m = unsafe { &mut *p.cast::<crate::scenario::elements::EESMMediaStrings>() };
                return core::ptr::from_mut(m.string(a as usize)) as usize as i64;
            }
            _ => {}
        }
        // SAFETY: the statement host's contract: `p` the live object its op names, `a` and `b` as the op names
        unsafe { (crate::host::game().ee_scenariocpp_entry)(op, p, a, b) }
    }
    /// One C++ member's value (`EE_SCENARIO_EN_*` on `p`).
    pub fn en_value(op: u32, p: *mut c_void) -> i64 {
        en(op, p, 0, 0)
    }
    fn en_ptr(op: u32, p: *mut c_void, a: i64) -> *mut c_void {
        core::ptr::with_exposed_provenance_mut(en(op, p, a, 0) as usize)
    }
    /// `&manager->mMediaStrings` (its seven `UWideString`s in the save's member order).
    pub fn manager_media(m: *mut c_void) -> *mut c_void {
        en_ptr(EE_SCENARIO_EN_MANAGER_MEDIA, m, 0)
    }
    /// The manager `m`'s element lists (`mLists`, Rust-owned: manager.rs [`EeScenarioLists`]), borrowed until the next
    /// call back into the C++.
    pub fn manager_lists<'a>(m: *mut c_void) -> &'a mut EeScenarioLists {
        // SAFETY: a live manager's record and its lists (made by its constructor, freed by its destructor); the
        // callers use the borrow before any call back into the C++
        unsafe { &mut *(*en_ptr(EE_SCENARIO_EN_MANAGER_FIELDS, m, 0).cast::<EeScenarioManagerFields>()).mLists }
    }
    /// A copy of the manager `m`'s list `list` (`EE_SCENARIO_LIST_*`; a NULL manager's: empty).
    pub fn manager_list(m: *mut c_void, list: u32) -> Vec<usize> {
        if m.is_null() {
            return Vec::new();
        }
        manager_lists(m).list(list).clone()
    }
    /// `gWorld.mScenarioManager`'s record (NULL without a manager): the editor's debug-ids flag.
    pub fn manager_fields() -> *mut EeScenarioManagerFields {
        let manager = en_ptr(EE_SCENARIO_EN_MANAGER, std::ptr::null_mut(), 0);
        if manager.is_null() {
            return std::ptr::null_mut();
        }
        en_ptr(EE_SCENARIO_EN_MANAGER_FIELDS, manager, 0).cast()
    }
    fn active() -> bool {
        crate::app::capture::ee_app_capture_active()
    }
    fn seed() -> u32 {
        en(EE_SCENARIO_EN_CAPTURE_SEED, std::ptr::null_mut(), 0, 0) as u32
    }
    fn save_version() -> EeScenarioCapVersion {
        en(EE_SCENARIO_EN_SAVE_VERSION, std::ptr::null_mut(), 0, 0)
    }
    fn version(major: u32, minor: u32) -> EeScenarioCapVersion {
        ((major as u64 as i64) << 32) | (minor as u32 as i64)
    }

    /// A world call: the C++ host world_route.rs names for `op` (the C++ dispatcher's range tests, in its order).
    unsafe extern "C" fn world(ctx: *mut c_void, op: u32, args: *const i64) -> i64 {
        use crate::scenario::world_route::{route, EeScenarioWorldRoute as R};
        // SAFETY: the host table's contract: six arguments
        let a = unsafe { std::slice::from_raw_parts(args, 6) };
        // the tech tree's statements are Rust's (tech_native.rs); the effect's technology is the run's (the world
        // views answer it: this function again)
        // SAFETY: the same host context, six arguments
        let tech = &mut || unsafe {
            world(ctx, crate::scenario::world_compose::EE_SCENARIO_WX_EFFECT_TECH, [0i64; 6].as_ptr())
        };
        if let Some(v) = crate::scenario::tech_native::world(op, a, tech) {
            return v;
        }
        {
            use crate::scenario::effect_text::{
                EE_SCENARIO_WY_MSG_ADD, EE_SCENARIO_WY_MSG_FREE, EE_SCENARIO_WY_MSG_NEW,
            };
            let message = core::ptr::with_exposed_provenance_mut::<EESMDialogMessage>(a[0] as usize);
            match op {
                EE_SCENARIO_WY_MSG_NEW => return Box::into_raw(Box::new(EESMDialogMessage::new())) as usize as i64,
                EE_SCENARIO_WY_MSG_ADD => {
                    // `gWorld.mScenarioManager->mMessages.push_back(*message)`
                    // SAFETY: the effect's live message
                    messages_of(en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0)).push_copy(unsafe { &*message });
                    return 0;
                }
                EE_SCENARIO_WY_MSG_FREE => {
                    // SAFETY: the message MSG_NEW made, freed once
                    unsafe { elements::ee_scenario_message_free(message) };
                    return 0;
                }
                _ => {}
            }
        }
        {
            use crate::scenario::ca_compose::{
                EE_SCENARIO_WK_EFFECT_ADD, EE_SCENARIO_WK_EFFECT_FREE, EE_SCENARIO_WK_EFFECT_NEW,
            };
            use crate::scenario::read_compose::EE_SCENARIO_RX_EFFECT_COPY;
            let effect = core::ptr::with_exposed_provenance_mut::<EESMEffect>(a[0] as usize);
            match op {
                EE_SCENARIO_WK_EFFECT_NEW => return EESMEffect::boxed() as usize as i64,
                EE_SCENARIO_WK_EFFECT_ADD => {
                    let m = en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0);
                    ee_scenario_en_round(m, EE_SCENARIO_MN_ADD_PENDING, effect.cast(), 0, 0);
                    return 0;
                }
                EE_SCENARIO_WK_EFFECT_FREE => {
                    // SAFETY: the effect WK_EFFECT_NEW made, freed once
                    unsafe { elements::ee_scenario_effect_free(effect) };
                    return 0;
                }
                EE_SCENARIO_RX_EFFECT_COPY => {
                    // `effect->Copy(*context->mEffect)`
                    // SAFETY: the world call's context (a host context first) and its live effects
                    unsafe { EESMEffect::copy(effect, (*ctx.cast::<EeScenarioHostContext>()).effect.cast()) };
                    return 0;
                }
                _ => {}
            }
        }
        {
            use crate::scenario::read_compose::*;
            let obj_ptr = core::ptr::with_exposed_provenance_mut(a[0] as usize);
            match op {
                EE_SCENARIO_RX_OBJECT_UNIT_COUNT => return with_object(obj_ptr, |o| o.mUnits.len() as i64),
                EE_SCENARIO_RX_OBJECT_UNIT_AT => {
                    return with_object(obj_ptr, |o| o.mUnits.as_slice()[a[1] as usize] as i64)
                }
                EE_SCENARIO_RX_OBJECT_ATTRIBUTE => return with_object(obj_ptr, |o| o.mFields.mAttribute as i64),
                EE_SCENARIO_RX_OBJECT_ATTRIBUTE_PERCENT => {
                    return with_object(obj_ptr, |o| o.mFields.mIsAttributePercent as i64)
                }
                _ => {}
            }
            // the manager's elements by index and id (its lists are Rust's), their evaluations, and GetUnits' list
            // (the original's local: Rust's since scenario/RTS round 5)
            let m = || en_ptr(EE_SCENARIO_EN_MANAGER, std::ptr::null_mut(), 0);
            let at = |list: u32| manager_lists(m()).list(list).get(a[0] as u32 as usize).map_or(0, |&e| e as i64);
            let find = |list: u32| ee_scenario_en_list(m(), EE_SCENARIO_LS_FIND, list, a[0] as i32 as i64, 0, null());
            match op {
                EE_SCENARIO_RX_OBJECT => return at(lists::EE_SCENARIO_LIST_OBJECTS),
                EE_SCENARIO_RX_TRIGGER => return at(lists::EE_SCENARIO_LIST_TRIGGERS),
                EE_SCENARIO_RX_CONDITION => return at(lists::EE_SCENARIO_LIST_CONDITIONS),
                EE_SCENARIO_RX_FIND_OBJECT => return find(lists::EE_SCENARIO_LIST_OBJECTS),
                EE_SCENARIO_RX_FIND_CONDITION => return find(lists::EE_SCENARIO_LIST_CONDITIONS),
                EE_SCENARIO_RX_OBJECT_EVALUATE => {
                    return ee_scenario_en_object_evaluate(core::ptr::with_exposed_provenance_mut(a[0] as usize), false)
                        as i64
                }
                EE_SCENARIO_RX_CONDITION_EVALUATE => {
                    return ee_scenario_en_condition_evaluate(core::ptr::with_exposed_provenance_mut(a[0] as usize))
                        as i64
                }
                EE_SCENARIO_RX_OBJECT_UNIT_ATTRIBUTE => {
                    return ee_scenario_en_unit_attribute(
                        a[1] as u32,
                        a[2] != 0,
                        core::ptr::with_exposed_provenance_mut(a[3] as usize),
                    ) as i64
                }
                EE_SCENARIO_RX_OBJECT_GET_UNITS => {
                    let units = with_object(obj_ptr, |o| o.mUnits.as_slice().to_vec());
                    READ_IDS.with(|ids| *ids.borrow_mut() = units);
                    return 0;
                }
                EE_SCENARIO_RX_IDS_CLEAR => {
                    READ_IDS.with(|ids| ids.borrow_mut().clear());
                    return 0;
                }
                EE_SCENARIO_RX_IDS_COUNT => return READ_IDS.with(|ids| ids.borrow().len() as i64),
                EE_SCENARIO_RX_IDS_AT => return READ_IDS.with(|ids| ids.borrow()[a[0] as usize] as i64),
                _ => {}
            }
        }
        // the reads the world views answer (world_views.rs)
        // SAFETY: the host table's contract: six arguments, `ctx` the operation's live context
        if let Some(value) = unsafe { crate::scenario::world_views::answer(ctx, op, &*args.cast::<[i64; 6]>(), &Look) }
        {
            return value;
        }
        // the statements on records and Rust exports (host_native.rs)
        let unit = |id: i64| en(EE_SCENARIO_EN_UNIT_BY_ID, std::ptr::null_mut(), id, 0) as u64;
        let manager = || en_ptr(EE_SCENARIO_EN_MANAGER, std::ptr::null_mut(), 0);
        // SAFETY: the host table's contract, as the world views'
        if let Some(value) = unsafe { crate::scenario::host_native::world(ctx, op, a, &unit, &manager) } {
            return value;
        }
        let f = match route(op) {
            R::ChangeUnit => crate::host::game().ee_scenariocpp_world_cu,
            R::Class => crate::host::game().ee_scenariocpp_world_class,
            R::Read => crate::host::game().ee_scenariocpp_world_read,
            R::Text => crate::host::game().ee_scenariocpp_world_y,
            R::Object => crate::host::game().ee_scenariocpp_world_object,
            R::Create => crate::host::game().ee_scenariocpp_world_create,
            R::Atom => crate::host::game().ee_scenariocpp_world_atom,
            R::Run => crate::host::game().ee_scenariocpp_host_world,
        };
        // SAFETY: the host table's contract, passed through to the host that answers `op`
        unsafe { f(ctx, op, args) }
    }

    /// The world views' lookups through the C++ host: `gWorld.GetUnit(id)`, an effect's record.
    struct Look;
    impl crate::scenario::world_views::Lookups for Look {
        fn unit(&self, id: i64) -> u64 {
            en(EE_SCENARIO_EN_UNIT_BY_ID, std::ptr::null_mut(), id, 0) as u64
        }
        fn effect(&self, effect: *mut c_void) -> *const EeScenarioEffectFields {
            en_ptr(EE_SCENARIO_EN_EFFECT_FIELDS, effect, 0).cast()
        }
        fn fields(&self, op: u32, element: *mut c_void) -> *const c_void {
            en_ptr(op, element, 0)
        }
        fn area(&self, index: i64) -> *const EeScenarioAreaFields {
            en_ptr(EE_SCENARIO_EN_AREA_FIELDS, en_ptr(EE_SCENARIO_EN_AREA_AT, std::ptr::null_mut(), index), 0).cast()
        }
        fn object(&self, index: i64) -> *const EeScenarioObjectFields {
            // SAFETY: the host's object lookup (it reads the manager's list)
            unsafe { (crate::host::game().ee_scenariocpp_host_object)(std::ptr::null_mut(), index as i32) }
        }
        fn trigger(&self, index: i64) -> *const EeScenarioTriggerFields {
            // `gWorld.mScenarioManager->GetTrigger((unsigned long)index)` (the lists are Rust's)
            let m = en_ptr(EE_SCENARIO_EN_MANAGER, std::ptr::null_mut(), 0);
            let t =
                manager_lists(m).list(lists::EE_SCENARIO_LIST_TRIGGERS).get(index as u32 as usize).map_or(0, |&e| e);
            en_ptr(EE_SCENARIO_EN_TRIGGER_FIELDS, core::ptr::with_exposed_provenance_mut(t), 0).cast()
        }
        fn change_unit(
            &self,
            attribute: u32,
            percent: bool,
            unit: u64,
            minimum: i32,
            maximum: u32,
            random: bool,
            mode: i32,
        ) {
            ee_scenario_en_change_unit(
                attribute,
                percent,
                core::ptr::with_exposed_provenance_mut(unit as usize),
                minimum,
                maximum,
                random,
                mode,
            );
        }
        fn area_center(&self, index: i64) -> i64 {
            let mut tile: [i32; 2] = [0; 2];
            // SAFETY: the manager's area `index` (the operation's), its centre into `tile`
            unsafe {
                ee_scenario_en_area_center_tile(
                    en_ptr(EE_SCENARIO_EN_AREA_AT, std::ptr::null_mut(), index),
                    tile.as_mut_ptr(),
                )
            };
            crate::scenario::world_route::ee_scenario_pack_xy(tile[0], tile[1])
        }
    }

    /// The record `EE_SCENARIO_EN_*_FIELDS` operation `op` names of the element `element` (sm_capture_game.rs, the
    /// editor's object screen).
    pub fn element_record(op: u32, element: u64) -> u64 {
        en(op, core::ptr::with_exposed_provenance_mut(element as usize), 0, 0) as u64
    }

    /// `gWorld.GetUnit((unsigned long)id)`'s handle (sm_capture_game.rs).
    pub(crate) fn unit_by_id(id: i64) -> u64 {
        en(EE_SCENARIO_EN_UNIT_BY_ID, std::ptr::null_mut(), id, 0) as u64
    }

    /// A round operation: a dialog message's record, the world views' answer (world_views.rs round), else the C++
    /// host's.
    unsafe extern "C" fn round_op(ctx: *mut c_void, op: u32, a: i64, b: i64, time: f32) -> i64 {
        use crate::scenario::cinematic::{EE_SCENARIO_ROUND_MESSAGE_SCROLL, EE_SCENARIO_ROUND_MESSAGE_UNIT};
        use crate::scenario::round::EE_SCENARIO_ROUND_MESSAGE_CINEMATIC;
        {
            use crate::scenario::cinematic::{EE_SCENARIO_ROUND_MEDIA_CLEAR, EE_SCENARIO_ROUND_MEDIA_COUNT};
            use crate::scenario::manager_compose::{EE_SCENARIO_ROUND_EFFECT_COPY, EE_SCENARIO_ROUND_EFFECT_NEW};
            use crate::scenario::round::EE_SCENARIO_ROUND_CLEAR_CHAT;
            match op {
                EE_SCENARIO_ROUND_CLEAR_CHAT => {
                    // SAFETY: the manager's live string
                    unsafe { ee_base::ustring::ee_uwstring_clear(data_of(ctx).mLastChatText.rec) };
                    return 0;
                }
                EE_SCENARIO_ROUND_MEDIA_COUNT => return data_of(ctx).mUnitClassMedia.len() as i64,
                EE_SCENARIO_ROUND_MEDIA_CLEAR => {
                    data_of(ctx).mUnitClassMedia.clear();
                    return 0;
                }
                EE_SCENARIO_ROUND_EFFECT_NEW => return EESMEffect::boxed() as usize as i64,
                EE_SCENARIO_ROUND_EFFECT_COPY => {
                    // SAFETY: the round's two live effects
                    unsafe {
                        EESMEffect::copy(
                            core::ptr::with_exposed_provenance_mut(a as usize),
                            core::ptr::with_exposed_provenance(b as usize),
                        )
                    };
                    return 0;
                }
                _ => {}
            }
        }
        if let Some(v) = round_list_op(ctx, op, a, b, time)
            .or_else(|| record_round_op(ctx, op))
            .or_else(|| message_round_op(ctx, op, a))
        {
            return v;
        }
        if matches!(
            op,
            EE_SCENARIO_ROUND_MESSAGE_CINEMATIC | EE_SCENARIO_ROUND_MESSAGE_SCROLL | EE_SCENARIO_ROUND_MESSAGE_UNIT
        ) {
            let m = messages_of(ctx).as_mut_slice()[a as usize].mFields;
            return match op {
                EE_SCENARIO_ROUND_MESSAGE_CINEMATIC => m.mIsCinematic as i64,
                EE_SCENARIO_ROUND_MESSAGE_SCROLL => m.mScrollSpeed as i64,
                // gWorld.GetUnit(mUnitID) != NULL
                _ => (unit_by_id(m.mUnitID as i64) != 0) as i64,
            };
        }
        // SAFETY: the round host's contract, passed through
        unsafe {
            crate::scenario::world_views::round(op, a)
                .or_else(|| crate::scenario::host_native::round(ctx, op, a, b))
                .unwrap_or_else(|| (crate::host::game().ee_scenariocpp_round_op)(ctx, op, a, b, time))
        }
    }

    /// A host write: a computer player's difficulty is stored in its record (`EeCpFields`), the player record's
    /// members written in place (player.rs `EE_SCENARIO_WRITE_*`), the rest the C++'s.
    unsafe extern "C" fn write(ctx: *mut c_void, op: u32, player: i32, b: i64, c: i64, d: i64) {
        use crate::scenario::player::EE_SCENARIO_WRITE_DIFFICULTY;
        use crate::world::view::{WorldRead, WorldView};
        if op == EE_SCENARIO_WRITE_DIFFICULTY {
            // SAFETY: the world's player `player` (`gWorld.mPlayers[player]->mComputerPlayer`, as the C++ wrote it)
            unsafe {
                let t = WorldRead::begin();
                let pl = usize::try_from(player).ok().and_then(|i| WorldView::global(&t)?.player(i));
                let pl = pl.map_or(0, |pl| pl.handle() as usize);
                let cp = (*crate::world::player_fields::objects_of(pl as u64)).mComputerPlayer as usize;
                let f = crate::cp::fields::fields_of(cp as u64);
                (*f).mDifficulty = b as i32 as u32;
            }
            return;
        }
        if crate::scenario::player::write_in_place(op, player, b, c) {
            return;
        }
        // SAFETY: the host table's contract (host_native.rs)
        if unsafe { crate::scenario::host_native::write(ctx, op, player, b, c, d) } {
            return;
        }
        if (objeval::EE_SCENARIO_WRITE_OBJ_CLEAR..=objeval::EE_SCENARIO_WRITE_OBJ_TRUNCATE).contains(&op) {
            // SAFETY: the host context's object (objeval.rs: the object an evaluation changes)
            object_write(ctx, unsafe { (*ctx.cast::<EeScenarioHostContext>()).object }, op, b);
            return;
        }
        // SAFETY: the host table's contract, passed through
        unsafe { (crate::host::game().ee_scenariocpp_host_write)(ctx, op, player, b, c, d) }
    }

    /// Evaluate's change `op` (objeval.rs `EE_SCENARIO_WRITE_OBJ_*`) of the object `o`'s unit list (`ctx` the host
    /// context: the shuffle's random draws).
    fn object_write(ctx: *mut c_void, o: *mut c_void, op: u32, b: i64) {
        use crate::scenario::objeval::*;
        if op == EE_SCENARIO_WRITE_OBJ_COPY_PARENT {
            let parent = manager_list(en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0), lists::EE_SCENARIO_LIST_OBJECTS)
                .get(b as usize)
                .map_or(Vec::new(), |&p| {
                    with_object(core::ptr::with_exposed_provenance_mut(p), |obj| obj.mUnits.as_slice().to_vec())
                });
            with_object(o, |obj| obj.mUnits.assign(&parent));
            return;
        }
        with_object(o, |obj| {
            let units = &mut obj.mUnits;
            match op {
                EE_SCENARIO_WRITE_OBJ_CLEAR => units.clear(),
                EE_SCENARIO_WRITE_OBJ_ERASE => units.remove(b as usize),
                EE_SCENARIO_WRITE_OBJ_PUSH => units.push(b as u32 as u32),
                EE_SCENARIO_WRITE_OBJ_SHUFFLE => {
                    let mut h = table(ctx);
                    crate::scenario::condition::shuffle(&mut h, units.as_mut_slice());
                }
                _ => units.with(|v| v.truncate(b as usize)),
            }
        });
    }

    /// The object reads of the record (objeval.rs, placement.rs): a unit count and id of the context's object or of
    /// the manager's object `a`; else None.
    fn object_read(ctx: *mut c_void, op: u32, a: i32, b: i32) -> Option<i64> {
        use crate::scenario::objeval::{EE_SCENARIO_READ_OBJ_UNIT_AT, EE_SCENARIO_READ_OBJ_UNIT_COUNT};
        use crate::scenario::placement::{EE_SCENARIO_READ_OBJECT_UNIT_AT, EE_SCENARIO_READ_OBJECT_UNIT_COUNT};
        let indexed = |i: i32| {
            let m = en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0);
            core::ptr::with_exposed_provenance_mut(manager_lists(m).list(lists::EE_SCENARIO_LIST_OBJECTS)[i as usize])
        };
        // SAFETY: the host context record (`host`)
        let context = || unsafe { (*ctx.cast::<EeScenarioHostContext>()).object };
        Some(match op {
            EE_SCENARIO_READ_OBJ_UNIT_COUNT => with_object(context(), |o| o.mUnits.len() as i64),
            EE_SCENARIO_READ_OBJ_UNIT_AT => with_object(context(), |o| o.mUnits.as_slice()[a as usize] as u32 as i64),
            EE_SCENARIO_READ_OBJECT_UNIT_COUNT => with_object(indexed(a), |o| o.mUnits.len() as i64),
            EE_SCENARIO_READ_OBJECT_UNIT_AT => {
                with_object(indexed(a), |o| o.mUnits.as_slice()[b as usize] as u32 as i64)
            }
            _ => return None,
        })
    }

    /// A host read: the tech tree's are Rust's (tech_native.rs), the world's population limit its record's, the
    /// rest the C++'s.
    unsafe extern "C" fn read(ctx: *mut c_void, op: u32, a: i32, b: i32, c: i32, d: i32) -> i64 {
        if let Some(v) = crate::scenario::tech_native::read(op, a).or_else(|| object_read(ctx, op, a, b)) {
            return v;
        }
        if op == crate::scenario::host::EE_SCENARIO_READ_CAPTURE_SEED {
            // the capture's seed (-1 outside a capture)
            return if active() { seed() as i64 } else { -1 };
        }
        // the statements on records and Rust exports (host_native.rs)
        let manager = || en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0);
        // SAFETY: the host table's contract
        if let Some(v) = unsafe { crate::scenario::host_native::read(ctx, op, a, b, c, d, &unit_by_id, &manager) } {
            return v;
        }
        if op == crate::scenario::host::EE_SCENARIO_READ_WORLD_POPULATION_LIMIT {
            // SAFETY: the world the scenario runs in, read in place
            let t = unsafe { crate::world::view::WorldRead::begin() };
            if let Some(w) = crate::world::view::WorldView::global(&t) {
                return w.player_population_limit();
            }
        }
        // SAFETY: the host table's contract
        unsafe { (crate::host::game().ee_scenariocpp_host_read)(ctx, op, a, b, c, d) }
    }

    /// A text host op: the player count is the world's record's (`gWorld.mNumPlayers`), the rest the C++'s.
    unsafe extern "C" fn text_op(
        ctx: *mut c_void,
        op: u32,
        slot: u32,
        value: i32,
        element: *mut c_void,
        text: *const c_char,
        text2: *const c_char,
    ) -> *mut c_void {
        let get = op == text::EE_SCENARIO_TEXT_OP_GET;
        if slot == text::EE_SCENARIO_TEXT_CHAT && (get || op == text::EE_SCENARIO_TEXT_OP_SET) {
            // a condition's chat text, the record's
            // SAFETY: the text host's contract: `element` a live condition, `text` a C string for a set
            unsafe {
                let chat = &mut elements::of::<EESMCondition>(element).mChatText;
                if get {
                    return chat.string().cast();
                }
                ee_uwstring_assign_text(chat.rec, text);
            }
            return std::ptr::null_mut();
        }
        if get || op == text::EE_SCENARIO_TEXT_OP_SET {
            // an effect's description, message or new name, the record's
            // SAFETY: the text host's contract: `element` a live effect, `text` a C string for a set
            unsafe {
                let e = elements::of::<EESMEffect>(element);
                let s = match slot {
                    text::EE_SCENARIO_TEXT_MESSAGE => &mut e.mMessage,
                    text::EE_SCENARIO_TEXT_NEW_NAME => &mut e.mNewName,
                    _ => &mut e.mDescription,
                };
                if get {
                    return s.string().cast();
                }
                ee_uwstring_assign_text(s.rec, text);
            }
            return std::ptr::null_mut();
        }
        if op == text::EE_SCENARIO_TEXT_OP_CLEAR_ERRORS {
            // SAFETY: the text host's context record (the manager)
            data_of(unsafe { (*ctx.cast::<EeScenarioTextContext>()).manager }).mImportErrors.clear();
            return std::ptr::null_mut();
        }
        if op == text::EE_SCENARIO_TEXT_OP_PLAYERS {
            // SAFETY: the world the text is written from, read in place
            let t = unsafe { crate::world::view::WorldRead::begin() };
            return core::ptr::with_exposed_provenance_mut(
                crate::world::view::WorldView::global(&t).map_or(0, |w| w.num_players()) as usize,
            );
        }
        // SAFETY: the text host's contract, passed through
        unsafe { (crate::host::game().ee_scenariocpp_text_op)(ctx.cast(), op, slot, value, element, text, text2) }
    }

    /// The host table over the context `ctx` (it must outlive the calls).
    fn table(ctx: *mut c_void) -> EeScenarioHost {
        EeScenarioHost {
            ctx,
            read,
            players: (crate::host::game().ee_scenariocpp_host_players),
            write,
            tiles: (crate::host::game().ee_scenariocpp_host_tiles),
            world,
            object: (crate::host::game().ee_scenariocpp_host_object),
        }
    }

    /// The host table over `ctx` (it must outlive the calls).
    fn host(ctx: &mut EeScenarioHostContext) -> EeScenarioHost {
        table(core::ptr::from_mut(ctx).cast())
    }

    /// One effect run's call `op` (world_route.rs EE_SCENARIO_WORLD_RUN_*) on the run `run`, argument `a`.
    fn run_op(run: *mut c_void, op: u32, a: i64) -> i64 {
        let args = [a, 0, 0, 0, 0, 0];
        // the run's statements answered in Rust (host_native.rs: RUN_OBJECT) before the C++ host's
        if !run.is_null() {
            let unit = |id: i64| en(EE_SCENARIO_EN_UNIT_BY_ID, std::ptr::null_mut(), id, 0) as u64;
            let manager = || en_ptr(EE_SCENARIO_EN_MANAGER, std::ptr::null_mut(), 0);
            // SAFETY: `run` a live EESMEffectRun (its host context first), as the host table's calls
            if let Some(value) = unsafe { crate::scenario::host_native::world(run, op, &args, &unit, &manager) } {
                return value;
            }
        }
        // SAFETY: the run host's contract: `run` a live EESMEffectRun (null for RUN_NEW), six arguments
        unsafe { (crate::host::game().ee_scenariocpp_host_world)(run, op, args.as_ptr()) }
    }

    /// `f` over a new effect run of effect `e` (the C++'s EESMEffectRun, the original's locals) and its host table;
    /// the run is freed after.
    fn with_run(e: *mut c_void, f: impl FnOnce(&mut EeScenarioHost, *mut c_void)) {
        use crate::scenario::world_route::{EE_SCENARIO_WORLD_RUN_FREE, EE_SCENARIO_WORLD_RUN_NEW};
        let run = core::ptr::with_exposed_provenance_mut(
            run_op(null(), EE_SCENARIO_WORLD_RUN_NEW, e as usize as i64) as usize
        );
        let mut h = table(run);
        f(&mut h, run);
        run_op(run, EE_SCENARIO_WORLD_RUN_FREE, 0);
    }

    /// The strings of `object` the member op `strings` answers, slots 0..count.
    fn slots(strings: u32, object: *mut c_void, count: u32) -> Vec<*mut c_void> {
        (0..count).map(|k| en_ptr(strings, object, k as i64)).collect()
    }

    /// `f` over a stream table of `file`, the strings `slots` (each a `UWideString`'s address), the list, trigger and
    /// manager (null for none) and the version.
    #[allow(clippy::too_many_arguments)]
    fn with_stream<R>(
        file: *mut c_void,
        slots: Vec<*mut c_void>,
        list: *mut c_void,
        trigger: *mut c_void,
        manager: *mut c_void,
        major: u32,
        minor: u32,
        f: impl FnOnce(&mut EeScenarioStream) -> R,
    ) -> R {
        let mut ctx = EeScenarioStreamContext { file, strings: slots.as_ptr(), list, trigger, manager, major, minor };
        let mut table = EeScenarioStream { ctx: core::ptr::from_mut(&mut ctx).cast(), io: stream_io };
        f(&mut table)
    }

    /// [`with_stream`] with the stream callback `io`.
    #[allow(clippy::too_many_arguments)]
    fn with_stream_io<R>(
        file: *mut c_void,
        slots: Vec<*mut c_void>,
        list: *mut c_void,
        trigger: *mut c_void,
        manager: *mut c_void,
        major: u32,
        minor: u32,
        io: unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut c_void) -> i32,
        f: impl FnOnce(&mut EeScenarioStream) -> R,
    ) -> R {
        let mut ctx = EeScenarioStreamContext { file, strings: slots.as_ptr(), list, trigger, manager, major, minor };
        let mut table = EeScenarioStream { ctx: core::ptr::from_mut(&mut ctx).cast(), io };
        f(&mut table)
    }

    /// A stream operation whose id list is an object's or effect's Rust array (`EeScenarioObjectUnits`), else
    /// [`stream_io`]'s.
    unsafe extern "C" fn units_stream_io(ctx: *mut c_void, op: u32, slot: u32, index: u32, value: *mut c_void) -> i32 {
        use crate::scenario::stream::*;
        if (EE_SCENARIO_IO_LIST_CLEAR..=EE_SCENARIO_IO_LIST_AT).contains(&op) {
            // SAFETY: the stream's context record (with_stream_io) naming the object's units; `value` an id's word
            unsafe {
                let units = &mut *(*ctx.cast::<EeScenarioStreamContext>()).list.cast::<EeScenarioObjectUnits>();
                let v = value.cast::<u32>();
                match op {
                    EE_SCENARIO_IO_LIST_CLEAR => units.clear(),
                    EE_SCENARIO_IO_LIST_PUSH => units.push(*v),
                    EE_SCENARIO_IO_LIST_COUNT => *v = units.len() as u32,
                    _ => *v = units.as_slice()[index as usize],
                }
            }
            return 0;
        }
        // SAFETY: the stream host's contract, passed through
        unsafe { stream_io(ctx, op, slot, index, value) }
    }

    /// The list host over `manager` (`names` the name list out, null for none).
    fn with_lists<R>(manager: *mut c_void, names: *mut c_void, f: impl FnOnce(&EeScenarioListHost) -> R) -> R {
        let mut ctx = EeScenarioListContext { manager, names };
        let host = EeScenarioListHost {
            ctx: core::ptr::from_mut(&mut ctx).cast(),
            manager: en_ptr(EE_SCENARIO_EN_MANAGER_FIELDS, manager, 0).cast(),
            timed: en_ptr(EE_SCENARIO_EN_MANAGER_TIMED, manager, 0).cast(),
            op: list_op,
        };
        f(&host)
    }

    /// A list operation: an element's numbers are the element itself (no vtable: its record is its first base), the
    /// rest the C++'s.
    unsafe extern "C" fn list_op(
        ctx: *mut c_void,
        op: u32,
        list: u32,
        index: usize,
        element: *mut c_void,
        text: *const c_char,
    ) -> *mut c_void {
        use crate::scenario::lists::*;
        if op == EE_SCENARIO_LIST_OP_FIELDS {
            return element;
        }
        if op <= EE_SCENARIO_LIST_OP_PUSH {
            // SAFETY: the list host's context record (with_lists)
            let l = manager_lists(unsafe { (*ctx.cast::<EeScenarioListContext>()).manager }).list_mut(list);
            let e = element as usize;
            match op {
                EE_SCENARIO_LIST_OP_COUNT => return core::ptr::with_exposed_provenance_mut(l.len()),
                EE_SCENARIO_LIST_OP_AT => {
                    return l.get(index).map_or(std::ptr::null_mut(), |&e| core::ptr::with_exposed_provenance_mut(e))
                }
                EE_SCENARIO_LIST_OP_SET => l[index] = e,
                EE_SCENARIO_LIST_OP_INSERT => l.insert(index, e),
                EE_SCENARIO_LIST_OP_ERASE => drop(l.remove(index)),
                _ => l.push(e),
            }
            return std::ptr::null_mut();
        }
        if op == EE_SCENARIO_LIST_OP_OUT_NAME {
            // the name list out: a Rust-owned [`EeScenarioNames`]
            // SAFETY: the list host's context record (with_lists); `names` a live name list; `text` a C string
            unsafe {
                let names = (*ctx.cast::<EeScenarioListContext>()).names.cast::<EeScenarioNames>();
                (*names).push(std::ffi::CStr::from_ptr(text).to_bytes().to_vec());
            }
            return std::ptr::null_mut();
        }
        if op == EE_SCENARIO_LIST_OP_MEDIA_KEEP {
            // `mUnitClassMedia.push_back({player, class})`
            // SAFETY: the list host's context record (with_lists)
            let m = unsafe { (*ctx.cast::<EeScenarioListContext>()).manager };
            let media = crate::scenario::manager::EeScenarioUnitClassMedia {
                mPlayer: list as i32 as i32,
                mUnitClass: index as i32,
            };
            data_of(m).mUnitClassMedia.push(media);
            return std::ptr::null_mut();
        }
        if op == EE_SCENARIO_LIST_OP_ANCHOR {
            // `SetAnchor(U2DPoint<long>(list, index))` on the area
            ee_scenario_en_area_set_anchor(element, list as i32 as i32, index as isize as i32);
            return std::ptr::null_mut();
        }
        if (EE_SCENARIO_LIST_OP_CREATE..=EE_SCENARIO_LIST_OP_SET_ID).contains(&op) && elements::is_record(list) {
            // SAFETY: the list host's context record (with_lists); the element a live one of `list`
            unsafe {
                let m = (*ctx.cast::<EeScenarioListContext>()).manager;
                return record_list_op(m, op, list, index, element, text);
            }
        }
        // SAFETY: the list host's contract, passed through
        unsafe { (crate::host::game().ee_scenariocpp_list_op)(ctx, op, list, index, element, text) }
    }

    /// A list operation (`EE_SCENARIO_LIST_OP_CREATE` .. `_SET_ID`) on an element of a Rust record kind
    /// (elements.rs) of the manager `m`'s list `list`.
    ///
    /// # Safety
    /// `element` is NULL or a live element of `list` (as each op needs it), `text` a C string for `SET_NAME`.
    unsafe fn record_list_op(
        m: *mut c_void,
        op: u32,
        list: u32,
        index: usize,
        element: *mut c_void,
        text: *const c_char,
    ) -> *mut c_void {
        use crate::scenario::lists::*;
        // SAFETY: the caller's contract
        unsafe {
            match op {
                EE_SCENARIO_LIST_OP_CREATE => return elements::new(list),
                EE_SCENARIO_LIST_OP_COPY => record_copy(
                    list,
                    element,
                    core::ptr::with_exposed_provenance_mut(manager_lists(m).list(list)[index]),
                ),
                EE_SCENARIO_LIST_OP_DESTROY => elements::free(list, element),
                EE_SCENARIO_LIST_OP_NAME => return elements::name(list, element).string().cast(),
                EE_SCENARIO_LIST_OP_SET_NAME if list == EE_SCENARIO_LIST_OBJECTS => {
                    // `SetName` (it renames the object's conditions)
                    let mut name = EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new_text(text) };
                    ee_scenario_en_object_set_name(element, core::ptr::from_ref(&name).cast());
                    name.free();
                }
                EE_SCENARIO_LIST_OP_SET_NAME => ee_uwstring_assign_text(elements::name(list, element).rec, text),
                EE_SCENARIO_LIST_OP_ID => {
                    return core::ptr::with_exposed_provenance_mut(*elements::id(list, element) as usize)
                }
                _ => *elements::id(list, element) = index as u32,
            }
        }
        std::ptr::null_mut()
    }

    /// `to->Copy(*from)` of two elements of the Rust record kind `kind`.
    fn record_copy(kind: u32, to: *mut c_void, from: *mut c_void) {
        match kind {
            lists::EE_SCENARIO_LIST_AREAS => ee_scenario_en_area_copy(to, from),
            lists::EE_SCENARIO_LIST_OBJECTS => ee_scenario_en_object_copy(to, from),
            lists::EE_SCENARIO_LIST_TRIGGERS => {
                trigger_members::ee_scenario_trigger_member(
                    to,
                    trigger_members::EE_SCENARIO_TRM_COPY,
                    0,
                    from as usize as i64,
                    0,
                    0,
                );
            }
            // SAFETY: two live effects
            lists::EE_SCENARIO_LIST_EFFECTS | lists::EE_SCENARIO_LIST_PENDING => unsafe {
                EESMEffect::copy(to.cast(), from.cast())
            },
            _ => ee_scenario_en_condition_copy(to, from),
        }
    }

    /// `element->Load` (or `Save`) of an element of the Rust record kind `kind` on the stream context `ctx`'s file
    /// and version.
    fn record_io(kind: u32, element: *mut c_void, ctx: &EeScenarioStreamContext, save: bool) -> i32 {
        match kind {
            lists::EE_SCENARIO_LIST_AREAS => ee_scenario_en_area_io(element, ctx.file, save),
            lists::EE_SCENARIO_LIST_OBJECTS => ee_scenario_en_object_io(element, ctx.file, ctx.major, ctx.minor, save),
            lists::EE_SCENARIO_LIST_EFFECTS | lists::EE_SCENARIO_LIST_PENDING => {
                ee_scenario_en_effect_io(element, ctx.file, ctx.major, ctx.minor, save)
            }
            lists::EE_SCENARIO_LIST_TRIGGERS => ee_scenario_en_trigger_io(element, ctx.file, save),
            _ => ee_scenario_en_condition_io(element, ctx.file, save),
        }
    }

    /// A stream operation on the elements of the Rust record kinds (elements.rs) and on the strings, else None.
    ///
    /// # Safety
    /// `ctx` is the stream's context record (with_stream), `value` as the op names it.
    unsafe fn record_stream_io(ctx: *mut c_void, op: u32, slot: u32, index: u32, value: *mut c_void) -> Option<i32> {
        use crate::scenario::ids::EE_SCENARIO_SM_CONDITION_OBJECT;
        use crate::scenario::manager_compose::*;
        use crate::scenario::stream::*;
        use ee_base::ustring::{ee_uwstring_load_file, ee_uwstring_save_file, EeUWideStringObj};
        // SAFETY: the caller's contract
        let c = unsafe { &*ctx.cast::<EeScenarioStreamContext>() };
        // SAFETY: the caller's contract: the string slots are the element's `UWideString`s
        unsafe {
            match op {
                EE_SCENARIO_IO_LOAD_STRING | EE_SCENARIO_IO_SAVE_STRING => {
                    let s = (*(*c.strings.add(slot as usize)).cast::<EeUWideStringObj>()).rec;
                    return Some(if op == EE_SCENARIO_IO_LOAD_STRING {
                        ee_uwstring_load_file(s, c.file)
                    } else {
                        ee_uwstring_save_file(s, c.file)
                    } as i32);
                }
                EE_SCENARIO_IO_MESSAGES_COUNT => {
                    *value.cast::<u32>() = messages_of(c.manager).mCount as u32;
                    return Some(0);
                }
                EE_SCENARIO_IO_MESSAGES_RESIZE => {
                    messages_of(c.manager).resize(*value.cast::<u32>() as usize);
                    return Some(0);
                }
                EE_SCENARIO_IO_MESSAGE_LOAD | EE_SCENARIO_IO_MESSAGE_SAVE => {
                    let m = core::ptr::from_mut(&mut messages_of(c.manager).as_mut_slice()[index as usize]);
                    let save = op == EE_SCENARIO_IO_MESSAGE_SAVE;
                    return Some(ee_scenario_en_message_io(m.cast(), c.file, c.major, c.minor, save));
                }
                EE_SCENARIO_IO_TRIGGER => {
                    *value.cast::<*mut c_void>() = c.trigger;
                    return Some(0);
                }
                EE_SCENARIO_IO_CONDITION_OBJECT_ZERO => {
                    let f = &elements::of::<EESMCondition>(value).mFields;
                    return Some((f.mType == EE_SCENARIO_SM_CONDITION_OBJECT as u32 && f.mObjectIndex == 0) as i32);
                }
                _ => {}
            }
            if !elements::is_record(slot) {
                return None;
            }
            match op {
                EE_SCENARIO_IO_ELEMENT_NEW => *value.cast::<*mut c_void>() = elements::new(slot),
                EE_SCENARIO_IO_ELEMENT_READ => return Some(record_io(slot, value, c, false)),
                EE_SCENARIO_IO_ELEMENT_FREE => elements::free(slot, value),
                EE_SCENARIO_IO_ELEMENT_SAVE => {
                    let e = core::ptr::with_exposed_provenance_mut(manager_lists(c.manager).list(slot)[index as usize]);
                    return Some(record_io(slot, e, c, true));
                }
                _ => return None,
            }
        }
        Some(0)
    }

    /// `EE_SCENARIO_ROUND_DELETE_*` of a Rust record kind: every element of the manager `m`'s list freed, the list
    /// emptied; else None.
    fn record_round_op(m: *mut c_void, op: u32) -> Option<i64> {
        use crate::scenario::manager_compose::{EE_SCENARIO_ROUND_DELETE_PENDING, EE_SCENARIO_ROUND_DELETE_TRIGGERS};
        if !(EE_SCENARIO_ROUND_DELETE_TRIGGERS..=EE_SCENARIO_ROUND_DELETE_PENDING).contains(&op) {
            return None;
        }
        let kind = op - EE_SCENARIO_ROUND_DELETE_TRIGGERS;
        if !elements::is_record(kind) {
            return None;
        }
        for e in std::mem::take(manager_lists(m).list_mut(kind)) {
            // SAFETY: the list's own elements, each freed once
            unsafe { elements::free(kind, core::ptr::with_exposed_provenance_mut(e)) };
        }
        Some(0)
    }

    /// The capture's reads of the Rust record elements (sm_capture_game.rs), else None: an element's save into the
    /// memory file `a`, a condition's chat text.
    pub fn record_capture(op: u32, p: u64, a: i64, b: i64) -> Option<i64> {
        use crate::scenario::sm_capture::*;
        let e = core::ptr::with_exposed_provenance_mut(p as usize);
        Some(match op {
            EE_SCENARIO_CAP_SAVE_CONDITION => {
                ee_scenario_en_condition_io(e, core::ptr::with_exposed_provenance_mut(a as usize), true) as i64
            }
            EE_SCENARIO_CAP_SAVE_AREA => {
                ee_scenario_en_area_io(e, core::ptr::with_exposed_provenance_mut(a as usize), true) as i64
            }
            EE_SCENARIO_CAP_LAST_CHAT => data_of(e).mLastChatText.string() as i64,
            EE_SCENARIO_CAP_SAVE_TRIGGER => {
                ee_scenario_en_trigger_io(e, core::ptr::with_exposed_provenance_mut(a as usize), true) as i64
            }
            // SAFETY: the capture's live trigger
            EE_SCENARIO_CAP_TRIGGER_CONDITIONS => unsafe { elements::of::<EESMTrigger>(e).mConditions.len() as i64 },
            // SAFETY: as above
            EE_SCENARIO_CAP_TRIGGER_EFFECTS => unsafe { elements::of::<EESMTrigger>(e).mEffects.len() as i64 },
            EE_SCENARIO_CAP_SAVE_EFFECT => {
                let (major, minor) = ((b >> 32) as u32, b as u32 as u32);
                ee_scenario_en_effect_io(e, core::ptr::with_exposed_provenance_mut(a as usize), major, minor, true)
                    as i64
            }
            EE_SCENARIO_CAP_SAVE_OBJECT => {
                let (major, minor) = ((b >> 32) as u32, b as u32 as u32);
                ee_scenario_en_object_io(e, core::ptr::with_exposed_provenance_mut(a as usize), major, minor, true)
                    as i64
            }
            EE_SCENARIO_CAP_OBJECT_UNITS => with_object(e, |o| o.mUnits.len() as i64),
            EE_SCENARIO_CAP_OBJECT_UNIT => with_object(e, |o| o.mUnits.as_slice()[a as usize] as u32 as i64),
            // SAFETY: the capture's live condition
            EE_SCENARIO_CAP_CONDITION_CHAT => unsafe { elements::of::<EESMCondition>(e).mChatText.string() as i64 },
            _ => return None,
        })
    }

    /// The manager `m`'s strings and lists (a Rust record), borrowed until the next call back into the C++.
    pub fn data_of<'a>(m: *mut c_void) -> &'a mut EeScenarioManagerData {
        // SAFETY: the live manager's member
        unsafe { &mut *en_ptr(EE_SCENARIO_EN_MANAGER_DATA, m, 0).cast::<EeScenarioManagerData>() }
    }

    /// The manager `m`'s dialog messages (Rust's), borrowed until the next call back into the C++.
    pub fn messages_of<'a>(m: *mut c_void) -> &'a mut EeScenarioMessages {
        // SAFETY: the live manager's member
        unsafe { &mut *en_ptr(EE_SCENARIO_EN_MANAGER_MESSAGES, m, 0).cast::<EeScenarioMessages>() }
    }

    /// The round's operations on the manager `m`'s dialog messages, else None.
    fn message_round_op(m: *mut c_void, op: u32, a: i64) -> Option<i64> {
        use crate::scenario::cinematic::{EE_SCENARIO_ROUND_MESSAGE_ERASE, EE_SCENARIO_ROUND_MESSAGE_VOICED};
        use crate::scenario::round::{EE_SCENARIO_ROUND_MESSAGE_AT, EE_SCENARIO_ROUND_MESSAGE_COUNT};
        let list = messages_of(m);
        Some(match op {
            EE_SCENARIO_ROUND_MESSAGE_COUNT => list.mCount as i64,
            EE_SCENARIO_ROUND_MESSAGE_AT => {
                core::ptr::from_mut(&mut list.as_mut_slice()[a as usize].mFields) as usize as i64
            }
            EE_SCENARIO_ROUND_MESSAGE_ERASE => {
                list.erase(a as usize);
                0
            }
            EE_SCENARIO_ROUND_MESSAGE_VOICED => !list.as_mut_slice()[a as usize].mSound.bytes().is_empty() as i64,
            _ => return None,
        })
    }

    /// A round operation on the manager `m`'s element lists (Rust's), else None.
    fn round_list_op(m: *mut c_void, op: u32, a: i64, b: i64, time: f32) -> Option<i64> {
        use crate::scenario::cinematic::{
            EE_SCENARIO_ROUND_OBJECT_COUNT, EE_SCENARIO_ROUND_OBJECT_REPLACE, EE_SCENARIO_ROUND_PENDING_COUNT,
            EE_SCENARIO_ROUND_PENDING_EXECUTE, EE_SCENARIO_ROUND_PENDING_EXISTS, EE_SCENARIO_ROUND_TRIGGER_FIELDS,
        };
        use crate::scenario::lists::{
            EE_SCENARIO_LIST_EFFECTS, EE_SCENARIO_LIST_OBJECTS, EE_SCENARIO_LIST_PENDING, EE_SCENARIO_LIST_TRIGGERS,
        };
        use crate::scenario::manager_compose::{
            EE_SCENARIO_ROUND_EFFECTS, EE_SCENARIO_ROUND_EFFECT_AT, EE_SCENARIO_ROUND_PENDING_PUSH,
        };
        use crate::scenario::round::{
            EE_SCENARIO_ROUND_EFFECT_EXISTS, EE_SCENARIO_ROUND_EVALUATE_TRIGGER, EE_SCENARIO_ROUND_EXECUTE,
            EE_SCENARIO_ROUND_TRIGGER_COUNT,
        };
        let at = |list: u32| {
            manager_lists(m)
                .list(list)
                .get(a as usize)
                .map_or(std::ptr::null_mut(), |&e| core::ptr::with_exposed_provenance_mut(e))
        };
        let len = |list: u32| manager_lists(m).list(list).len() as i64;
        Some(match op {
            EE_SCENARIO_ROUND_TRIGGER_COUNT => len(EE_SCENARIO_LIST_TRIGGERS),
            EE_SCENARIO_ROUND_TRIGGER_FIELDS => at(EE_SCENARIO_LIST_TRIGGERS) as usize as i64,
            EE_SCENARIO_ROUND_EVALUATE_TRIGGER => {
                ee_scenario_en_trigger_evaluate(at(EE_SCENARIO_LIST_TRIGGERS), time);
                0
            }
            EE_SCENARIO_ROUND_EFFECTS => len(EE_SCENARIO_LIST_EFFECTS),
            EE_SCENARIO_ROUND_EFFECT_AT => at(EE_SCENARIO_LIST_EFFECTS) as usize as i64,
            EE_SCENARIO_ROUND_EFFECT_EXISTS => !at(EE_SCENARIO_LIST_EFFECTS).is_null() as i64,
            EE_SCENARIO_ROUND_EXECUTE => {
                ee_scenario_en_effect_execute(at(EE_SCENARIO_LIST_EFFECTS), b != 0);
                0
            }
            EE_SCENARIO_ROUND_PENDING_PUSH => {
                manager_lists(m).list_mut(EE_SCENARIO_LIST_PENDING).push(a as usize);
                0
            }
            EE_SCENARIO_ROUND_PENDING_COUNT => len(EE_SCENARIO_LIST_PENDING),
            EE_SCENARIO_ROUND_PENDING_EXISTS => !at(EE_SCENARIO_LIST_PENDING).is_null() as i64,
            EE_SCENARIO_ROUND_PENDING_EXECUTE => {
                ee_scenario_en_effect_execute(at(EE_SCENARIO_LIST_PENDING), false);
                0
            }
            EE_SCENARIO_ROUND_OBJECT_COUNT => len(EE_SCENARIO_LIST_OBJECTS),
            EE_SCENARIO_ROUND_OBJECT_REPLACE => {
                ee_scenario_en_object_replace_unit(at(EE_SCENARIO_LIST_OBJECTS), (b >> 32) as i32, b as i32 as i32);
                0
            }
            _ => return None,
        })
    }

    /// A stream operation: the manager's lists are Rust's (an element kept, a list's count), the rest the C++'s.
    unsafe extern "C" fn stream_io(ctx: *mut c_void, op: u32, slot: u32, index: u32, value: *mut c_void) -> i32 {
        use crate::scenario::manager_compose::EE_SCENARIO_IO_ELEMENT_KEEP;
        use crate::scenario::stream::EE_SCENARIO_IO_ELEMENT_COUNT;
        if op == EE_SCENARIO_IO_ELEMENT_KEEP || op == EE_SCENARIO_IO_ELEMENT_COUNT {
            // SAFETY: the stream's context record (with_stream) naming its manager
            let l = manager_lists(unsafe { (*ctx.cast::<EeScenarioStreamContext>()).manager }).list_mut(slot);
            if op == EE_SCENARIO_IO_ELEMENT_KEEP {
                l.push(value as usize);
            } else {
                // SAFETY: the count's out word
                unsafe { *value.cast::<u32>() = l.len() as u32 };
            }
            return 0;
        }
        // SAFETY: the stream host's contract
        if let Some(r) = unsafe { record_stream_io(ctx, op, slot, index, value) } {
            return r;
        }
        {
            use crate::scenario::stream::{EE_SCENARIO_IO_MEDIA, EE_SCENARIO_IO_MEDIA_SAVE};
            if op == EE_SCENARIO_IO_MEDIA || op == EE_SCENARIO_IO_MEDIA_SAVE {
                // the manager's media strings (a Rust record) over the stream's file
                // SAFETY: the stream's context record naming its manager and file
                let s = unsafe { &*ctx.cast::<EeScenarioStreamContext>() };
                let media = en_ptr(EE_SCENARIO_EN_MANAGER_MEDIA, s.manager, 0);
                return ee_scenario_en_media_io(media, s.file, op == EE_SCENARIO_IO_MEDIA_SAVE);
            }
        }
        // SAFETY: the stream host's contract, passed through
        unsafe { (crate::host::game().ee_scenariocpp_stream_io)(ctx.cast(), op, slot, index, value) }
    }

    /// The round host over `manager` (`EESMRoundHost`).
    fn round_host(manager: *mut c_void) -> EeScenarioRoundHost {
        EeScenarioRoundHost {
            ctx: manager,
            fields: en_ptr(EE_SCENARIO_EN_MANAGER_FIELDS, manager, 0).cast(),
            queue: en_ptr(EE_SCENARIO_EN_MANAGER_TIMED, manager, 0).cast(),
            op: round_op,
        }
    }

    fn null() -> *mut c_void {
        std::ptr::null_mut()
    }

    // SAFETY (every entry below): the C++ member passes its live `this` and its arguments as its own declaration
    // names them, on the thread that owns the object; no Rust reference lives across a call back into the C++.

    // --------------------------------------------------------------------------------------- the condition
    /// `EESMCondition::Evaluate` (with the SMCE record).
    pub fn ee_scenario_en_condition_evaluate(c: *mut c_void) -> bool {
        let mut run = || {
            let mut ctx = EeScenarioHostContext { condition: c, ..Default::default() };
            let mut h = host(&mut ctx);
            let fields = en_ptr(EE_SCENARIO_EN_CONDITION_FIELDS, c, 0).cast::<EeScenarioConditionFields>();
            // SAFETY: as above; `fields` is copied before the first read
            let cond = crate::scenario::condition::EeScenarioCondition::from(unsafe { &*fields });
            crate::scenario::condition::evaluate(&mut h, &cond)
        };
        captured(active(), &mut seed, &mut run, &mut |r, s| cap::ee_scenario_cap_condition(c, r, s))
    }

    /// `EESMCondition::Load` / `Save`.
    pub fn ee_scenario_en_condition_io(c: *mut c_void, file: *mut c_void, save: bool) -> i32 {
        // SAFETY: the C++ hands a live condition
        let record = unsafe { elements::of::<EESMCondition>(c) };
        let mut f = record.mFields;
        let r = with_stream(file, record.strings(), null(), null(), null(), 0, 0, |t| {
            if save {
                save::condition_save(t, &f)
            } else {
                save::condition_load(t, &mut f)
            }
        });
        if !save {
            record.mFields = f;
        }
        r
    }

    /// `EESMCondition::Copy`: the name, text and chat text, then every number.
    pub fn ee_scenario_en_condition_copy(c: *mut c_void, from: *mut c_void) {
        // SAFETY: two live conditions (a copy onto itself copies nothing: ee_uwstring_assign)
        unsafe {
            let (to, from) = (elements::of::<EESMCondition>(c), elements::of::<EESMCondition>(from));
            ee_uwstring_assign(to.mName.rec, from.mName.rec);
            ee_uwstring_assign(to.mText.rec, from.mText.rec);
            ee_uwstring_assign(to.mChatText.rec, from.mChatText.rec);
            to.mFields = from.mFields;
        }
    }

    // ------------------------------------------------------------------------------------------ the object
    /// Run `f` on the live object `o` (a Rust record, elements.rs).
    fn with_object<R>(o: *mut c_void, f: impl FnOnce(&mut EESMObject) -> R) -> R {
        // SAFETY: the object is live for the entry's call; the borrow ends before returning
        f(unsafe { elements::of::<EESMObject>(o) })
    }
    fn object_fields(o: *mut c_void) -> *mut EeScenarioObjectFields {
        with_object(o, |obj| core::ptr::from_mut(&mut obj.mFields))
    }

    /// `EESMObject::Evaluate` (with the SMOB record).
    pub fn ee_scenario_en_object_evaluate(o: *mut c_void, include_dead: bool) -> bool {
        let run = || {
            let mut ctx = EeScenarioHostContext { object: o, ..Default::default() };
            let mut t = crate::scenario::objeval::ObjectTable { host: host(&mut ctx), fields: object_fields(o) };
            crate::scenario::objeval::evaluate(&mut t, include_dead)
        };
        if !active() {
            return run();
        }
        let before = cap::ee_scenario_cap_object_begin(o);
        let r = run();
        // SAFETY: `before` lives through the call
        unsafe { cap::ee_scenario_cap_object_end(o, include_dead, r, &before) };
        r
    }

    /// `EESMObject::PickUnitType`.
    pub fn ee_scenario_en_object_pick_unit_type(o: *mut c_void) -> i32 {
        let mut ctx = EeScenarioHostContext::default();
        let mut h = host(&mut ctx);
        let filter = with_object(o, |obj| crate::scenario::object::EeScenarioObjectFilter::from(&obj.mFields));
        crate::scenario::object::pick_unit_type(&mut h, &filter) as i32
    }

    /// `EESMObject::GetUnitAttribute` (0 for no unit).
    pub fn ee_scenario_en_unit_attribute(attribute: u32, percent: bool, unit: *mut c_void) -> i32 {
        if unit.is_null() {
            return 0;
        }
        let mut ctx = EeScenarioHostContext { unit, ..Default::default() };
        let mut h = host(&mut ctx);
        crate::scenario::attribute::unit_attribute(&mut h, attribute as u32, percent) as i32
    }

    /// `EESMObject::FindPlacement` (with the SMFP record; a retry is the whole call again without the random try).
    pub fn ee_scenario_en_find_placement(
        o: *mut c_void,
        unit_type: u32,
        x: *mut f32,
        y: *mut f32,
        try_random: bool,
    ) -> bool {
        if !active() {
            return find_placement_uncaptured(o, unit_type, x, y, try_random);
        }
        let s = seed();
        let r = find_placement_uncaptured(o, unit_type, x, y, try_random);
        // SAFETY: the location's two floats are live
        let (px, py) = if r { unsafe { (*x, *y) } } else { (0.0, 0.0) };
        cap::ee_scenario_cap_placement(o, unit_type, try_random, r, px, py, s);
        r
    }

    fn find_placement_uncaptured(o: *mut c_void, unit_type: u32, x: *mut f32, y: *mut f32, random: bool) -> bool {
        let obj_fields = with_object(o, |obj| obj.mFields);
        let area = en_ptr(EE_SCENARIO_EN_AREA_AT, null(), obj_fields.mArea as i64);
        let record = (!area.is_null()).then(|| with_area_fields(area, |f| f.record()));
        let mut ctx = EeScenarioHostContext::default();
        let mut h = host(&mut ctx);
        // SAFETY: the location's two floats are live
        let mut location = unsafe { [*x, *y] };
        let result =
            placement::find_placement(&mut h, &obj_fields, record.as_ref(), unit_type as u32, random, &mut location);
        // SAFETY: as above
        unsafe {
            *x = location[0];
            *y = location[1];
        }
        if result == placement::EE_SCENARIO_PLACEMENT_RETRY {
            return ee_scenario_en_find_placement(o, unit_type, x, y, false);
        }
        result == placement::EE_SCENARIO_PLACEMENT_FOUND
    }

    /// `EESMObject::Load` / `Save` (the name, the unit ids).
    pub fn ee_scenario_en_object_io(o: *mut c_void, file: *mut c_void, major: u32, minor: u32, save: bool) -> i32 {
        let (units, mut f, strings) =
            with_object(o, |obj| (core::ptr::from_mut(&mut obj.mUnits).cast(), obj.mFields, obj.strings()));
        let r = with_stream_io(file, strings, units, null(), null(), 0, 0, units_stream_io, |t| {
            if save {
                save::object_save(t, &f, minor)
            } else {
                save::object_load(t, &mut f, major, minor)
            }
        });
        if !save {
            with_object(o, |obj| obj.mFields = f);
        }
        r
    }

    /// `EESMObject::ReplaceUnit`.
    pub fn ee_scenario_en_object_replace_unit(o: *mut c_void, old: i32, new: i32) {
        with_object(o, |obj| {
            let units = obj.mUnits.as_mut_slice();
            let count = units.len();
            let units = std::cell::RefCell::new(units);
            replace_ids(
                count,
                &mut |i| units.borrow()[i] as u64,
                &mut |i, v| units.borrow_mut()[i] = v as u32,
                old as u32 as u64,
                new as u32 as u64,
            );
        });
    }

    /// `EESMObject::Copy`: the name, every number, the units when selected on the map.
    pub fn ee_scenario_en_object_copy(o: *mut c_void, from: *mut c_void) {
        if o == from {
            return;
        }
        let (src_name, src_fields, src_units) = with_object(from, |src| {
            let units = src.mFields.mIsSelectOnMap.then(|| src.mUnits.as_slice().to_vec());
            (src.mName.rec, src.mFields, units)
        });
        with_object(o, |to| {
            // SAFETY: two distinct live objects' names
            unsafe { ee_uwstring_assign(to.mName.rec, src_name) };
            to.mFields = src_fields;
            if let Some(units) = src_units {
                to.mUnits.assign(&units);
            }
        });
    }

    /// `EESMObject::SetName` (the manager renames the conditions that use the object).
    pub fn ee_scenario_en_object_set_name(o: *mut c_void, name: *const c_void) {
        // SAFETY: the C++ hands a live `UWideString`
        with_object(o, |obj| unsafe { ee_uwstring_assign(obj.mName.rec, (*name.cast::<EeUWideStringObj>()).rec) });
        let manager = en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0);
        if !manager.is_null() {
            ee_scenario_en_list(manager, EE_SCENARIO_LS_OBJECT_CHANGED, 0, 0, 0, o);
        }
    }

    /// `EESMObject::SetParent` (the manager breaks a cycle).
    pub fn ee_scenario_en_object_set_parent(o: *mut c_void, parent: i32) {
        // SAFETY: the object's record is live
        unsafe { (*object_fields(o)).mParent = parent as u32 };
        let manager = en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0);
        if !manager.is_null() {
            ee_scenario_en_list(manager, EE_SCENARIO_LS_OBJECT_CHANGED, 0, 1, parent as i64, o);
        }
    }

    /// `EEChangeUnit` (with the SMCU record: the unit read again by id after, as a kill may free it).
    pub fn ee_scenario_en_change_unit(
        attribute: u32,
        percent: bool,
        unit: *mut c_void,
        minimum: i32,
        maximum: u32,
        random: bool,
        mode: i32,
    ) {
        let s = if active() { seed() } else { 0 };
        let id: i32 = if unit.is_null() { -1 } else { en(EE_SCENARIO_EN_UNIT_ID, unit, 0, 0) as i32 };
        {
            let mut ctx = EeScenarioHostContext { unit, ..Default::default() };
            let mut h = host(&mut ctx);
            crate::scenario::unit_change::change_unit(&mut h, attribute, percent, minimum, maximum, random, mode);
        }
        if active() {
            let args: [i32; 7] = [attribute as i32, percent as i32, id, minimum, maximum as i32, random as i32, mode];
            let after = if id >= 0 { en_ptr(EE_SCENARIO_EN_UNIT_BY_ID, null(), id as u32 as i64) } else { null() };
            // SAFETY: `args` lives through the call
            unsafe { cap::ee_scenario_cap_unit_change(0, args.as_ptr(), after, null(), null(), s, save_version()) };
        }
    }

    // ----------------------------------------------------------------------------------------- the trigger
    /// `EESMTrigger::Evaluate` (with the SMTE record).
    pub fn ee_scenario_en_trigger_evaluate(t: *mut c_void, time: f32) {
        let run = || {
            let mut ctx = EeScenarioHostContext::default();
            let h = host(&mut ctx);
            // SAFETY: as above
            unsafe { trigger_members::ee_scenario_trigger_evaluate_member(&h, t, time) };
        };
        if !active() {
            run();
            return;
        }
        let before = cap::ee_scenario_cap_trigger_before(t);
        let s = seed();
        run();
        // SAFETY: `before` lives through the call
        unsafe { cap::ee_scenario_cap_trigger(t, &before, time, s) };
    }

    /// `EESMTrigger::Load` / `Save` (the name, the text, the entries through the trigger).
    pub fn ee_scenario_en_trigger_io(t: *mut c_void, file: *mut c_void, save: bool) -> i32 {
        // SAFETY: the caller's live trigger
        let trigger = unsafe { elements::of::<EESMTrigger>(t) };
        let mut f = trigger.mFields;
        let r = with_stream(file, trigger.strings(), null(), t, null(), 0, 0, |s| {
            if save {
                save::trigger_save(s, &f)
            } else {
                save::trigger_load(s, &mut f)
            }
        });
        if !save {
            trigger.mFields = f;
        }
        r
    }

    // ------------------------------------------------------------------------------------------ the effect
    fn effect_fields(e: *mut c_void) -> *mut EeScenarioEffectFields {
        en_ptr(EE_SCENARIO_EN_EFFECT_FIELDS, e, 0).cast()
    }

    /// `EESMEffect::SetPlayerAttribute` (with the SMPA record).
    pub fn ee_scenario_en_effect_set_player_attribute(
        e: *mut c_void,
        player: i32,
        attribute: u32,
        mode: i32,
        amount: i32,
    ) {
        let mut run = || {
            let mut ctx = EeScenarioHostContext { effect: e, ..Default::default() };
            let mut h = host(&mut ctx);
            crate::scenario::player::set_player_attribute(&mut h, player, attribute, mode, amount);
        };
        captured(active(), &mut seed, &mut run, &mut |(), s| {
            cap::ee_scenario_cap_player_attribute(player, attribute, mode, amount, s, save_version())
        });
    }

    /// `EESMEffect::Execute` (with the SMEX record; the run's context the C++'s EESMEffectRun).
    pub fn ee_scenario_en_effect_execute(e: *mut c_void, cinematic: bool) {
        let mut run = || {
            // SAFETY: the effect's numbers are copied before the first call
            let fields = unsafe { *en_ptr(EE_SCENARIO_EN_EFFECT_FIELDS, e, 0).cast::<EeScenarioEffectFields>() };
            with_run(e, |h, _| crate::scenario::effect::execute(h, &fields, cinematic));
        };
        captured(active(), &mut seed, &mut run, &mut |(), s| {
            cap::ee_scenario_cap_effect(e, cinematic, s, save_version())
        });
    }

    /// `EESMEffect::CreateUnits`: on its own effect run, the effect's object (none: nothing); create.rs's units, which
    /// become the object's units when it made any.
    pub fn ee_scenario_en_effect_create_units(e: *mut c_void) {
        use crate::scenario::world_route::{
            EE_SCENARIO_WORLD_RUN_CREATED, EE_SCENARIO_WORLD_RUN_OBJECT, EE_SCENARIO_WORLD_RUN_SET_UNITS,
        };
        with_run(e, |h, run| {
            let object: *mut c_void =
                core::ptr::with_exposed_provenance_mut(run_op(run, EE_SCENARIO_WORLD_RUN_OBJECT, 0) as usize);
            if object.is_null() {
                return;
            }
            // SAFETY: the effect's and the object's numbers are live for the call
            let index =
                unsafe { (*en_ptr(EE_SCENARIO_EN_EFFECT_FIELDS, e, 0).cast::<EeScenarioEffectFields>()).mObject };
            // SAFETY: the object's numbers are copied before the first read
            let fields = unsafe { *en_ptr(EE_SCENARIO_EN_OBJECT_FIELDS, object, 0).cast::<EeScenarioObjectFields>() };
            if crate::scenario::create::create_units(h, index as i32, &fields)
                && run_op(run, EE_SCENARIO_WORLD_RUN_CREATED, 0) > 0
            {
                run_op(run, EE_SCENARIO_WORLD_RUN_SET_UNITS, 0);
            }
        });
    }

    /// `EESMEffect::ExpandTokens` (with the SMTK record): `text` and `out` the C++ strings (they may be one).
    pub fn ee_scenario_en_effect_expand_tokens(e: *mut c_void, text: *mut c_void, out: *mut c_void) {
        let capture = active();
        let s = if capture { seed() } else { 0 };
        let input = core::ptr::with_exposed_provenance::<c_char>(en(EE_SCENARIO_EN_STRING_TEXT, text, 0, 0) as usize);
        // SAFETY: the string's text is live until the string changes; copied before that
        let kept = unsafe { std::ffi::CStr::from_ptr(input) }.to_owned();
        let mut ctx = EeScenarioHostContext { effect: e, ..Default::default() };
        let mut h = host(&mut ctx);
        let expanded = crate::scenario::tokens::expand_tokens(&mut h, kept.as_bytes());
        let result = std::ffi::CString::new(expanded).unwrap_or_default();
        en(EE_SCENARIO_EN_STRING_SET_TEXT, out, result.as_ptr() as usize as i64, 0);
        if capture {
            let done = core::ptr::with_exposed_provenance::<c_char>(en(EE_SCENARIO_EN_STRING_TEXT, out, 0, 0) as usize);
            // SAFETY: two live texts
            unsafe { cap::ee_scenario_cap_tokens(kept.as_ptr(), done, s) };
        }
    }

    /// `EESMEffect::Load` / `Save` (the eight strings, the object list: the record's).
    pub fn ee_scenario_en_effect_io(e: *mut c_void, file: *mut c_void, major: u32, minor: u32, save: bool) -> i32 {
        // SAFETY: the caller's live effect
        let effect = unsafe { elements::of::<EESMEffect>(e) };
        let objects = core::ptr::from_mut(&mut effect.mObjects).cast();
        let fields = effect_fields(e);
        // SAFETY: the effect's fields are live
        let mut f = unsafe { *fields };
        let r = with_stream_io(file, effect.strings(), objects, null(), null(), 0, 0, units_stream_io, |t| {
            if save {
                save::effect_save(t, &f, major, minor)
            } else {
                save::effect_load(t, &mut f, major, minor)
            }
        });
        if !save {
            // SAFETY: as above
            unsafe { *fields = f };
        }
        r
    }

    // ------------------------------------------------------------------------- the media strings, messages
    /// `EESMMediaStrings::Load` / `Save` (the seven strings).
    pub fn ee_scenario_en_media_io(m: *mut c_void, file: *mut c_void, save: bool) -> i32 {
        with_stream(file, slots(EE_SCENARIO_EN_MEDIA_STRING, m, 7), null(), null(), null(), 0, 0, |t| {
            save::strings(t, 7, save)
        })
    }

    /// `EESMDialogMessage::Load` / `Save`.
    pub fn ee_scenario_en_message_io(m: *mut c_void, file: *mut c_void, major: u32, minor: u32, save: bool) -> i32 {
        // SAFETY: the caller's live message
        let message = unsafe { elements::of::<EESMDialogMessage>(m) };
        let mut n = save::MessageNumbers {
            scroll_speed: message.mFields.mScrollSpeed,
            unit_type: message.mFields.mUnitType,
            duration: message.mFields.mDuration,
            unit_id: message.mFields.mUnitID,
            cinematic: message.mFields.mIsCinematic,
        };
        let r = with_stream(file, message.strings(), null(), null(), null(), 0, 0, |t| {
            save::message_io(t, &mut n, major, minor, save)
        });
        if !save {
            message.mFields.mScrollSpeed = n.scroll_speed;
            message.mFields.mUnitType = n.unit_type;
            message.mFields.mDuration = n.duration;
            message.mFields.mUnitID = n.unit_id;
            message.mFields.mIsCinematic = n.cinematic;
        }
        r
    }

    // ----------------------------------------------------------------------------------------- the manager
    /// `EEScenarioManager::Load` (with the SMSV record): `Reset`, then the manager's save.
    pub fn ee_scenario_en_manager_load(m: *mut c_void, file: *mut c_void, major: u32, minor: u32) -> i32 {
        // `Reset()`
        ee_scenario_en_manager(m, EE_SCENARIO_MN_RESET);
        let r = manager_io(m, file, major, minor, false);
        if active() {
            cap::ee_scenario_cap_saved(m, 0, r as i32, version(major, minor));
        }
        r as i32
    }

    /// `EEScenarioManager::Save`.
    pub fn ee_scenario_en_manager_save(m: *mut c_void, file: *mut c_void, major: u32, minor: u32) -> i32 {
        manager_io(m, file, major, minor, true) as i32
    }

    fn manager_io(m: *mut c_void, file: *mut c_void, major: u32, minor: u32, save: bool) -> i32 {
        let fields = en_ptr(EE_SCENARIO_EN_MANAGER_FIELDS, m, 0).cast::<EeScenarioManagerFields>();
        let timed = en_ptr(EE_SCENARIO_EN_MANAGER_TIMED, m, 0).cast::<EeScenarioTimedQueue>();
        let d = data_of(m);
        let strings =
            vec![core::ptr::from_mut(&mut d.mExportFileName).cast(), core::ptr::from_mut(&mut d.mLastChatText).cast()];
        // SAFETY: the manager's fields and timed queue are live
        let mut f = unsafe { *fields };
        let r = with_stream(file, strings, null(), null(), m, major, minor, |t| {
            if save {
                // SAFETY: the entries are copied before the first callback
                let entries = unsafe { &*timed }.entries.clone();
                crate::scenario::manager::save(t, &f, &entries, minor)
            } else {
                crate::scenario::manager::load(t, &mut f, minor, &mut |e| {
                    // SAFETY: the queue is live and untouched by callbacks; borrow ends with push
                    unsafe { &mut *timed }.entries.push(e)
                })
            }
        });
        if !save {
            // SAFETY: as above
            unsafe { *fields = f };
        }
        r
    }

    /// TEST ONLY: SMUP of manager `m` (`human` a human plays) with the save version.
    pub fn ee_scenario_en_cap_update(m: *const c_void, human: bool) {
        cap::ee_scenario_cap_update(m, human, save_version());
    }

    /// TEST ONLY: SMCU (`kind`, the 7 longs at `args`, the unit, player and upgrade, the seed) with the save version.
    ///
    /// # Safety
    /// `args` must hold 7 longs; the objects as `ee_scenario_cap_unit_change` takes them.
    pub unsafe fn ee_scenario_en_cap_unit_change(
        kind: i32,
        args: *const i32,
        unit: *const c_void,
        player: *const c_void,
        upgrade: *const c_void,
        seed: u32,
    ) {
        // SAFETY: the caller's contract
        unsafe { cap::ee_scenario_cap_unit_change(kind, args, unit, player, upgrade, seed, save_version()) };
    }

    /// The manager's methods over its round host (`EE_SCENARIO_MN_DESTROY` ..): `effect` the effect of the pending and
    /// timed ones, `a`, `b` their numbers.
    pub fn ee_scenario_en_round(m: *mut c_void, op: u32, effect: *const c_void, a: i32, b: i32) {
        use crate::scenario::manager_compose as mc;
        let h = round_host(m);
        match op {
            EE_SCENARIO_MN_DESTROY => mc::ee_scenario_manager_destroy(h),
            EE_SCENARIO_MN_END_CINEMATIC => cinematic::ee_scenario_end_cinematic(h),
            EE_SCENARIO_MN_EXIT_CINEMATIC => cinematic::ee_scenario_exit_cinematic(h),
            EE_SCENARIO_MN_START_CINEMATIC => cinematic::ee_scenario_start_cinematic(h),
            EE_SCENARIO_MN_APPLY_PENDING => cinematic::ee_scenario_apply_pending(h),
            EE_SCENARIO_MN_MOVE_CAMERA => mc::ee_scenario_move_camera_to_start(h),
            EE_SCENARIO_MN_ADD_PENDING => mc::ee_scenario_add_pending(h, effect),
            EE_SCENARIO_MN_SET_TIMED_HAS_RUN => mc::ee_scenario_set_timed_has_run(h, effect, a != 0),
            EE_SCENARIO_MN_REPLACE_UNIT => cinematic::ee_scenario_replace_unit(h, a, b),
            _ => {}
        }
    }

    /// `EEScenarioManager::Update`, `ShowDialogMessage`, `Prepare` (`EE_SCENARIO_MN_*`).
    pub fn ee_scenario_en_manager(m: *mut c_void, op: u32) {
        let mut h = round_host(m);
        match op {
            EE_SCENARIO_MN_UPDATE => crate::scenario::round::update(&mut h),
            EE_SCENARIO_MN_SHOW_DIALOG => crate::scenario::round::show_dialog(&mut h),
            EE_SCENARIO_MN_RESET => {
                // SAFETY: the manager's fields and timed queue are live
                unsafe { crate::scenario::manager::reset(&mut *h.fields, &mut *h.queue) };
                ee_scenario_en_list(m, EE_SCENARIO_LS_RESET, 0, 0, 0, null());
                en(EE_SCENARIO_EN_PENDING_CLEAR, m, 0, 0);
            }
            EE_SCENARIO_MN_PREPARE => {
                cinematic::ee_scenario_unload_media(h, true);
                with_lists(m, null(), |l| {
                    let mut ctx = EeScenarioHostContext::default();
                    let mut sh = host(&mut ctx);
                    lists::host_prepare_media(l, &mut sh);
                });
            }
            _ => {}
        }
    }

    /// `EESMMediaStrings::ListMediaFiles`: the sound and the map picture (not the movie) of the media strings `m`
    /// appended to `files` in lower case (`PlatMbsLwr`), each missing one's first name and a line feed appended to
    /// `error`; false when one is missing. `scenario` the scenario file's name (checked for its three parts).
    pub fn ee_scenario_en_media_files(
        m: *mut c_void,
        scenario: *mut c_void,
        files: *mut c_void,
        error: *mut c_void,
        prefix: bool,
    ) -> bool {
        let text = |s: *mut c_void| {
            let p = core::ptr::with_exposed_provenance::<c_char>(en(EE_SCENARIO_EN_STRING_TEXT, s, 0, 0) as usize);
            // SAFETY: a live string's text, copied at once
            unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned()
        };
        let none = ee_base::util::strings::resource_string(EE_SCENARIO_IDS_SE_MAP_NONE).unwrap_or("");
        let mut result = true;
        for kind in 1..3usize {
            // the sound file (string 4), the map file (string 6)
            let name = text(en_ptr(EE_SCENARIO_EN_MEDIA_STRING, m, if kind == 1 { 4 } else { 6 }));
            let campaign = if prefix {
                let p = core::ptr::with_exposed_provenance::<c_char>(
                    en(EE_SCENARIO_EN_CAMPAIGN_PREFIX, null(), 0, 0) as usize
                );
                // SAFETY: the prefix's live text
                Some(unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned())
            } else {
                None
            };
            let mut find = |path: &str| {
                let c = std::ffi::CString::new(path).unwrap_or_default();
                en(EE_SCENARIO_EN_DATA_FIND, null(), c.as_ptr() as usize as i64, 0) == 0
            };
            match media_file(&name, none, kind, campaign.as_deref(), &mut find) {
                Ok(Some(file)) => {
                    let mut bytes = std::ffi::CString::new(file).unwrap_or_default().into_bytes_with_nul();
                    // SAFETY: a NUL-terminated buffer
                    unsafe { ee_base::plat_core::string::PlatMbsLwr(bytes.as_mut_ptr()) };
                    en(EE_SCENARIO_EN_STRINGS_PUSH_TEXT, files, bytes.as_ptr() as usize as i64, 0);
                }
                Ok(None) => {}
                Err(first) => {
                    let parts = ee_base::ustring::tokenize(text(scenario).as_bytes(), b"/.\\").len();
                    if parts != 3 {
                        let file = c"C:\\EEX\\Empire Earth\\Scenario Manager\\EESMMediaStrings.cpp";
                        let what = c"theTokens.size() == 3";
                        en(EE_SCENARIO_EN_VERIFY, file.as_ptr().cast_mut().cast(), 182, what.as_ptr() as usize as i64);
                    }
                    let line = std::ffi::CString::new(first + "\n").unwrap_or_default();
                    en(EE_SCENARIO_EN_STRING_APPEND_TEXT, error, line.as_ptr() as usize as i64, 0);
                    result = false;
                }
            }
        }
        result
    }

    /// `EEScenarioManager::ExportText` (`export`) or `ImportTriggerText` (`kind`, `validate`) of the open `file`.
    pub fn ee_scenario_en_text(m: *mut c_void, file: *mut c_void, export: bool, kind: u32, validate: bool) -> i32 {
        let mut ctx = EeScenarioTextContext { manager: m, file };
        with_lists(m, null(), |l| {
            let h = text::EeScenarioTextHost { lists: l, ctx: core::ptr::from_mut(&mut ctx).cast(), op: text_op };
            // SAFETY: as above
            unsafe {
                if export {
                    text::ee_scenario_text_export(&h)
                } else {
                    text::ee_scenario_text_import(&h, kind, validate)
                }
            }
        })
    }

    /// The manager's list entries (`EE_SCENARIO_LS_*`; `Reset`'s lists, `SortList`, `NewEntry`, `MoveEntry`,
    /// `DeleteEntry`, `DuplicateEntry`, `GetNames`, the `Find*ByID`s, `GetObjectIndex`, `ObjectChanged`): an
    /// element's address, a bool or an index.
    pub fn ee_scenario_en_list(m: *mut c_void, op: u32, list: u32, a: i64, b: i64, p: *mut c_void) -> i64 {
        let names = if op == EE_SCENARIO_LS_NAMES { p } else { null() };
        with_lists(m, names, |l| match op {
            EE_SCENARIO_LS_RESET => {
                lists::host_reset(l);
                0
            }
            EE_SCENARIO_LS_SORT => {
                lists::host_sort(l, list);
                0
            }
            EE_SCENARIO_LS_NEW => lists::host_new(l, list) as usize as i64,
            EE_SCENARIO_LS_MOVE => {
                lists::host_move(l, list, a as u32, b != 0);
                0
            }
            EE_SCENARIO_LS_DELETE => lists::host_delete(l, list, a as u32) as i64,
            EE_SCENARIO_LS_DUPLICATE => lists::host_duplicate(l, list, a as u32) as usize as i64,
            EE_SCENARIO_LS_NAMES => {
                lists::host_names(l, list);
                0
            }
            EE_SCENARIO_LS_FIND => lists::host_find(l, list, a as i32) as usize as i64,
            EE_SCENARIO_LS_INDEX_OF => lists::host_index_of(l, list, p) as i64,
            EE_SCENARIO_LS_OBJECT_CHANGED => {
                crate::scenario::manager_compose::object_changed(l, p, a != 0, b as i32);
                0
            }
            _ => 0,
        })
    }

    // -------------------------------------------------------------------------------------------- the area
    /// Run `f` on the live area `a` (a Rust record, elements.rs).
    fn with_area<R>(a: *mut c_void, f: impl FnOnce(&mut EESMArea) -> R) -> R {
        // SAFETY: the area is live for the entry's call; the borrow ends before returning
        f(unsafe { elements::of::<EESMArea>(a) })
    }
    fn with_area_fields<R>(a: *mut c_void, f: impl FnOnce(&mut EeScenarioAreaFields) -> R) -> R {
        with_area(a, |area| f(&mut area.mFields))
    }

    /// `EESMArea::SetAnchor`.
    pub fn ee_scenario_en_area_set_anchor(a: *mut c_void, x: i32, y: i32) {
        with_area(a, |area| {
            area.mFields.set_anchor(x, y);
            area.mTiles.clear();
        });
    }

    /// `EESMArea::SetRectangle` (as `GERectangle(left, top, right, bottom)`).
    pub fn ee_scenario_en_area_set_rectangle(a: *mut c_void, left: f32, top: f32, right: f32, bottom: f32) {
        with_area(a, |area| {
            area.mFields.set_rectangle(EeScenarioAreaRect { mBottom: bottom, mLeft: left, mRight: right, mTop: top });
            area.mTiles.clear();
        });
    }

    /// `EESMArea::Copy`: the name, the text, the numbers but the tile cache.
    pub fn ee_scenario_en_area_copy(a: *mut c_void, from: *mut c_void) {
        if a == from {
            return;
        }
        let (src_name, src_text, src_fields) = with_area(from, |src| (src.mName.rec, src.mText.rec, src.mFields));
        with_area(a, |to| {
            // SAFETY: two distinct live areas' strings
            unsafe {
                ee_uwstring_assign(to.mName.rec, src_name);
                ee_uwstring_assign(to.mText.rec, src_text);
            }
            to.mFields.copy_from(&src_fields);
        });
    }

    /// `EESMArea::ContainsUnit` (with the SMAR record kind 0).
    pub fn ee_scenario_en_area_contains_unit(a: *mut c_void, unit: *mut c_void) -> bool {
        let result = !unit.is_null() && {
            let mut ctx = EeScenarioHostContext { unit, ..Default::default() };
            let mut h = host(&mut ctx);
            let record = with_area_fields(a, |f| f.record());
            area::contains_unit(&mut h, &record)
        };
        if active() {
            let id: i32 = if unit.is_null() { -1 } else { en(EE_SCENARIO_EN_UNIT_ID, unit, 0, 0) as i32 };
            cap::ee_scenario_cap_area(a, 0, id, 0, result as i32, 0, 0);
        }
        result
    }

    /// `EESMArea::ContainsTile` (with the SMAR record kind 1).
    pub fn ee_scenario_en_area_contains_tile(a: *mut c_void, x: i32, y: i32) -> bool {
        let result = {
            let mut ctx = EeScenarioHostContext::default();
            let mut h = host(&mut ctx);
            let record = with_area_fields(a, |f| f.record());
            area::contains_tile(&mut h, &record, x as i32, y as i32)
        };
        if active() {
            cap::ee_scenario_cap_area(a, 1, x, y, result as i32, 0, 0);
        }
        result
    }

    /// `EESMArea::GetCenterTile` (with the SMAR record kind 2): the centre computed once and cached.
    ///
    /// # Safety
    /// `out` points to two longs.
    pub unsafe fn ee_scenario_en_area_center_tile(a: *mut c_void, out: *mut i32) {
        let (x, y) = {
            let mut ctx = EeScenarioHostContext::default();
            let mut h = host(&mut ctx);
            let mut record = with_area_fields(a, |f| f.record());
            let tile = area::center_tile(&mut h, &mut record);
            with_area_fields(a, |f| {
                f.mCenterTile.mX = record.center_x as i32;
                f.mCenterTile.mY = record.center_y as i32;
            });
            (tile.0 as i32, tile.1 as i32)
        };
        // SAFETY: the caller's contract
        unsafe {
            *out = x;
            *out.add(1) = y;
        }
        if active() {
            cap::ee_scenario_cap_area(a, 2, 0, 0, x, y, 0);
        }
    }

    /// `EESMArea::GetTiles` (with the SMAR record kind 3): the cache rebuilt when empty or unread for 3000 ticks,
    /// every read restarting the timer, copied out to `out` (a `std::vector<U2DPoint<long>>`).
    pub fn ee_scenario_en_area_tiles(a: *mut c_void, out: *mut c_void) {
        use crate::scenario::area_fields::EeScenarioAreaPoint;
        let tick = en(EE_SCENARIO_EN_PHYSICS_TICK, null(), 0, 0) as u32;
        let stale = with_area(a, |area| {
            let count = area.mTiles.len();
            if area.mFields.tiles_stale(count, tick) {
                area.mTiles.clear();
                Some(area.mFields.record())
            } else {
                None
            }
        });
        if let Some(record) = stale {
            let mut ctx = EeScenarioHostContext::default();
            let mut h = host(&mut ctx);
            let tiles: Vec<EeScenarioAreaPoint> = area::tiles(&mut h, &record)
                .into_iter()
                .map(|(x, y)| EeScenarioAreaPoint { mX: x as i32, mY: y as i32 })
                .collect();
            with_area(a, |area| area.mTiles.with(|v| v.extend_from_slice(&tiles)));
        }
        let (data, n, time) = with_area(a, |area| {
            area.mFields.mTilesTime = tick;
            let (data, n) = area.mTiles.data();
            (data, n, area.mFields.mTilesTime as i32)
        });
        en(EE_SCENARIO_EN_TILES_ASSIGN, out, data as usize as i64, n as i64);
        if active() {
            // SAFETY: the cache's `n` tiles
            let hash = unsafe { crate::scenario::object_reads::ee_scenario_tiles_hash(data.cast(), n) };
            cap::ee_scenario_cap_area(a, 3, time, 0, n as i32, 0, hash);
        }
    }

    /// `EESMArea::Load` / `Save` (the name, the text, the numbers through the save's copy).
    pub fn ee_scenario_en_area_io(a: *mut c_void, file: *mut c_void, save: bool) -> i32 {
        let (mut record, strings) = with_area(a, |area| (area.mFields.save_record(), area.strings()));
        let r = with_stream(file, strings, null(), null(), null(), 0, 0, |t| {
            if save {
                save::area_save(t, &record)
            } else {
                save::area_load(t, &mut record)
            }
        });
        with_area_fields(a, |f| f.store_save_record(&record));
        r
    }

    /// The scenario manager's areas as the continent manager's `BuildRegions` reads them (`EEAIContinentManager`:
    /// for each area, [`area_fields::region_input`]), with their ids; empty without a manager.
    pub fn region_inputs() -> (Vec<crate::astar::manager::EeScenarioArea>, Vec<i32>) {
        let manager = en_ptr(EE_SCENARIO_EN_MANAGER, null(), 0);
        if manager.is_null() {
            return (Vec::new(), Vec::new());
        }
        let n = en(EE_SCENARIO_EN_AREA_COUNT, manager, 0, 0) as usize;
        (0..n)
            .map(|i| {
                let area = en_ptr(EE_SCENARIO_EN_AREA_INDEX, manager, i as i64);
                let fields = (!area.is_null()).then(|| with_area_fields(area, |f| *f));
                area_fields::region_input(fields.as_ref())
            })
            .unzip()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_runs_once_without_the_capture() {
        let log = std::cell::RefCell::new(Vec::new());
        let r = captured(
            false,
            &mut || {
                log.borrow_mut().push("seed");
                7
            },
            &mut || {
                log.borrow_mut().push("run");
                true
            },
            &mut |_, _| log.borrow_mut().push("record"),
        );
        assert!(r);
        assert_eq!(*log.borrow(), vec!["run"]);
    }

    #[test]
    fn captured_takes_the_seed_before_the_run() {
        let log = std::cell::RefCell::new(Vec::new());
        let mut got = None;
        let r = captured(
            true,
            &mut || {
                log.borrow_mut().push("seed");
                7
            },
            &mut || {
                log.borrow_mut().push("run");
                5
            },
            &mut |r, s| {
                log.borrow_mut().push("record");
                got = Some((r, s));
            },
        );
        assert_eq!(r, 5);
        assert_eq!(got, Some((5, 7)));
        assert_eq!(*log.borrow(), vec!["seed", "run", "record"]);
    }

    #[test]
    fn media_files_are_searched_in_order() {
        let mut asked = Vec::new();
        // the second extension found, with the campaign prefix
        let r = media_file("intro", "<NONE>", 1, Some("pre_"), &mut |p| {
            asked.push(p.to_string());
            p.ends_with(".mp3")
        });
        assert_eq!(r, Ok(Some("Sounds\\pre_intro.mp3".to_string())));
        assert_eq!(asked, vec!["Sounds\\intro.wav", "Sounds\\intro.mp3"]);
        assert_eq!(media_file("map", "<NONE>", 2, None, &mut |_| true), Ok(Some("Scenarios\\map.jpg".into())));
        assert_eq!(media_file("<NONE>", "<NONE>", 2, None, &mut |_| true), Ok(None));
        assert_eq!(media_file("", "<NONE>", 1, None, &mut |_| true), Ok(None));
        assert_eq!(media_file("x", "<NONE>", 1, None, &mut |_| false), Err("x.wav".to_string()));
    }

    /// The trigger statements' entry ranges and the end operator (once EESMObject.cpp's static_assert).
    #[test]
    fn trigger_numbers() {
        use crate::scenario::trigger_members::{EE_SCENARIO_TR_CONDITIONS, EE_SCENARIO_TR_EFFECTS};
        assert_eq!(EE_SCENARIO_TR_EFFECTS - EE_SCENARIO_TR_CONDITIONS, 20);
        assert_eq!(crate::scenario::ids::EE_SCENARIO_SM_TRIGGER_OPERATOR_END, 0);
    }

    #[test]
    fn replace_ids_changes_every_match() {
        let mut v = vec![3u64, 5, 3, 7];
        let n = v.len();
        let copy = v.clone();
        replace_ids(n, &mut |i| copy[i], &mut |i, x| v[i] = x, 3, 9);
        assert_eq!(v, vec![9, 5, 9, 7]);
    }

    #[test]
    fn context_records_are_pointer_lists() {
        assert_eq!(std::mem::size_of::<EeScenarioHostContext>(), 6 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<EeScenarioListContext>(), 2 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<EeScenarioTextContext>(), 2 * std::mem::size_of::<usize>());
        assert!(EeScenarioHostContext::default().unit.is_null());
    }
}
