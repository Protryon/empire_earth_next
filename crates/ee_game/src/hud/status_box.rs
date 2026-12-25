//! The main group's status box: `fill` (a new selection), `refresh` (each update of it), `fill_armor_attributes`,
//! `update_armor_texts`, `update_queued_counts` and `hide_backgrounds`.
//!
//! The numbers are [`crate::hud::attributes`]'s; here is the order in which the box's controls take them. The host
//! ([`StatusBoxHost`]) keeps the box's fields and controls and reads the shown unit.

use ee_base::string_ids;
use ee_sim::game_ids::{ArmorKind, EEImprovementKind};
use ee_sim::ids::ClassId;
use ee_sim::World;

use crate::hud::attributes::{self as hud, ComplexBar, EeScreensHudIcon, EeScreensHudUnit};
use crate::iced_ui::hud::Background;

#[cfg(test)]
mod golden;

/// A control of the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxControl {
    /// One of the nine attribute icons.
    Icon(u32),
    /// The label of one of the nine attribute icons.
    Label(u32),
    Bar(BoxBar),
    Portrait,
    Name,
    /// The civilization's name (absent in the scenario editor).
    Civilization,
    ArmorTitle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxBar {
    HitPoints,
    Middle,
    /// Absent in the scenario editor, as the fourth.
    Third,
    Fourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarColor {
    Blue = 1,
    Yellow = 2,
    Green = 3,
}

/// One of a bar's two value labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarLine {
    Value,
    Bonus,
}

/// The numbers a label of the box shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxText {
    /// "3/40"
    Pair(i32, i32),
    /// "+ 2"
    Bonus(i32),
    /// "3+2"
    Sum(i32, i32),
    One(i32),
    Empty,
}

impl core::fmt::Display for BoxText {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Pair(a, b) => write!(f, "{a}/{b}"),
            Self::Bonus(a) => write!(f, "+ {a}"),
            Self::Sum(a, b) => write!(f, "{a}+{b}"),
            Self::One(a) => write!(f, "{a}"),
            Self::Empty => Ok(()),
        }
    }
}

/// A bar's icon cell, colour (`None`: left as it is), range and value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarFace {
    pub cell: usize,
    pub color: Option<BarColor>,
    pub max: i32,
    pub current: i32,
}

/// The box's two counts of shown attribute icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconCount {
    All,
    Armor,
}

/// One kind of armor of the shown unit: its own value, its class's and its stats' class's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmorValues {
    pub stat: f32,
    pub class: i32,
    pub stats_class: i32,
}

/// The box's fields and controls, and the reads of its unit.
pub trait StatusBoxHost {
    /// The numbers of the unit (`fill`: whether the owner's friendliness is read).
    fn view(&mut self, fill: bool, world: &World) -> EeScreensHudUnit;
    /// The unit's name with the gate's lock state (`refresh`: read again for the same selection).
    fn unit_name(&mut self, refresh: bool, world: &World) -> String;
    fn civilization_name(&mut self, world: &World) -> String;
    fn armor(&mut self, kind: ArmorKind, world: &World) -> ArmorValues;
    /// The complex unit's type.
    fn unit_type(&mut self, world: &World) -> Option<ClassId>;
    /// How often the unit's player has queued the improvement for units of the type.
    fn count_queued(&mut self, unit_type: ClassId, improvement: EEImprovementKind, world: &World) -> i64;
    fn in_cinematic(&mut self, world: &World) -> bool;

    // the fields kept between `fill` and `refresh`
    fn count(&mut self, which: IconCount) -> u32;
    fn set_count(&mut self, which: IconCount, count: u32);
    fn resource_shown(&mut self) -> bool;
    fn set_resource_shown(&mut self, shown: bool);
    /// The icon that shows the attribute of the slot.
    fn attribute_icon(&mut self, slot: usize) -> Option<u32>;
    fn set_attribute_icon(&mut self, slot: usize, icon: Option<u32>);

    // the controls
    fn present(&mut self, control: BoxControl) -> bool;
    fn shown(&mut self, control: BoxControl) -> bool;
    fn show(&mut self, control: BoxControl, shown: bool);
    fn text_differs(&mut self, control: BoxControl, text: &str) -> bool;
    fn set_text(&mut self, control: BoxControl, text: &str);
    fn improvement(&mut self, control: BoxControl) -> Option<EEImprovementKind>;
    fn set_improvement(&mut self, control: BoxControl, improvement: EEImprovementKind);
    fn set_queued(&mut self, control: BoxControl, count: i64);
    /// The label that shows the icon's cost.
    fn set_cost_label(&mut self, icon: u32, label: Option<u32>);
    /// The text of the control's cost label.
    fn set_cost(&mut self, control: BoxControl, text: BoxText);
    /// The icon's two faces (`cell` normal, `cell + 1` pressed) in the size of the icon `sized_as`.
    fn set_face(&mut self, icon: u32, sized_as: u32, cell: usize);
    /// The same, setting only a face that changes.
    fn update_face(&mut self, icon: u32, cell: usize);
    fn set_help(&mut self, bar: BoxBar, string: u32);

    fn set_bar_face(&mut self, bar: BoxBar, face: BarFace);
    fn set_bar_range(&mut self, bar: BoxBar, max: i32);
    fn set_bar_value(&mut self, bar: BoxBar, value: i32);
    /// Whether the bar offers its improvement.
    fn enable_bar(&mut self, bar: BoxBar, enabled: bool);
    fn bar_line_differs(&mut self, bar: BoxBar, line: BarLine, text: BoxText) -> bool;
    fn set_bar_line(&mut self, bar: BoxBar, line: BarLine, text: BoxText);

    fn show_portrait(&mut self, world: &World);
    fn update_portrait(&mut self, world: &World);
    fn clear_portrait(&mut self, world: &World);
    /// A background panel of the main game form.
    fn show_background(&mut self, background: Background, shown: bool);
    /// More attributes than the box has icons.
    fn report_too_many(&mut self, which: IconCount);
}

// The improvements (`ee/EEImprovementIDs.h`) and string ids (`ee/EEStringIDs.h`) the box sets.

/// The background panels `fill` and `hide_backgrounds` show or hide (the last is always shown).
const BACKGROUNDS: [Background; 5] = [
    Background::UnitInfo,
    Background::UnitInfoTopEdge,
    Background::UnitInfoTopRight,
    Background::UnitInfoBottomRight,
    Background::NoUnitInfo,
];
const ICONS: u32 = 9;

/// The name label (and the civilization's, when the box has it), set for a new selection or, on a refresh, when
/// changed.
fn names<H: StatusBoxHost + ?Sized>(h: &mut H, refresh: bool, world: &World) {
    let name = h.unit_name(refresh, world);
    set_name(h, BoxControl::Name, refresh, &name);
    if h.present(BoxControl::Civilization) {
        let name = h.civilization_name(world);
        set_name(h, BoxControl::Civilization, refresh, &name);
    }
}

fn set_name<H: StatusBoxHost + ?Sized>(h: &mut H, label: BoxControl, refresh: bool, name: &str) {
    if !refresh {
        h.set_text(label, name);
        h.show(label, true);
    } else if h.text_differs(label, name) {
        h.set_text(label, name);
    }
}

/// One bar's two value labels as `refresh` updates them, each set with the bar's value (and range) only when
/// changed, then the second text as the bar's cost.
fn bar_texts<H: StatusBoxHost + ?Sized>(
    h: &mut H,
    bar: BoxBar,
    value: [i32; 2],
    bonus: BoxText,
    max: i32,
    current: i32,
) {
    let value = BoxText::Pair(value[0], value[1]);
    if h.bar_line_differs(bar, BarLine::Value, value) {
        h.set_bar_line(bar, BarLine::Value, value);
        h.set_bar_value(bar, current);
    }
    if h.bar_line_differs(bar, BarLine::Bonus, bonus) {
        h.set_bar_line(bar, BarLine::Bonus, bonus);
        h.set_bar_range(bar, max);
        h.set_bar_value(bar, current);
    }
    h.set_cost(BoxControl::Bar(bar), bonus);
}

/// One attribute icon of a `fill` plan.
fn show_icon<H: StatusBoxHost + ?Sized>(h: &mut H, plan: &EeScreensHudIcon) {
    let icon = u32::try_from(plan.icon).ok();
    h.set_attribute_icon(plan.slot as usize, icon);
    let Some(icon) = icon else { return };
    let control = BoxControl::Icon(icon);
    h.set_face(icon, plan.rect_icon as u32, plan.bitmap as usize);
    h.set_improvement(control, plan.improvement);
    h.set_queued(control, 0);
    h.show(control, true);
    h.set_cost_label(icon, Some(icon));
}

/// The armor attributes' icons.
pub fn fill_armor_attributes<H: StatusBoxHost + ?Sized>(h: &mut H, world: &World) {
    let count = h.count(IconCount::All);
    h.set_count(IconCount::Armor, count);
    let view = h.view(false, world);
    let icons = hud::armor_icons(count as i32, view.upgrades_armor);
    for icon in &icons.icons {
        show_icon(h, icon);
    }
    h.set_count(IconCount::Armor, icons.next as u32);
    let armor = h.count(IconCount::Armor);
    h.set_count(IconCount::All, armor);
    if armor > ICONS {
        h.report_too_many(IconCount::Armor);
    }
}

fn hide_all<H: StatusBoxHost + ?Sized>(h: &mut H) {
    for bar in [BoxBar::HitPoints, BoxBar::Middle] {
        h.show(BoxControl::Bar(bar), false);
        h.set_queued(BoxControl::Bar(bar), 0);
    }
    for bar in [BoxBar::Third, BoxBar::Fourth] {
        if h.present(BoxControl::Bar(bar)) {
            h.show(BoxControl::Bar(bar), false);
            h.set_queued(BoxControl::Bar(bar), 0);
        }
    }
    h.show(BoxControl::Portrait, false);
    h.show(BoxControl::Name, false);
    if h.present(BoxControl::Civilization) {
        h.show(BoxControl::Civilization, false);
    }
    h.show(BoxControl::ArmorTitle, false);
    for i in 0..ICONS {
        h.show(BoxControl::Icon(i), false);
        h.show(BoxControl::Label(i), false);
    }
}

/// A new selection (`unit`: the box has a unit; without one the box is cleared).
pub fn fill<H: StatusBoxHost + ?Sized>(h: &mut H, unit: bool, world: &World) {
    h.set_count(IconCount::All, 0);
    h.set_resource_shown(false);
    hide_all(h);
    if unit {
        fill_unit(h, world);
    }
    if !h.in_cinematic(world) {
        for background in BACKGROUNDS {
            h.show_background(background, unit || background == Background::NoUnitInfo);
        }
        if !unit {
            h.clear_portrait(world);
        }
    }
}

fn fill_unit<H: StatusBoxHost + ?Sized>(h: &mut H, world: &World) {
    names(h, false, world);
    let view = h.view(true, world);
    let bars = hud::fill_bars(&view);
    if bars.hit_points {
        let bar = BoxBar::HitPoints;
        h.set_bar_face(bar, BarFace { cell: 24, color: None, max: view.max_hit_points, current: view.hit_points });
        h.set_improvement(BoxControl::Bar(bar), EEImprovementKind::kImprovementHitPoints);
        h.show(BoxControl::Bar(bar), true);
    }
    let icons = hud::fill_icons(&view);
    for icon in &icons.icons {
        show_icon(h, icon);
    }
    h.set_count(IconCount::All, icons.next as u32);
    h.set_attribute_icon(11, None);
    fill_armor_attributes(h, world);
    let count = h.count(IconCount::All);
    let icons = hud::transport_icon(count as i32, &view);
    show_icon(h, &icons.icons[0]);
    h.set_count(IconCount::All, icons.next as u32);
    h.show(BoxControl::Portrait, true);
    h.show_portrait(world);
    if bars.complex == Some(ComplexBar::FlightTime) {
        let bar = BoxBar::Middle;
        let face = BarFace { cell: 26, color: Some(BarColor::Green), max: bars.max, current: bars.current };
        fill_bar(h, bar, face, EEImprovementKind::kImprovementFlightTimeOrPower, true);
    } else if let Some(ComplexBar::Power(bar)) = bars.complex {
        let face = BarFace { cell: 42, color: Some(BarColor::Blue), max: bars.max, current: bars.current };
        fill_bar(h, bar, face, EEImprovementKind::kImprovementFlightTimeOrPower, true);
        h.set_help(bar, string_ids::IDS_IMPROVEMENT_GARRISON);
    }
    if bars.garrison {
        let color = Some(BarColor::Yellow);
        let face = BarFace { cell: 44, color, max: bars.garrison_max, current: bars.garrison_current };
        fill_bar(h, BoxBar::Middle, face, EEImprovementKind::kImprovementTransport, false);
        h.set_help(BoxBar::Middle, string_ids::IDS_IMPROVEMENT_GARRISON);
    }
    let count = h.count(IconCount::All);
    if count > ICONS {
        h.report_too_many(IconCount::All);
    }
    for i in count..5 {
        h.show(BoxControl::Icon(i), false);
        h.show(BoxControl::Label(i), false);
        h.set_cost_label(i, None);
    }
    refresh(h, world);
}

fn fill_bar<H: StatusBoxHost + ?Sized>(
    h: &mut H,
    bar: BoxBar,
    face: BarFace,
    improvement: EEImprovementKind,
    enabled: bool,
) {
    h.set_bar_face(bar, face);
    h.set_improvement(BoxControl::Bar(bar), improvement);
    h.show(BoxControl::Bar(bar), true);
    h.enable_bar(bar, enabled);
}

/// The status box's panels hidden, all but the plain stone.
pub fn hide_backgrounds<H: StatusBoxHost + ?Sized>(h: &mut H) {
    for background in BACKGROUNDS {
        h.show_background(background, background == Background::NoUnitInfo);
    }
}

/// The armor icons' "base+bonus".
pub fn update_armor_texts<H: StatusBoxHost + ?Sized>(h: &mut H, world: &World) {
    for (i, kind) in hud::ARMOR_KINDS.into_iter().enumerate() {
        let Some(icon) = h.attribute_icon(4 + i) else { continue };
        let ArmorValues { stat, class, stats_class } = h.armor(kind, world);
        let (base, bonus) = hud::armor_attribute(stat, class, stats_class);
        let (base, bonus) = hud::attribute_text(base, bonus);
        h.set_cost(BoxControl::Icon(icon), BoxText::Sum(base, bonus));
    }
}

/// The texts and bars of the same selection.
pub fn refresh<H: StatusBoxHost + ?Sized>(h: &mut H, world: &World) {
    names(h, true, world);
    update_armor_texts(h, world);
    let view = h.view(false, world);
    let plan = hud::refresh(&view);
    if plan.hit_points {
        let bonus = BoxText::Bonus(plan.hit_points_bonus);
        bar_texts(h, BoxBar::HitPoints, plan.hit_points_text, bonus, view.max_hit_points, view.hit_points);
    }
    for (slot, [base, bonus]) in [0, 1, 2, 3, 10].into_iter().zip(plan.attributes) {
        if let Some(icon) = h.attribute_icon(slot) {
            h.set_cost(BoxControl::Icon(icon), BoxText::Sum(base, bonus));
        }
    }
    h.update_portrait(world);
    if view.complex {
        if let Some(icon) = h.attribute_icon(12) {
            h.set_cost(BoxControl::Icon(icon), BoxText::Pair(plan.cargo[0], plan.cargo[1]));
        }
        if let Some(complex) = plan.complex {
            let bar = match complex {
                ComplexBar::FlightTime => BoxBar::Middle,
                ComplexBar::Power(bar) => bar,
            };
            bar_texts(h, bar, plan.bar_text, BoxText::Bonus(plan.bar_bonus), plan.bar_max, plan.bar_current);
        }
        if plan.garrison {
            let (max, current) = (plan.garrison_max, plan.garrison_current);
            bar_texts(h, BoxBar::Middle, plan.garrison_text, BoxText::Empty, max, current);
        }
    }
    if plan.resource {
        // the icon after the attributes'
        let icon = h.count(IconCount::All);
        let control = BoxControl::Icon(icon);
        if !h.resource_shown() {
            h.set_improvement(control, EEImprovementKind::kImprovementTransport);
            h.set_cost_label(icon, Some(icon));
            h.show(control, true);
            h.show(BoxControl::Label(icon), true);
            h.set_resource_shown(true);
        }
        if let Ok(cell) = usize::try_from(plan.resource_bitmap) {
            h.update_face(icon, cell);
        }
        let [amount, capacity] = plan.resource_text;
        let text = if plan.resource_pair { BoxText::Pair(amount, capacity) } else { BoxText::One(amount) };
        h.set_cost(control, text);
    } else if h.resource_shown() {
        let icon = h.count(IconCount::All);
        h.show(BoxControl::Icon(icon), false);
        h.show(BoxControl::Label(icon), false);
        h.set_resource_shown(false);
    }
}

/// Each shown improvement button's queued count.
pub fn update_queued_counts<H: StatusBoxHost + ?Sized>(h: &mut H, world: &World) {
    let kind = h.unit_type(world);
    let recount = |h: &mut H, control: BoxControl| {
        if h.shown(control) {
            let improvement = kind.zip(h.improvement(control));
            let count = improvement.map_or(0, |(kind, improvement)| h.count_queued(kind, improvement, world));
            h.set_queued(control, count);
        }
    };
    for bar in [BoxBar::HitPoints, BoxBar::Middle, BoxBar::Third, BoxBar::Fourth] {
        let control = BoxControl::Bar(bar);
        if matches!(bar, BoxBar::HitPoints | BoxBar::Middle) || h.present(control) {
            recount(h, control);
        }
    }
    for (which, first) in [(IconCount::All, 0), (IconCount::Armor, 5)] {
        let mut icon = first;
        while icon < h.count(which) {
            recount(h, BoxControl::Icon(icon));
            icon += 1;
        }
    }
}

/// One cell of the three unit improvement textures: its corners and size.
struct Cell {
    top_left: (f32, f32),
    bottom_right: (f32, f32),
    #[cfg(test)]
    size: (i32, i32),
}

const fn c(l: f32, t: f32, r: f32, b: f32, _w: i32, _h: i32) -> Cell {
    Cell {
        top_left: (l, t),
        bottom_right: (r, b),
        #[cfg(test)]
        size: (_w, _h),
    }
}

/// The original's `sIconCells` (0x564890): every cell's texture flag is set.
#[rustfmt::skip]
const CELLS: [Cell; 50] = [
    c(1.0, 1.0, 80.0, 80.0, 80, 80), c(0.0, 0.0, 79.0, 79.0, 80, 80),
    c(161.0, 1.0, 240.0, 80.0, 80, 80), c(160.0, 0.0, 239.0, 79.0, 80, 80),
    c(81.0, 1.0, 160.0, 80.0, 80, 80), c(80.0, 0.0, 159.0, 79.0, 80, 80),
    c(161.0, 161.0, 240.0, 240.0, 80, 80), c(160.0, 160.0, 239.0, 239.0, 80, 80),
    c(1.0, 81.0, 80.0, 160.0, 80, 80), c(0.0, 80.0, 79.0, 159.0, 80, 80),
    c(161.0, 81.0, 240.0, 160.0, 80, 80), c(160.0, 80.0, 239.0, 159.0, 80, 80),
    c(81.0, 81.0, 160.0, 160.0, 80, 80), c(80.0, 80.0, 159.0, 159.0, 80, 80),
    c(1.0, 161.0, 80.0, 240.0, 80, 80), c(0.0, 160.0, 79.0, 239.0, 80, 80),
    c(0.0, 40.0, 35.0, 57.0, 35, 17), c(35.0, 40.0, 70.0, 57.0, 35, 17),
    c(81.0, 161.0, 160.0, 240.0, 80, 80), c(80.0, 160.0, 159.0, 239.0, 80, 80),
    c(96.0, 0.0, 131.0, 17.0, 35, 17), c(131.0, 0.0, 166.0, 17.0, 35, 17),
    c(96.0, 0.0, 131.0, 17.0, 35, 17), c(131.0, 0.0, 166.0, 17.0, 35, 17),
    c(1.0, 81.0, 63.0, 143.0, 63, 63), c(0.0, 80.0, 62.0, 142.0, 63, 63),
    c(1.0, 144.0, 63.0, 206.0, 63, 63), c(0.0, 143.0, 62.0, 205.0, 63, 63),
    c(160.0, 1.0, 239.0, 80.0, 80, 80), c(160.0, 1.0, 239.0, 80.0, 80, 80),
    c(1.0, 80.0, 80.0, 159.0, 80, 80), c(1.0, 80.0, 80.0, 159.0, 80, 80),
    c(81.0, 1.0, 160.0, 80.0, 80, 80), c(81.0, 1.0, 160.0, 80.0, 80, 80),
    c(1.0, 1.0, 80.0, 80.0, 80, 80), c(1.0, 1.0, 80.0, 80.0, 80, 80),
    c(81.0, 80.0, 160.0, 159.0, 80, 80), c(81.0, 80.0, 160.0, 159.0, 80, 80),
    c(196.0, 143.0, 218.0, 160.0, 22, 17), c(196.0, 143.0, 218.0, 160.0, 22, 17),
    c(196.0, 41.0, 218.0, 58.0, 22, 17), c(196.0, 41.0, 218.0, 58.0, 22, 17),
    c(81.0, 1.0, 160.0, 81.0, 80, 80), c(80.0, 0.0, 159.0, 80.0, 80, 80),
    c(1.0, 1.0, 80.0, 81.0, 80, 80), c(0.0, 0.0, 79.0, 80.0, 80, 80),
    c(1.0, 1.0, 80.0, 81.0, 80, 80), c(0.0, 0.0, 79.0, 80.0, 80, 80),
    c(160.0, 80.0, 239.0, 159.0, 80, 80), c(160.0, 80.0, 239.0, 159.0, 80, 80),
];

/// The texture (1..3) of icon cell `i`.
pub fn cell_texture(i: usize) -> i64 {
    match i {
        24..=27 | 42..=47 => 2,
        28..=37 | 48 | 49 => 3,
        _ => 1,
    }
}

/// Texture stem and texel rectangle `[left, top, right, bottom]` of unit-improvement icon cell `i` (`0..50`).
pub fn icon_cell_spec(i: usize) -> Option<(&'static str, [i32; 4])> {
    let cell = CELLS.get(i)?;
    let tex = match cell_texture(i) {
        2 => "unit improvements_02",
        3 => "unit upgrades_03",
        _ => "unit improvements_01",
    };
    Some((
        tex,
        [cell.top_left.0 as i32, cell.top_left.1 as i32, cell.bottom_right.0 as i32, cell.bottom_right.1 as i32],
    ))
}
