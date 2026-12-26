//! Presentation adapter. The desktop form owns layout, text fitting, sprites,
//! help, hit testing, widgets, pointer capture and click interpretation.
use super::panel::{self, Buttons};
use crate::iced_ui::hud::{
    self, Background, BoxBar, BoxControl, ChatLine, CommandFace, Control, HudHost, IdleUnit, LiveUnitIcon,
    MinimapSnapshot, PortraitFace, PortraitProgress, StatusBarDetail, UnitIconBarSnapshot,
};
use ee_play::{game::Game, hud::MINI};
use ee_web_api::{Actor, Seat, Upgrade};
use std::collections::HashMap;

pub(super) struct Live<'a> {
    pub game: &'a Game,
    pub strings: &'a HashMap<u32, String>,
    pub buttons: &'a Buttons,
    pub size: (f32, f32),
    pub paused: bool,
    pub clock: bool,
    pub menu: &'a str,
    pub selected: &'a [u32],
    pub marked: &'a [u32],
    pub chat: &'a [ChatLine],
    pub online: bool,
}

pub(super) fn units(game: &Game) -> Vec<u32> {
    if let [carrier] = game.selected.as_slice() {
        game.frame.cargo.iter().filter(|p| p.carrier == *carrier).map(|p| p.actor.id).collect()
    } else {
        game.selected.clone()
    }
}

impl Live<'_> {
    fn me(&self) -> Option<&Seat> {
        self.game.frame.players.iter().find(|p| p.id == self.game.frame.local)
    }
    fn unit(&self) -> Option<&Actor> {
        self.game.active().or_else(|| self.game.hover.and_then(|id| self.game.get(id)))
    }
    fn unit_name(&self) -> String {
        let Some(a) = self.unit() else { return String::new() };
        let name = &self.game.assets.object(a).name;
        if self.game.selected.len() > 1 {
            format!("{} ({})", name, self.game.selected.len())
        } else {
            name.clone()
        }
    }
    fn state_text(&self) -> String {
        let Some(a) = self.unit() else { return String::new() };
        if let Some(id) = a.current {
            return format!("{}  {}s", self.game.technology(id), (a.production.max(0) as u32).div_ceil(1000));
        }
        if self.game.frame.cargo.iter().any(|p| p.parked && p.actor.id == a.id) {
            return "At air base".into();
        }
        if !a.built {
            return "Under construction".into();
        }
        if a.owner == 0 && a.resource >= 0 {
            return format!("{} {}", a.amount, panel::RESOURCES.get(a.resource as usize).copied().unwrap_or_default());
        }
        if let Some(p) = self.game.frame.players.iter().find(|p| p.id == a.owner) {
            return format!("Player {}", p.id);
        }
        String::new()
    }
    fn bar(&self, bar: BoxBar) -> Option<StatusBarDetail> {
        let unit = self.unit()?;
        let abilities = self.game.frame.abilities.get(&unit.class).copied().unwrap_or_default();
        let (cur, max, icon_index, color_code, enabled) = match bar {
            BoxBar::HitPoints if unit.hp[1] > 0 => (unit.hp[0], unit.hp[1], 24, 3, true),
            BoxBar::Middle if abilities.garrison_limit > 0 && unit.owner == self.game.frame.local => {
                (unit.garrisoned, abilities.garrison_limit, 44, 2, false)
            }
            BoxBar::Middle if unit.power > 0 => (unit.power, unit.power.max(100), 42, 1, true),
            _ => return None,
        };
        Some(StatusBarDetail {
            cur,
            max,
            value_top: cur.to_string(),
            value_bottom: max.to_string(),
            icon_index: Some(icon_index),
            color_code,
            enabled,
        })
    }
    fn upgrade(&self, control: Control) -> Option<&Upgrade> {
        let unit = self.game.mine()?.class;
        let id = improvement(self.game, control)?.0;
        self.game.frame.upgrades.get(&unit)?.iter().find(|u| u.kind == id)
    }
}

const ATTRIBUTES: [&str; 16] = [
    "Area effect",
    "Attack",
    "Arrow armor",
    "Gun armor",
    "Laser armor",
    "Missile armor",
    "Pierce armor",
    "Shock armor",
    "Endurance",
    "Hit points",
    "Leadership",
    "Range",
    "Repair",
    "",
    "Speed",
    "Transport",
];

pub(super) fn improvement(game: &Game, control: Control) -> Option<(u32, usize)> {
    let slot = match control {
        Control::Box(BoxControl::Bar(BoxBar::HitPoints)) => return Some((9, 24)),
        Control::Box(BoxControl::Bar(BoxBar::Middle)) => return Some((8, 42)),
        Control::Box(BoxControl::Label(i) | BoxControl::Icon(i)) => i,
        _ => return None,
    };
    let actor = game.active()?;
    let list = game.frame.upgrades.get(&actor.class)?;
    [(1, 0), (11, 2), (14, 4), (0, 6), (12, 20), (7, 8), (6, 10), (2, 12), (3, 14), (5, 16), (4, 18), (15, 46)]
        .into_iter()
        .filter(|&(id, _)| list.iter().any(|u| u.kind == id && (!u.maxed || u.level > 0 || u.pending > 0)))
        .nth(slot as usize)
}

impl HudHost<()> for Live<'_> {
    fn form_size(&mut self) -> (f32, f32) {
        self.size
    }
    fn background_state(&mut self, bg: &hud::BgDef) -> Option<(bool, [f32; 4])> {
        let visible = match bg.id {
            Background::UnitInfo
            | Background::UnitInfoTopEdge
            | Background::UnitInfoTopRight
            | Background::UnitInfoBottomRight => self.unit().is_some(),
            Background::NoUnitInfo => self.unit().is_none(),
            Background::Behaviors => self.menu == "behaviors",
            Background::Formations => self.menu == "formations",
            _ => bg.default_visible,
        };
        Some((visible, hud::layout_pixels(bg.rect_frac, self.size)))
    }
    fn string(&mut self, id: u32) -> String {
        self.strings.get(&id).cloned().unwrap_or_default()
    }
    fn label_text(&mut self, c: Control) -> String {
        match c {
            Control::Resource(r) => self.me().map(|p| p.resources[r.index()].to_string()).unwrap_or_default(),
            Control::Population => {
                self.me().map(|p| format!("{}/{}", p.population[0], p.population[1])).unwrap_or_default()
            }
            Control::Title => self.game.technology(self.me().map_or(0, |p| p.epoch)),
            Control::Box(BoxControl::Name) => self.unit_name(),
            Control::Box(BoxControl::Civilization) => self.state_text(),
            Control::Box(BoxControl::Label(_)) => self
                .upgrade(c)
                .map(|u| if u.pending > 0 { format!("{}+{}", u.level, u.pending) } else { u.level.to_string() })
                .unwrap_or_default(),
            Control::Clock => {
                let secs = self.game.frame.ms.max(0) / 1000;
                format!("{}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
            }
            Control::Result if !self.game.frame.result.is_empty() => self.game.frame.result.clone(),
            Control::Result if self.paused => "Paused".into(),
            Control::SavedGroup(n) if self.game.groups[n as usize].is_empty() => n.to_string(),
            Control::Help => self.game.mode_text(),
            _ => String::new(),
        }
    }
    fn is_visible(&mut self, def: &hud::ControlDef) -> bool {
        let c = def.control;
        match c {
            Control::Box(BoxControl::Name | BoxControl::Portrait | BoxControl::Civilization) => self.unit().is_some(),
            Control::Box(BoxControl::Bar(bar)) => self.bar(bar).is_some(),
            Control::Box(BoxControl::Label(_) | BoxControl::Icon(_)) => self.upgrade(c).is_some(),
            Control::Action(_) | Control::Research(_) => self.buttons.contains_key(&c),
            Control::CancelMode => !self.game.intent.is_empty(),
            Control::Result => self.paused || !self.game.frame.result.is_empty(),
            Control::Clock => self.clock,
            Control::Help => !self.game.intent.is_empty(),
            Control::Idle(IdleUnit::Citizen) => !self.game.frame.shortcuts.idle_workers.is_empty(),
            Control::Idle(IdleUnit::Military) => !self.game.frame.shortcuts.idle_military.is_empty(),
            Control::ChatLine(n) => self.chat.get(n as usize).is_some(),
            Control::Behavior(_) => self.menu == "behaviors",
            Control::Formation(_) => self.menu == "formations",
            Control::Chat => self.online || self.game.frame.cheats_enabled,
            Control::Flare => self.online,
            Control::UnitIcons => !self.selected.is_empty(),
            Control::SavedGroup(_)
            | Control::Resource(_)
            | Control::Title
            | Control::Population
            | Control::MiniMap
            | Control::Options
            | Control::HiddenUnits
            | Control::PreviousMessages => true,
            _ => false,
        }
    }
    fn control_rect(&mut self, def: &hud::ControlDef) -> Option<[f32; 4]> {
        Some(def.layout_pixels(self.size))
    }
    fn status_bar(&mut self, c: Control) -> Option<(i32, i32)> {
        self.status_bar_detail(c).map(|d| (d.cur, d.max))
    }
    fn status_bar_detail(&mut self, c: Control) -> Option<StatusBarDetail> {
        if let Control::Box(BoxControl::Bar(bar)) = c {
            self.bar(bar)
        } else {
            None
        }
    }
    fn command_face(&mut self, c: Control) -> CommandFace {
        if let Control::SavedGroup(n) = c {
            let icon_id = self.game.groups[n as usize]
                .first()
                .and_then(|&id| self.game.get(id))
                .and_then(|a| self.game.assets.object(a).icon);
            return CommandFace { icon_id, ..Default::default() };
        }
        self.buttons.get(&c).map(|b| b.face).unwrap_or_default()
    }
    fn command_sprite(&self, c: Control) -> Option<Control> {
        self.buttons.get(&c)?.sprite
    }
    fn attr_icon_indices(&mut self, c: Control) -> (Option<usize>, Option<usize>) {
        improvement(self.game, c).map_or((None, None), |(_, cell)| (Some(cell), Some(cell + 1)))
    }
    fn upgrade_available(&mut self, c: Control, _: &mut ()) -> bool {
        self.upgrade(c).is_some_and(|u| !u.maxed && u.affordable)
    }
    fn improvement_help(&mut self, def: &hud::ControlDef, _: &mut ()) -> Option<String> {
        let c = def.control;
        if let Some(b) = self.buttons.get(&c) {
            return Some(b.help.clone());
        }
        if let Control::SavedGroup(n) = c {
            return Some(format!("Group {n}   {} units", self.game.groups[n as usize].len()));
        }
        let u = self.upgrade(c)?;
        let name = ATTRIBUTES.get(u.kind as usize)?;
        Some(if u.maxed {
            format!("{name} +{}   Upgrade limit reached", u.level)
        } else {
            format!("Improve {name}   {}   Right-click to cancel", panel::cost(u.cost))
        })
    }
    fn control_help_id(&mut self, _: Control) -> u32 {
        0
    }
    fn chat_line(&mut self, c: Control) -> Option<ChatLine> {
        if let Control::ChatLine(i) = c {
            self.chat.get(i as usize).cloned()
        } else {
            None
        }
    }

    fn unit_icon_bar(&mut self) -> UnitIconBarSnapshot {
        let slots = self
            .selected
            .iter()
            .filter_map(|&id| {
                let actor = self.game.get(id)?;
                let button_id = self.game.assets.object(actor).icon.unwrap_or(-1);
                Some(LiveUnitIcon {
                    button_id,
                    health: actor.hp[0] as f32 / actor.hp[1].max(1) as f32,
                    marked: self.marked.contains(&id),
                    number: None,
                })
            })
            .collect::<Vec<_>>();
        let spacing = (15. / slots.len().max(1) as f32).min(1.);
        UnitIconBarSnapshot { icon_w: 0., icon_h: 0., spacing, slots }
    }
    fn portrait(&mut self, _: f32) -> PortraitFace {
        let Some(a) = self.unit() else { return PortraitFace::default() };
        let icon_id = self.game.assets.object(a).icon;
        let training = a
            .current
            .and_then(|id| self.game.choice(panel::production_button(id)))
            .map(|c| (1.0 - a.production as f32 / c.duration.max(1) as f32).clamp(0., 1.));
        PortraitFace { icon_id, progress: PortraitProgress { training, improvement: None } }
    }
    fn portrait_help(&mut self) -> [String; 2] {
        let name = self.unit_name();
        let info = self.state_text();
        [format!("{name}  {info}"), info]
    }
    fn minimap(&mut self, _: f32, _: f32) -> MinimapSnapshot {
        let p = self.game.viewport();
        let lines = std::array::from_fn(|i| [p[2 * i], p[2 * i + 1], p[(2 * i + 2) % 8], p[(2 * i + 3) % 8]]);
        MinimapSnapshot::from_gpu_readback(MINI as u32, MINI as u32, self.game.minimap(), lines, false)
    }
}
