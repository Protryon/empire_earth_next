//! HUD adapters for form actions, localized strings, and cursor state.
//! The viewport comes from the renderer, including before the first view is registered.

#![cfg_attr(test, allow(dead_code))]

use crate::ui_runtime::world_form::FormKey;
use ee_base::ustring::ByteText;
use ee_sim::ids::{GroupId, PlayerId, UnitId};

use crate::hud::status_box::IconCount;
use crate::input::mouse_modes::MouseMode;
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
#[derive(Default)]
pub struct EeScreensFormCallObjects {
    pub(crate) form: Option<FormKey>,
    pub picked: Option<ee_sim::ids::UnitId>,
    pub message: Option<std::sync::Arc<ee_sim::scenario::elements::EESMDialogMessage>>,
    pub node: Option<ee_sim::ids::TechNodeId>,
    pub unit: Option<ee_sim::ids::UnitId>,
    pub caster: Option<ee_sim::ids::UnitId>,
    pub calamity: Option<ee_sim::ids::CalamityClassHandle>,
    pub first: Option<ee_sim::ids::UnitId>,
    pub tile: Option<ee_sim::ids::TileHandle>,
    pub wall: Option<crate::input::mouse_modes::Placement<crate::input::mouse_modes::EeScreensBuildWallFields>>,
    pub gate: Option<crate::input::mouse_modes::Placement<crate::input::mouse_modes::EeScreensBuildGateFields>>,
}

/// Inputs normally read from the window, communication and clock owners.
#[derive(Clone, Copy)]
pub(crate) struct FrameStatus {
    pub paused: bool,
    pub messages: u32,
    pub time: f32,
    pub speed: f32,
    pub fps: f32,
}

/// All commands within this form action share the enclosing access scope.
/// Re-resolve IDs after callbacks since they can replace the underlying records.
pub(crate) struct FormCallHead<'a> {
    pub(crate) status: Option<FrameStatus>,
    pub(crate) owner: Option<&'static crate::sim_world::WorldCell>,
    pub(crate) session: Option<std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>>,
    pub(crate) o: EeScreensFormCallObjects,
    pub(crate) text: CallText,
    pub(crate) scope: &'a crate::sim_world::WorldScope<'a>,
}

impl<'a> FormCallHead<'a> {
    pub(crate) fn new(scope: &'a crate::sim_world::WorldScope<'a>) -> Self {
        Self { status: None, owner: None, session: None, o: Default::default(), text: Default::default(), scope }
    }
    /// Copy the requested facts from the catalog retained by this form's owner.
    pub(crate) fn class_at<R>(
        &self,
        class: ee_sim::ids::ClassId,
        read: impl FnOnce(&ee_sim::world::UnitClass) -> R,
        sim_world: &ee_sim::World,
    ) -> Option<R> {
        self.owner?;
        sim_world.class(class).map(read)
    }

    /// The first operation on a live form retains its placement session across
    /// reentry. Stale forms cannot start a new placement in another session.
    pub(crate) fn with_fields<R>(
        &mut self,
        read: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensMainFormFields) -> R,
    ) -> Option<R> {
        crate::hud::main_form_fields::with_registered_fields(self.o.form, |fields, owner, session| {
            self.owner.get_or_insert(owner);
            self.session.get_or_insert_with(|| session.clone());
            read(fields)
        })
    }
}

/// The held text = the string `id`, kept as it was when there is none.
pub(crate) fn hold_string(call: &mut FormCallHead, id: u32) {
    if let Some(text) = resource_string(id.into()) {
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

/// Each call borrows the shared status fields once and lets go: the box's other calls may call back into the UI.
impl BoxCallHead {
    pub(crate) fn fields(&self) -> crate::hud::main_form_fields::EeScreensStatusBoxFields {
        *self.o.status_box.borrow()
    }
    pub(crate) fn edit_fields(&self, edit: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensStatusBoxFields)) {
        edit(&mut self.o.status_box.borrow_mut())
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

// The main game form's record (`main_form_fields`), `form` the event's. Without the record nothing is read or written.

pub(crate) fn ui_state(form: Option<FormKey>) -> MouseMode {
    crate::hud::main_form_fields::with_fields(form, |r| r.ui_state).unwrap_or_default()
}

pub(crate) fn lock_cursor(form: Option<FormKey>, locked: bool) {
    crate::hud::main_form_fields::with_fields(form, |r| r.is_cursor_locked = locked);
}

pub(crate) fn set_main_panel(form: Option<FormKey>, panel: crate::hud::main_form::MainPanel) {
    crate::hud::main_form_fields::with_fields(form, |r| r.current_group = panel);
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
    pub(crate) fn members<'w>(&self, world: &'w ee_sim::World) -> &'w [ee_sim::ids::UnitHandle] {
        self.group.map_or(&[], |group| ee_sim::units::group_obj::members(world, group))
    }

    /// The player whose cursor it is, one still being loaded among them.
    pub(crate) fn player_key(&self, world: &ee_sim::World) -> Option<ee_sim::ids::PlayerHandle> {
        world.player_key(self.player?)
    }

    /// The unit under the pointer.
    pub(crate) fn target_unit(&self, world: &ee_sim::World) -> Option<ee_sim::ids::UnitHandle> {
        world.units().key_of_opt(self.target)
    }

    /// The first unit of the selection.
    pub(crate) fn first_unit(&self, world: &ee_sim::World) -> Option<ee_sim::ids::UnitHandle> {
        world.units().key_of_opt(self.first)
    }

    #[cfg(test)]
    pub(crate) fn empty(_token: &'a ee_sim::world::WorldRead<'a>) -> Self {
        Self { owner: None, player: None, group: None, first: None, target: None }
    }
}

#[cfg(test)]
#[path = "hud_direct_tests.rs"]
mod tests;
