//! A pass of the UI thread over the screens: what is up, in which order, and what each shows.

use super::*;

#[cfg(not(test))]
/// The top form and its id (0 when there is none).
pub(super) fn top_form() -> (Option<FormKey>, u32) {
    world_stack::current().map_or((None, 0), |form| (Some(form.key()), form.id()))
}

/// The UI thread, before each window event: the iced screens up (and the forms the toolkit draws), each new one's
/// texts, each other one's refreshes, and the screen actions the top screen sent; then the pass counted (the
/// fixture's [`await_pump`]). Only on the window pump's thread: the pass reads the toolkit's forms and the screens'
/// shared scratch and runs their actions, which are that thread's (a pass from another thread raced it).
#[cfg(not(test))]
pub fn pump_begin(sim_world: &mut ee_sim::World) {
    if !ee_base::ts::on_pump_thread() {
        debug_out("iced: pump_begin off the UI thread ignored\n");
        return;
    }
    crate::fixture::scene::panic_if_asked(crate::fixture::scene::PanicOn::Ui);
    pump_pass(sim_world);
    mailbox(|m| m.pumps = m.pumps.wrapping_add(1));
}

/// Waits up to `timeout` for the UI thread to finish a pump of the iced screens begun after this call (a thread's
/// wait for the screens to follow a change it made, the fixture's) -> whether one finished.
pub fn await_pump(timeout: std::time::Duration) -> bool {
    let start = mailbox(|m| m.pumps);
    let end = std::time::Instant::now() + timeout;
    loop {
        // two passes: the one under way at the call may have begun before the change
        if mailbox(|m| m.pumps).wrapping_sub(start) >= 2 {
            return true;
        }
        if std::time::Instant::now() >= end {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[cfg(not(test))]
pub(super) fn pump_pass(sim_world: &mut ee_sim::World) {
    hud_model::dialog::pump();
    bridge::mod_form::run(sim_world);
    if let Some(copied) = mailbox(|m| m.clipboard_out.take()) {
        ee_base::plat_winit::set_clipboard_text(&copied);
    }
    let (stack, ids, top_form, was, opened, modal_changed) = crate::gamecpp::with_world_read_lock(|| {
        let stack = iced_stack();
        let ids: Vec<ScreenId> = stack.iter().map(|&(screen, _)| screen).collect();
        sync_top_covered();
        // the fixture's iclick / itype name the screen's form: a lobby screen stands in for the lobby's own window (its
        // stack entry carries the toolkit's form under the lobby), so it names its own
        let top_form = stack.last().map_or(0, |&(screen, form)| {
            if lobby_screens::is_lobby_screen(screen) {
                screen.toolkit_form().unwrap_or(lan_lobby::FORM_LAN_LOBBY)
            } else if screen.is_model_backed() {
                screen.toolkit_form().unwrap_or(0)
            } else {
                form_id_of(form)
            }
        });
        if let Some(covers) = areas_over_hud(&ids, &bridge::mod_form::areas()) {
            mailbox(|m| m.hud.covering_rects = covers);
        }
        let (was, modal_changed) = mailbox(|m| (m.stack.clone(), std::mem::take(&mut m.modal_changed)));
        let mut opened = Vec::new();
        for &screen in &ids {
            if was.contains(&screen) && !(modal_changed && screen == ScreenId::ModalDialog) {
                bridge::menus::poll_screen(screen, sim_world);
            } else {
                opened.push(bridge::menus::read_opened(screen, sim_world));
            }
        }
        (stack, ids, top_form, was, opened, modal_changed)
    });
    if ids != was {
        // the UI thread's half of a screen change (the graphics thread logs its layers as it draws them): a screen
        // that never shows has this line and not the other
        debug_out(&format!("iced: stack {ids:?} published\n"));
    }
    let Some(music) = mailbox(|m| {
        // A load can publish its splash after this poll read the previous screens.
        if m.stack != was {
            return None;
        }
        let music = m.uncovered_music(ids.last().copied());
        m.publish_stack(ids, top_form, opened, modal_changed);
        Some(music)
    }) else {
        return;
    };
    if let Some(top) = music {
        play_row_music(top);
    }
    let Some(&sender) = stack.last() else { return };
    bridge::dispatch_actions(sender, || crate::gamecpp::with_world_read_lock(iced_stack).last().copied(), sim_world);
}

/// The toolkit id of `form` (0 for none).
#[cfg(not(test))]
pub(super) fn form_id_of(form: Option<FormKey>) -> u32 {
    form.and_then(crate::ui_runtime::world_form::get).map_or(0, |f| f.id())
}

/// Visible layers, bottom first. Lobby layers replace the underlying world forms.
#[cfg(not(test))]
pub(super) fn iced_stack() -> Vec<(ScreenId, Option<FormKey>)> {
    if let Some(lobby) = lobby_screens::lobby_screens() {
        let (top, _) = top_form();
        return lobby.into_iter().map(|screen| (screen, top)).collect();
    }
    if crate::ui_runtime::ui_objects::manager().is_none() {
        return Vec::new();
    }
    let stack = world_stack::stack_snapshot();
    let mut toolkit = Vec::with_capacity(stack.len());
    let mut visible = Vec::new();
    for (index, (form, shown)) in stack.into_iter().enumerate() {
        let id = form.id();
        toolkit.push(id);
        if shown {
            visible.push((id, Some(form.key()), index));
        }
    }
    let layers = visible_layers(&visible, |&(id, _, _)| screen_for(id));
    let toolkit_iced: Vec<(ScreenId, Option<FormKey>, usize)> =
        layers.into_iter().map(|(screen, (_, form, index))| (screen, form, index)).collect();
    // Model-backed screens are interleaved with the world stack and have no form key.
    let drawn = mailbox(|m| {
        m.nav.prune(&toolkit);
        m.nav.drawn(&toolkit)
    });
    nav::merge(&toolkit_iced, &drawn, None)
}

/// The areas of the screens open over the HUD, `ids` being the stack from the bottom up and `mod_forms` the areas of
/// the mods' forms. None without the HUD.
pub(super) fn areas_over_hud(ids: &[ScreenId], mod_forms: &[[f32; 4]]) -> Option<Vec<[f32; 4]>> {
    let hud = ids.iter().position(|&id| id == ScreenId::Hud)?;
    let areas = |id: &ScreenId| if *id == ScreenId::ModForm { mod_forms.to_vec() } else { vec![id.area()] };
    Some(ids[hud + 1..].iter().flat_map(areas).collect())
}

/// The active scenario editor tab selects the shell, a sub-dialog, or the trigger page.
#[cfg(not(test))]
pub(super) fn screen_for(id: u32) -> Option<ScreenId> {
    if id == FORM_SCENARIO_EDITOR {
        let tab = crate::editor::editor_form_ffi::editor_snapshot().current_tab;
        return Some(editor_screen(
            tab == crate::editor::editor_groups::EditorPage::Triggers,
            editor_subscreens::is_subscreen_tab(tab),
        ));
    }
    ScreenId::from_form(id)
}

/// Map-editing tabs leave clicks over the map to the editor shell.
pub(super) const fn editor_screen(triggers_tab: bool, sub_dialog_tab: bool) -> ScreenId {
    if triggers_tab {
        ScreenId::EditorTriggers
    } else if sub_dialog_tab {
        ScreenId::EditorSubscreens
    } else {
        ScreenId::ScenarioEditor
    }
}

/// Resolve the visible top segment. Dialogs sharing a layer use the uppermost form.
pub(super) fn visible_layers<T: Copy>(visible: &[T], screen_of: impl Fn(&T) -> Option<ScreenId>) -> Vec<(ScreenId, T)> {
    let mut layers: Vec<(ScreenId, T)> = Vec::new();
    for form in visible.iter().rev() {
        let Some(screen) = screen_of(form) else { break };
        if !layers.iter().any(|(s, _)| s.layer() == screen.layer()) {
            layers.push((screen, *form));
        }
    }
    layers.reverse();
    layers
}
