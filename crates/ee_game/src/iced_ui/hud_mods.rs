//! What mods add to the HUD (docs/MODS.md "The game's panels"): their buttons in the line of the alerts and in the top
//! bar are controls of form 11 after the game's own, and the bar of the resources closes up over the hidden ones.

use ee_mods::ui::hud::{HudNow, Line, LineButton, RESOURCES};

use super::hud::*;

/// The index of the first of the mods' buttons on form 11.
const FIRST_BUTTON: u32 = 0x1_0000;
/// How many buttons a line takes at the game's distance. More stand closer, and are smaller where they would touch.
const FREE_PLACES: f32 = 4.0;
/// The control and the picture of each of [`RESOURCES`].
const RESOURCE_CONTROLS: [(u32, u32); RESOURCES.len()] = [
    (CTL_FOOD, BG_ICON_FOOD),
    (CTL_WOOD, BG_ICON_WOOD),
    (CTL_STONE, BG_ICON_STONE),
    (CTL_GOLD, BG_ICON_GOLD),
    (CTL_IRON, BG_ICON_IRON),
    (CTL_POPULATION, BG_ICON_POPULATION),
];

/// The mods' button that a control of form 11 is.
pub(crate) fn button_of(control: u32) -> Option<usize> {
    control.checked_sub(FIRST_BUTTON).map(|at| at as usize)
}

/// The name of a mod's button, for the tests that click it.
pub(super) fn button_name(control: u32) -> &'static str {
    let button = button_of(control).and_then(|at| crate::mods::active().screens.line_buttons.get(at));
    button.map_or("", |b| &b.name)
}

/// Where the `at`th of `count` buttons lies in a line: the line goes on from the game's button `last`, whose distance to
/// the one before it, `other`, the mods' have too.
fn place(line: Line, [left, top, right, bottom]: [f32; 4], other: [f32; 4], at: usize, count: usize) -> [f32; 4] {
    let (width, step) = (right - left, (left - other[0]).abs());
    let near = step * (FREE_PLACES / count as f32).min(1.0);
    let scale = (near / width).min(1.0);
    let (width, inset) = (width * scale, (bottom - top) * (1.0 - scale) / 2.0);
    let left = match line {
        Line::TopBar => left + step + near * at as f32,
        Line::Alerts => right - step - near * at as f32 - width,
    };
    [left, top + inset, left + width, bottom - inset]
}

impl Form11Db {
    /// Puts the mods' buttons after the game's controls.
    pub(super) fn add_buttons(&mut self, buttons: &[LineButton]) {
        for (at, button) in buttons.iter().enumerate() {
            let (last, before) = match button.line {
                Line::Alerts => (CTL_LARGE_CIV_BUILDER_ALERT, CTL_LARGE_SCEN_BRIEFING_ALERT),
                Line::TopBar => (CTL_CIV_BUILDER, CTL_DIPLOMACY),
            };
            let control = |index| self.controls.iter().find(|c| c.index == index);
            let (Some(last), Some(before)) = (control(last), control(before)) else { continue };
            let of_line = |buttons: &[LineButton]| buttons.iter().filter(|b| b.line == button.line).count();
            let rect_frac =
                place(button.line, last.rect_frac, before.rect_frac, of_line(&buttons[..at]), of_line(buttons));
            let [normal, pressed] = button.pictures.each_ref().map(|p| {
                let uv = p.cut.map(|n| i32::try_from(n).unwrap_or_default());
                Some(SpriteCut { texture: normalize_texture_stem(&p.texture), uv })
            });
            let index = FIRST_BUTTON + at as u32;
            let made = ControlDef {
                index,
                rect_frac,
                normal,
                pressed,
                help_id: button.help,
                // (its state says whether it shows)
                default_visible: false,
                ..last.clone()
            };
            self.controls.push(made);
            self.blink_rates.insert(index, button.blink_rate);
        }
    }
}

impl Snapshot {
    /// Takes the hidden resources out of their bar: the others close up toward its middle, and plain stone fills the
    /// ends of the bar.
    pub(super) fn hide_resources(&mut self, now: &HudNow, db: &Form11Db, size: (f32, f32)) {
        let hidden = now.hidden.iter().filter(|hidden| **hidden).count();
        if hidden == 0 {
            return;
        }
        let control = |index| db.controls.iter().find(|c| c.index == index).map(|c| c.layout_pixels(size));
        let back = |id| db.backgrounds.iter().find(|b| b.id == id);
        let picture = |id| back(id).map(|b| layout_pixels(b.rect_frac, size));
        let places: Option<Vec<_>> =
            RESOURCE_CONTROLS.iter().map(|&(c, b)| Some((control(c)?[0], picture(b)?[0]))).collect();
        let Some(places) = places else { return };
        let step = places[1].0 - places[0].0;
        let moved = (step * hidden as f32 / 2.0).round();
        let to = |frac: &mut [f32; 4], left: f32| {
            let by = left / size.0 - frac[0];
            (frac[0], frac[2]) = (frac[0] + by, frac[2] + by);
        };
        let mut rank = 0;
        for (&(index, id), hidden) in RESOURCE_CONTROLS.iter().zip(now.hidden) {
            if hidden {
                self.controls.retain(|c| c.index != index);
                self.backgrounds.retain(|b| b.id != id);
                continue;
            }
            let (text, icon) = places[rank];
            rank += 1;
            self.controls.iter_mut().filter(|c| c.index == index).for_each(|c| to(&mut c.rect_frac, text + moved));
            self.backgrounds.iter_mut().filter(|b| b.id == id).for_each(|b| to(&mut b.rect_frac, icon + moved));
        }
        let Some(at) = self.backgrounds.iter().position(|b| b.id == BG_RESOURCE_BAR) else { return };
        let tiles = |id| match back(id) {
            Some(BgDef { fill: BgFillSpec::Tiled { across, .. }, rect_frac, .. }) => {
                Some(across / (rect_frac[2] - rect_frac[0]))
            }
            _ => None,
        };
        let (Some(bar), Some(stone)) = (tiles(BG_RESOURCE_BAR), tiles(BG_NO_UNIT_INFO)) else { return };
        let [left, top, right, bottom] = self.backgrounds[at].rect_frac;
        let (pixel, moved) = (1.0 / size.0, moved / size.0);
        let (first, last) = (left + moved, right + moved - step * hidden as f32 / size.0);
        let part = |id, tiles: f32, left: f32, right: f32| LiveBackground {
            id,
            rect_frac: [left, top, right, bottom],
            across: Some(tiles * (right - left)),
        };
        let parts = if hidden == RESOURCES.len() {
            vec![part(BG_NO_UNIT_INFO, stone, left, right)]
        } else {
            vec![
                part(BG_NO_UNIT_INFO, stone, left, first - pixel),
                part(BG_RESOURCE_BAR, bar, first, last),
                part(BG_NO_UNIT_INFO, stone, last + pixel, right),
            ]
        };
        self.backgrounds.splice(at..=at, parts);
    }
}

#[cfg(test)]
#[path = "hud_mods_tests.rs"]
mod tests;
