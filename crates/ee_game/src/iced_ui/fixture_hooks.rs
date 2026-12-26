//! What the test fixture reads of the screens and clicks in them.

use super::*;

/// The poll runs on the fixture thread. Let the UI pump dispatch world actions
/// alongside real clicks, with access to the form that owns the fields.
pub(crate) fn fixture_screen_event(screen: ScreenId, event: u32) -> bool {
    if let Some(action) = fixture_world_action(screen, event) {
        return mailbox(|m| m.queue_fixture_action(screen, action));
    }
    if nav_top() == Some(screen) {
        // (a number that is no event's does nothing)
        if let Some(event) = MenuEvent::from_number(event) {
            queue_nav_event(event);
        }
    } else {
        return false;
    }
    true
}

impl mailbox::Mailbox {
    /// Only target the published, uncovered form. A subsequent screen change
    /// discards its pending actions in `publish_stack`.
    pub(super) fn queue_fixture_action(&mut self, screen: ScreenId, action: actions::ScreenAction) -> bool {
        if self.stack.last() != Some(&screen) || self.top_form != Some(screen) {
            return false;
        }
        self.outbox.push(action);
        true
    }
}

pub(super) fn fixture_world_action(screen: ScreenId, event: u32) -> Option<actions::ScreenAction> {
    use crate::editor::scenario_editor::ScenarioEvent;
    use crate::hud::main_game::MainGameEvent;
    use crate::menu::main_game_options::OptionsEvent;
    use actions::{EditorAction, InGameAction, ScreenAction};
    if let (ScreenId::Hud, Some(event)) = (screen, MainGameEvent::from_number(event)) {
        return Some(ScreenAction::InGame(InGameAction::Hud(hud::Action::MainGameEvent(event))));
    }
    if let (ScreenId::Hud, Some(event)) = (screen, OptionsEvent::from_number(event)) {
        return Some(ScreenAction::InGame(InGameAction::Hud(hud::Action::OptionsEvent(event))));
    }
    let event = ScenarioEvent::from_number(event).filter(|_| screen == ScreenId::ScenarioEditor)?;
    Some(ScreenAction::Editor(EditorAction::ScenarioEditor(scenario_editor::Action::ScenarioEvent(event))))
}

/// The combo boxes and check boxes of the game setup, while it is the top screen of all.
pub(crate) fn fixture_lobby_view() -> Option<LobbyFixtureView> {
    (nav_top() == Some(ScreenId::RandomMap)).then(|| with_lobby(|m| m.fixture_view()))
}

/// The fixture's combo boxes (index, selection, lines) and check boxes (index, checked) of the lobby's form.
pub(crate) type LobbyFixtureView = crate::lobby::setup_model::FixtureView;

/// The fixture's model-backed commands: a control's line picked, checked (a radio button: clicked), clicked, set to
/// a value (a slider) or given a number as its text (an edit box).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FixtureAct {
    Pick(u32),
    Check(bool),
    Click,
    Range(i32),
    Number(u32),
}

/// The list boxes of the model-backed top screen of all, when its model keeps them (the
/// campaign editor's): each control's selection, if it has one, and lines (the fixture's `list` lines).
pub(crate) fn fixture_nav_lists() -> Option<nav::ListView> {
    let screen = nav_top()?;
    mailbox(|m| m.nav.model_of(screen).map(|model| model.list_view()))
}

/// The fixture's act on control `control` of the model-backed `screen` (the lobby's or the settings'), queued for
/// the UI thread as the screen's action, or on the campaign editor's model as the toolkit's list and edit box took the
/// fixture's `lselect` and `editnum` -> whether it is the top screen of all and has such a control.
pub(crate) fn fixture_model_act(screen: ScreenId, control: u32, act: FixtureAct) -> bool {
    use crate::lobby::setup_model::LobbyAct;
    if nav_top() != Some(screen) {
        return false;
    }
    if screen == ScreenId::CampaignEditor {
        return match act {
            // `ChangeSelection(line, true, ..)`: the list's event fires when the selection changed
            FixtureAct::Pick(line) => {
                let lines =
                    mailbox(|m| m.nav.model_of(ScreenId::CampaignEditor).map(|model| model.list_count(control)))
                        .unwrap_or(0);
                line < lines && nav_list_select(ScreenId::CampaignEditor, control, line)
            }
            FixtureAct::Number(n) => mailbox(|m| {
                m.nav
                    .model_of(ScreenId::CampaignEditor)
                    .map(|model| model.set_edit_text(control, n.to_string().as_bytes()))
            })
            .is_some(),
            _ => false,
        };
    }
    let action: actions::ScreenAction = match screen {
        ScreenId::RandomMap => {
            let act = match act {
                FixtureAct::Pick(line) => LobbyAct::Pick(line),
                FixtureAct::Check(checked) => LobbyAct::Check(checked),
                FixtureAct::Click => LobbyAct::Click,
                FixtureAct::Range(_) | FixtureAct::Number(_) => return false,
            };
            let Some(control) = crate::lobby::lobby_form::Control::from_number(control) else { return false };
            actions::SetupAction::LobbyAct { control, act }.into()
        }
        ScreenId::Settings => {
            let Some(action) = with_settings(|m| settings::Action::from_fixture(m, control, act)) else {
                return false;
            };
            actions::MenuAction::Settings(action).into()
        }
        _ => return false,
    };
    mailbox(|m| m.outbox.push(action));
    true
}

/// The fixture's `lselect` on list `control` of the model-backed `screen`, the top screen of all -> whether it was.
pub(crate) fn fixture_nav_list_select(screen: ScreenId, control: u32, line: u32) -> bool {
    let has_list = with_nav_model(screen, |m| m.has_list(control));
    has_list == Some(true) && nav_list_select(screen, control, line)
}

/// The fixture's view of the settings' model while they are the top screen.
pub(crate) fn fixture_settings_view() -> Option<crate::menu::settings_model::FixtureView> {
    (nav_top() == Some(ScreenId::Settings)).then(|| with_settings(|m| m.fixture_view()))
}

/// The open screens, bottom to top. A live test names one by its form's number ([`ScreenId::toolkit_form`]).
pub(crate) fn fixture_navigation() -> Vec<ScreenId> {
    mailbox(|m| m.nav.merged(&m.world_forms))
}

/// Match the HUD's input routing. Reject order clicks when another screen is up,
/// input is still starting, or the pointer is captured by the UI.
pub(crate) fn fixture_mouseover(owner: &crate::sim_world::WorldCell) -> Option<i64> {
    let pointer = Some(&owner.mouse).filter(|mouse| mouse.present())?.position();
    let point = Point::new(pointer.x, pointer.y);
    mailbox(|m| hud_mouseover(m, point))
}

pub(super) fn hud_mouseover(m: &mailbox::Mailbox, point: Point) -> Option<i64> {
    if m.stack.last() != Some(&ScreenId::Hud)
        || m.top_form != Some(ScreenId::Hud)
        || m.hud_mouse_captured
        || m.hud_hit_rects.is_empty()
    {
        return None;
    }
    if !hud::is_point_in_rects(point, &m.hud_hit_rects) {
        return Some(-1);
    }
    let key = m.probed.iter().rev().find(|p| !p.key.is_empty() && p.bounds.contains(point)).map(|p| p.key);
    // -1 is the game view. -2 is a HUD panel without its own numeric slot.
    let slot = key.and_then(|key| m.hud_db.as_ref()?.controls.iter().find(|c| c.control.probe_key() == key));
    Some(slot.map_or(-2, |c| i64::from(c.control.number())))
}

/// Extended iced probed editor state: `(tab, trigger_sub, players_page, ui_hidden)`.
///
/// - `tab`: `0=Map, 1=Elevation, 2=Terrain, 3=Units, 4=Triggers, 5=Players, 6=Instructions`.
/// - `trigger_sub`: `0..=4` when on Triggers, else `-1`.
/// - `players_page`: `0=Page1, 1=Page2, 2=AI, 3=Tech, 4=Options` when on Players, else `-1`.
/// - `ui_hidden`: `1` when the editor workbench is hidden via Hide UI, else `0`.
pub fn probed_editor_state_ext(probed: &[ee_iced::Probed]) -> Option<(i32, i32, i32, i32)> {
    let has = |key: &str| probed.iter().any(|p| p.key == key);

    // 1. EditorTriggers screen (`et_*` body widgets — always editor tab 4).
    if has("et_entry_tree") || has("et_btn_new") || has("et_chk_hide_ui") {
        let ui_hidden = i32::from(has("et_chk_hide_ui") && !has("et_entry_tree") && !has("et_btn_new"));
        let sub = if ui_hidden != 0 {
            -1
        } else if has("et_cond_type_combo") {
            1
        } else if has("et_eff_type_combo") || has("et_action_palette") || has("et_effect_props") {
            2
        } else if has("et_obj_mode_map")
            || has("et_obj_mode_spec")
            || has("et_object_props")
            || has("et_object_unit_list")
        {
            3
        } else if has("et_area_mode_combo") || has("et_area_center_cam") || has("et_area_props") {
            4
        } else {
            0
        };
        return Some((4, sub, -1, ui_hidden));
    }

    // 2. EditorSubscreens full-view tabs (`esub_*` body widgets).
    if has("esub_tech_player_label") || has("esub_tech_enabled_list") {
        return Some((5, -1, 3, 0));
    }
    if has("esub_players_general")
        || has("esub_players_diplomacy")
        || has("esub_players_ai")
        || has("esub_players_options")
        || has("esub_players_set_all")
        || has("esub_players_page_general")
    {
        let pp = if has("esub_players_page2_body") {
            1
        } else if has("esub_players_ai_body") {
            2
        } else if has("esub_players_options_body") {
            4
        } else {
            0
        };
        return Some((5, -1, pp, 0));
    }
    if has("esub_instr_media") || has("esub_instr_texts") || has("esub_instr_import") {
        return Some((6, -1, -1, 0));
    }

    // 3. ScenarioEditor bottom-panel tabs (`se_*` body widgets — never the always-present bottom tab strip).
    if has("se_chk_hide_ui") && !has("se_tab_map") {
        return Some((0, -1, -1, 1));
    }
    if has("se_btn_create_map") {
        return Some((0, -1, -1, 0));
    }
    if has("se_elev_hills") || has("se_elev_cliffs") || has("se_elev_cliff_paths") || has("se_elevation_props") {
        return Some((1, -1, -1, 0));
    }
    if has("se_terrain_mode_paint") || has("se_terrain_mode_bulldozer") || has("se_terrain_palette") {
        return Some((2, -1, -1, 0));
    }
    if has("se_unit_palette") || has("se_unit_props") {
        return Some((3, -1, -1, 0));
    }
    if has("se_trigger_tree") || has("se_trigger_props") {
        return Some((4, -1, -1, 0));
    }
    if has("se_player_props") {
        return Some((5, -1, -1, 0));
    }

    None
}

/// Derives iced's own drawn editor tab and trigger sub-screen `(tab, trigger_sub)` purely from iced's rendered
/// widget probe tree (`probed`), independent of any toolkit slot.
pub fn probed_editor_state(probed: &[ee_iced::Probed]) -> Option<(i32, i32)> {
    probed_editor_state_ext(probed).map(|(tab, sub, _, _)| (tab, sub))
}

/// The fixture's `ui-state.txt` lines for the screen: `iced <n> <key> <x> <y> <width> <height>` (the game's pixels),
/// `iced_lan selected <0|1> joinable <0|1>` while the LAN lobby is the top screen (its selection and Join),
/// `checked <0|1>` after the bounds for Players page checkboxes,
/// plus `iced_editor_tab <tab> iced_trigger_sub <sub>` derived from iced's own probed widget tree on editor screens.
pub fn fixture_lines() -> String {
    #[cfg(not(test))]
    let live_form = nav_top().or_else(top_world_form);
    mailbox(|m| {
        if m.stack.is_empty() {
            return String::new();
        }
        let mut out = format!("iced_top_form {}\n", m.top_form.map_or(0, ScreenId::number));
        #[cfg(not(test))]
        #[cfg(not(target_os = "emscripten"))]
        if m.crossplay.is_some() {
            out.push_str(&m.crossplay_status);
        }
        out.push_str(&format!("iced_drawn {}", m.drawn_frames));
        for screen in &m.drawn {
            out.push_str(&format!(" {screen:?}"));
        }
        out.push('\n');
        out.push_str(&format!("iced_help {}\n", u8::from(m.help_shown)));
        out.push_str(&format!("iced_pumps {}\n", m.pumps));
        if let Some((selected, joinable)) = m.lan_selection {
            out.push_str(&format!("iced_lan selected {} joinable {}\n", u8::from(selected), u8::from(joinable)));
        }
        #[cfg(not(test))]
        if m.top_form != live_form && !m.stack.last().is_some_and(|&s| lobby_screens::is_lobby_screen(s)) {
            return out;
        }
        if let Some((tab, sub, pp, hidden)) = probed_editor_state_ext(&m.probed) {
            out.push_str(&format!(
                "iced_editor_tab {tab} iced_trigger_sub {sub} iced_players_page {pp} iced_ui_hidden {hidden}\n"
            ));
        }
        for (n, p) in m.probed.iter().enumerate() {
            let b = p.bounds;
            out.push_str(&format!(
                "iced {n} {} {} {} {} {}",
                p.key,
                b.x.round(),
                b.y.round(),
                b.width.round(),
                b.height.round()
            ));
            if matches!(p.key, "esub_players_ai_check" | "esub_players_option_check")
                && matches!(p.label.as_str(), "0" | "1")
            {
                out.push_str(" checked ");
                out.push_str(&p.label);
            }
            out.push('\n');
        }
        out
    })
}

/// The foremost box's mode for the live fixture.
#[cfg(not(test))]
pub fn fixture_modal_dialog_mode() -> Option<modal_dialog::DialogMode> {
    mailbox(|m| m.nav.modal().map(|model| model.snapshot.mode))
}

/// The foremost modal dialog's message (the fixture's `modal_dialog text` line), so a run can tell which message
/// interrupted it.
#[cfg(not(test))]
pub fn fixture_modal_dialog_text() -> Option<String> {
    mailbox(|m| m.nav.modal().map(|model| model.snapshot.message.clone()))
}

/// The loading screen ([`ScreenId::Splash`], model-backed), read from its model as the iced screen reads it: the fixture's
/// `splash` line ([`splash::fixture_line`]).
#[cfg(not(test))]
#[cfg(not(target_os = "emscripten"))]
pub fn fixture_splash_line() -> String {
    splash::fixture_line(&bridge::menus::read_splash_snapshot())
}

/// The chat input's fixture line, while it is the top screen: `chat_input observer <0|1> radios <n>` (the observer
/// answer the screens read, and how many of the four recipient radios its open left shown on its model).
#[cfg(not(test))]
pub fn fixture_chat_input_line() -> Option<String> {
    if nav_top() != Some(ScreenId::ChatInput) {
        return None;
    }
    mailbox(|m| chat_input_line(m.nav.model_of(ScreenId::ChatInput)?))
}

pub(super) fn chat_input_line(model: &nav::Model) -> Option<String> {
    let observer = model.chat_observer?;
    let shown = chat_input::Recipient::ALL.into_iter().filter(|r| model.shown(r.control()) != Some(false)).count();
    Some(format!("chat_input observer {} radios {shown}\n", u8::from(observer)))
}

/// The fixture's `iclick`: a left click at the centre of the top screen's probed widget `n`.
pub fn fixture_click(screen: ScreenId, n: usize) -> bool {
    click_probe(screen, |probes| probes.get(n))
}

/// The numeric `click` command on the HUD must hit a widget actually shown for this selection.
pub(crate) fn fixture_hud_click(screen: ScreenId, slot: u32) -> bool {
    let key = hud::Control::from_number(slot).probe_key();
    screen == ScreenId::Hud && !key.is_empty() && click_probe(screen, |probes| probes.iter().find(|p| p.key == key))
}

/// Read the action binding and its last rendered position in the same mailbox transaction.
pub(crate) fn fixture_command_center(command: crate::hud::command_panel::Command) -> Option<(f32, f32)> {
    mailbox(|m| {
        if m.stack.last() != Some(&ScreenId::Hud) || m.top_form != Some(ScreenId::Hud) {
            return None;
        }
        m.hud.fixture_command_center(command, &m.probed)
    })
}

pub(super) fn click_probe(screen: ScreenId, find: impl FnOnce(&[ee_iced::Probed]) -> Option<&ee_iced::Probed>) -> bool {
    mailbox(|m| {
        if m.stack.is_empty() || m.top_form != Some(screen) {
            return false;
        }
        let Some(centre) = find(&m.probed).map(|p| p.bounds.center()) else { return false };
        m.events.extend(ee_iced::events::click_at(centre).into_iter().map(|e| (e, Some(centre))));
        true
    })
}

/// The characters the fixture's `itype` clear deletes (more than any input takes).
pub(super) const MAX_FIXTURE_CLEAR: usize = 64;

/// The fixture's `itype`: a character typed into the focused input of the top screen (a key press with its
/// text), or, for `None`, the input's text deleted (End, then Backspace); false when `screen` is not it.
pub fn fixture_type(screen: ScreenId, ch: Option<char>) -> bool {
    use iced_core::keyboard::{self, key, Key, Location, Modifiers};
    let press = |key: Key, text: Option<&str>| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        })
    };
    let events: Vec<Event> = match ch {
        Some(c) => {
            let s = c.to_string();
            vec![press(Key::Character(s.as_str().into()), Some(&s))]
        }
        // the cursor to the end, then the text deleted back to its start (a select-all's Ctrl+A needs the key's
        // physical code, which a typed event has not)
        None => std::iter::once(press(Key::Named(key::Named::End), None))
            .chain((0..MAX_FIXTURE_CLEAR).map(|_| press(Key::Named(key::Named::Backspace), None)))
            .collect(),
    };
    mailbox(|m| {
        if m.stack.is_empty() || m.top_form != Some(screen) {
            return false;
        }
        m.events.extend(events.into_iter().map(|e| (e, None)));
        true
    })
}
