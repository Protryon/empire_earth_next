//! Civilization builder actions backed by the world form, player and technology records.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' `u32` stay)
#![allow(clippy::unnecessary_cast)]

use crate::gamecpp::globals::sound_manager;

use crate::gamecpp::records::{complex_of_in, read_unit_in, try_with_unit_in, UnitKey};
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_sim::world::player_fields::EeUnitsPlayerSaved;
use ee_sim::world::WorldView;

use crate::civilization::EeGameCivFields;
use crate::ui_host::game_cpp::EeScreensShimText;

/// A text handed in (the bytes of the call).
fn text(t: EeScreensShimText<'_>) -> &[u8] {
    t.bytes()
}

// ---- EECivilizationBuilder.cpp's builder host (civ_host.rs)

/// The physics thread blinks the options button only in the main game.
pub(crate) fn current_form_is_main_game() -> bool {
    crate::ui_runtime::world_form::get(crate::ui_runtime::world_stack::current_form_ptr())
        .is_some_and(|form| form.id() == crate::iced_ui::FORM_MAIN_GAME)
}

// ---- the builder's list box (EECBUIListBox: a UILBString, its lines and selection the Rust list's; civ_host.rs's
// list ops)

// ---- the list's constructor and copy (EECBUIListBox.cpp's: hud_bodies.rs)

// ---- the world's players and units through ee_sim's views (the builder's, the civilization capture's, the area
// effects' hosts: the simulation or UI thread inside a call from C++, which holds the world)

fn current_player_handle(sim_world: &ee_sim::World) -> usize {
    WorldView::from_world(sim_world).and_then(|w| w.current_player()).map_or(0, |p| p.handle() as usize)
}

/// The save reader normalizes each flag to a Rust bool. Copy the requested value
/// before the player view expires, using the original fallback for an empty slot.
fn read_current_saved<R: Default>(sim_world: &ee_sim::World, read: impl FnOnce(&EeUnitsPlayerSaved) -> R) -> R {
    WorldView::from_world(sim_world)
        .and_then(|w| w.current_player())
        .map(|p| read(&p.player().saved))
        .unwrap_or_default()
}

/// `gWorld.GetCurrentPlayer()`.
pub(crate) fn cbh_current_player(sim_world: &ee_sim::World) -> usize {
    current_player_handle(sim_world)
}

/// `(unsigned char)gWorld.mCurrentPlayer`.
pub(crate) fn cbh_player_id(sim_world: &ee_sim::World) -> u8 {
    ee_sim::world::WorldView::from_world(sim_world).map_or(0, |w| w.current_player_index() as u8)
}

/// `gWorld.mNumPlayers`.
pub(crate) fn cbh_num_players(sim_world: &ee_sim::World) -> u32 {
    WorldView::from_world(sim_world).map_or(0, |w| w.num_players() as u32)
}

/// `gWorld.GetCurrentPlayer()->mCivilizationChosen`.
pub(crate) fn cbh_civ_chosen(sim_world: &ee_sim::World) -> bool {
    read_current_saved(sim_world, |saved| saved.mCivilizationChosen)
}

/// `gWorld.GetCurrentPlayer()->mCivilizationLocked`.
pub(crate) fn cbh_civ_locked(sim_world: &ee_sim::World) -> bool {
    read_current_saved(sim_world, |saved| saved.mCivilizationLocked)
}

fn edit_current_saved(change: impl FnOnce(&mut EeUnitsPlayerSaved), sim_world: &mut ee_sim::World) {
    let Some(handle) =
        ee_sim::world::WorldView::from_world(sim_world).and_then(|w| w.current_player()).map(|p| p.handle())
    else {
        return;
    };
    if let Some(player) = sim_world.player_by_handle_mut(handle) {
        change(&mut player.saved);
    }
}

/// `gWorld.GetCurrentPlayer()->mCivilizationChosen = value`.
pub(crate) fn cbh_set_civ_chosen(value: bool, sim_world: &mut ee_sim::World) {
    edit_current_saved(|saved| saved.mCivilizationChosen = value, sim_world);
}

/// `gWorld.GetCurrentPlayer()->mCivilizationLocked = value`.
pub(crate) fn cbh_set_civ_locked(value: bool, sim_world: &mut ee_sim::World) {
    edit_current_saved(|saved| saved.mCivilizationLocked = value, sim_world);
}

/// `unit->mNext`.
pub(crate) fn aec_next_unit(unit: usize, sim_world: &ee_sim::World) -> usize {
    crate::gamecpp::records::unit_next(unit, sim_world)
}

/// `((EEComplexUnit*)unit)->mIsCloakable`.
pub(crate) fn aec_cloakable(unit: usize, sim_world: &ee_sim::World) -> bool {
    try_with_unit_in(unit, |u| u.complex.mIsCloakable, sim_world).unwrap_or(false)
}

/// `((EEComplexUnit*)unit)->mIsCloaked`.
pub(crate) fn aec_cloaked(unit: usize, sim_world: &ee_sim::World) -> bool {
    try_with_unit_in(unit, |u| u.complex.mIsCloaked, sim_world).unwrap_or(false)
}

/// `gWorld.mPlayers[player]->mFirstUnit` (the civilization manager's host).
pub(crate) fn civh_first_unit(player: i32, sim_world: &ee_sim::World) -> usize {
    ee_sim::world::WorldView::from_world(sim_world)
        .and_then(|w| w.player(player as usize))
        .and_then(|p| {
            let head = p.player().objects.mFirstUnit.raw();
            read_unit_in(UnitKey::Handle(head), |_, unit| Some(unit.as_handle() as usize), sim_world)
        })
        .unwrap_or_default()
}

/// `t->mHitPoints`.
pub(crate) fn aeh_hit_points(t: usize, sim_world: &ee_sim::World) -> i32 {
    try_with_unit_in(t, |u| u.unit.mHitPoints as i32, sim_world).unwrap_or(0)
}

/// `((EEUnit*)unit)->mComplexUnit` (the running state's).
pub(crate) fn aes_unit_complex(unit: usize, sim_world: &ee_sim::World) -> usize {
    complex_of_in(unit, sim_world)
}

/// `unit->GetUnitID()`.
pub(crate) fn aes_unit_id(unit: usize, sim_world: &ee_sim::World) -> u64 {
    try_with_unit_in(unit, |u| u.rts.mUnitID as u64, sim_world).unwrap_or(0)
}

// ---- the game options, the unit sets, the powers, the classes and the tech nodes (Rust's records and tables)

/// Resolve the live options record while the world view is borrowed.
fn read_options<R>(
    sim_world: &ee_sim::World,
    read: impl FnOnce(ee_sim::world::view::Record<'_, ee_sim::app::options_fields::EeAppOptionsFields>) -> R,
) -> Option<R> {
    WorldView::from_world(sim_world).and_then(|view| {
        let options = view.game_options();
        (!options.ptr().is_null()).then(|| read(options))
    })
}

/// `&gWorld.mGameOptions` for a callee that takes the options record's address (0 without a world).
pub(crate) fn game_options(sim_world: &ee_sim::World) -> usize {
    read_options(sim_world, |o| o.ptr().addr()).unwrap_or(0)
}

/// `gWorld.mGameOptions.CanBuyCivilization()`.
pub(crate) fn cbh_can_buy(sim_world: &ee_sim::World) -> bool {
    let o = game_options(sim_world);
    o != 0 && crate::gamecpp::options::can_buy_civilization(o)
}

/// `gAllowCustomCivs` (`gWorld.mGameOptions.mAllowCustomCivs`).
pub(crate) fn cbh_custom_civs(sim_world: &ee_sim::World) -> bool {
    read_options(sim_world, |o| o.get().mAllowCustomCivs).unwrap_or(false)
}

/// `gWorld.GetCurrentPlayer()->GetGameResult()`.
pub(crate) fn cbh_game_result(sim_world: &ee_sim::World) -> i32 {
    read_current_saved(sim_world, |saved| saved.mGameResult as i32)
}

/// Capture the live options once before validating an upgrade request.
pub(crate) fn request_options(sim_world: &ee_sim::World) -> Option<ee_sim::tech::civ_file::RequestOptions> {
    read_options(sim_world, |options| {
        let fields = options.get();
        ee_sim::tech::civ_file::RequestOptions {
            allow_custom: fields.mAllowCustomCivs,
            scenario: fields.mIsScenarioGame,
        }
    })
}

// ---- the communications, the sound manager, a unit set's types and a node's kind

/// `gCommunications->GetIsMultiplayerSession()` (false without communications).
pub(crate) fn cbh_multiplayer() -> bool {
    let n = crate::gamecpp::net::global();
    n.comms.is_some() && n.get(EeNetCommsField::IsMultiplayerSession) != 0
}

/// `gCommunications->GetIsMultiplayerSession()` (the civilization files' host).
pub(crate) fn civf_multiplayer() -> bool {
    cbh_multiplayer()
}

/// `gSoundManager->Load(name, 0, 1)`.
pub(crate) fn cbh_sound_load(name: EeScreensShimText) -> u32 {
    let Some(m) = sound_manager() else { return 0 };
    let name = ee_base::plat_ui::font::c_terminated(text(name));
    // (not loaded: u32::MAX, as the C++ answered)
    m.load(name.strip_suffix(b"\0").unwrap_or(&name), 0, 1).unwrap_or(u32::MAX)
}

/// `gSoundManager->Unload(sound)`.
pub(crate) fn cbh_sound_unload(sound: u32) {
    if let Some(m) = sound_manager() {
        let _ = m.unload(sound);
    }
}

/// `gSoundManager->Play(sound, 1.0f, 0.0f, 1.0f, false, NULL)`.
pub(crate) fn cbh_sound_play(sound: u32) {
    if let Some(m) = sound_manager() {
        m.play(sound, 1.0, 0.0, 1.0, false);
    }
}

// ---- a civilization's plain members (its Rust base: ee_game civilization.rs)

pub(super) fn civ<R: Default>(c: usize, f: impl FnOnce(&EeGameCivFields) -> R, sim_world: &ee_sim::World) -> R {
    if c == 0 {
        return R::default();
    }
    if c == crate::ui_host::ui15a_direct::MENU_CIV {
        return crate::ui_host::ui15a_direct::read_menu_civ(f);
    }
    // The editable may still own the editor after its world form has closed.
    let owner = crate::ui_runtime::world_form::editor_owner(c)
        .or_else(|| crate::civilization::civ_whole::editable().and_then(|edit| edit.retained_editor(c)));
    if let Some(editor) = owner {
        return f(&editor.lock().unwrap());
    }
    sim_world.player_by_handle(c as u64).map(|p| f(&p.civilization)).unwrap_or_default()
}

/// `civ->GetAvailablePoints()`.
pub(crate) fn cbh_civ_available(c: usize, sim_world: &ee_sim::World) -> i32 {
    civ(c, |v| v.mAvailablePoints as i32 as i32, sim_world)
}

/// `civ->GetUnchanged()`.
pub(crate) fn cbh_civ_unchanged(c: usize, sim_world: &ee_sim::World) -> i32 {
    civ(c, |v| v.mUnchanged as i32, sim_world)
}

/// `civ->GetMaxPoints()`.
pub(crate) fn cbh_civ_max(c: usize, sim_world: &ee_sim::World) -> i32 {
    civ(c, |v| v.mMaxPoints as i32 as i32, sim_world)
}

/// `gWorld.PauseGame()`.
pub(crate) fn cbh_pause() -> i32 {
    crate::gamecpp::world::ee_gamecpp_world_pause(true) as i32
}

/// `gWorld.UnpauseGame()`.
pub(crate) fn cbh_unpause() -> i32 {
    crate::gamecpp::world::ee_gamecpp_world_pause(false) as i32
}

/// Player keys are resolved on demand.
pub(crate) fn cbh_player_civ(player: usize) -> usize {
    player
}

/// `civ->GetPurchasedUpgrades().size()`.
pub(crate) fn cbh_civ_purchased_count(c: usize, sim_world: &ee_sim::World) -> u32 {
    civ(c, |v| v.mPurchasedUpgrades.as_slice().len() as u32, sim_world)
}

/// `civ->GetPurchasedUpgrades()[i]`.
pub(crate) fn cbh_civ_purchased(c: usize, i: u32, sim_world: &ee_sim::World) -> u32 {
    civ(c, |v| v.mPurchasedUpgrades.as_slice()[i as usize], sim_world)
}
