//! HUD adapters for form actions, localized strings, and cursor state.
//! The viewport comes from the renderer, including before the first view is registered.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use ee_sim::ids::{GroupId, PlayerId, UnitId};

use crate::ui_runtime::world_form;

use crate::hud::main_form::*;

// ------------------------------------------------------------------------------------------------ the strings

/// A C++ `UWideString` in place: its Rust-owned record's pointer (lle/UWideString.h; User Interface.cpp asserts
/// `sizeof(UWideString) == sizeof(void*)`).
pub(crate) type CppWide = ee_base::ustring::UWideString;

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
            let world = &*sim_world;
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

/// Form actions on the call's text, HUD model and language strings.
pub(crate) fn main_form(
    call: &mut FormCallHead,
    op: u32,
    a: i64,
    b: i64,
    io: &mut EeScreensMainFormIo,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    let form = call.o.mForm;
    Some(match op {
        // ---- the viewport's view rectangle: only the original's replay reads it, before any viewport exists
        #[cfg(test)]
        EE_SCREENS_MF_OP_VIEW_RECT => {
            io.f[..4].fill(0.0);
            0
        }
        // ---- the chat log's entries (EEUIECLEFormManager::GetEntryCount: chat_log_ffi.rs; absent from a test build)
        #[cfg(not(test))]
        EE_SCREENS_MF_OP_LOG_ENTRIES => crate::menu::chat_log_ffi::ee_screens_chat_log_count() as i64,
        EE_SCREENS_MF_OP_TEXT_STRING => {
            call.text.assign_bytes(resource_string(a)?);
            0
        }
        #[cfg(not(test))]
        EE_SCREENS_MF_OP_CHAT_SHADOW => {
            crate::iced_ui::hud_model::set_chat_offset(b as i32);
            1
        }
        // ---- the labels
        EE_SCREENS_MF_OP_LABEL_INT => crate::iced_ui::hud_model::resource_count(a as u32) as i64,
        EE_SCREENS_MF_OP_LABEL_SET_LONG => {
            crate::iced_ui::hud_model::record_label(a as u32, (b as i32).to_string().as_bytes());
            0
        }
        EE_SCREENS_MF_OP_LABEL_DIFFERS => crate::iced_ui::hud_model::label_changed(a as u32, call.text.bytes()) as i64,
        EE_SCREENS_MF_OP_LABEL_SET_TEXT => {
            crate::iced_ui::hud_model::record_label(a as u32, call.text.bytes());
            0
        }
        EE_SCREENS_MF_OP_STATUS_TEXT => {
            crate::iced_ui::hud_model::record_label(EE_SCREENS_MF_CTL_TITLE as u32, call.text.bytes());
            0
        }
        // ---- the dialog message's scrolling text and portrait
        EE_SCREENS_MF_OP_INFO_HAS_TEXT => {
            (form != 0 && crate::iced_ui::hud_model::has_control(EE_SCREENS_MF_CTL_DIALOG_MESSAGE as u32)) as i64
        }
        EE_SCREENS_MF_OP_INFO_HAS_PORTRAIT => {
            (form != 0 && crate::iced_ui::hud_model::has_control(EE_SCREENS_MF_CTL_DIALOG_PORTRAIT as u32)) as i64
        }
        EE_SCREENS_MF_OP_INFO_SCROLL => {
            crate::iced_ui::hud_model::dialog::start(a as u32, b as u32);
            0
        }
        EE_SCREENS_MF_OP_INFO_RECT => {
            let r = crate::iced_ui::hud_model::dialog::rect();
            io.f[0] = r[3];
            io.f[1] = r[1];
            0
        }
        EE_SCREENS_MF_OP_INFO_STOP => {
            crate::iced_ui::hud_model::dialog::stop();
            0
        }
        EE_SCREENS_MF_OP_INFO_PAUSE => {
            crate::iced_ui::hud_model::dialog::set_paused(a != 0);
            0
        }
        // ---- the form
        EE_SCREENS_MF_OP_MOUSE_CAPTURED | crate::input::mouse_modes::EE_SCREENS_MF_OP_MD_CAPTURED => {
            i64::from(crate::iced_ui::hud_model::world_capture())
        }
        #[cfg(test)]
        EE_SCREENS_MF_OP_ADD_DIRTY => 0,
        EE_SCREENS_MF_OP_ENTITY_GROUP => {
            crate::iced_ui::hud_model::record_group(a as u32, b != 0);
            0
        }
        EE_SCREENS_MF_OP_HOT_KEY_GROUP => {
            #[cfg(not(test))]
            crate::input::hud_shortcuts::live::Shortcuts::for_owner(form).enable(a as usize, b != 0);
            0
        }
        EE_SCREENS_MF_OP_FORCE_UI_UPDATE => {
            crate::ui_runtime::world_stack::request_input_update();
            0
        }
        EE_SCREENS_MF_OP_BACKGROUND => {
            crate::iced_ui::hud_model::record_background(a as u32, b != 0);
            0
        }
        EE_SCREENS_MF_OP_ALL_DIRTY | EE_SCREENS_MF_OP_REDRAW_ALL => {
            crate::frame::request_redraw();
            0
        }
        EE_SCREENS_MF_OP_FORM_VISIBLE => {
            crate::ui_runtime::world_stack::is_visible(crate::ui_runtime::world_form::FormKey::from_word(form)) as i64
        }
        EE_SCREENS_MF_OP_BASE_COPY_DATA => 0,
        #[cfg(not(test))]
        EE_SCREENS_MF_OP_BASE if a == EE_SCREENS_MF_BASE_UPDATE_MOUSE && crate::iced_ui::hud_model::world_capture() => {
            if crate::iced_ui::hud_model::world_selection().active() {
                crate::ui_host::ui14a_direct::update_selection(
                    call.owner.or(call.scope.owner).expect("captured selection world"),
                    form,
                    false,
                    sim_world,
                );
            } else {
                crate::ui_host::ui14a_direct::update_command(
                    call.owner.or(call.scope.owner).expect("command session"),
                    form,
                    None,
                    sim_world,
                );
            }
            0
        }
        #[cfg(not(test))]
        EE_SCREENS_MF_OP_BASE if a == EE_SCREENS_MF_BASE_UPDATE_MOUSE => {
            crate::input::camera_ffi::pointer(crate::input::camera::View::Game, sim_world);
            0
        }
        EE_SCREENS_MF_OP_BASE if a == EE_SCREENS_MF_BASE_UPDATE_KEYBOARD => {
            #[cfg(not(test))]
            crate::input::hud_shortcuts::live::Owner::Hud(crate::input::hud_shortcuts::live::Shortcuts::for_owner(
                form,
            ))
            .dispatch(sim_world);
            0
        }
        EE_SCREENS_MF_OP_BASE => {
            #[cfg(not(test))]
            if matches!(a, EE_SCREENS_MF_BASE_CLOSE | EE_SCREENS_MF_BASE_DEACTIVATE) {
                crate::ui_host::ui14a_direct::cancel_selection();
                crate::ui_host::ui14a_direct::cancel_command();
            }
            if let Some(state) = world_form::get_by_key(form) {
                match a {
                    EE_SCREENS_MF_BASE_ACTIVATE => state.activate(),
                    EE_SCREENS_MF_BASE_OPEN => state.open(),
                    EE_SCREENS_MF_BASE_CLOSE | EE_SCREENS_MF_BASE_DEACTIVATE => {}
                    _ => return None,
                }
            }
            0
        }
        _ => return None,
    })
}

// ------------------------------------------------------------------------------------------ the command buttons

/// Resolve command sprites and queue bindings by form slot, including the first
/// refresh before the new selection has published any icons.
pub(crate) fn main_group(op: u32, a: i64, b: i64) -> Option<i64> {
    use crate::hud::main_group::*;
    match op {
        EE_SCREENS_MGR_OP_COPY_BITMAPS => {
            crate::iced_ui::hud_model::copy_command_sprites(a as u32, b as u32);
            Some(0)
        }
        EE_SCREENS_MGR_OP_RESET_COUNT | EE_SCREENS_MGR_OP_ADD_COUNT | EE_SCREENS_MGR_OP_BUTTON_TECH => {
            Some(crate::iced_ui::hud_model::command_queue(a as u32, op, b as i32))
        }
        _ => None,
    }
}

// --------------------------------------------------------------------------------------------- the status box

/// The action owns the string buffer. Native operations borrow it for the length of one call.
#[derive(Default)]
pub(crate) struct CallText(ee_base::ustring::UWideString);

impl CallText {
    pub(crate) fn bytes(&self) -> &[u8] {
        self.0.bytes()
    }
    pub(crate) fn assign_bytes(&mut self, source: &[u8]) {
        self.0.assign_bytes(source);
    }

    pub(crate) fn with_wide<T>(&mut self, f: impl FnOnce(&mut CppWide) -> T) -> T {
        f(&mut self.0)
    }
}

/// A status update owns its text. The group retains the box between updates.
#[derive(Default)]
pub(crate) struct BoxCallHead {
    pub(crate) o: crate::hud::hud_fields::EeScreensStatusBoxCallObjects,
    pub(crate) text: CallText,
}

/// Lock the shared status fields for one GET or SET only. All other operations
/// may call back into the UI without holding the lock.
pub(crate) fn status_box(
    call: &mut BoxCallHead,
    op: u32,
    a: i64,
    b: i64,
    c: i64,
    sim_world: &ee_sim::World,
) -> Option<i64> {
    use crate::hud::status_box::*;
    if op == EE_SCREENS_BOX_OP_FORMAT {
        let (b, c) = (b as i32, c as i32);
        call.text.assign_bytes(
            match a {
                EE_SCREENS_BOX_FMT_PAIR => format!("{b}/{c}"),
                EE_SCREENS_BOX_FMT_BONUS => format!("+ {b}"),
                EE_SCREENS_BOX_FMT_SUM => format!("{b}+{c}"),
                EE_SCREENS_BOX_FMT_ONE => format!("{b}"),
                _ => String::new(),
            }
            .as_bytes(),
        );
        return Some(0);
    }
    if op == EE_SCREENS_BOX_OP_IN_CINEMATIC {
        // SAFETY: the UI thread holds the world's lock over the box's update
        return Some(ee_sim::world::WorldView::from_world(sim_world).is_some_and(|w| w.in_cinematic()) as i64);
    }
    if !matches!(op, EE_SCREENS_BOX_OP_GET | EE_SCREENS_BOX_OP_SET) {
        return None;
    }
    let mut rec = call.o.mBox.lock().expect("status fields");
    Some(match op {
        EE_SCREENS_BOX_OP_GET => match a {
            EE_SCREENS_BOX_FIELD_COUNT => rec.mAttributeCount as i64,
            EE_SCREENS_BOX_FIELD_ARMOR_COUNT => rec.mArmorAttributeCount as i64,
            EE_SCREENS_BOX_FIELD_RESOURCE_SHOWN => rec.mIsResourceShown as i64,
            _ => *rec.mAttributes.get((a - EE_SCREENS_BOX_FIELD_ATTRIBUTES) as usize)? as i64,
        },
        EE_SCREENS_BOX_OP_SET => {
            match a {
                EE_SCREENS_BOX_FIELD_COUNT => rec.mAttributeCount = b as i32,
                EE_SCREENS_BOX_FIELD_ARMOR_COUNT => rec.mArmorAttributeCount = b as i32,
                EE_SCREENS_BOX_FIELD_RESOURCE_SHOWN => rec.mIsResourceShown = b != 0,
                _ => *rec.mAttributes.get_mut((a - EE_SCREENS_BOX_FIELD_ATTRIBUTES) as usize)? = b as i32,
            }
            0
        }
        _ => return None,
    })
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

/// Read cursor facts for the first selected unit, target, group member `a`
/// or cargo slot `b`. Spatial queries write to `f`.
pub(crate) fn cursor(
    read: &EeScreensCursorRead,
    op: u32,
    a: u32,
    b: u32,
    f: &mut [f32; 3],
    sim_world: &ee_sim::World,
) -> Option<i32> {
    use crate::input::cursor::*;
    use ee_sim::world::{PlayerView, UnitView};
    let members = read.members(sim_world);
    let player = read.player_handle(sim_world);
    let first = read.first_handle(sim_world);
    let unit = |handle| UnitView::from_world_handle(sim_world, handle);
    let selected = || unit(*members.get(a as usize)?);
    let cargo = || selected()?.complex_unit()?.cargo(b as usize);
    let target = || unit(read.target_handle(sim_world) as u64);
    let class_flag = |u: Option<UnitView<'_>>, k: fn(&ee_sim::world::ClassView<'_>) -> bool| {
        u.and_then(|u| u.class()).is_some_and(|c| k(&c)) as i32
    };
    let attack =
        |u: Option<UnitView<'_>>| u.and_then(|u| u.stats()).is_some_and(|s| s.upgrade().fields.mAttack > 0.0) as i32;
    let kind_flags =
        |u: Option<UnitView<'_>>| u.and_then(|u| u.class()).map_or(0, |c| c.unit_class().fields.mKindFlags);
    let position = |u: Option<UnitView<'_>>, f: &mut [f32; 3]| {
        *f = u.map_or([0.0; 3], |u| u.location());
        0
    };
    let min_range = |u: Option<UnitView<'_>>, f: &mut [f32; 3]| {
        f[0] = u.and_then(|u| u.class()).map_or(0.0, |c| c.unit_class().fields.mMinRange);
        0
    };
    Some(match op {
        EE_SCREENS_CURSOR_OP_FIRST => match unit(first) {
            None => 0,
            Some(u) if u.hit_points() > 0 => 1,
            Some(_) => 2,
        },
        EE_SCREENS_CURSOR_OP_FIRST_MEDIC => class_flag(unit(first), |c| c.unit_class().fields.mIsMedic),
        EE_SCREENS_CURSOR_OP_T_KIND => kind_flags(target()),
        EE_SCREENS_CURSOR_OP_T_OWNER => {
            let owner = target().and_then(|u| u.player());
            if owner.as_ref().map_or(0, |p| p.handle()) == player {
                0
            } else {
                let me = { PlayerView::from_world_handle(sim_world, player) };
                let id = owner.map_or(0, |p| p.id()) as usize;
                if me.is_some_and(|p| p.enemy(id) != 0) {
                    1
                } else {
                    2
                }
            }
        }
        EE_SCREENS_CURSOR_OP_T_HP => target().map_or(0, |u| u.hit_points() as i32 as i32),
        EE_SCREENS_CURSOR_OP_T_MAX_HP => {
            target().and_then(|u| u.stats()).map_or(0, |s| s.max_hit_points() as i32 as i32)
        }
        EE_SCREENS_CURSOR_OP_T_ATTACK => attack(target()),
        EE_SCREENS_CURSOR_OP_T_TYPE => target().and_then(|u| u.class()).map_or(0, |c| c.unit_type() as i32),
        EE_SCREENS_CURSOR_OP_T_TOWER => class_flag(target(), |c| c.unit_class().fields.mIsTower),
        EE_SCREENS_CURSOR_OP_T_CATEGORY => target().and_then(|u| u.class()).map_or(0, |c| c.category() as i32),
        EE_SCREENS_CURSOR_OP_T_ENTERABLE => {
            target().is_some_and(|u| u.has_tile_node() && u.complex_unit().is_some_and(|c| c.is_built())) as i32
        }
        EE_SCREENS_CURSOR_OP_T_COMPLEX => target().is_some_and(|u| u.complex_unit_handle() != 0) as i32,
        EE_SCREENS_CURSOR_OP_SEL_COUNT => members.len() as i32,
        EE_SCREENS_CURSOR_OP_SEL_KIND => kind_flags(selected()),
        EE_SCREENS_CURSOR_OP_SEL_ATTACK => attack(selected()),
        EE_SCREENS_CURSOR_OP_SEL_BUILT => {
            selected().and_then(|u| u.complex_unit()).is_some_and(|c| c.is_built()) as i32
        }
        EE_SCREENS_CURSOR_OP_SEL_ON_MAP => selected().is_some_and(|u| u.has_tile_node()) as i32,
        EE_SCREENS_CURSOR_OP_SEL_CARGO => selected().and_then(|u| u.complex_unit()).map_or(0, |c| c.cargo_len() as i32),
        EE_SCREENS_CURSOR_OP_SEL_TYPE => selected().and_then(|u| u.class()).map_or(0, |c| c.unit_type() as i32),
        EE_SCREENS_CURSOR_OP_SEL_COMPLEX => selected().is_some_and(|u| u.complex_unit_handle() != 0) as i32,
        EE_SCREENS_CURSOR_OP_SEL_POSITION => position(selected().and_then(|u| u.complex_unit()), f),
        EE_SCREENS_CURSOR_OP_SEL_MIN_RANGE => min_range(selected(), f),
        EE_SCREENS_CURSOR_OP_CARGO_ATTACK => attack(cargo()),
        EE_SCREENS_CURSOR_OP_CARGO_POSITION => position(cargo(), f),
        EE_SCREENS_CURSOR_OP_CARGO_MIN_RANGE => min_range(cargo(), f),
        _ => return None,
    })
}

#[cfg(test)]
#[path = "hud_direct_tests.rs"]
mod tests;
