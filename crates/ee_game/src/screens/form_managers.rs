//! Campaign and scenario introduction managers owned by the screens runtime.
#![cfg_attr(test, allow(dead_code))]

#[cfg(not(test))]
use core::ffi::c_void;

use ee_base::ustring::EeUWideStringObj;

use crate::screens::hud_fields::EeScreensSciFormFields;

/// `kUIFormManagerScenarioIntro`.
const FORM_MANAGER_SCENARIO_INTRO: usize = 2;
/// `EESMMediaStrings`' strings in its order (ee/EESMMediaStrings.h).
const MEDIA_HINTS: usize = 1;
const MEDIA_HISTORY: usize = 2;
const MEDIA_SOUND: usize = 4;
const MEDIA_INSTRUCTIONS: usize = 5;
const MEDIA_MAP: usize = 6;

/// `EEUISCIFormManager`, the scenario intro form's manager, whole (LLE/UI round 13: Rust-made, the C++ class gone):
/// its kind word, its flags and open files, and its copy of the scenario's media strings.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeScreensSciForm {
    /// `kUIFormManagerScenarioIntro` (the original's vtable slot)
    pub mKind: usize,
    pub mFields: EeScreensSciFormFields,
    /// `EESMMediaStrings mMediaStrings`: its seven handles in its order (aftermath, hints, history, movie, sound,
    /// instructions, map; the C++ reads them as the class)
    pub mMediaStrings: [EeUWideStringObj; 7],
}

/// The campaign picker and the post-game summary share this mailbox-owned
/// selection. The game holds the campaign itself by handle for archive I/O.
pub(crate) struct CampaignManager {
    pub(crate) campaign: crate::gamecpp::OwnedPtr,
    pub(crate) description: Vec<u8>,
    pub(crate) campaign_name: Vec<u8>,
    pub(crate) scenario_name: Vec<u8>,
    pub(crate) first_scenario: Vec<u8>,
    pub(crate) difficulty: i32,
    pub(crate) checksum: u32,
    pub(crate) all_scenarios_open: bool,
}

impl CampaignManager {
    #[cfg(not(test))]
    pub(crate) fn new() -> Self {
        Self {
            campaign: crate::gamecpp::OwnedPtr::new(crate::gamecpp::campaign_new(), crate::gamecpp::campaign_delete),
            description: Vec::new(),
            campaign_name: Vec::new(),
            scenario_name: Vec::new(),
            first_scenario: Vec::new(),
            difficulty: crate::gamecpp::global_objects::with_pref(|p| p.mComputerPlayerDifficultyLevel),
            checksum: 0,
            all_scenarios_open: false,
        }
    }

    /// Match the wide-string assignment boundary of the campaign file format.
    pub(super) fn text(bytes: &[u8]) -> Vec<u8> {
        bytes.split(|&b| b == 0).next().unwrap_or_default().to_vec()
    }
}

#[test]
fn campaign_text_copies_the_first_string_without_reencoding() {
    assert_eq!(CampaignManager::text("Île 灯台\0discard".as_bytes()), "Île 灯台".as_bytes());
    assert_eq!(CampaignManager::text(b"\0discard"), b"");
    assert_eq!(CampaignManager::text(b"abc"), b"abc");
}

/// Borrow the live intro manager only for a local record operation. File and host
/// calls can reenter the manager, so run those between borrows.
pub(crate) fn with_sci<R>(m: usize, f: impl FnOnce(&mut EeScreensSciForm) -> R) -> R {
    // SAFETY: intro shims receive the live SciManager handle, including during
    // DeleteObjects before the box is released. No record reference escapes f.
    let form = unsafe { (m as *mut EeScreensSciForm).as_mut() }.expect("missing scenario intro manager");
    f(form)
}

pub(crate) fn with_sci_fields<R>(m: usize, f: impl FnOnce(&mut EeScreensSciFormFields) -> R) -> R {
    with_sci(m, |form| f(&mut form.mFields))
}

/// `EEUISCIFormManager`, owned: no form holds it (the scenario intro screen is model-backed), so the screens' runtime
/// does, from its first use until the UI manager goes (`iced_ui::sci_form_manager`), as the form that held it did. It
/// is the crate's owner of a game object ([`crate::gamecpp::OwnedPtr`]): dropping it is `~EEUISCIFormManager`
/// (`DeleteObjects`, then the strings).
#[cfg(not(test))]
pub(crate) struct SciManager(crate::gamecpp::OwnedPtr);

#[cfg(not(test))]
impl SciManager {
    /// `new EEUISCIFormManager`: empty strings, no files, every flag cleared (its constructor's `Clear`).
    pub(crate) fn new() -> Self {
        let m = Box::new(EeScreensSciForm {
            mKind: FORM_MANAGER_SCENARIO_INTRO,
            mFields: EeScreensSciFormFields {
                mBA0: false,
                mIsInGame: false,
                mIsLoadingFromGame: false,
                mIsCampaign: false,
                mScrollBriefingToEnd: false,
                mMap: core::ptr::null_mut(),
                mFile: core::ptr::null_mut(),
                mSound: core::ptr::null_mut(),
            },
            mMediaStrings: core::array::from_fn(|_| EeUWideStringObj::new()),
        });
        SciManager(crate::gamecpp::OwnedPtr::new(Box::into_raw(m) as usize, sci_delete))
    }

    /// The manager as the shims take it (`EEUISCIFormManager*`, the `m` of `sci_calls`; it stays where it is while it
    /// lives).
    pub(crate) fn handle(&self) -> usize {
        self.0 .0
    }
}

/// `delete m` (`~EEUISCIFormManager`: `DeleteObjects`, then the strings): [`SciManager`]'s drop, of the manager its
/// `new` made.
#[cfg(not(test))]
fn sci_delete(m: usize) {
    crate::screens::sci_calls::ffi::ee_screens_sci_delete_objects(m);
    // SAFETY: `m` is the box `SciManager::new` made, dropped once with its owner
    let mut m = unsafe { Box::from_raw(m as *mut EeScreensSciForm) };
    for s in &mut m.mMediaStrings {
        crate::gamecpp::wstr::free_wide(s);
    }
}

/// A media string's text out.
fn media_out(m: usize, which: usize, out: crate::screens::game_cpp::EeScreensShimOut) {
    with_sci(m, |form| out.0.extend_from_slice(form.mMediaStrings[which].bytes()));
}

/// Whether a media string has text.
fn media_has(m: usize, which: usize) -> bool {
    with_sci(m, |form| !form.mMediaStrings[which].bytes().is_empty())
}

/// `EEShimOut(out, m->MapFileName())`.
pub(crate) fn sci_map_name(m: usize, out: crate::screens::game_cpp::EeScreensShimOut) {
    media_out(m, MEDIA_MAP, out)
}
/// `EEShimOut(out, m->SoundFileName())`.
pub(crate) fn sci_sound_name(m: usize, out: crate::screens::game_cpp::EeScreensShimOut) {
    media_out(m, MEDIA_SOUND, out)
}
/// `m->mMediaStrings.GetSection(3).GetLength() > 0` (the instructions).
pub(crate) fn sci_has_instructions(m: usize) -> bool {
    media_has(m, MEDIA_INSTRUCTIONS)
}
/// `GetSection(0)` (the hints).
pub(crate) fn sci_has_hints(m: usize) -> bool {
    media_has(m, MEDIA_HINTS)
}
/// `GetSection(2)` (the history).
pub(crate) fn sci_has_history(m: usize) -> bool {
    media_has(m, MEDIA_HISTORY)
}

/// The scenario intro's manager (`EEUISCIFormManager::Get()`).
#[cfg(not(test))]
fn intro() -> usize {
    crate::screens::sci_calls::ffi::ee_screens_sci_get()
}

/// `EEShimOut(out, UWideString(EEUISCIFormManager::Get()->GetBriefing()))` (the instructions).
#[cfg(not(test))]
pub(crate) fn gt_intro_briefing(out: crate::screens::game_cpp::EeScreensShimOut) {
    media_out(intro(), MEDIA_INSTRUCTIONS, out)
}
/// `GetHints()`.
#[cfg(not(test))]
pub(crate) fn gt_intro_hints(out: crate::screens::game_cpp::EeScreensShimOut) {
    media_out(intro(), MEDIA_HINTS, out)
}
/// `GetHistory()`.
#[cfg(not(test))]
pub(crate) fn gt_intro_history(out: crate::screens::game_cpp::EeScreensShimOut) {
    media_out(intro(), MEDIA_HISTORY, out)
}

/// `EEUISCIFormManager::Get()->SetFile(spec)`: the scenario file it owns replaced (the old one deleted).
#[cfg(not(test))]
pub(crate) fn intro_set_file(spec: usize) {
    let m = intro();
    sci_delete_file(m);
    with_sci_fields(m, |f| f.mFile = spec as *mut c_void);
}

/// `EEScreensMedia::Prefix(EEUISCIFormManager::Get()->mMediaStrings)`: the sound's and the map's names below the
/// campaign's scenario prefix (`gU52A280 + name`).
#[cfg(not(test))]
pub(crate) fn uh_intro_media_prefix() {
    let mut prefix = Vec::new();
    crate::screens::str_direct::scenario_prefix(crate::screens::game_cpp::EeScreensShimOut::of(&mut prefix));
    with_sci(intro(), |form| prefix_media(&mut form.mMediaStrings, &prefix));
}

fn prefix_media(strings: &mut [EeUWideStringObj; 7], prefix: &[u8]) {
    for which in [MEDIA_SOUND, MEDIA_MAP] {
        let s = &mut strings[which];
        let text = [prefix, s.bytes()].concat();
        s.assign_bytes(&text);
    }
}

/// `EEOpenSaveGameFile(UString(name), directory, (FSFileSpec*&)slot)`.
#[cfg(not(test))]
fn open_into(
    m: usize,
    name: crate::screens::game_cpp::EeScreensShimText,
    directory: &[u8],
    slot: fn(&mut EeScreensSciFormFields) -> &mut *mut c_void,
) -> i64 {
    use crate::screens::game_cpp::{Cpp, EeScreensShimPtrOut, EeScreensShimText, Ffi};
    let mut spec = with_sci_fields(m, |f| *slot(f) as usize);
    let r = Ffi.open_save_game_file(name, EeScreensShimText::of(directory), EeScreensShimPtrOut(&mut spec));
    with_sci_fields(m, |f| *slot(f) = spec as *mut c_void);
    r as i64
}
/// `EEOpenSaveGameFile(name, "Scenarios\\", m->mMap)`.
#[cfg(not(test))]
pub(crate) fn sci_open_map(m: usize, name: crate::screens::game_cpp::EeScreensShimText) -> i64 {
    open_into(m, name, b"Scenarios\\", |f| &mut f.mMap)
}
/// `EEOpenSaveGameFile(name, "Scenarios\\", m->mFile)`.
#[cfg(not(test))]
pub(crate) fn sci_open_file(m: usize, name: crate::screens::game_cpp::EeScreensShimText) -> i64 {
    open_into(m, name, b"Scenarios\\", |f| &mut f.mFile)
}
/// `EEOpenSaveGameFile(name, "Sounds\\", m->mSound)`.
#[cfg(not(test))]
pub(crate) fn sci_open_sound(m: usize, name: crate::screens::game_cpp::EeScreensShimText) -> i64 {
    open_into(m, name, b"Sounds\\", |f| &mut f.mSound)
}

/// `FSDeleteFile(m->mMap)`, `->mFile`, `->mSound`.
#[cfg(not(test))]
pub(crate) fn sci_delete_map(m: usize) {
    let file = with_sci_fields(m, |f| f.mMap as usize);
    crate::screens::fs_direct::spec_delete(file);
}
#[cfg(not(test))]
pub(crate) fn sci_delete_file(m: usize) {
    let file = with_sci_fields(m, |f| f.mFile as usize);
    crate::screens::fs_direct::spec_delete(file);
}
#[cfg(not(test))]
pub(crate) fn sci_delete_sound(m: usize) {
    let file = with_sci_fields(m, |f| f.mSound as usize);
    crate::screens::fs_direct::spec_delete(file);
}

#[test]
fn media_prefix_only_changes_the_sound_and_map_names() {
    let mut strings = core::array::from_fn(|_| EeUWideStringObj::from_bytes(b"original"));
    strings[MEDIA_MAP].assign_bytes("東京".as_bytes());
    strings[MEDIA_SOUND].assign_bytes(b"");
    prefix_media(&mut strings, b"folder/");
    assert_eq!(strings[MEDIA_SOUND].bytes(), b"folder/");
    assert_eq!(strings[MEDIA_MAP].bytes(), "folder/東京".as_bytes());
    assert_eq!(strings[MEDIA_INSTRUCTIONS].bytes(), b"original");
    for s in &mut strings {
        crate::gamecpp::wstr::free_wide(s);
    }
}
