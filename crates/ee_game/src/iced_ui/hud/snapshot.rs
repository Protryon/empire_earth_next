//! What the HUD shows, read from the game on the UI thread.

use super::*;

/// The visible face of one action or research button on the main form.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommandFace {
    pub icon_id: Option<i32>,
    pub disabled: bool,
    pub queue_count: i32,
    /// A mod's number in the place of the count: none when less than 0.
    pub number: Option<i32>,
}

impl CommandFace {
    /// The number drawn on it.
    fn shown_number(&self) -> Option<i32> {
        match self.number {
            Some(number) => (number >= 0).then_some(number),
            None => (self.queue_count > 0).then_some(self.queue_count),
        }
    }
}

/// Detailed live state of a toolkit `EEUIFMGStatusBar` (`30, 31, 50, 51`).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusBarDetail {
    pub cur: i32,
    pub max: i32,
    pub value_top: String,
    pub value_bottom: String,
    /// Unit-improvement icon cell index (`0..50` in `status_box::icon_cell_spec`).
    pub icon_index: Option<usize>,
    /// `1` blue, `2` yellow, `3` green.
    pub color_code: u8,
    /// `mEnabled`: whether this bar handles improvement clicks (garrisons do not).
    pub enabled: bool,
}

/// One slot in the selected-units icon bar (`Control::UnitIcons` = 222).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct LiveUnitIcon {
    pub button_id: i32,
    pub health: f32,
    pub marked: bool,
    /// The number on a card of several units.
    pub number: Option<i32>,
}

/// Live snapshot of the selected-units icon bar (`Control::UnitIcons` = 222).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct UnitIconBarSnapshot {
    pub icon_w: f32,
    pub icon_h: f32,
    pub spacing: f32,
    pub slots: Vec<LiveUnitIcon>,
}

/// Live state of one visible form 11 background.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct LiveBackground {
    pub id: Background,
    /// Normalized `[x0, y0, x1, y1]` in `[0..1]` form coordinates.
    pub rect_frac: [f32; 4],
    /// How many of its tiles lie side by side, in one row, in place of its definition's. (A second row, which the
    /// plain stone's definition has begin, shows a stray line of its texture.)
    pub across: Option<f32>,
}

/// Live state of one visible form 11 control.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct LiveControl {
    pub control: Control,
    /// Normalized `[x0, y0, x1, y1]` in `[0..1]` form coordinates.
    pub rect_frac: [f32; 4],
    pub text: String,
    pub player_color: Option<[f32; 3]>,
    pub disabled: bool,
    pub queue_count: i32,
    /// The number drawn on the button.
    pub number: Option<i32>,
    pub button_icon_id: Option<i32>,
    /// Behavior/formation button owning the normal and pressed sprites, even with its menu hidden.
    pub sprite_source: Option<Control>,
    pub blink_start: Option<u64>,
    pub attr_icons: (Option<usize>, Option<usize>),
    /// Show the upgrade tint independently of input so a queued upgrade can still be cancelled.
    pub upgrade_available: bool,
    pub status: Option<(i32, i32)>,
    pub status_detail: Option<StatusBarDetail>,
    pub help: String,
}

/// The selected unit's icon and progress on control 42.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct PortraitFace {
    pub icon_id: Option<i32>,
    pub progress: PortraitProgress,
}

/// Active training/research (green) and unit-improvement (yellow) progress bars on the HUD portrait (`Control::PORTRAIT`).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct PortraitProgress {
    pub training: Option<f32>,
    pub improvement: Option<f32>,
}

impl PortraitProgress {
    /// The portrait only accepts clicks while a progress bar is shown.
    pub(super) fn active(self) -> bool {
        self.training.is_some() || self.improvement.is_some()
    }
}

/// Complete immutable snapshot of live form 11 HUD state read on the UI thread.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub backgrounds: Vec<LiveBackground>,
    pub controls: Vec<LiveControl>,
    #[serde(skip)]
    pub minimap: MinimapSnapshot,
    pub unit_icon_bar: UnitIconBarSnapshot,
    pub portrait_progress: PortraitProgress,
    pub dialog: DialogFrame,
    pub chat: [Option<ChatLine>; Control::CHAT_LINES as usize],
    pub portrait_help: [String; 2],
    /// The areas of the screens open over the HUD ([`HudHost::covering_rects`]).
    pub text_clip_rects: Vec<[f32; 4]>,
}

/// Form 11 uses proportional offsets throughout. Its bounds are inclusive and its controls
/// round each edge before pulling the right and bottom edges in by one pixel.
pub fn layout_pixels(rect: [f32; 4], size: (f32, f32)) -> [f32; 4] {
    let (w, h) = (size.0 + 1.0, size.1 + 1.0);
    let edge = |fraction: f32, span: f32| (fraction * span + 0.5).floor();
    [edge(rect[0], w), edge(rect[1], h), edge(rect[2], w) - 1.0, edge(rect[3], h) - 1.0]
}

impl ControlDef {
    pub fn layout_pixels(&self, size: (f32, f32)) -> [f32; 4] {
        let mut rect = layout_pixels(self.rect_frac, size);
        // The status box constructs these from the rounded rectangle's width and height.
        if self.role == ControlRole::StatusBar || self.control.is_icon() {
            rect[2] -= 1.0;
            rect[3] -= 1.0;
        }
        rect
    }
}

pub(super) fn normalize_rect(px: [f32; 4], w: f32, h: f32, fallback: [f32; 4]) -> [f32; 4] {
    if w > 1.0 && h > 1.0 && px[2] > px[0] && px[3] > px[1] {
        [px[0] / w, px[1] / h, px[2] / w, px[3] / h]
    } else {
        fallback
    }
}

impl Snapshot {
    /// Reads the current live HUD state from `host` using form 11's `db` definitions.
    pub fn read_with_db<W>(host: &mut impl HudHost<W>, db: &Form11Db, sim_world: &mut W) -> Snapshot {
        let (fw, fh) = host.form_size();
        let mut backgrounds = Vec::with_capacity(db.backgrounds.len());
        for bg in &db.backgrounds {
            if let Some((vis, px)) = host.background_state(bg) {
                if vis {
                    let rect_frac = normalize_rect(px, fw, fh, bg.rect_frac);
                    backgrounds.push(LiveBackground { id: bg.id, rect_frac, across: None });
                }
            }
        }

        let mut controls = Vec::new();
        let mut minimap = MinimapSnapshot::default();
        let mut unit_icon_bar = UnitIconBarSnapshot::default();
        let mut portrait_progress = PortraitProgress::default();
        for ctl in &db.controls {
            if !host.is_visible(ctl) {
                continue;
            }
            let rect_frac =
                host.control_rect(ctl).map(|px| normalize_rect(px, fw, fh, ctl.rect_frac)).unwrap_or(ctl.rect_frac);

            if ctl.role == ControlRole::MiniMap {
                let rw = (rect_frac[2] - rect_frac[0]) * if fw > 1.0 { fw } else { DESIGN.width };
                let rh = (rect_frac[3] - rect_frac[1]) * if fh > 1.0 { fh } else { DESIGN.height };
                minimap = host.minimap(rw, rh);
            }
            if ctl.role == ControlRole::UnitIconBar {
                unit_icon_bar = host.unit_icon_bar();
            }

            let text = match ctl.role {
                ControlRole::Label | ControlRole::Button => host.label_text(ctl.control),
                _ => String::new(),
            };
            let face = match ctl.role {
                ControlRole::Button => host.command_face(ctl.control),
                ControlRole::Bitmap if ctl.control == Control::DialogPortrait => host.command_face(ctl.control),
                ControlRole::Portrait => {
                    let portrait = host.portrait((rect_frac[2] - rect_frac[0]) * fw);
                    portrait_progress = portrait.progress;
                    CommandFace { icon_id: portrait.icon_id, ..Default::default() }
                }
                _ => CommandFace::default(),
            };
            let CommandFace { icon_id: button_icon_id, disabled, queue_count, .. } = face;
            let attr_icons = if ctl.role == ControlRole::Button && ctl.control.is_icon() {
                host.attr_icon_indices(ctl.control)
            } else {
                (None, None)
            };
            let (status, status_detail) = if ctl.role == ControlRole::StatusBar {
                let detail = host.status_bar_detail(ctl.control);
                let values = detail.as_ref().map(|d| (d.cur, d.max)).or_else(|| host.status_bar(ctl.control));
                (values, detail)
            } else {
                (None, None)
            };
            let upgrade_available = (attr_icons.0.is_some() || status_detail.as_ref().is_some_and(|bar| bar.enabled))
                && host.upgrade_available(ctl.control, sim_world);
            let help_id = match host.control_help_id(ctl.control) {
                0 => ctl.help_id,
                id => id,
            };
            let help = host.improvement_help(ctl, sim_world).unwrap_or_else(|| {
                if help_id != 0 {
                    host.string(help_id)
                } else {
                    String::new()
                }
            });

            controls.push(LiveControl {
                control: ctl.control,
                rect_frac,
                text,
                player_color: host.player_color(ctl.control),
                disabled,
                queue_count,
                number: face.shown_number(),
                button_icon_id,
                sprite_source: host.command_sprite(ctl.control),
                blink_start: host.blink_start(ctl.control),
                attr_icons,
                upgrade_available,
                status,
                status_detail,
                help,
            });
        }

        Snapshot {
            backgrounds,
            controls,
            minimap,
            unit_icon_bar,
            portrait_progress,
            dialog: host.dialog(),
            chat: std::array::from_fn(|i| host.chat_line(Control::ChatLine(i as u32))),
            portrait_help: host.portrait_help(),
            text_clip_rects: host.covering_rects(),
        }
    }

    /// Reads the current live HUD state using the built-in form 11 table (convenience for callers/tests).
    pub fn read<W>(host: &mut impl HudHost<W>, sim_world: &mut W) -> Snapshot {
        Self::read_with_db(host, &Form11Db::builtin(), sim_world)
    }
}
