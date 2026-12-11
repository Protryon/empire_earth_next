//! Live toolkit host adapters and the executor for the setup screens (Random Map, Civ Builder, Civ Choice; lane P3-2).

#[cfg(not(test))]
use ee_ui::direct::{self, Cpp};

#[cfg(not(test))]
use super::super::actions::SetupAction;
#[cfg(not(test))]
use super::super::{civ_builder, civ_choice, random_map, ui_manager};

#[cfg(not(test))]
pub(crate) fn read_random_map_snapshot(host: &mut crate::screens::menus_ffi::Form) -> random_map::Snapshot {
    use crate::screens::lobby_form::{
        LobbyHost, EE_SCREENS_GAME_LE_LOCK, EE_SCREENS_LE_READ_LOCK, EE_SCREENS_LE_READ_UNLOCK, LE_FORM_LOBBY,
    };
    host.call(LE_FORM_LOBBY, EE_SCREENS_GAME_LE_LOCK, EE_SCREENS_LE_READ_LOCK, 0, 0, 0);
    let snap = random_map::Snapshot::read(host);
    host.call(LE_FORM_LOBBY, EE_SCREENS_GAME_LE_LOCK, EE_SCREENS_LE_READ_UNLOCK, 0, 0, 0);
    snap
}

#[cfg(not(test))]
struct LiveCivHost;

#[cfg(not(test))]
impl civ_builder::CivUiHost for LiveCivHost {
    fn string(&mut self, id: u32) -> String {
        use crate::screens::civ_whole::Cb;
        let (_, bytes) = crate::screens::civ_whole_ffi::Host.string(id as i64);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn label_text(&mut self, form: u32, control: u32) -> String {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_LABEL_TEXT};
        let (r, bytes) =
            crate::screens::civ_whole_ffi::Host.t(EE_SCREENS_CBW_LABEL_TEXT, 0, form as i64, control as i64, 0);
        if r == 0 {
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::new()
        }
    }

    fn edit_text(&mut self, form: u32, control: u32) -> String {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_EDIT_TEXT};
        let (r, bytes) =
            crate::screens::civ_whole_ffi::Host.t(EE_SCREENS_CBW_EDIT_TEXT, 0, form as i64, control as i64, 0);
        if r == 0 {
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::new()
        }
    }

    fn is_visible(&mut self, form_id: u32, control_id: u32) -> bool {
        let mgr = ui_manager();
        if mgr.is_null() {
            return false;
        }
        let form = direct::form_by_id(mgr, form_id);
        if form.is_null() {
            return false;
        }
        let ctl = direct::form_control_by_id(form, control_id);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode != 0).unwrap_or(false)
    }

    fn upgrade_list_lines(&mut self, form: u32, control: u32) -> (Vec<Vec<u8>>, Option<u32>, bool) {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_FLAG_SHOW_POINTS, EE_SCREENS_CBW_L_FLAG};
        let h = &mut crate::screens::civ_whole_ffi::Host;
        let list = crate::screens::civ_whole::upgrade_list(h, form as i64, control as i64);
        if list == 0 {
            return (Vec::new(), None, false);
        }
        let lines = crate::screens::civ_list::lines(h, list);
        let selected = crate::screens::civ_list::current_selection(h, list);
        let show_points = h.v(EE_SCREENS_CBW_L_FLAG, list, EE_SCREENS_CBW_FLAG_SHOW_POINTS, 0, 0) != 0;
        (lines, selected, show_points)
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_IS_POWER_LEVEL};
        crate::screens::civ_whole_ffi::Host.v(EE_SCREENS_CBW_IS_POWER_LEVEL, 0, level as i64, 0, 0) != 0
    }

    fn file_list(&mut self, form_id: u32, control_id: u32) -> (Vec<String>, Option<usize>) {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_FILE_SELECTION};
        let mgr = ui_manager();
        let mut files = Vec::new();
        if !mgr.is_null() {
            let form = direct::form_by_id(mgr, form_id);
            if !form.is_null() {
                let ctl = direct::form_control_by_id(form, control_id);
                if !ctl.is_null() {
                    let mut i = 0isize;
                    while let Some(line) = direct::list_line(ctl, i) {
                        files.push(String::from_utf8_lossy(&line).into_owned());
                        i += 1;
                    }
                }
            }
        }
        let (r, vals) =
            crate::screens::civ_whole_ffi::Host.vs(EE_SCREENS_CBW_FILE_SELECTION, 0, form_id as i64, control_id as i64);
        let selected = if r == 0 { vals.first().copied().map(|v| v as usize) } else { None };
        (files, selected)
    }

    fn is_locked(&mut self) -> bool {
        crate::screens::civ_whole::state().locked
    }
}

#[cfg(not(test))]
pub(crate) fn read_civ_builder_snapshot(active_form: u32) -> civ_builder::Snapshot {
    civ_builder::Snapshot::read(&mut LiveCivHost, active_form)
}

#[cfg(not(test))]
pub(crate) fn dispatch_civ_builder_action(form: Cpp, action: civ_builder::Action) {
    use crate::screens::civ_builder::{
        EE_SCREENS_CB_POTENTIAL_SELECTED, EE_SCREENS_CB_PURCHASE, EE_SCREENS_CB_PURCHASED_SELECTED,
        EE_SCREENS_CB_RETURNED,
    };
    use crate::screens::civ_whole::{
        Cb, EE_SCREENS_CBW_L_SELECT, EE_SCREENS_CBW_SET_EDIT_TEXT, FORM_BUILDER, LIST_AVAILABLE, LIST_BOUGHT,
    };
    match action {
        civ_builder::Action::Event(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::civ_builder_ffi::dispatch(&mut host, event);
        }
        civ_builder::Action::BuyUpgrade { line } => {
            let h = &mut crate::screens::civ_whole_ffi::Host;
            let list = crate::screens::civ_whole::upgrade_list(h, FORM_BUILDER, LIST_AVAILABLE);
            if list != 0 {
                h.v(EE_SCREENS_CBW_L_SELECT, list, line as i64, 0, 0);
            }
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_POTENTIAL_SELECTED);
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_PURCHASE);
        }
        civ_builder::Action::ReturnUpgrade { line } => {
            let h = &mut crate::screens::civ_whole_ffi::Host;
            let list = crate::screens::civ_whole::upgrade_list(h, FORM_BUILDER, LIST_BOUGHT);
            if list != 0 {
                h.v(EE_SCREENS_CBW_L_SELECT, list, line as i64, 0, 0);
            }
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_PURCHASED_SELECTED);
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_RETURNED);
        }
        civ_builder::Action::SetEditText { form: form_id, control, text } => {
            crate::screens::civ_whole_ffi::Host.vt(
                EE_SCREENS_CBW_SET_EDIT_TEXT,
                0,
                form_id as i64,
                control as i64,
                text.as_bytes(),
            );
        }
        civ_builder::Action::SelectFile { form: form_id, control, line, event } => {
            let mgr = ui_manager();
            if !mgr.is_null() {
                let target_form = direct::form_by_id(mgr, form_id);
                if !target_form.is_null() {
                    let ctl = direct::form_control_by_id(target_form, control);
                    if !ctl.is_null() {
                        direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
                    }
                }
            }
            if let Some(ev) = event {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::civ_builder_ffi::dispatch(&mut host, ev);
            }
        }
    }
}

#[cfg(not(test))]
fn read_list_raw_lines(ctl: Cpp) -> Vec<Vec<u8>> {
    if ctl.is_null() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut i = 0isize;
    while let Some(line) = direct::list_line(ctl, i) {
        lines.push(line);
        i += 1;
    }
    lines
}

#[cfg(not(test))]
struct LiveCivChoiceHost(Cpp);

#[cfg(not(test))]
impl civ_choice::CivChoiceUiHost for LiveCivChoiceHost {
    fn string(&mut self, id: u32) -> String {
        use crate::screens::civ_whole::Cb;
        let (_, bytes) = crate::screens::civ_whole_ffi::Host.string(id as i64);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn civ_list(&mut self) -> (Vec<Vec<u8>>, Option<usize>) {
        let ctl = direct::control(self.0, civ_choice::CTL_CIV_LIST);
        if ctl.is_null() {
            return (Vec::new(), None);
        }
        let lines = read_list_raw_lines(ctl);
        let selected = direct::list_op(ctl, ee_ui::obj::EeUiOp::ListSelection, 0, 0, 0)
            .and_then(|(r, f)| (r == 0).then(|| f[0].to_bits() as usize));
        (lines, selected)
    }

    fn stats_list(&mut self) -> Vec<Vec<u8>> {
        let ctl = direct::control(self.0, civ_choice::CTL_STATS_LIST);
        read_list_raw_lines(ctl)
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_IS_POWER_LEVEL};
        crate::screens::civ_whole_ffi::Host.v(EE_SCREENS_CBW_IS_POWER_LEVEL, 0, level as i64, 0, 0) != 0
    }

    fn is_visible(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false)
    }

    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }
}

#[cfg(not(test))]
pub(crate) fn read_civ_choice_snapshot(form: Cpp) -> civ_choice::Snapshot {
    civ_choice::Snapshot::read(&mut LiveCivChoiceHost(form))
}

/// One setup action on `form` (the UI's lock held).
#[cfg(not(test))]
pub(super) fn run_setup_action(form: Cpp, action: SetupAction) {
    match action {
        SetupAction::LobbyEvent { control, event } => {
            let entity = direct::form_control_by_id(form, control);
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            crate::screens::lobby_form_ffi::dispatch(&mut host, event);
        }
        SetupAction::LobbyCombo { control, selection, event } => {
            let entity = direct::form_control_by_id(form, control);
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            host.op(crate::screens::lobby_form::EE_SCREENS_OP_LE_TYPE_SELECT, control, 1, selection, 0);
            crate::screens::lobby_form_ffi::dispatch(&mut host, event);
        }
        SetupAction::LobbyCheckbox { control, checked, event } => {
            let entity = direct::form_control_by_id(form, control);
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            host.op(crate::screens::settings_form::EE_SCREENS_OP_SET_CHECKBOX, control, checked as u32, 0, 0);
            crate::screens::lobby_form_ffi::dispatch(&mut host, event);
        }
        SetupAction::CivBuilder(act) => dispatch_civ_builder_action(form, act),
        SetupAction::CivChoice(act) => match act {
            civ_choice::Action::SelectCiv(line) => {
                let ctl = direct::control(form, civ_choice::CTL_CIV_LIST);
                if !ctl.is_null() {
                    direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
                }
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::civ_choice_ffi::dispatch(&mut host, civ_choice::EVENT_SELECT);
            }
            civ_choice::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::civ_choice_ffi::dispatch(&mut host, event);
            }
        },
    }
}
