//! HUD adapters for form actions, localized strings, and cursor state.
//! The viewport comes from the renderer, including before the first view is registered.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use ee_base::ustring::ByteText;
use ee_sim::ids::{GroupId, PlayerId, UnitId};

use crate::hud::status_box::IconCount;
// ------------------------------------------------------------------------------------------------ the strings

/// `UResourceFile::GetString(id, out)`'s text: the language string `(uint16_t)id`, cut to 4,499 bytes; `None`
/// when the table has none (the C++'s error path, which records a native error and leaves `out` alone).
pub(crate) fn resource_string(id: i64) -> Option<&'static [u8]> {
    let s = ee_base::util::strings::resource_string(id as u16)?.as_bytes();
    Some(&s[..s.len().min(4499)])
}

/// C's `atoi` on the bytes: leading white space, a sign, the digits (wrapping as the 32-bit `int` the CRT's
/// accumulates in).
pub(crate) fn atoi(text: &[u8]) -> i32 {
    let mut i = 0;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let negative = i < text.len() && text[i] == b'-';
    if i < text.len() && (text[i] == b'-' || text[i] == b'+') {
        i += 1;
    }
    let mut value: i32 = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        value = value.wrapping_mul(10).wrapping_add((text[i] - b'0') as i32);
        i += 1;
    }
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

// ---------------------------------------------------------------------------------------- the main game form

/// One form action retains a posted dialog independently of its UI queue.
#[allow(non_snake_case)]
#[derive(Default)]
pub struct EeScreensFormCallObjects {
    pub mForm: usize,
    pub mPicked: Option<ee_sim::ids::UnitId>,
    pub mMessage: Option<std::sync::Arc<ee_sim::scenario::elements::EESMDialogMessage>>,
    pub mNode: Option<ee_sim::ids::TechNodeId>,
    pub mUnit: Option<ee_sim::ids::UnitId>,
    pub mCaster: Option<ee_sim::ids::UnitId>,
    pub mCalamity: Option<core::num::NonZeroUsize>,
    pub mOldMedia: Option<core::num::NonZeroUsize>,
    pub mMedia: Option<core::num::NonZeroUsize>,
    pub mFirst: Option<ee_sim::ids::UnitId>,
    pub mTile: Option<core::num::NonZeroUsize>,
    pub mWall: Option<crate::input::mouse_modes::Placement<crate::input::mouse_modes::EeScreensBuildWallFields>>,
    pub mGate: Option<crate::input::mouse_modes::Placement<crate::input::mouse_modes::EeScreensBuildGateFields>>,
}

/// All commands within this form action share the enclosing access scope.
/// Re-resolve IDs after callbacks since they can replace the underlying records.
pub(crate) struct FormCallHead<'a> {
    pub(crate) owner: Option<&'static crate::sim_world::WorldCell>,
    pub(crate) session: Option<std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>>,
    pub(crate) o: EeScreensFormCallObjects,
    pub(crate) text: CallText,
    pub(crate) scope: &'a crate::sim_world::WorldScope<'a>,
}

impl<'a> FormCallHead<'a> {
    pub(crate) fn new(scope: &'a crate::sim_world::WorldScope<'a>) -> Self {
        Self { owner: None, session: None, o: Default::default(), text: Default::default(), scope }
    }
    /// Copy the requested facts from the catalog retained by this form's owner.
    pub(crate) fn class_at<R>(
        &self,
        index: i64,
        read: impl FnOnce(&ee_sim::world::UnitClass) -> R,
        sim_world: &ee_sim::World,
    ) -> Option<R> {
        self.owner?;
        let slot = ee_sim::ids::ClassId::new(u16::try_from(index).ok()?);
        {
            let world = sim_world;
            world.class(slot).map(read)
        }
    }

    /// The first operation on a live form retains its placement session across
    /// reentry. Stale forms cannot start a new placement in another session.
    pub(crate) fn with_fields<R>(
        &mut self,
        read: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensMainFormFields) -> R,
    ) -> Option<R> {
        crate::hud::main_form_fields::with_registered_fields(self.o.mForm, |fields, owner, session| {
            self.owner.get_or_insert(owner);
            self.session.get_or_insert_with(|| session.clone());
            read(fields)
        })
    }
}

/// The held text = the string `id`, kept as it was when there is none.
pub(crate) fn hold_string(call: &mut FormCallHead, id: i64) {
    if let Some(text) = resource_string(id) {
        call.text.assign_bytes(text);
    }
}

// --------------------------------------------------------------------------------------------- the status box

/// The action owns the string buffer. Native operations borrow it for the length of one call.
#[derive(Default)]
pub(crate) struct CallText(ByteText);

impl CallText {
    pub(crate) fn bytes(&self) -> &[u8] {
        self.0.bytes()
    }
    pub(crate) fn assign_bytes(&mut self, source: &[u8]) {
        self.0.assign_bytes(source);
    }

    pub(crate) fn with_wide<T>(&mut self, f: impl FnOnce(&mut ByteText) -> T) -> T {
        f(&mut self.0)
    }
}

/// A status update owns its text. The group retains the box between updates.
#[derive(Default)]
pub(crate) struct BoxCallHead {
    pub(crate) o: crate::hud::hud_fields::EeScreensStatusBoxCallObjects,
    pub(crate) text: CallText,
}

/// Each call locks the shared status fields once and lets go: the box's other calls may call back into the UI.
impl BoxCallHead {
    pub(crate) fn fields(&self) -> crate::hud::main_form_fields::EeScreensStatusBoxFields {
        *self.o.mBox.lock().expect("status fields")
    }
    pub(crate) fn edit_fields(&self, edit: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensStatusBoxFields)) {
        edit(&mut self.o.mBox.lock().expect("status fields"))
    }
    pub(crate) fn count(&self, which: IconCount) -> u32 {
        match which {
            IconCount::All => self.fields().icon_count,
            IconCount::Armor => self.fields().armor_icon_count,
        }
    }
    pub(crate) fn set_count(&self, which: IconCount, count: u32) {
        self.edit_fields(|fields| match which {
            IconCount::All => fields.icon_count = count,
            IconCount::Armor => fields.armor_icon_count = count,
        })
    }
}

// ---------------------------------------------------------------------------------- the main game form's events

/// The main game form's events' ops of the screens' host (`EEScreensMainGameCall`, main_game.rs
/// `EE_SCREENS_GAME_MG_*`) on the form's record (`EeScreensMainFormFields`) and its controls: `form` the event's
/// form (the main game form).
pub(crate) fn main_game(form: usize, op: u32, a: u32, sim_world: &ee_sim::World) -> Option<u32> {
    use crate::hud::main_game::*;
    let field = |f: &mut dyn FnMut(&mut crate::hud::main_form_fields::EeScreensMainFormFields) -> u32| {
        crate::hud::main_form_fields::with_fields(form, f)
    };
    match op {
        EE_SCREENS_GAME_MG_UI_STATE => field(&mut |r| r.mUIState as u32),
        EE_SCREENS_GAME_MG_CURSOR_LOCK => field(&mut |r| {
            r.mIsCursorLocked = a != 0;
            0
        }),
        EE_SCREENS_GAME_MG_CURRENT_GROUP => field(&mut |r| {
            r.mCurrentGroup = a as u32;
            0
        }),
        EE_SCREENS_GAME_MG_DIALOG_SHOWN => {
            let shown = crate::iced_ui::hud_model::dialog::shown();
            // SAFETY: the UI thread holds the world over its events
            Some((shown || ee_sim::world::WorldView::from_world(sim_world).is_some_and(|w| w.in_cinematic())) as u32)
        }
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------------ the cursor

/// Snapshot identities across pick callbacks. Resolve unit generations again
/// for each legacy host read and for the final release.
pub struct EeScreensCursorRead<'a> {
    // The frame owns the world throughout one cursor update, including pick and release.
    pub(crate) owner: Option<&'a crate::sim_world::WorldCell>,
    pub(crate) player: Option<PlayerId>,
    pub(crate) group: Option<GroupId>,
    pub(crate) first: Option<UnitId>,
    pub(crate) target: Option<UnitId>,
}

impl<'a> EeScreensCursorRead<'a> {
    pub(crate) fn members<'w>(&self, world: &'w ee_sim::World) -> &'w [u64] {
        self.group.map_or(&[], |group| ee_sim::units::group_obj::members(world, group))
    }

    pub(crate) fn player_handle(&self, world: &ee_sim::World) -> u64 {
        self.player.map_or(0, |id| world.player_handle(id))
    }

    pub(crate) fn target_handle(&self, world: &ee_sim::World) -> usize {
        crate::gamecpp::records::unit_handle_opt_in(self.target, world)
    }

    pub(crate) fn first_handle(&self, world: &ee_sim::World) -> u64 {
        crate::gamecpp::records::unit_handle_opt_in(self.first, world) as u64
    }

    #[cfg(test)]
    pub(crate) fn empty(_token: &'a ee_sim::world::WorldRead<'a>) -> Self {
        Self { owner: None, player: None, group: None, first: None, target: None }
    }
}

#[cfg(test)]
#[path = "hud_direct_tests.rs"]
mod tests;
