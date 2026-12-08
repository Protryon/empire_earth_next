//! Live toolkit host adapters for the scenario editor shell, sub-screens, and triggers editor.

#[cfg(not(test))]
use ee_ui::direct::{self, Cpp};

#[cfg(not(test))]
use super::super::{editor_subscreens, editor_triggers, hud, scenario_editor};
#[cfg(not(test))]
use super::hud::LiveHudHost;

#[cfg(not(test))]
pub(crate) struct LiveScenarioEditorHost(pub(crate) Cpp);

#[cfg(not(test))]
impl scenario_editor::ScenarioEditorHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut i = 0isize;
        while let Some(line) = direct::list_line(ctl, i) {
            lines.push(String::from_utf8_lossy(&line).into_owned());
            i += 1;
        }
        lines
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        use crate::screens::settings_form::SettingsHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        let (rc, sel) = host.list_selection(control);
        (rc == 0).then_some(sel as usize)
    }

    fn is_checked(&mut self, control: u32) -> bool {
        use crate::screens::settings_form::SettingsHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        host.checkbox(control)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false)
    }

    fn active_tab_index(&mut self) -> usize {
        crate::sim_driver::sed_host::slot(crate::screens::editor_form::EE_SCREENS_SEFM_CURRENT_TAB)
    }

    fn ui_hidden(&mut self) -> bool {
        let ctl = scenario_editor::CTL_HIDE_UI_CHECKBOX;
        self.is_visible(ctl) && !self.is_checked(ctl)
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        <LiveHudHost as hud::HudHost>::minimap(&mut LiveHudHost(self.0), rect_w, rect_h)
    }
}

#[cfg(not(test))]
pub(crate) fn read_scenario_editor_snapshot(form: Cpp) -> scenario_editor::Snapshot {
    scenario_editor::Snapshot::read(&mut LiveScenarioEditorHost(form))
}

#[cfg(not(test))]
pub(crate) fn dispatch_scenario_editor_action(form: Cpp, action: scenario_editor::Action) {
    match action {
        scenario_editor::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        scenario_editor::Action::TriggerControl(control) => {
            if (scenario_editor::CTL_TAB_BASE..scenario_editor::CTL_TAB_BASE + 7).contains(&control) {
                let tab_idx = control - scenario_editor::CTL_TAB_BASE;
                let btn = crate::sim_driver::sed_host::slot(
                    crate::screens::editor_form::EE_SCREENS_SEFM_TAB_BUTTON + tab_idx,
                );
                crate::sim_driver::sed_host::shell_op(
                    btn,
                    crate::screens::shells_editor::EE_SCREENS_SKOP_CHECK_DIRECT,
                    0,
                    0,
                );
            } else {
                let ctl = direct::control(form, control);
                if !ctl.is_null() {
                    let mut f = [0.0f32; 4];
                    direct::control_virtual(ctl, ee_ui::obj::EeUiOp::ButtonUp, 0, 0, &mut f);
                }
            }
        }
        scenario_editor::Action::SelectListLine { control, line } => {
            let ctl = direct::control(form, control);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
            }
        }
        scenario_editor::Action::SelectPlayer(idx) => {
            let ctl = direct::control(form, scenario_editor::CTL_PLAYER_COMBO);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, idx as isize, 0);
            }
        }
    }
}

#[cfg(not(test))]
impl editor_subscreens::EditorSubscreensHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        <Self as scenario_editor::ScenarioEditorHost>::string(self, id)
    }

    fn label_text(&mut self, control: u32) -> String {
        <Self as scenario_editor::ScenarioEditorHost>::label_text(self, control)
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        <Self as scenario_editor::ScenarioEditorHost>::list_lines(self, control)
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        <Self as scenario_editor::ScenarioEditorHost>::list_selection(self, control)
    }

    fn is_checked(&mut self, control: u32) -> bool {
        <Self as scenario_editor::ScenarioEditorHost>::is_checked(self, control)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        <Self as scenario_editor::ScenarioEditorHost>::is_visible(self, control)
    }

    fn active_tab_index(&mut self) -> usize {
        <Self as scenario_editor::ScenarioEditorHost>::active_tab_index(self)
    }
}

#[cfg(not(test))]
pub(crate) fn read_editor_subscreens_snapshot(form: Cpp) -> editor_subscreens::Snapshot {
    editor_subscreens::Snapshot::read(&mut LiveScenarioEditorHost(form))
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_subscreens_action(form: Cpp, action: editor_subscreens::Action) {
    match action {
        editor_subscreens::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_subscreens::Action::TriggerControl(control) => {
            if (editor_subscreens::CTL_TAB_BASE..editor_subscreens::CTL_TAB_BASE + 7).contains(&control) {
                let tab_idx = control - editor_subscreens::CTL_TAB_BASE;
                let btn = crate::sim_driver::sed_host::slot(
                    crate::screens::editor_form::EE_SCREENS_SEFM_TAB_BUTTON + tab_idx,
                );
                crate::sim_driver::sed_host::shell_op(
                    btn,
                    crate::screens::shells_editor::EE_SCREENS_SKOP_CHECK_DIRECT,
                    0,
                    0,
                );
            } else {
                let ctl = direct::control(form, control);
                if !ctl.is_null() {
                    let mut f = [0.0f32; 4];
                    direct::control_virtual(ctl, ee_ui::obj::EeUiOp::ButtonUp, 0, 0, &mut f);
                }
            }
        }
        editor_subscreens::Action::SelectPlayer(idx) => {
            let ctl = direct::control(form, editor_subscreens::CTL_PLAYER_COMBO);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, idx as isize, 0);
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn is_editor_triggers_tab_active(form: Cpp) -> bool {
    scenario_editor::ScenarioEditorHost::active_tab_index(&mut LiveScenarioEditorHost(form)) == 4
}

#[cfg(not(test))]
struct LiveEditorTriggersHost(Cpp);

#[cfg(not(test))]
impl editor_triggers::EditorTriggersHost for LiveEditorTriggersHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut i = 0isize;
        while let Some(line) = direct::list_line(ctl, i) {
            lines.push(String::from_utf8_lossy(&line).into_owned());
            i += 1;
        }
        lines
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        use crate::screens::settings_form::SettingsHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        let (rc, sel) = host.list_selection(control);
        (rc == 0).then_some(sel as usize)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false)
    }

    fn is_checked(&mut self, control: u32) -> bool {
        use crate::screens::settings_form::SettingsHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        host.checkbox(control)
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        <LiveHudHost as hud::HudHost>::minimap(&mut LiveHudHost(self.0), rect_w, rect_h)
    }
}

#[cfg(not(test))]
pub(crate) fn read_editor_triggers_snapshot(form: Cpp) -> editor_triggers::Snapshot {
    editor_triggers::Snapshot::read(&mut LiveEditorTriggersHost(form))
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_triggers_action(form: Cpp, action: editor_triggers::Action) {
    match action {
        editor_triggers::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_triggers::Action::ScenarioControlEvent { control, event } => {
            let entity = direct::control(form, control);
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_triggers::Action::SelectListLine { control, line, event } => {
            let ctl = direct::control(form, control);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
            }
            if let Some(ev) = event {
                let mut host = crate::screens::menus_ffi::Form(form, ctl);
                crate::screens::scenario_editor_ffi::dispatch(&mut host, ev);
            }
        }
        editor_triggers::Action::TriggerControl(control) => {
            if (scenario_editor::CTL_TAB_BASE..scenario_editor::CTL_TAB_BASE + 7).contains(&control) {
                let tab_idx = control - scenario_editor::CTL_TAB_BASE;
                let btn = crate::sim_driver::sed_host::slot(
                    crate::screens::editor_form::EE_SCREENS_SEFM_TAB_BUTTON + tab_idx,
                );
                crate::sim_driver::sed_host::shell_op(
                    btn,
                    crate::screens::shells_editor::EE_SCREENS_SKOP_CHECK_DIRECT,
                    0,
                    0,
                );
            } else {
                let ctl = direct::control(form, control);
                if !ctl.is_null() {
                    let mut f = [0.0f32; 4];
                    direct::control_virtual(ctl, ee_ui::obj::EeUiOp::ButtonUp, 0, 0, &mut f);
                }
            }
        }
        editor_triggers::Action::SetEditText { control, text, commit_event } => {
            use crate::screens::menus::MenuHost;
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            host.set_edit_text(control, text.as_bytes());
            if let Some(ev) = commit_event {
                let ctl = direct::control(form, control);
                let mut ev_host = crate::screens::menus_ffi::Form(form, ctl);
                crate::screens::scenario_editor_ffi::dispatch(&mut ev_host, ev);
            }
        }
    }
}
