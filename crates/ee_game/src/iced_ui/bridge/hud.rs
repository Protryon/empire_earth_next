//! Live toolkit host adapter for the in-game HUD (`form 11`), and the executor of the in-game screens' actions (the
//! HUD and its dialogs: `run_in_game_action`, lane P3-3).

#[cfg(not(test))]
use ee_ui::direct::{self, Cpp};

#[cfg(not(test))]
use super::super::actions::InGameAction;
#[cfg(not(test))]
use super::super::mailbox::mailbox;
#[cfg(not(test))]
use super::super::{chat_input, diplomacy, hud, hud_model::{BarModel, ButtonModel}};

#[cfg(not(test))]
pub(super) struct LiveHudHost(pub(super) Cpp);

#[cfg(not(test))]
impl LiveHudHost {
    /// Whether status bar `control` is shown (`mDisplayMode != 0`: the visibility kind, still the control's).
    fn bar_shown(&self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        !ctl.is_null() && direct::with_fields(ctl, |f| f.mDisplayMode != 0).unwrap_or(false)
    }
}

/// Status bar `ctl`'s state (`EEUIFMGStatusBar`) for the HUD's model: its inner bar's range and value as the toolkit
/// clamped them, its value labels' line 0 and `mEnabled`.
#[cfg(not(test))]
pub(crate) fn bar_model(ctl: Cpp) -> BarModel {
    use ee_ui::statusobj::EeUiStatusBarCall as S;
    let refs = crate::screens::uit_direct::hud_status_bar_refs(ctl);
    let target = if !refs.bar.is_null() { refs.bar } else { ctl };
    let mut f = [0.0f32; 4];
    let range = direct::status_call(target, S::CurrentRangeValue, 0, 0, &mut f)
        .zip(direct::status_call(target, S::MaxRange, 0, 0, &mut f))
        .map(|(cur, max)| (cur as i32, max as i32));
    let line = |label: Cpp| {
        if label.is_null() {
            String::new()
        } else {
            String::from_utf8_lossy(&crate::screens::hud_direct::label_text(label)).into_owned()
        }
    };
    BarModel { range, value_top: line(refs.value_top), value_bottom: line(refs.value_bottom), enabled: refs.enabled }
}

/// Whether form 11's control `control` is a command button (`EEUIFMGStatusButton`).
#[cfg(not(test))]
fn is_command_button(control: u32) -> bool {
    (hud::CTL_ACTION_FIRST..hud::CTL_ACTION_FIRST + hud::CTL_ACTION_COUNT as u32).contains(&control)
        || (110..=205).contains(&control)
}

/// Form 11's control `control` (`ctl`)'s face for the HUD's model: the portrait's icon, a command button's icon,
/// dither and queue count; `None` for another control.
#[cfg(not(test))]
pub(crate) fn button_model(control: u32, ctl: Cpp) -> Option<ButtonModel> {
    if control == hud::CTL_PORTRAIT {
        let icon_id = crate::screens::uit_direct::hud_portrait_icon_id(ctl);
        return Some(ButtonModel { icon_id, ..ButtonModel::default() });
    }
    if !is_command_button(control) {
        return None;
    }
    let st = crate::screens::uit_direct::hud_status_button_state(ctl);
    Some(ButtonModel {
        icon_id: st.icon_id,
        disabled: st.draw_icon && !st.available,
        queue_count: if st.show_count { st.count } else { 0 },
    })
}

/// The HUD's open: the model's labels and status bars read once from form `form` (`db`'s controls); the game's writers
/// keep them from here ([`super::super::hud_label_written`], [`super::super::hud_bar_written`]).
#[cfg(not(test))]
fn seed_hud_model(form: Cpp, db: &hud::Form11Db) {
    let mut labels = Vec::new();
    let mut bars = Vec::new();
    let mut buttons = Vec::new();
    for def in &db.controls {
        let ctl = direct::control(form, def.index);
        if ctl.is_null() {
            continue;
        }
        match def.role {
            hud::ControlRole::Label | hud::ControlRole::Button | hud::ControlRole::Portrait => {
                let line = String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned();
                labels.push((def.index, line));
            }
            hud::ControlRole::StatusBar => bars.push((def.index, bar_model(ctl))),
            _ => {}
        }
        if let Some(button) = button_model(def.index, ctl) {
            buttons.push((def.index, button));
        }
    }
    mailbox(|m| m.hud.seed(labels, bars, buttons));
}

#[cfg(not(test))]
impl hud::HudHost for LiveHudHost {
    fn form_size(&mut self) -> (f32, f32) {
        direct::form_rect(self.0).map(|r| (r.width(), r.height())).unwrap_or((1024.0, 768.0))
    }

    fn background_state(&mut self, bg_id: u32) -> Option<(bool, [f32; 4])> {
        let bg = direct::form_background_by_id(self.0, bg_id);
        if bg.is_null() {
            return None;
        }
        direct::with_background(bg, |b| {
            (b.mIsVisible, [b.mRectangle.left, b.mRectangle.top, b.mRectangle.right, b.mRectangle.bottom])
        })
    }

    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        // the help strip is the toolkit's help pass's (the help kind); the other labels are the model's
        if control == hud::CTL_HELP_INFO {
            let ctl = direct::control(self.0, control);
            return String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned();
        }
        mailbox(|m| m.hud.label(control))
    }

    fn is_visible(&mut self, control: u32) -> bool {
        // the help strip while a model-backed screen covers the main game form (the pause menu, the chat log, the
        // chat input, diplomacy): the form's deactivation hid it, as when a toolkit form covered it, but the form stays
        // the toolkit's top and its mouse pass would show it again on a hover
        if control == hud::CTL_HELP_INFO && super::super::nav_top_form().is_some() {
            return false;
        }
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        let (shown, id) = direct::with_fields(ctl, |f| (f.mDisplayMode == 1, f.mId)).unwrap_or((false, 0));
        if !shown {
            return false;
        }
        let group = direct::form_entity_group_by_id(self.0, id);
        if !group.is_null() && direct::group_call(group, ee_ui::groupobj::EeUiEntityGroupCall::IsEnabled, 0) == 0 {
            return false;
        }
        true
    }

    fn control_rect(&mut self, control: u32) -> Option<[f32; 4]> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return None;
        }
        direct::with_fields(ctl, |f| [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom])
    }

    fn is_pressed(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mLeftButtonDown).unwrap_or(false)
    }

    fn status_bar(&mut self, control: u32) -> Option<(i32, i32)> {
        if !self.bar_shown(control) {
            return None;
        }
        mailbox(|m| m.hud.bar_range(control))
    }

    fn status_bar_detail(&mut self, control: u32) -> Option<hud::StatusBarDetail> {
        if !self.bar_shown(control) {
            return None;
        }
        Some(mailbox(|m| m.hud.bar_detail(control)))
    }

    fn button_icon_id(&mut self, control: u32) -> Option<i32> {
        mailbox(|m| m.hud.button(control).icon_id)
    }

    fn button_disabled(&mut self, control: u32) -> bool {
        mailbox(|m| m.hud.button(control).disabled)
    }

    fn button_queue_count(&mut self, control: u32) -> i32 {
        mailbox(|m| m.hud.button(control).queue_count)
    }

    fn attr_icon_indices(&mut self, control: u32) -> (Option<usize>, Option<usize>) {
        mailbox(|m| m.hud.attr_icons(control))
    }

    fn unit_icon_bar(&mut self) -> hud::UnitIconBarSnapshot {
        mailbox(|m| m.hud.icon_bar.clone())
    }

    fn portrait_progress(&mut self) -> hud::PortraitProgress {
        let ctl = direct::control(self.0, hud::CTL_PORTRAIT);
        if ctl.is_null() {
            return hud::PortraitProgress::default();
        }
        let rect = self.control_rect(hud::CTL_PORTRAIT).unwrap_or([0.0; 4]);
        let (training, improvement) = crate::screens::uit_direct::hud_portrait_progress(ctl, rect);
        hud::PortraitProgress { training, improvement }
    }

    fn control_help_id(&mut self, control: u32) -> u32 {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return 0;
        }
        direct::with_fields(ctl, |f| f.mStringTableID).unwrap_or(0)
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        // When the wgpu renderer is active, the graphics thread feeds the zero-readback GPU minimap view once per
        // frame (`rts::frame::poll_gpu_minimap`), so skip redundant CPU compositing on the UI thread.
        if crate::rts::frame::is_wgpu_engine() {
            return hud::MinimapSnapshot::default();
        }
        let (fw, fh) = self.form_size();
        match crate::screens::mm_direct::minimap_snapshot(
            fw.round().max(1.0) as u32,
            fh.round().max(1.0) as u32,
            rect_w,
            rect_h,
        ) {
            Some((width, height, pixels, camera_lines)) => hud::MinimapSnapshot {
                source: hud::MinimapSource::CpuPixels { width, height, pixels },
                camera_lines,
                show_camera_lines: true,
            },
            None => hud::MinimapSnapshot::default(),
        }
    }

    fn covering_rects(&mut self) -> Vec<[f32; 4]> {
        use ee_ui::managerobj::EeUiManagerCall;
        let manager = direct::manager_of(self.0);
        if manager.is_null() {
            return Vec::new();
        }
        let count = direct::manager_call(manager, EeUiManagerCall::FormCount, 0, 0, 0).max(0);
        let mut above = false;
        let mut rects = Vec::new();
        for i in 0..count {
            let form = direct::manager_stacked_form(manager, i as usize);
            if form.is_null() {
                continue;
            }
            if form == self.0 {
                above = true;
                continue;
            }
            if above && direct::manager_is_form_visible(manager, form) {
                if let Some(r) = direct::form_rect(form) {
                    rects.push([r.left, r.top, r.right, r.bottom]);
                }
            }
        }
        rects
    }
}

/// The HUD's snapshot when it opens: its model seeded from the form first.
#[cfg(not(test))]
pub(crate) fn open_hud_snapshot(form: Cpp) -> hud::Snapshot {
    let db = hud_db();
    seed_hud_model(form, &db);
    hud::Snapshot::read_with_db(&mut LiveHudHost(form), &db)
}

#[cfg(not(test))]
pub(crate) fn read_hud_snapshot(form: Cpp) -> hud::Snapshot {
    let db = hud_db();
    if std::env::var_os("EE_HUD_MODEL_CHECK").is_some() {
        // TEMP-HUD-CHECK
        for def in &db.controls {
            let ctl = direct::control(form, def.index);
            if ctl.is_null() || def.index == hud::CTL_HELP_INFO {
                continue;
            }
            match def.role {
                hud::ControlRole::Label | hud::ControlRole::Button | hud::ControlRole::Portrait => {
                    let c = String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned();
                    let m = mailbox(|m| m.hud.label(def.index));
                    if c != m {
                        super::super::debug_out(&format!("HUDCHECK label {} control {:?} model {:?}
", def.index, c, m));
                    }
                }
                hud::ControlRole::StatusBar => {
                    let c = bar_model(ctl);
                    let m = mailbox(|m| m.hud.bar_detail(def.index));
                    let mc = c.range.unwrap_or((0, 0));
                    if (mc.0, mc.1, &c.value_top, &c.value_bottom, c.enabled) != (m.cur, m.max, &m.value_top, &m.value_bottom, m.enabled) {
                        super::super::debug_out(&format!("HUDCHECK bar {} control {:?} model {:?}
", def.index, c, m));
                    }
                }
                _ => {}
            }
            if let Some(c) = button_model(def.index, ctl) {
                let m = mailbox(|m| m.hud.button(def.index));
                if c != m {
                    super::super::debug_out(&format!("HUDCHECK button {} control {:?} model {:?}
", def.index, c, m));
                }
            }
        }
    }
    hud::Snapshot::read_with_db(&mut LiveHudHost(form), &db)
}

/// Form 11's tables, loaded on the HUD's first read.
#[cfg(not(test))]
fn hud_db() -> hud::Form11Db {
    mailbox(|m| {
        if m.hud_db.is_none() {
            let loaded = hud::Form11Db::load_from_root(std::path::Path::new("."))
                .unwrap_or_else(|e| panic!("failed to load form 11 UI tables: {e}"));
            m.hud_db = Some(loaded);
        }
        m.hud_db.clone().expect("hud_db initialized")
    })
}

#[cfg(not(test))]
pub(crate) fn dispatch_hud_action(form: Cpp, action: hud::Action) {
    use ee_ui::controlobj::EeUiControlSlot as S;
    use ee_ui::ctlslots::{slot_of, NO_F};
    use ee_ui::formobj::EeUiFormCall;

    let set_form_mouse = |x: f32, y: f32| {
        let mut pts = [x, y, 0.0, 0.0];
        direct::form_call_f(form, EeUiFormCall::UpdateMouseLocation, 0, 0, &mut pts);
    };

    match action {
        hud::Action::MainGameEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::main_game_ffi::dispatch(&mut host, event);
        }
        hud::Action::OptionsEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::main_game_options_ffi::dispatch(&mut host, event);
        }
        hud::Action::TriggerControl { control, right_button, shift } => {
            let ctl = direct::control(form, control);
            if !ctl.is_null() {
                if let Some(r) = direct::with_fields(ctl, |f| {
                    [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom]
                }) {
                    set_form_mouse((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5);
                }
                run_trigger_control(right_button, shift, |is_right, modifiers| {
                    if !crate::screens::status_button::dispatch_live_click(form, ctl, is_right, modifiers) {
                        if is_right {
                            slot_of(ctl, S::MouseRButtonUp, 0, 0, &NO_F);
                        } else {
                            slot_of(ctl, S::ButtonUp, 0, 0, &NO_F);
                        }
                    }
                });
            }
        }
        hud::Action::Minimap(ev) => {
            let ctl = direct::control(form, hud::CTL_MINIMAP);
            if !ctl.is_null() {
                if let Some(r) = direct::with_fields(ctl, |f| {
                    [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom]
                }) {
                    let mx = r[0] + ev.u.clamp(0.0, 1.0) * (r[2] - r[0]);
                    let my = r[1] + ev.v.clamp(0.0, 1.0) * (r[3] - r[1]);
                    set_form_mouse(mx, my);
                }
                match ev.button {
                    ee_iced::MinimapButton::Right => {
                        slot_of(ctl, S::MouseRButtonDown, 0, 0, &NO_F);
                        slot_of(ctl, S::MouseRButtonUp, 0, 0, &NO_F);
                    }
                    ee_iced::MinimapButton::Left => {
                        slot_of(ctl, S::MouseLButtonDown, 0, 0, &NO_F);
                        slot_of(ctl, S::MouseLButtonUp, 0, 0, &NO_F);
                    }
                }
            }
        }
        hud::Action::UnitIconClick(click) => {
            let ctl = direct::control(form, hud::CTL_UNIT_ICON_BAR);
            if !ctl.is_null() {
                let (icon_w, spacing) = mailbox(|m| (m.hud.icon_bar.icon_w, m.hud.icon_bar.spacing));
                if let Some(r) = direct::with_fields(ctl, |f| {
                    [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom]
                }) {
                    let w = if icon_w > 1.0 { icon_w } else { (r[3] - r[1]).max(1.0) };
                    let step = w * spacing.clamp(0.05, 1.0) + 1.0;
                    let mx = (r[0] + (click.slot as f32 + 0.5) * step).clamp(r[0], r[2]);
                    let my = (r[1] + r[3]) * 0.5;
                    set_form_mouse(mx, my);
                }
                if click.right_button {
                    slot_of(ctl, S::MouseRButtonUp, 0, 0, &NO_F);
                } else {
                    slot_of(ctl, S::MouseLButtonUp, 0, 0, &NO_F);
                }
            }
        }
    }
}

/// Dispatches a HUD control trigger (`ButtonUp` / `MouseRButtonUp`) with the captured `shift`
/// modifier forwarded explicitly via [`crate::screens::status_button::ClickModifiers`].
pub(crate) fn run_trigger_control(
    right_button: bool,
    shift: bool,
    invoke_slot: impl FnOnce(bool, crate::screens::status_button::ClickModifiers),
) {
    invoke_slot(right_button, crate::screens::status_button::ClickModifiers { shift: Some(shift) });
}

/// One in-game action on `form` (the UI's lock held).
#[cfg(not(test))]
pub(super) fn run_in_game_action(form: Cpp, action: InGameAction) {
    match action {
        InGameAction::PauseMenuEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::main_game_options_ffi::dispatch(&mut host, event);
        }
        InGameAction::ChatEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::chat_ffi::dispatch(&mut host, event);
        }
        InGameAction::Hud(act) => dispatch_hud_action(form, act),
        InGameAction::Diplomacy(act) => match act {
            // the box set on the screen's model, which fires the event its open hung on the check or uncheck
            diplomacy::Action::ToggleCheckbox { control, checked } => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.op(crate::screens::settings_form::EE_SCREENS_OP_SET_CHECKBOX, control, checked as u32, 0, 0);
            }
            // the clicked button is the event's entity (its index, the model's)
            diplomacy::Action::TributeClick { control, event } => {
                super::super::with_nav_model(super::super::FORM_DIPLOMACY, |m| m.set_entity(control));
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::diplomacy_ffi::dispatch(&mut host, event);
            }
            diplomacy::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::diplomacy_ffi::dispatch(&mut host, event);
            }
        },
        InGameAction::ChatInput(act) => match act {
            chat_input::Action::SetEditText(text) => {
                use crate::screens::menus::MenuHost;
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.set_edit_text(chat_input::CTL_EDIT, text.as_bytes());
            }
            // the radio checked on the screen's model, which fires the event its open hung on the radio's check
            // (the recipients' chat type), as the toolkit's radio did
            chat_input::Action::SelectRecipient(control) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.op(crate::screens::settings_form::EE_SCREENS_OP_CHECK_RADIO, control, 0, 0, 0);
            }
            chat_input::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::chat_ffi::dispatch(&mut host, event);
            }
        },
    }
}
