//! Publish the desktop form 11 model for both the window and match workers.
use super::super::{hud, mailbox::mailbox};
use hud::Control;

struct LiveHudHost<'a> {
    db: &'a hud::Form11Db,
    model: super::super::hud_model::HudModel,
    size: (f32, f32),
    /// What the mods made of the panels.
    mods: Option<std::sync::Arc<ee_mods::ui::hud::HudNow>>,
}

impl LiveHudHost<'_> {
    /// How a mod's button is, if the control is one.
    fn button(&self, control: Control) -> Option<ee_mods::ui::hud::ButtonNow> {
        let Control::Mod(button) = control else { return None };
        self.mods.as_ref()?.buttons.get(button).copied()
    }
}

impl hud::HudHost<ee_sim::World> for LiveHudHost<'_> {
    fn form_size(&mut self) -> (f32, f32) {
        self.size
    }

    fn background_state(&mut self, bg: &hud::BgDef) -> Option<(bool, [f32; 4])> {
        Some((self.model.background_visible(bg), hud::layout_pixels(bg.rect_frac, self.form_size())))
    }

    fn string(&mut self, id: u32) -> String {
        crate::hud::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: Control) -> String {
        if let Some(line) = self.model.label(control) {
            return line.to_owned();
        }
        self.db.initial_label(control, |id| self.string(id))
    }

    fn is_visible(&mut self, ctl: &hud::ControlDef) -> bool {
        match self.button(ctl.control) {
            Some(button) => self.model.button_visible(ctl, button.shown),
            None => self.model.visible(ctl),
        }
    }

    fn control_rect(&mut self, ctl: &hud::ControlDef) -> Option<[f32; 4]> {
        let mut rect = ctl.layout_pixels(self.form_size());
        if super::super::hud_model::chat::slot(ctl.control).is_some() {
            let offset = self.model.chat.offset as f32;
            rect[1] += offset;
            rect[3] += offset;
        }
        Some(rect)
    }

    fn player_color(&self, control: Control) -> Option<[f32; 3]> {
        self.model.player_colors.get(&control).copied()
    }

    fn status_bar(&mut self, control: Control) -> Option<(i32, i32)> {
        self.status_bar_detail(control).map(|d| (d.cur, d.max))
    }

    fn status_bar_detail(&mut self, control: Control) -> Option<hud::StatusBarDetail> {
        // Fill sets the range and current value before showing any bar, including garrisons.
        self.model.bar(control)
    }

    fn blink_start(&self, control: Control) -> Option<u64> {
        let of_mod = self.button(control).filter(|button| button.blinking).map(|_| 0);
        of_mod.or_else(|| self.model.blinking.get(&control).copied())
    }

    fn command_sprite(&self, control: Control) -> Option<Control> {
        self.model.command_sprite(control)
    }

    fn command_face(&mut self, control: Control) -> hud::CommandFace {
        self.model.command(control).unwrap_or_default()
    }

    fn attr_icon_indices(&mut self, control: Control) -> (Option<usize>, Option<usize>) {
        self.model.attr_icons(control)
    }

    fn upgrade_available(&mut self, control: Control, sim_world: &mut ee_sim::World) -> bool {
        self.model.improvement(control).is_some_and(|i| crate::hud::upgrade::hud_available(i, sim_world))
    }

    fn unit_icon_bar(&mut self) -> hud::UnitIconBarSnapshot {
        let mut bar = std::mem::take(&mut self.model.icon_bar);
        for &index in &self.model.icon_selection.select_icons {
            if let Some(slot) = bar.slots.get_mut(index as usize) {
                slot.marked = true;
            }
        }
        bar
    }

    fn portrait(&mut self, width: f32) -> hud::PortraitFace {
        let mut portrait = self.model.portrait.face;
        if let Some(progress) = &mut portrait.progress.improvement {
            *progress = (*progress + 1.0 / width.max(1.0)).clamp(0.0, 1.0);
        }
        portrait
    }

    fn portrait_help(&mut self) -> [String; 2] {
        self.model.portrait.help.clone()
    }

    fn dialog(&mut self) -> hud::DialogFrame {
        std::mem::take(&mut self.model.dialog.frame)
    }

    fn chat_line(&mut self, control: Control) -> Option<hud::ChatLine> {
        let slot = super::super::hud_model::chat::slot(control)?;
        let line = &self.model.chat.lines[slot];
        (line.expires > ee_base::plat_core::time::milliseconds64()).then(|| line.clone())
    }

    fn improvement_help(&mut self, ctl: &hud::ControlDef, sim_world: &mut ee_sim::World) -> Option<String> {
        let improvement = self.model.improvement(ctl.control);
        let command = self.model.command_input(ctl.control);
        if improvement.is_none() && command.is_none() {
            return None;
        }
        // A renderer in another process owns hover timing. Send the
        // native tooltips with the faces so a hover needs no round trip.
        if self.model.viewport.is_none() {
            let [left, top, right, bottom] = ctl.layout_pixels(self.size);
            let point = crate::ui_runtime::ui_objects::mouse()?.position();
            if point.x < left || point.x > right || point.y < top || point.y > bottom {
                return None;
            }
        }
        if let Some((target, _)) = command {
            return Some(crate::hud::status_button::hud_command_help(target, sim_world));
        }
        crate::hud::upgrade::hud_help(improvement?, sim_world)
    }

    fn control_help_id(&mut self, control: Control) -> u32 {
        self.model.help_ids.get(&control).copied().unwrap_or_default()
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        live_minimap(self.size, rect_w, rect_h)
    }

    fn covering_rects(&mut self) -> Vec<[f32; 4]> {
        std::mem::take(&mut self.model.covering_rects)
    }
}

pub(crate) fn live_minimap((fw, fh): (f32, f32), rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
    let (w, h) = (fw.round().max(1.0) as u32, fh.round().max(1.0) as u32);
    let point = crate::ui_runtime::ui_objects::manager().and_then(|manager| {
        let map = manager.owner.minimap.latest()?;
        crate::hud::mini_map::signal_point(&map.map_to_pixel, map.flare, manager.session.camera.free())
    });
    let flare = super::super::minimap_flare::current(point, w, h, rect_w, rect_h);
    // The renderer composites the pixels and the camera's outline.
    hud::MinimapSnapshot { flare, ..Default::default() }
}

pub(crate) fn read_hud_snapshot(sim_world: &mut ee_sim::World) -> hud::Snapshot {
    // Take a consistent copy of the model in one lock. Localized strings and the minimap
    // resolve outside the lock, and the immutable layout is shared across frames.
    snapshot_at(super::super::hud_model::form_size(), sim_world)
}

pub(crate) fn snapshot_at(size: (f32, f32), sim_world: &mut ee_sim::World) -> hud::Snapshot {
    let db = super::super::hud_model::layout();
    let model = mailbox(|m| m.hud.draw_snapshot());
    let mods = crate::mods::presentation::hud();
    let mut host = LiveHudHost { db: &db, model, size, mods: mods.clone() };
    let mut snapshot = hud::Snapshot::read_with_db(&mut host, &db, sim_world);
    if let Some(now) = mods {
        snapshot.hide_resources(&now, &db, size);
    }
    snapshot
}
