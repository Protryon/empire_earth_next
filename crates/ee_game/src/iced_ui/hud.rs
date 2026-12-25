//! The in-game HUD (form 11, `scott_main_game_form`) in iced, built from the form database and gameplay state.
//!
//! - Walks form 11's visible backgrounds in `mDrawPriority` order (stone top bar, epoch plaque & bookends,
//!   stone resource bar with icons, carved-stone bottom strip, unit-info & minimap spear frames, translucent
//!   sub-panel backdrops) and renders each from its exact texture cut (`ingamebackground_01a/b`, etc.) with
//!   proper horizontal/vertical flips and stretched tiling.
//! - Walks form 11's visible controls in draw order (top-bar icon buttons `topbuttons.png`, epoch title,
//!   game clock, resource/population labels, unit status box with portrait/HP/secondary bars/stats/upgrades,
//!   3x3 command grid `78..=86` + Cancel UI Mode `244`, control-group bevel buttons `212..=221`, idle-citizen /
//!   hidden-units / flare buttons `mgbevels.png`, hover help strip, chat/win-lose overlays).
//! - Renders the real minimap (control `26`) behind [`MinimapSource`]: the renderer composites the latest
//!   published snapshot (`crate::rts::minimap`) and the camera's outline into a texture.
//! - Preserves transparent 3D center-viewport pass-through: [`HudScreen::hit_rects`] / [`is_point_in_rects`]
//!   report only visible HUD panels and opaque interactive controls (never `SelectUnits` `28`, `CommandUnits`
//!   `29`, or floating chat/status overlays).
//! - Pure safe Rust with no global mutable state.

mod assets;
mod builtin;
mod form;
mod ids;
mod minimap;
mod snapshot;

use super::ScreenId;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ee_iced::hud_widgets::{ButtonClick, HudUnitIconBar, MinimapEvent, UnitIconClick, UnitIconSlot};
use ee_iced::wgpu;
use ee_iced::{
    ClippedLabel, Element, FixedCanvas, HudMinimap, HudStatusBar, LayeredQuad, PortraitProgressOverlay, Rgba,
    SpriteButton, TiledSprite, UiRenderer,
};
use iced_core::{alignment, image, text as iced_text, Border, Color, Font, Length, Point, Rectangle, Size};
use iced_widget::{container, text, Space};

use ee_mods::ui::screens::Did;

use super::hud_mods::{button_name, button_of};
use super::mod_form_widgets::{Touch, Touched};
use super::theme::{self, DESIGN};
use super::toolkit_text::{ControlFont, FontCache, FontScale};
use super::ui_db::UiDb;
use crate::hud::main_game::{MainGameEvent, RallyTimer};
use crate::hud::main_group::Behavior;
use crate::input::hot_keys::IdleUnit;
use crate::menu::main_game_options::OptionsEvent;

pub(super) use assets::cut_button_cell;
#[cfg(test)]
use assets::filter_alert;
use assets::upgrade_border;
pub(crate) use assets::UnitArt;
pub use assets::{cut_sprite, normalize_texture_stem, Assets, ButtonIconSpec};
#[cfg(test)]
use form::control_role_for_type;
use form::{csv_col, parse_eedata_csv};
pub use form::{BgDef, BgFillSpec, ControlDef, ControlRole, Form11Db, SpriteCut, TextAlign};
pub use ids::*;
pub use minimap::{MinimapSnapshot, MinimapSource};
pub(crate) use snapshot::layout_pixels;
use snapshot::normalize_rect;
pub use snapshot::{
    CommandFace, LiveBackground, LiveControl, LiveUnitIcon, PortraitFace, PortraitProgress, Snapshot, StatusBarDetail,
    UnitIconBarSnapshot,
};

pub use super::hud_model::chat::Line as ChatLine;
pub use super::hud_model::dialog::Frame as DialogFrame;

// =====================================================================================================================
// Live Snapshot & Host Trait
// =====================================================================================================================

/// Read-only host interface for form 11's live HUD controls and backgrounds on the UI thread.
pub trait HudHost {
    /// Live form size `(width, height)` in pixels (`UIForm::GetRectangle`).
    fn form_size(&mut self) -> (f32, f32);
    /// Live `(visible, [left, top, right, bottom])` of background `bg_id` in form pixels, if present.
    fn background_state(&mut self, bg: &BgDef) -> Option<(bool, [f32; 4])>;
    /// Localized string table entry (`gResource->GetString`).
    fn string(&mut self, id: u32) -> String;
    /// Current text of label control `control` (by `mFormIndex` on form 11).
    fn label_text(&mut self, control: u32) -> String;
    /// Player colour for a wonder countdown or the corresponding network lag indicator.
    fn player_color(&self, _control: u32) -> Option<[f32; 3]> {
        None
    }
    /// Whether control `control` is currently shown (`mDisplayMode != 0`).
    fn is_visible(&mut self, control: &ControlDef) -> bool;
    /// Live `[left, top, right, bottom]` rectangle of control `control` in form pixels, if present.
    fn control_rect(&mut self, control: &ControlDef) -> Option<[f32; 4]>;
    /// Status bar `(current, max)` for control `control`, if it is a status bar and visible.
    fn status_bar(&mut self, control: u32) -> Option<(i32, i32)>;
    /// Detailed status bar state (`EEUIFMGStatusBar`: icon, values, color, enabled) if available.
    fn status_bar_detail(&mut self, _control: u32) -> Option<StatusBarDetail> {
        None
    }
    fn blink_start(&self, _control: u32) -> Option<u64> {
        None
    }
    fn command_sprite(&self, _control: u32) -> Option<u32> {
        None
    }
    fn command_face(&mut self, _control: u32) -> CommandFace {
        CommandFace::default()
    }
    /// Dynamic `(normal, pressed)` unit-improvement icon indices (`0..50`) for attribute/upgrade buttons (`69..=77`).
    fn attr_icon_indices(&mut self, _control: u32) -> (Option<usize>, Option<usize>) {
        (None, None)
    }
    fn upgrade_available(&mut self, _control: u32, _sim_world: &mut ee_sim::World) -> bool {
        false
    }
    /// Live selected-units icon bar (`CTL_UNIT_ICON_BAR` = 222).
    fn unit_icon_bar(&mut self) -> UnitIconBarSnapshot {
        UnitIconBarSnapshot::default()
    }
    /// Selected unit or building, with both progress bars from the same update.
    fn portrait(&mut self, _width: f32) -> PortraitFace {
        PortraitFace::default()
    }
    fn portrait_help(&mut self) -> [String; 2] {
        Default::default()
    }
    fn dialog(&mut self) -> DialogFrame {
        DialogFrame::default()
    }

    fn chat_line(&mut self, _control: u32) -> Option<ChatLine> {
        None
    }
    fn improvement_help(&mut self, _ctl: &ControlDef, _sim_world: &mut ee_sim::World) -> Option<String> {
        None
    }
    /// Dynamic help override. Zero keeps the database string.
    fn control_help_id(&mut self, control: u32) -> u32;
    /// Live minimap pixels/texture and camera viewport trapezoid lines.
    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> MinimapSnapshot;
    /// The areas `[left, top, right, bottom]`, as fractions of the frame, of the screens open over the HUD: no text
    /// of the HUD shows through a translucent dialog (`UIForm::DrawClippedText`).
    fn covering_rects(&mut self) -> Vec<[f32; 4]> {
        Vec::new()
    }
}

// =====================================================================================================================
// Messages, Actions & State Machine
// =====================================================================================================================

/// Events produced by interacting with the HUD widgets.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// Clicked toolkit control `index` (`mFormIndex` on form 11) with mouse button + modifiers.
    ControlClicked(u32, ButtonClick),
    PortraitClicked {
        top: bool,
    },
    /// Left/right click or left-drag on the minimap (`CTL_MINIMAP`, normalized `[0..1]` coords).
    Minimap(MinimapEvent),
    /// Left/right click on a unit slot in the selected-units icon bar (`CTL_UNIT_ICON_BAR`).
    UnitIconClicked(UnitIconClick),
    /// Finish selecting marked units when Shift is released.
    FinishIconSelection,
    /// The pointer did something on a button of a mod's.
    ModButton(usize, Touched),
}

/// Actions dispatched back to the game on the UI thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Dispatch a `hud::main_game` event.
    MainGameEvent(MainGameEvent),
    /// Dispatch a `menu::main_game_options` event (`EE_SCREENS_GO_*`).
    OptionsEvent(OptionsEvent),
    /// Invoke the action or research slot with the modifiers captured by the HUD.
    Command { control: u32, right_button: bool, shift: bool },
    /// Select the next idle citizen or military unit, adding it to the selection with Shift.
    SelectIdle { unit: IdleUnit, shift: bool },
    /// Group number in the saved-group table (0..10), with the HUD's captured modifiers.
    SavedGroup { group: u32, click: ButtonClick },
    /// Cancel training or an improvement in the indicated half of the portrait.
    CancelPortrait { top: bool },
    /// Buy (left) or sell (right) the selected unit's improvement.
    Upgrade { control: u32, right_button: bool },
    /// The clicked point and layout of the minimap that received the event.
    Minimap { event: MinimapEvent, size_fraction: (f32, f32), border: f32 },
    /// Forward a unit-icon-bar left/right click (select / type-select / Shift-collect / right-deselect / unload).
    UnitIconClick(UnitIconClick),
    /// Finish selecting marked units when Shift is released.
    FinishIconSelection,
    /// The player did something to a button of a mod's.
    ModButton(usize, Did),
}

/// The left-click action of a form 11 control, if bound.
pub fn action_for_control(control: u32) -> Option<Action> {
    action_for_control_click(control, ButtonClick::default())
}

/// Commands, improvements, saved groups and cancel handle both buttons. Other form 11 events
/// bind only to a left release. A right click on them must not trigger their left action.
pub fn action_for_control_click(control: u32, click: ButtonClick) -> Option<Action> {
    if let Some(control) = super::hud_model::command_slot(control) {
        return Some(Action::Command { control, right_button: click.right_button, shift: click.shift });
    }
    if (CTL_CONTROL_GROUP_FIRST..CTL_CONTROL_GROUP_FIRST + CTL_CONTROL_GROUP_COUNT as u32).contains(&control) {
        return Some(Action::SavedGroup { group: control - CTL_CONTROL_GROUP_FIRST, click });
    }
    if status_bar_slot(control).is_some()
        || (CTL_UPGRADE_FIRST..CTL_UPGRADE_FIRST + CTL_UPGRADE_COUNT as u32).contains(&control)
    {
        return Some(Action::Upgrade { control, right_button: click.right_button });
    }
    if control == CTL_CANCEL_UI_MODE {
        // The original main form explicitly bound both releases when it opened.
        return Some(Action::MainGameEvent(MainGameEvent::CancelMode));
    }
    if click.right_button {
        return None;
    }
    Some(match control {
        CTL_IDLE_CITIZEN => Action::SelectIdle { unit: IdleUnit::Citizen, shift: click.shift },
        CTL_IDLE_MILITARY => Action::SelectIdle { unit: IdleUnit::Military, shift: click.shift },
        CTL_RALLY_FIGHTER => Action::MainGameEvent(MainGameEvent::Rally(RallyTimer::Fighter)),
        CTL_RALLY_BOMBER => Action::MainGameEvent(MainGameEvent::Rally(RallyTimer::Bomber)),
        CTL_RALLY_ATOMIC => Action::MainGameEvent(MainGameEvent::Rally(RallyTimer::Atomic)),
        CTL_BEHAVIOR_SCOUT => Action::MainGameEvent(MainGameEvent::Behavior(Behavior::Scout)),
        CTL_BEHAVIOR_GUARD => Action::MainGameEvent(MainGameEvent::Behavior(Behavior::Guard)),
        CTL_BEHAVIOR_AGGRESSIVE => Action::MainGameEvent(MainGameEvent::Behavior(Behavior::Aggressive)),
        CTL_BEHAVIOR_STAND_GROUND => Action::MainGameEvent(MainGameEvent::Behavior(Behavior::StandGround)),
        CTL_FORMATION_FIRST..=CTL_FORMATION_LAST => {
            Action::MainGameEvent(MainGameEvent::Formation(control - CTL_FORMATION_FIRST))
        }
        CTL_OPTIONS => Action::MainGameEvent(MainGameEvent::Options),
        CTL_DIPLOMACY => Action::MainGameEvent(MainGameEvent::Diplomacy),
        CTL_CIV_BUILDER | CTL_LARGE_CIV_BUILDER_ALERT => Action::MainGameEvent(MainGameEvent::CivBuilder),
        CTL_GAME_CLOCK => Action::MainGameEvent(MainGameEvent::ToggleClock),
        CTL_BRIEFING | CTL_LARGE_SCEN_BRIEFING_ALERT => Action::OptionsEvent(OptionsEvent::DisplayIntro),
        CTL_PREV_MESSAGES => Action::MainGameEvent(MainGameEvent::PreviousMessages),
        CTL_CHAT => Action::MainGameEvent(MainGameEvent::Chat),
        CTL_HIDDEN_UNITS => Action::MainGameEvent(MainGameEvent::ToggleHidden),
        CTL_MINIMAP_FLARE => Action::MainGameEvent(MainGameEvent::Flare),
        _ => return None,
    })
}

/// Live state of the iced in-game HUD overlay.
pub struct HudScreen {
    assets: Assets,
    snapshot: Snapshot,
    /// Counts the changes of what [`HudScreen::view`] reads (`revision`).
    changes: u64,
    /// Optional GPU-composited minimap override from Renderer R3.8 (`Renderer::minimap()`), cached by revision.
    gpu_minimap: Option<(u64, MinimapSnapshot)>,
    /// The pointer can leave a panel for the world without sending iced a mouse event.
    now_ms: u64,
    last_pointer: Option<Point>,
    button_hover: Option<(u32, u64)>,
    button_help: Option<LiveControl>,
    bg_by_id: HashMap<u32, usize>,
    ctl_by_index: HashMap<u32, usize>,
    /// The toolkit's fonts, for the sizes `SetupFont` gives the controls' fonts (`toolkit_text`).
    fonts: FontCache,
}

/// Returns `true` when `point` falls inside any HUD panel rectangle (used for 3D world click pass-through).
pub fn is_point_in_rects(point: Point, rects: &[Rectangle]) -> bool {
    rects.iter().any(|r| r.contains(point))
}

fn frac_to_rect(frac: [f32; 4], viewport: Size) -> Rectangle {
    theme::scale_frac_rect(frac, viewport)
}

/// The behavior and formation menus supply both faces of the corresponding command button.
pub(crate) fn command_sprite_source(slot: u32) -> bool {
    matches!(
        slot,
        CTL_BEHAVIOR_STAND_GROUND
            | CTL_BEHAVIOR_AGGRESSIVE
            | CTL_BEHAVIOR_SCOUT
            | CTL_BEHAVIOR_GUARD
            | CTL_FORMATION_FIRST..=CTL_FORMATION_LAST
    )
}

pub(crate) fn status_bar_slot(index: u32) -> Option<usize> {
    [CTL_HP_BAR, CTL_MIDDLE_STATUS, CTL_SMALL_STATUS_BAR, CTL_SECONDARY_BAR].iter().position(|slot| *slot == index)
}

/// Buttons whose actions, help and visibility no longer need a toolkit widget.
pub(crate) fn model_button(slot: u32) -> bool {
    if super::hud_model::command_slot(slot).is_some()
        || slot == CTL_PORTRAIT
        || status_bar_slot(slot).is_some()
        || (CTL_UPGRADE_FIRST..CTL_UPGRADE_FIRST + CTL_UPGRADE_COUNT as u32).contains(&slot)
        || button_of(slot).is_some()
    {
        return true;
    }
    if (CTL_CONTROL_GROUP_FIRST..CTL_CONTROL_GROUP_FIRST + CTL_CONTROL_GROUP_COUNT as u32).contains(&slot) {
        return true;
    }
    matches!(
        slot,
        CTL_OPTIONS | CTL_CIV_BUILDER | CTL_BRIEFING | CTL_LARGE_CIV_BUILDER_ALERT | CTL_LARGE_SCEN_BRIEFING_ALERT
    ) || command_sprite_source(slot)
        || matches!(slot, CTL_DIPLOMACY..=CTL_CHAT | CTL_IDLE_CITIZEN..=CTL_RALLY_ATOMIC
        | CTL_HIDDEN_UNITS | CTL_MINIMAP_FLARE | CTL_CANCEL_UI_MODE | CTL_PREV_MESSAGES)
}

/// RefreshStatus visits player 1 through 8 in descending slot order.
pub(crate) fn is_lag_icon(slot: u32) -> bool {
    (CTL_LAG_ICON_FIRST..CTL_LAG_ICON_FIRST + 8).contains(&slot)
}

/// Form 11's help, countdowns, result and clock use the database's mFitRectToText.
pub(crate) fn fits_text(index: u32) -> bool {
    matches!(index, CTL_HELP_INFO..=23 | CTL_GAME_CLOCK)
}

/// Size the font from the original row and then fit the text, as label_fit::fit_line does.
/// MainGame's SetHelpTextPopupLocation leaves the help strip on its database row.
fn fitted_label(
    fonts: &FontCache,
    def: &ControlDef,
    text: &str,
    size: (f32, f32),
    designed_height: f32,
) -> Option<[f32; 4]> {
    let [left, top, right, bottom] = def.layout_pixels(size);
    // Form 11 uses exclusive coordinates. SetupFont adds a pixel back to the
    // lower and right edges (controls_table::font_rect) before computing the size.
    let rect = Rectangle { x: left, y: top, width: right - left + 2.0, height: bottom - top + 2.0 };
    let font = fonts.control(def.font?, rect, def.border_width, size.1 + 1.0, designed_height)?;
    use ee_base::plat_ui::label_fit::{fit_line, Align};
    let align = match def.align {
        TextAlign::Left => Align::Left,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Right,
    };
    let row = ee_base::plat_ui::rect::UiRect::new(left, top, right, bottom);
    let r = fit_line(row, align, font.measure(text) as f32, font.line_height() as f32);
    Some([r.left, r.top, r.right, r.bottom])
}

fn rgba_color(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3] as f32 / 255.0)
}

impl HudScreen {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        let bg_by_id = assets.db.backgrounds.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
        let ctl_by_index = assets.db.controls.iter().enumerate().map(|(i, c)| (c.index, i)).collect();
        HudScreen {
            assets,
            snapshot,
            changes: 0,
            gpu_minimap: None,
            now_ms: 0,
            last_pointer: None,
            button_hover: None,
            button_help: None,
            bg_by_id,
            ctl_by_index,
            fonts: FontCache::default(),
        }
    }

    /// Cached revision of the Renderer R3.8 GPU minimap (`0` when using CPU fallback).
    pub fn gpu_minimap_revision(&self) -> u64 {
        self.gpu_minimap.as_ref().map(|(rev, _)| *rev).unwrap_or(0)
    }

    /// Fractional `(width, height)` of the HUD minimap control (`CTL_MINIMAP`) relative to the form.
    pub fn minimap_rect_frac(&self) -> (f32, f32) {
        self.snapshot
            .controls
            .iter()
            .find(|c| c.index == CTL_MINIMAP)
            .map(|c| (c.rect_frac[2] - c.rect_frac[0], c.rect_frac[3] - c.rect_frac[1]))
            .unwrap_or((128.0 / DESIGN.width, 128.0 / DESIGN.height))
    }

    /// Installs a GPU-composited minimap snapshot from Renderer R3.8.
    pub fn set_gpu_minimap(&mut self, revision: u64, snapshot: MinimapSnapshot) {
        if !self.gpu_minimap.as_ref().is_some_and(|(_, shown)| shown.same_drawing(&snapshot)) {
            self.changes += 1;
        }
        self.gpu_minimap = Some((revision, snapshot));
    }

    /// Clears the Renderer R3.8 GPU minimap override, falling back to `snapshot.minimap` (`classic`).
    pub fn clear_gpu_minimap(&mut self) {
        if self.gpu_minimap.take().is_some() {
            self.changes += 1;
        }
    }

    /// The number of the state [`HudScreen::view`] draws, another one after each change of it: a new snapshot, a minimap
    /// drawn otherwise ([`MinimapSnapshot::same_drawing`]), the help of the button under the pointer shown, changed or hidden. `None` while a button blinks: its
    /// face changes with the clock. (The render scale also counts for the view: it is the frame's, which the overlay
    /// compares itself.)
    pub fn revision(&self) -> Option<u64> {
        let blinks =
            |ctl: &LiveControl| ctl.blink_start.is_some() && self.assets.db.blink_rates.contains_key(&ctl.index);
        (!self.controls().any(blinks)).then_some(self.changes)
    }

    /// Returns the active minimap snapshot (Renderer R3.8 GPU texture when present, else CPU fallback).
    pub fn active_minimap(&self) -> &MinimapSnapshot {
        self.gpu_minimap.as_ref().map(|(_, m)| m).unwrap_or(&self.snapshot.minimap)
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn assets(&self) -> &Assets {
        &self.assets
    }

    /// Hit-test at draw time, including after a stationary pointer's control disappears.
    /// Show Form 11 help after one millisecond at rest, matching its minimum delay.
    pub(super) fn set_pointer(&mut self, point: Point, active: bool, size: Size, now: u64) {
        let shown = self.button_help.as_ref().map(|help| help.text.clone());
        self.point_at(point, active, size, now);
        if self.button_help.as_ref().map(|help| &help.text) != shown.as_ref() {
            self.changes += 1;
        }
    }

    fn point_at(&mut self, point: Point, active: bool, size: Size, now: u64) {
        self.now_ms = now;
        // Reactivating the HUD does not synthesize a mouse move over the old button.
        let moved = self.last_pointer.replace(point) != Some(point);
        if !moved && self.button_hover.is_none() {
            return;
        }
        let hovered = active.then_some(point).and_then(|point| {
            self.snapshot.controls.iter().rev().find_map(|ctl| {
                let rect = frac_to_rect(ctl.rect_frac, size);
                if !model_button(ctl.index) || !rect.contains(point) {
                    return None;
                }
                let help = if ctl.index == CTL_PORTRAIT {
                    &self.snapshot.portrait_help[usize::from(point.y >= rect.y + rect.height * 0.5)]
                } else {
                    &ctl.help
                };
                (!help.is_empty()).then_some((ctl, help))
            })
        });
        let Some((ctl, help)) = hovered else {
            self.button_hover = None;
            self.button_help = None;
            return;
        };
        if self.button_hover.map(|(slot, _)| slot) != Some(ctl.index) {
            self.button_hover = moved.then_some((ctl.index, now));
            self.button_help = None;
            return;
        }
        if self.button_hover.is_some_and(|(_, start)| now > start)
            && self.button_help.as_ref().is_none_or(|label| label.text != *help)
        {
            self.button_help = self.ctl_by_index.get(&CTL_HELP_INFO).map(|&i| LiveControl {
                index: CTL_HELP_INFO,
                rect_frac: self.assets.db.controls[i].rect_frac,
                text: help.clone(),
                ..Default::default()
            });
        }
    }

    /// A blink fades up over one poll period and back down over the next.
    /// The font of the first research button's count, its size and its shadow's distance: the cards' numbers have it.
    fn count_font(&self, viewport: Size) -> (iced_core::Font, f32, Option<f32>) {
        let def = self.ctl_by_index.get(&CTL_RESEARCH_FIRST).map(|&i| &self.assets.db.controls[i]);
        let font = def.and_then(|def| def.font).unwrap_or(ControlFont::tahoma(12, false, FontScale::Table));
        let size = def.and_then(|def| {
            let rect = frac_to_rect(def.rect_frac, viewport);
            self.fonts.control_px(font, rect, def.border_width, viewport.height, self.assets.designed_height)
        });
        (
            if font.bold { self.assets.font_bold } else { self.assets.font_regular },
            size.unwrap_or(font.px) as f32,
            font.shadow.then(|| ee_iced::shadow_offset_logical(self.fonts.render_scale())),
        )
    }

    fn button_opacity(&self, ctl: &LiveControl) -> f32 {
        let Some(start) = ctl.blink_start else { return 1.0 };
        let Some(&rate) = self.assets.db.blink_rates.get(&ctl.index) else { return 1.0 };
        let phase = self.now_ms.saturating_sub(start) % (2 * rate);
        let elapsed = phase.min(2 * rate - phase);
        ee_base::math::um::um_sin(elapsed as f32 / rate as f32 * std::f32::consts::FRAC_PI_2)
    }

    fn button_sprites<'a>(&'a self, ctl: &LiveControl, def: &'a ControlDef) -> &'a ControlDef {
        ctl.sprite_source
            .and_then(|source| self.ctl_by_index.get(&source))
            .map(|&i| &self.assets.db.controls[i])
            .unwrap_or(def)
    }

    fn controls(&self) -> impl Iterator<Item = &LiveControl> {
        self.snapshot.controls.iter().chain(self.button_help.iter())
    }

    /// Replaces the live snapshot read from form 11 on the UI thread.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        self.changes += 1;
    }

    /// Handles a HUD message and returns any game action to dispatch on the UI thread.
    pub fn update(&mut self, message: Message) -> Option<Action> {
        match message {
            Message::PortraitClicked { top } => Some(Action::CancelPortrait { top }),
            Message::ControlClicked(index, click) => action_for_control_click(index, click),
            Message::Minimap(event) => {
                let def = self.assets.db.controls.get(*self.ctl_by_index.get(&CTL_MINIMAP)?)?;
                Some(Action::Minimap { event, size_fraction: self.minimap_rect_frac(), border: def.border_width })
            }
            Message::UnitIconClicked(click) => Some(Action::UnitIconClick(click)),
            Message::FinishIconSelection => Some(Action::FinishIconSelection),
            Message::ModButton(button, touched) => {
                let did = match touched {
                    Touched::Over => Did::Over,
                    Touched::Out => Did::Out,
                    Touched::Press => Did::Press,
                    Touched::Click(at) => Did::Click((at.x, at.y)),
                    Touched::RightClick => Did::RightClick,
                    Touched::DoubleClick => Did::DoubleClick,
                    Touched::Release | Touched::Wheel(_) => return None,
                };
                Some(Action::ModButton(button, did))
            }
        }
    }

    fn control_rect(&self, def: &ControlDef, ctl: &LiveControl, viewport: Size) -> Rectangle {
        if def.fit_text && fits_text(ctl.index) && !ctl.text.is_empty() && viewport.width > 1.0 && viewport.height > 1.0
        {
            let size = (viewport.width - 1.0, viewport.height - 1.0);
            if let Some(px) = fitted_label(&self.fonts, def, &ctl.text, size, self.assets.designed_height) {
                return frac_to_rect(normalize_rect(px, size.0, size.1, ctl.rect_frac), viewport);
            }
        }
        frac_to_rect(ctl.rect_frac, viewport)
    }

    /// Logical screen rectangles currently occupied by opaque/interactive HUD panels at `viewport`.
    /// Points outside these rectangles pass straight through to the 3D game world.
    pub fn hit_rects(&self, viewport: Size) -> Vec<Rectangle> {
        let mut rects = Vec::with_capacity(self.snapshot.backgrounds.len() + 16);
        for bg in &self.snapshot.backgrounds {
            let r = frac_to_rect(bg.rect_frac, viewport);
            if r.width > 0.0 && r.height > 0.0 {
                rects.push(r);
            }
        }
        for ctl in self.controls() {
            let Some(&def_i) = self.ctl_by_index.get(&ctl.index) else { continue };
            let def = &self.assets.db.controls[def_i];
            if !def.blocks_world_clicks {
                continue;
            }
            let r = self.control_rect(def, ctl, viewport);
            if r.width > 0.0 && r.height > 0.0 {
                rects.push(r);
            }
        }
        rects
    }

    /// Builds the iced widget tree for the HUD at `viewport`, mirroring form 11's live backgrounds & controls.
    pub fn view<R: UiRenderer + 'static>(&self, viewport: Size) -> Element<'_, Message, R> {
        let scale_y = (viewport.height / DESIGN.height).clamp(0.75, 2.0);
        let mut items: Vec<(Rectangle, Element<'_, Message, R>)> =
            Vec::with_capacity(self.snapshot.backgrounds.len() + self.snapshot.controls.len() + 6);
        let mut panel_underlay = Vec::with_capacity(6);

        // 1. Visible backgrounds in exact `mDrawPriority` order.
        let unit_info_open = self.snapshot.backgrounds.iter().any(|b| b.id == BG_UNIT_INFO_TRANSLUCENT);
        for live_bg in &self.snapshot.backgrounds {
            if unit_info_open && live_bg.id == BG_NO_UNIT_INFO && live_bg.across.is_none() {
                continue;
            }
            let Some(&def_i) = self.bg_by_id.get(&live_bg.id) else { continue };
            let def = &self.assets.db.backgrounds[def_i];
            let rect = frac_to_rect(live_bg.rect_frac, viewport);
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }
            match &def.fill {
                BgFillSpec::Solid(rgba) => {
                    let color = rgba_color(*rgba);
                    if def.priority >= 3 {
                        items.push((rect, LayeredQuad::new(color).into()));
                    } else {
                        // Priority 1..2 solid fills (e.g. minimap inner border) stay in the base layer UNDER prio-2 sprites.
                        let panel = container(Space::new().width(Length::Fill).height(Length::Fill))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(iced_core::Background::Color(color)),
                                ..Default::default()
                            });
                        items.push((rect, panel.into()));
                    }
                }
                BgFillSpec::Bitmap(cut) => {
                    if let Some(handle) = self.assets.sprites.get(cut) {
                        // The original form drew these frames over the world before iced
                        // drew the resource bar and frames. Where the opaque bar covers a
                        // shadow, only the second pass should be visible.
                        if matches!(
                            live_bg.id,
                            BG_UNIT_INFO_TOP_EDGE
                                | BG_UNIT_INFO_TOP_RIGHT
                                | BG_UNIT_INFO_BOTTOM_RIGHT
                                | BG_MINIMAP_BOTTOM_LEFT
                                | BG_MINIMAP_TOP_LEFT
                                | BG_MINIMAP_TOP_EDGE
                        ) {
                            panel_underlay.push((rect, TiledSprite::single(handle.clone()).into()));
                        }
                        items.push((rect, TiledSprite::single(handle.clone()).into()));
                    }
                }
                BgFillSpec::Tiled { cut, across, down } => {
                    if let Some(handle) = self.assets.sprites.get(cut) {
                        let (across, down) = live_bg.across.map_or((*across, *down), |across| (across, 1.0));
                        items.push((rect, TiledSprite::tiled(handle.clone(), across, down).into()));
                    }
                }
            }
        }

        items.splice(..0, panel_underlay);

        // 2. Visible controls in draw order (in a fresh layer so controls render ON TOP of `LayeredQuad` backgrounds).
        let text_clips: Vec<Rectangle> =
            self.snapshot.text_clip_rects.iter().map(|&r| frac_to_rect(r, viewport)).collect();
        let controls_start = items.len();
        let mut command_keys = Vec::new();
        for live_ctl in self.controls() {
            let Some(&def_i) = self.ctl_by_index.get(&live_ctl.index) else { continue };
            let def = &self.assets.db.controls[def_i];
            let rect = self.control_rect(def, live_ctl, viewport);
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }

            // the control's record font at the size `SetupFont` gives it in this window
            let ctl_font = def.font.unwrap_or(ControlFont::tahoma(12, false, FontScale::Table));
            let font = if ctl_font.bold { self.assets.font_bold } else { self.assets.font_regular };
            let text_size = self
                .fonts
                .control_px(ctl_font, rect, def.border_width, viewport.height, self.assets.designed_height)
                .unwrap_or(ctl_font.px) as f32;
            let text_color = live_ctl
                .player_color
                .map(|[r, g, b]| Color::from_rgb(r, g, b))
                .unwrap_or_else(|| rgba_color(def.text_color));

            match def.role {
                ControlRole::MiniMap => {
                    let active_mm = self.active_minimap();
                    let handle = active_mm.source.to_handle();
                    let mut mm = HudMinimap::new(handle, active_mm.camera_lines, active_mm.show_camera_lines)
                        .flare(self.snapshot.minimap.flare.clone())
                        .on_event(Message::Minimap);
                    if let Some((view, revision)) = active_mm.source.gpu_view() {
                        mm = mm.gpu_texture(view.clone(), revision);
                    }
                    items.push((rect, mm.into()));
                }
                ControlRole::UnitIconBar => {
                    let bar = &self.snapshot.unit_icon_bar;
                    if !bar.slots.is_empty() {
                        let frame = def.normal.as_ref().and_then(|c| self.assets.sprites.get(c)).cloned();
                        let slots = bar
                            .slots
                            .iter()
                            .map(|s| UnitIconSlot {
                                icon: self.assets.button_icon(s.button_id),
                                health: s.health,
                                marked: s.marked,
                                number: s.number.map(|n| n.to_string()),
                            })
                            .collect();
                        let icon_h = if bar.icon_h > 1.0 { bar.icon_h } else { rect.height };
                        let icon_w = if bar.icon_w > 1.0 { bar.icon_w } else { icon_h };
                        let widget = HudUnitIconBar::new(slots, frame, (icon_w, icon_h), bar.spacing)
                            .on_click(Message::UnitIconClicked)
                            .on_shift_release(|| Message::FinishIconSelection);
                        let (font, size, shadow) = self.count_font(viewport);
                        let widget = widget.number_font(font, size, shadow);
                        items.push((rect, widget.into()));
                    }
                }
                ControlRole::Button => {
                    let faces = self.button_sprites(live_ctl, def);
                    let (normal, pressed) = if let Some(norm_idx) = live_ctl.attr_icons.0 {
                        let n = self.assets.status_icons.get(&norm_idx).cloned();
                        let p = live_ctl.attr_icons.1.and_then(|i| self.assets.status_icons.get(&i)).cloned();
                        (n, p)
                    } else {
                        let sprite = |c: &SpriteCut| {
                            self.assets.button_sprite(live_ctl.index, c, rect, self.fonts.render_scale())
                        };
                        (faces.normal.as_ref().and_then(sprite), faces.pressed.as_ref().and_then(sprite))
                    };
                    let underlay = live_ctl.button_icon_id.and_then(|id| self.assets.button_icon(id));
                    let key = probe_key_for_control(live_ctl.index);
                    let backdrop = def
                        .backdrop
                        .map(rgba_color)
                        .filter(|_| live_ctl.attr_icons.0.is_none() || live_ctl.upgrade_available);
                    let ctl_index = live_ctl.index;
                    let mut btn = SpriteButton::new(key)
                        .face_opacity(self.button_opacity(live_ctl))
                        .underlay(underlay)
                        .dither(self.assets.dither.clone())
                        .normal(normal)
                        .pressed(pressed)
                        .backdrop(backdrop)
                        .disabled(live_ctl.disabled)
                        .allow_cancel(live_ctl.queue_count > 0)
                        .on_click(move |click| Message::ControlClicked(ctl_index, click));
                    if let Some(face) = backdrop.filter(|_| live_ctl.upgrade_available) {
                        btn = btn.border(upgrade_border(face), def.border_width);
                    }
                    if let Some(number) = live_ctl.number {
                        btn = btn.count_label(number.to_string(), font, text_size);
                    }
                    if !live_ctl.text.is_empty() {
                        btn =
                            btn.label(live_ctl.text.clone(), font, text_size, text_color).align_x(def.align.to_iced());
                    }
                    if ctl_font.shadow {
                        btn = btn.text_shadow(Some(ee_iced::shadow_offset_logical(self.fonts.render_scale())));
                    }
                    // The portrait's progress bar and cancel buttons can appear between
                    // the next command's press and release. Keep the pressed slot by id.
                    if let Some(slot) = super::hud_model::command_slot(ctl_index) {
                        command_keys.push((slot, items.len()));
                    }
                    let mods = button_of(ctl_index);
                    if mods.is_some() {
                        command_keys.extend([(ctl_index, items.len()), (!ctl_index, items.len() + 1)]);
                    }
                    items.push((rect, btn.into()));
                    if let Some(button) = mods {
                        // (the button under it takes the presses)
                        let touch = Touch::new(false, move |touched| Message::ModButton(button, touched));
                        items.push((rect, touch.into()));
                    }
                }
                ControlRole::StatusBar => {
                    let track_color = def.backdrop.map(rgba_color).unwrap_or(Color::from_rgba8(28, 28, 28, 0.8));
                    if let Some(d) = &live_ctl.status_detail {
                        let mut bar = d
                            .widget(
                                &self.assets.status_icons,
                                self.assets.font_regular,
                                scale_y,
                                track_color,
                                text_color,
                            )
                            .show_backdrop(live_ctl.upgrade_available);
                        if !text_clips.is_empty() {
                            bar = bar.clip_text_outside(text_clips.clone());
                        }
                        items.push((rect, bar.into()));
                        // The full bar, including its icon, accepts improvement purchases and cancellations.
                        if d.enabled {
                            let index = live_ctl.index;
                            let hit = SpriteButton::new(probe_key_for_control(index))
                                .on_click(move |click| Message::ControlClicked(index, click));
                            items.push((rect, hit.into()));
                        }
                    } else {
                        let (cur, max) = live_ctl.status.unwrap_or((0, 0));
                        let frac = if max > 0 { (cur as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
                        let fill_color = if live_ctl.index == CTL_HP_BAR {
                            if frac > 0.35 {
                                Color::from_rgb8(46, 186, 68)
                            } else {
                                Color::from_rgb8(210, 56, 48)
                            }
                        } else {
                            Color::from_rgb8(76, 152, 224)
                        };
                        let mut bar = HudStatusBar::new(frac, fill_color, track_color, Color::from_rgb8(140, 130, 100))
                            .text(
                                if max > 0 { format!("{cur}/{max}") } else { String::new() },
                                font,
                                text_size,
                                text_color,
                            );
                        if !text_clips.is_empty() {
                            bar = bar.clip_text_outside(text_clips.clone());
                        }
                        items.push((rect, bar.into()));
                    }
                }
                ControlRole::Portrait | ControlRole::Bitmap => {
                    let from_button = live_ctl.button_icon_id.and_then(|id| self.assets.button_icon(id));
                    let is_button_icon = from_button.is_some();
                    let sprite =
                        from_button.or_else(|| def.normal.as_ref().and_then(|c| self.assets.sprites.get(c)).cloned());
                    if let Some(h) = sprite {
                        let h = match live_ctl.player_color {
                            Some(rgb) if is_lag_icon(live_ctl.index) => {
                                self.assets.network_icon(live_ctl.index, h, rgb)
                            }
                            _ => h,
                        };
                        let mut widget = TiledSprite::single(h);
                        if is_button_icon {
                            widget = widget.filter_method(image::FilterMethod::Nearest);
                        }
                        items.push((rect, widget.into()));
                    } else {
                        let bg_color = def.backdrop.map(rgba_color).unwrap_or(Color::from_rgba8(18, 16, 12, 0.9));
                        let frame = container(
                            text(live_ctl.text.as_str())
                                .font(font)
                                .size(text_size)
                                .color(text_color)
                                .align_x(alignment::Horizontal::Center)
                                .align_y(alignment::Vertical::Center),
                        )
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .style(move |_| container::Style {
                            background: Some(iced_core::Background::Color(bg_color)),
                            border: Border { color: Color::from_rgb8(160, 140, 96), width: 1.0, radius: 0.0.into() },
                            ..Default::default()
                        });
                        items.push((rect, frame.into()));
                    }
                    if def.role == ControlRole::Portrait
                        && (self.snapshot.portrait_progress.training.is_some()
                            || self.snapshot.portrait_progress.improvement.is_some())
                    {
                        items.push((
                            rect,
                            PortraitProgressOverlay::new(
                                self.snapshot.portrait_progress.training,
                                self.snapshot.portrait_progress.improvement,
                            )
                            .into(),
                        ));
                        for top in [true, false] {
                            let mut half = rect;
                            half.height *= 0.5;
                            if !top {
                                half.y += half.height;
                            }
                            let hit = SpriteButton::new(if top { "hud_portrait_top" } else { "hud_portrait_bottom" })
                                .on_click(move |_| Message::PortraitClicked { top });
                            items.push((half, hit.into()));
                        }
                    }
                }
                ControlRole::Label => {
                    if live_ctl.index == CTL_DIALOG_MESSAGE && self.snapshot.dialog.line_height > 0 {
                        let panel = ClippedLabel::new("", font, text_size, text_color, def.align.to_iced(), Vec::new())
                            .background(def.backdrop.map(rgba_color))
                            .border(Color::from_rgb8(120, 112, 92), def.border_width);
                        items.push((rect, panel.into()));
                        let frame = &self.snapshot.dialog;
                        let height = frame.line_height as f32;
                        let inset = def.border_width + 1.0;
                        let top = rect.y + inset;
                        let bottom = rect.y + rect.height - inset;
                        let mut clips = text_clips.clone();
                        clips.push(Rectangle { x: rect.x, y: top - height, width: rect.width, height });
                        clips.push(Rectangle { x: rect.x, y: bottom, width: rect.width, height });
                        let first = frame.offset / frame.line_height;
                        let mut y = top - (frame.offset % frame.line_height) as f32;
                        for line in frame.lines.iter().skip(first as usize) {
                            if y >= bottom {
                                break;
                            }
                            let bounds =
                                Rectangle { x: rect.x + inset, y, width: (rect.width - inset * 2.0).max(1.0), height };
                            let label = ClippedLabel::new(
                                line,
                                font,
                                text_size,
                                text_color,
                                def.align.to_iced(),
                                clips.clone(),
                            );
                            items.push((bounds, label.into()));
                            y += height;
                        }
                        continue;
                    }
                    if let Some(line) =
                        super::hud_model::chat::slot(live_ctl.index).and_then(|i| self.snapshot.chat[i].as_ref())
                    {
                        let measure = |s: &str, bold: bool| {
                            let spec = ControlFont { bold, ..ctl_font };
                            self.fonts
                                .control(spec, rect, def.border_width, viewport.height, self.assets.designed_height)
                                .map_or_else(|| s.chars().count() as f32 * text_size * 0.5, |f| f.measure(s) as f32)
                        };
                        let start = if line.name.is_empty() { 0.0 } else { measure(&line.name, true) + 5.0 };
                        let name = Rectangle { width: start.min(rect.width), ..rect };
                        // the backdrop as wide as the toolkit measures the text; the text clipped by the line only:
                        // its shaping (kerning, fractional advances) can come out a few pixels wider than that
                        // measure, and its last letters fell off the backdrop's edge
                        let line_rest = Rectangle { x: rect.x + name.width, width: rect.width - name.width, ..rect };
                        let body = Rectangle {
                            width: line_rest.width.min(measure(&line.text, ctl_font.bold) + 1.0),
                            ..line_rest
                        };
                        let bg = def.backdrop.map(rgba_color);
                        if name.width > 0.0 {
                            let [r, g, b] = line.color;
                            let label = ClippedLabel::new(
                                &line.name,
                                self.assets.font_bold,
                                text_size,
                                Color::from_rgb(r, g, b),
                                TextAlign::Left.to_iced(),
                                text_clips.clone(),
                            )
                            .background(bg);
                            items.push((name, label.into()));
                        }
                        if body.width > 0.0 {
                            if bg.is_some() {
                                let backdrop = ClippedLabel::new(
                                    "",
                                    font,
                                    text_size,
                                    text_color,
                                    TextAlign::Left.to_iced(),
                                    Vec::new(),
                                )
                                .background(bg);
                                items.push((body, backdrop.into()));
                            }
                            let label = ClippedLabel::new(
                                &line.text,
                                font,
                                text_size,
                                text_color,
                                TextAlign::Left.to_iced(),
                                text_clips.clone(),
                            );
                            items.push((line_rest, label.into()));
                        }
                        continue;
                    }
                    let content = live_ctl.text.as_str();
                    if content.is_empty() {
                        continue;
                    }
                    let is_help = live_ctl.index == CTL_HELP_INFO;
                    let bg_opt = if is_help {
                        // The strip can cover the portraits of a large selection. A layer draws its quads under its
                        // pictures, so the backdrop needs a layer of its own.
                        items.push((rect, LayeredQuad::new(Color::from_rgba8(0, 0, 0, 0.78)).into()));
                        None
                    } else {
                        def.backdrop.map(rgba_color)
                    };
                    let border_w = def.border_width;
                    let pad_x = if def.align == TextAlign::Left { 4.0 } else { 0.0 };
                    if is_help || !text_clips.is_empty() {
                        let mut cl = ClippedLabel::new(
                            content,
                            font,
                            text_size,
                            text_color,
                            def.align.to_iced(),
                            text_clips.clone(),
                        )
                        .pad_x(pad_x)
                        .background(bg_opt);
                        if border_w > 0.0 {
                            cl = cl.border(Color::from_rgb8(120, 112, 92), border_w);
                        }
                        items.push((rect, cl.into()));
                    } else {
                        let h_align = match def.align {
                            TextAlign::Left => alignment::Horizontal::Left,
                            TextAlign::Center => alignment::Horizontal::Center,
                            TextAlign::Right => alignment::Horizontal::Right,
                        };
                        let lbl = text(content)
                            .font(font)
                            .size(text_size)
                            .color(text_color)
                            .align_x(h_align)
                            .align_y(alignment::Vertical::Center);
                        let mut c = container(lbl)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(h_align)
                            .align_y(alignment::Vertical::Center)
                            .padding(iced_core::Padding { top: 0.0, right: pad_x, bottom: 0.0, left: pad_x });
                        if bg_opt.is_some() || border_w > 0.0 {
                            c = c.style(move |_| container::Style {
                                background: bg_opt.map(iced_core::Background::Color),
                                border: Border {
                                    color: Color::from_rgb8(120, 112, 92),
                                    width: border_w,
                                    radius: 0.0.into(),
                                },
                                ..Default::default()
                            });
                        }
                        items.push((rect, c.into()));
                    }
                }
            }
        }

        FixedCanvas::with_layer_split(items, controls_start).keyed(command_keys).into()
    }
}

#[cfg(test)]
#[path = "hud_tests.rs"]
mod tests;
