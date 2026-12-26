//! One frame of the interface: the events in, the screens drawn, what is left over.

use super::*;

/// The top screen's clipboard on the graphics thread: what the UI thread read for a paste, and what the screen
/// copied (handed back to the UI thread, which owns the platform's clipboard).
#[derive(Default)]
pub(in crate::iced_ui) struct MailboxClipboard {
    pub(in crate::iced_ui) pasted: Option<String>,
    pub(in crate::iced_ui) copied: Option<String>,
}

impl iced_core::Clipboard for MailboxClipboard {
    fn read(&self, kind: iced_core::clipboard::Kind) -> Option<String> {
        (kind == iced_core::clipboard::Kind::Standard).then(|| self.pasted.clone()).flatten()
    }

    fn write(&mut self, kind: iced_core::clipboard::Kind, contents: String) {
        if kind == iced_core::clipboard::Kind::Standard {
            self.copied = Some(contents);
        }
    }
}

/// What a frame's draw leaves to drop once the graphics system is let go: the command gesture's copy it drew may
/// hold the facing arrow's last reference, whose release replays on the renderer (which takes the system).
#[must_use = "dropped once the graphics system is let go"]
pub struct FrameLeftovers(
    #[allow(dead_code, reason = "held only to be dropped later")] Option<crate::input::command_units::gesture::Gesture>,
);

/// The graphics thread, after the game's frame and before its pointer, holding the graphics system: the screens up
/// drawn into the frame, the top one given the input. What it leaves is dropped after the system is let go.
pub fn draw_frame(
    g: &mut ee_render::renderer::system::System,
    screens: &mut Screens,
    pointer: ee_base::math::types::Ge2DPoint,
) -> FrameLeftovers {
    let mut kept = None;
    draw_frame_into(g, screens, pointer, &mut kept);
    FrameLeftovers(kept)
}

fn draw_frame_into(
    g: &mut ee_render::renderer::system::System,
    Screens(slot): &mut Screens,
    pointer: ee_base::math::types::Ge2DPoint,
    kept: &mut Option<crate::input::command_units::gesture::Gesture>,
) {
    #[cfg(test)]
    let _ = kept; // (the tests draw no gesture)
    let (
        stack,
        mut clipboard,
        events,
        opened,
        updated_rmap,
        updated_fp,
        updated_civ,
        updated_hud,
        updated_save,
        updated_dip,
        updated_se,
        updated_cc,
        updated_cs,
        updated_civ_choice,
        updated_splash,
        updated_editor_sub,
        updated_camp_ed,
        updated_editor_triggers,
        updated_lan_lobby,
        updated_lobby_internet,
        updated_lobby_dialogs,
        updated_lobby_staging,
        updated_modal_dialog,
        updated_mod_form,
        sound_values,
    ) = mailbox(|m| {
        (
            m.stack.clone(),
            MailboxClipboard { pasted: m.clipboard_in.take(), copied: None },
            std::mem::take(&mut m.events),
            std::mem::take(&mut m.opened),
            m.updated_random_map.take(),
            m.updated_file_picker.take(),
            m.updated_civ_builder.take(),
            m.updated_hud.take(),
            m.updated_save_game.take(),
            m.updated_diplomacy.take(),
            m.updated_scenario_editor.take(),
            m.updated_custom_campaign.take(),
            m.updated_campaign_scenario.take(),
            m.updated_civ_choice.take(),
            m.updated_splash.take(),
            m.updated_editor_subscreens.take(),
            m.updated_campaign_editor.take(),
            m.updated_editor_triggers.take(),
            m.updated_lan_lobby.take(),
            m.updated_lobby_internet.take(),
            m.updated_lobby_dialogs.take(),
            m.updated_lobby_staging.take(),
            m.updated_modal_dialog.take(),
            m.updated_mod_form.take(),
            m.nav.model_of(ScreenId::DebugSound).map(|model| model.sound_values),
        )
    });
    if stack.is_empty() {
        // close what was up, so that a screen opening again starts fresh
        if let Some(rt) = slot.as_mut() {
            rt.arrange(&[]);
        }
        return;
    }
    let rt = slot.get_or_insert_with(|| Box::new(Runtime::new()));
    for texts in opened {
        if let Err((id, problem)) = rt.open(texts) {
            debug_out(&format!("iced: failed to load pictures for {} ({problem}).\n", id.name()));
        }
    }
    if let Some(snap) = updated_rmap {
        if let Some(r) = rt.find_layer(|s| match s {
            Screen::RandomMap(x) => Some(x),
            _ => None,
        }) {
            r.refresh_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_fp {
        if let Some(f) = rt.find_layer(|s| match s {
            Screen::FilePicker(x) => Some(x),
            _ => None,
        }) {
            f.set_snapshot(snap);
        }
    }
    if let Some(snap) = updated_civ {
        if let Some(c) = rt.find_layer(|s| match s {
            Screen::CivBuilder(x) => Some(x),
            _ => None,
        }) {
            c.refresh_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_hud {
        if let Some(h) = rt.find_layer(|s| match s {
            Screen::Hud(x) => Some(x),
            _ => None,
        }) {
            h.set_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_save {
        if let Some(s) = rt.find_layer(|s| match s {
            Screen::SaveGame(x) => Some(x),
            _ => None,
        }) {
            s.refresh_list(snap);
        }
    }
    if let Some(snap) = updated_dip {
        if let Some(d) = rt.find_layer(|s| match s {
            Screen::Diplomacy(x) => Some(x),
            _ => None,
        }) {
            d.set_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_se {
        if let Some(se) = rt.find_layer(|s| match s {
            Screen::ScenarioEditor(x) => Some(x),
            _ => None,
        }) {
            se.refresh_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_cc {
        if let Some(c) = rt.find_layer(|s| match s {
            Screen::CustomCampaign(x) => Some(x),
            _ => None,
        }) {
            c.set_snapshot(snap);
        }
    }
    if let Some(snap) = updated_cs {
        if let Some(c) = rt.find_layer(|s| match s {
            Screen::CampaignScenario(x) => Some(x),
            _ => None,
        }) {
            c.refresh_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_civ_choice {
        if let Some(c) = rt.find_layer(|s| match s {
            Screen::CivChoice(x) => Some(x),
            _ => None,
        }) {
            c.set_snapshot(snap);
        }
    }
    if let Some(snap) = updated_splash {
        if let Some(s) = rt.find_layer(|s| match s {
            Screen::Splash(x) => Some(x),
            _ => None,
        }) {
            s.set_snapshot(snap);
        }
    }
    if let Some(snap) = updated_editor_sub {
        if let Some(e) = rt.find_layer(|s| match s {
            Screen::EditorSubscreens(x) => Some(x),
            _ => None,
        }) {
            e.set_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_camp_ed {
        if let Some(c) = rt.find_layer(|s| match s {
            Screen::CampaignEditor(x) => Some(x),
            _ => None,
        }) {
            c.set_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_editor_triggers {
        if let Some(et) = rt.find_layer(|s| match s {
            Screen::EditorTriggers(x) => Some(x),
            _ => None,
        }) {
            et.refresh_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_lan_lobby {
        if let Some(l) = rt.find_layer(|s| match s {
            Screen::LanLobby(x) => Some(x),
            _ => None,
        }) {
            l.refresh_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_lobby_internet {
        if let Some(w) = rt.find_layer(|s| match s {
            Screen::LobbyInternet(x) => Some(x),
            _ => None,
        }) {
            w.refresh_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_lobby_dialogs {
        if let Some(w) = rt.find_layer(|s| match s {
            Screen::LobbyDialogs(x) => Some(x),
            _ => None,
        }) {
            w.set_snapshot(*snap);
        }
    }
    if let Some(snap) = updated_lobby_staging {
        if let Some(w) = rt.find_layer(|s| match s {
            Screen::LobbyStaging(x) => Some(x),
            _ => None,
        }) {
            w.refresh_snapshot(*snap);
        }
    }
    if let Some(values) = sound_values {
        if let Some(Screen::DebugSound(panel)) = rt.layer_mut(ScreenId::DebugSound) {
            panel.show_values(values);
        }
    }
    if let Some(shown) = updated_mod_form {
        if let Some(Screen::ModForm(m)) = rt.layer_mut(ScreenId::ModForm) {
            m.set_shown(shown);
        }
    }
    if let Some(snap) = updated_modal_dialog {
        if let Some(m) = rt.find_layer(|s| match s {
            Screen::ModalDialog(x) => Some(x),
            _ => None,
        }) {
            m.refresh_snapshot(snap);
        }
    }
    #[cfg(not(test))]
    if let Some(session) = mailbox(|m| m.crossplay.clone()) {
        if rt.crossplay.as_ref().is_none_or(|view| !std::sync::Arc::ptr_eq(&session, &view.session)) {
            rt.overlay.reset();
            let view = rt.ui_db().and_then(|db| super::super::crossplay::View::new(session.clone(), &db));
            match view {
                Ok(view) => rt.crossplay = Some(Box::new(view)),
                Err(error) => {
                    eprintln!("lobby: cannot open crossplay HUD: {error}");
                    session.exit();
                    return;
                }
            }
        }
        let view = rt.crossplay.as_mut().expect("game view created");
        let pointer = Point::new(pointer.x, pointer.y);
        view.present(g, &mut rt.overlay, events, pointer, &mut clipboard);
        return;
    } else if rt.crossplay.take().is_some() {
        rt.overlay.reset();
    }
    let before: Vec<ScreenId> = rt.layers.iter().map(Screen::id).collect();
    rt.arrange(&stack);
    let now: Vec<ScreenId> = rt.layers.iter().map(Screen::id).collect();
    if now != before {
        debug_out(&format!(
            "iced: layers {now:?} (stack {stack:?})
"
        ));
    }
    let Some(bottom) = rt.layers.first().map(Screen::id) else { return };
    // Synchronize every active layer's preload set after all `opened` and `updated_*` refreshes so any
    // newly-loaded or swapped backdrop texture is uploaded synchronously before this frame draws.
    let preloads: Vec<(ScreenId, Vec<iced_core::image::Handle>)> =
        rt.layers.iter().map(|s| (s.id().layer(), rt.preload_images_for(s))).collect();
    for (key, handles) in preloads {
        rt.overlay.sync_preload(key, handles);
    }
    let rested = rt.rest.frame(
        stack.last().copied(),
        rt.layers.last().and_then(Screen::help_key),
        ee_base::plat_core::time::milliseconds64(),
    );
    for screen in rt.layers.iter_mut() {
        if let Screen::EditorSubscreens(editor) = screen {
            if stack.last() != Some(&ScreenId::EditorSubscreens) {
                editor.cancel_tech_repeat();
            }
        }
        screen.set_pointer_rest(rested, Point::new(pointer.x, pointer.y));
    }
    let help_shown = rt.layers.last().is_some_and(|s| s.help_shown(rested));
    let mut cancel_tech_repeat = false;
    for (event, at) in events {
        // Captured or off-widget releases need not reach the transfer button's mouse area.
        match &event {
            Event::Mouse(iced_core::mouse::Event::ButtonReleased(iced_core::mouse::Button::Left))
            | Event::Window(iced_core::window::Event::Unfocused) => cancel_tech_repeat = true,
            Event::Mouse(iced_core::mouse::Event::ButtonPressed(iced_core::mouse::Button::Left)) => {
                cancel_tech_repeat = false
            }
            _ => {}
        }
        match at {
            Some(point) => rt.overlay.push_at([event], point),
            None => rt.overlay.push(event),
        }
    }
    let mut messages = Vec::new();
    let mut logical_size = Size::ZERO;
    // Poll Renderer R3.8's persistent GPU minimap (`Renderer::minimap()`) before the overlay.
    let editor_mm_frac = (
        scenario_editor::RECT_MINIMAP[2] - scenario_editor::RECT_MINIMAP[0],
        scenario_editor::RECT_MINIMAP[3] - scenario_editor::RECT_MINIMAP[1],
    );
    for layer in &mut rt.layers {
        match layer {
            Screen::Hud(h) => {
                let (rw, rh) = h.minimap_rect_frac();
                match crate::rts::frame::poll_gpu_minimap(g, h.gpu_minimap_revision(), rw, rh) {
                    crate::rts::frame::GpuMinimapView::Inactive => h.clear_gpu_minimap(),
                    crate::rts::frame::GpuMinimapView::Unchanged => {}
                    crate::rts::frame::GpuMinimapView::Updated { revision, view, camera_lines, show_camera_lines } => {
                        h.set_gpu_minimap(
                            revision,
                            hud::MinimapSnapshot::from_gpu_view(view, revision, camera_lines, show_camera_lines),
                        );
                    }
                }
            }
            Screen::ScenarioEditor(se) => match crate::rts::frame::poll_gpu_minimap(
                g,
                se.gpu_minimap_revision(),
                editor_mm_frac.0,
                editor_mm_frac.1,
            ) {
                crate::rts::frame::GpuMinimapView::Inactive => se.clear_gpu_minimap(),
                crate::rts::frame::GpuMinimapView::Unchanged => {}
                crate::rts::frame::GpuMinimapView::Updated { revision, view, camera_lines, show_camera_lines } => {
                    se.set_gpu_minimap(
                        revision,
                        hud::MinimapSnapshot::from_gpu_view(view, revision, camera_lines, show_camera_lines),
                    );
                }
            },
            Screen::EditorTriggers(et) => match crate::rts::frame::poll_gpu_minimap(
                g,
                et.gpu_minimap_revision(),
                editor_mm_frac.0,
                editor_mm_frac.1,
            ) {
                crate::rts::frame::GpuMinimapView::Inactive => et.clear_gpu_minimap(),
                crate::rts::frame::GpuMinimapView::Unchanged => {}
                crate::rts::frame::GpuMinimapView::Updated { revision, view, camera_lines, show_camera_lines } => {
                    et.set_gpu_minimap(
                        revision,
                        hud::MinimapSnapshot::from_gpu_view(view, revision, camera_lines, show_camera_lines),
                    );
                }
            },
            _ => {}
        }
    }
    // Draw the captured lasso above the world and below the panels and pointer.
    #[cfg(not(test))]
    {
        let (gesture, rect) = if rt.layers.iter().any(|layer| matches!(layer, Screen::Hud(_))) {
            (Some(super::super::hud_model::command_drag()), super::super::hud_model::world_selection().outline())
        } else if rt.layers.iter().any(|layer| matches!(layer, Screen::EditorTriggers(_) | Screen::ScenarioEditor(_))) {
            super::super::editor_view().map_or((None, None), |view| (view.facing, view.outline))
        } else {
            (None, None)
        };
        if let Some(gesture) = &gesture {
            gesture.draw(g);
        }
        if let Some(rect) = rect {
            let lines = ee_render::view::select::box_lines(&rect);
            let segments = lines.points.map(|[a, b]| [a.x, a.y, b.x, b.y]);
            g.draw_selection_box(&segments);
        }
        *kept = gesture;
    }
    let (layers, overlay) = (&mut rt.layers, &mut rt.overlay);
    crate::rts::frame::overlay(g, &mut |t| {
        let target = ee_iced::Target {
            adapter: t.adapter,
            device: t.device,
            queue: t.queue,
            view: t.view,
            format: t.format,
            physical: t.physical,
            logical: t.logical,
        };
        // the frame's scale, handed to the screens before they lay out (no ambient state)
        let scale = target.scale();
        logical_size = Size::new(t.logical.0 as f32, t.logical.1 as f32);
        let top = layers.len().saturating_sub(1);
        for (i, screen) in layers.iter_mut().enumerate() {
            screen.set_render_scale(scale);
            if let Screen::ModForm(form) = screen {
                form.set_window(logical_size);
            }
            if let Screen::Hud(hud) = screen {
                hud.set_pointer(
                    Point::new(pointer.x, pointer.y),
                    i == top,
                    logical_size,
                    ee_base::plat_core::time::milliseconds64(),
                );
            }
        }
        // (the HUD alone, nothing over it: what is drawn stands until its state or the pointer changes)
        let revision = match layers.as_slice() {
            [Screen::Hud(hud)] => hud.revision(),
            _ => None,
        };
        let backdrop = bottom.backdrop();
        messages =
            overlay.frame(&target, Point::new(pointer.x, pointer.y), backdrop, revision, &mut clipboard, |size| {
                layers
                    .iter()
                    .map(|s| ee_iced::overlay::Layer {
                        key: s.id().layer(),
                        initial_focus: matches!(s, Screen::ChatInput(_)).then_some(chat_input::INPUT_ID),
                        element: s.view(size),
                    })
                    .collect()
            });
    });
    let probed = rt.overlay.probed().to_vec();
    let text_focused = rt.overlay.text_focused();
    let focusable_bounds = rt.overlay.focusable_bounds().to_vec();
    let Some(screen) = rt.layers.last_mut() else { return };
    let mut sent: Vec<ScreenAction> = messages.into_iter().flat_map(|m| screen.update(m)).collect();
    if let Screen::EditorSubscreens(editor) = screen {
        if cancel_tech_repeat {
            editor.cancel_tech_repeat();
        } else if let Some(step) = editor.repeat_tech_move(ee_base::plat_core::time::milliseconds64()) {
            sent.extend(screen.update(ScreenMessage::EditorSubscreens(step)));
        }
    }
    let hud_hit_rects = match screen {
        Screen::Hud(h) => h.hit_rects(logical_size),
        Screen::ScenarioEditor(se) => se.hit_rects(logical_size),
        Screen::EditorTriggers(et) => et.hit_rects(logical_size),
        Screen::EditorSubscreens(e) => e.hit_rects(logical_size),
        _ => Vec::new(),
    };
    let lan_selection = match screen {
        Screen::LanLobby(l) => {
            let selected = l.snapshot().selected();
            Some((selected.is_some(), selected.is_some_and(|g| g.joinable)))
        }
        _ => None,
    };
    let drawn_top = stack.last().copied();
    let drawn: Vec<ScreenId> = rt.layers.iter().map(Screen::id).collect();
    mailbox(|m| {
        m.drawn = drawn;
        m.drawn_frames += 1;
        m.help_shown = help_shown;
        m.lan_selection = lan_selection;
        if m.stack.last().copied() == drawn_top {
            m.outbox.extend(sent);
            // Preserve synchronous focus update if a newer left-click arrived while this frame was drawing.
            let pending_click = m.events.iter().any(|(e, _)| {
                matches!(e, Event::Mouse(iced_core::mouse::Event::ButtonPressed(iced_core::mouse::Button::Left)))
            });
            if !pending_click {
                m.text_focused = text_focused;
            }
            m.focusable_bounds = focusable_bounds;
            if clipboard.copied.is_some() {
                m.clipboard_out = clipboard.copied.take();
            }
            m.probed = probed;
            m.hud_hit_rects = hud_hit_rects;
        }
    });
}
