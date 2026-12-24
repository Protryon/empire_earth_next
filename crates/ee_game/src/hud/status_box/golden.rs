//! The status box against its recorded golden. The file holds the original's numbered operations; [`Replay`] turns
//! each typed call into them.

use super::*;
use ee_sim::game_ids::ResourceType;

/// The icons `mIcons[0..9]` are controls 0..8.
const CTL_ICON: i64 = 0;
/// The labels `mLabels[0..9]` are controls 9..17.
const CTL_LABEL: i64 = 9;
/// `mC84`: the hit points bar (control 0x1e).
const CTL_LEFT_BAR: i64 = 18;
/// `mC88`: the second bar (control 0x1f).
const CTL_MIDDLE_BAR: i64 = 19;
/// `mC8C`: the portrait.
const CTL_PORTRAIT: i64 = 20;
/// `mC90`: the unit's name.
const CTL_NAME: i64 = 21;
/// `mC94`: the civilization's name (absent in the scenario editor).
const CTL_CIV: i64 = 22;
/// `mC98`: the armor title.
const CTL_ARMOR_TITLE: i64 = 23;
/// `mCA8`: the third bar (control 0x33; absent in the scenario editor).
const CTL_THIRD_BAR: i64 = 24;
/// `mCAC`: the fourth bar (control 0x32; absent in the scenario editor).
const CTL_FOURTH_BAR: i64 = 25;

/// `mAttributeCount`.
const FIELD_COUNT: i64 = 0;
/// `mArmorAttributeCount`.
const FIELD_ARMOR_COUNT: i64 = 1;
/// `mIsResourceShown`.
const FIELD_RESOURCE_SHOWN: i64 = 2;
/// `attributes[i]` is field 16 + i.
const FIELD_ATTRIBUTES: i64 = 16;

/// The member a (`FIELD_*`).
const OP_GET: u32 = 1;
/// The member a = b.
const OP_SET: u32 = 2;
/// Whether control a is set.
const OP_PRESENT: u32 = 3;
/// Control a's `GetDisplayMode()`.
const OP_MODE: u32 = 4;
/// Control a's `SetDisplayMode(b)`.
const OP_SET_MODE: u32 = 5;
/// Button a's queued count b: `SetDirty(true)` when it changes, then `mNumQueued = b`.
const OP_QUEUED: u32 = 6;
/// Button a's `attribute`.
const OP_ATTRIBUTE: u32 = 7;
/// Button a's `attribute = b`.
const OP_SET_ATTRIBUTE: u32 = 8;
/// Button a's `mCostLabel` = control b (-1: NULL).
const OP_COST_LABEL: u32 = 9;
/// The held text = the unit's name with the gate's lock state (a = 0: `Fill`'s test of the stats' name, 1:
/// `Refresh`'s).
const OP_NAME: u32 = 10;
/// The held text = the unit's owner's civilization's name.
const OP_CIV: u32 = 11;
/// Label a's `SetText(held)`.
const OP_SET_TEXT: u32 = 12;
/// Whether label a's first line differs from the held text.
const OP_TEXT_DIFFERS: u32 = 13;
/// Bar a's `SetIconBitmap` with icon bitmap b.
const OP_BAR_ICON: u32 = 14;
/// Bar a's `mBar->SetRange(0, b)`.
const OP_BAR_RANGE: u32 = 15;
/// Bar a's `mBar->SetCurrentRangeValue(b)`.
const OP_BAR_VALUE: u32 = 16;
/// Control a's `SetDirty(true)`.
const OP_DIRTY: u32 = 17;
/// Bar a's `mBar->SetStatusBarColor` of the box's colour b (1 blue, 2 yellow, 3 green).
const OP_BAR_COLOR: u32 = 18;
/// Bar a's `mEnabled = b`.
const OP_BAR_ENABLED: u32 = 19;
/// Control a's `SetStringTableID(b)`.
const OP_STRING_ID: u32 = 20;
/// Icon bitmap a's `ComputeStretchedCoordsAndScale` over the icon rectangle of attribute b, on control c's screen.
const OP_STRETCH: u32 = 21;
/// Button a's normal (b = 0) or pressed (b = 1) bitmap = icon bitmap c.
const OP_SET_BITMAP: u32 = 22;
/// Whether button a's normal (b = 0) or pressed (b = 1) bitmap is icon bitmap c.
const OP_BITMAP_IS: u32 = 23;
/// The portrait's `SetUnit` (a = 1: the call's unit, 0: NULL).
const OP_PORTRAIT: u32 = 24;
/// The portrait's `Update()`.
const OP_PORTRAIT_UPDATE: u32 = 25;
/// The original's `ESVerify` at line a (367: the armor count, 708: the attribute count).
const OP_VERIFY: u32 = 26;
/// `gWorld.in_cinematic`.
const OP_IN_CINEMATIC: u32 = 27;
/// The main game form's background a made visible (b != 0) or hidden, when it has one.
const OP_BACKGROUND: u32 = 28;
/// The held text = format a (`FMT_*`) of b and c.
const OP_FORMAT: u32 = 29;
/// Whether bar a's value label b (0 the first, 1 the second) differs from the held text.
const OP_VALUE_DIFFERS: u32 = 30;
/// Bar a's value label b's `SetText(held)`.
const OP_SET_VALUE: u32 = 31;
/// Button a's `UpdateCost(held)`.
const OP_UPDATE_COST: u32 = 32;
/// Armor kind a of the unit's stats (b = 0, f32 bits), its class (1) or the stats' class (2).
const OP_ARMOR: u32 = 33;
/// The complex unit's class's `unit_type`.
const OP_UNIT_TYPE: u32 = 34;
/// The complex unit's player's `CountQueuedImprovements(a, b)`.
const OP_COUNT_QUEUED: u32 = 35;
/// `sIconBitmaps[a].mBitmap = new GEBitmap`.
const OP_NEW_BITMAP: u32 = 36;
/// `LoadIcons`' texture description (the pixel depth, the primary surface's width).
const OP_DESCRIPTION: u32 = 37;
/// Texture a (1..3) loaded with the description, its seven stage modes set.
const OP_LOAD_TEXTURE: u32 = 38;
/// `sIconBitmaps[a].rectangle` from the corners b and c (two f32s each, x low).
const OP_SET_RECT: u32 = 39;
/// Texture a's surface's width (high 32 bits) and height (low).
const OP_TEXTURE_SIZE: u32 = 40;
/// `sIconBitmaps[a & 0xff]`'s `SetTexture(texture a >> 8, gScreenIndex)` and `SetTextureCoordinates` of the top
/// left b and bottom right c (u low, v high).
const OP_BITMAP_TEXTURE: u32 = 41;
/// `sIconBitmaps[a]`'s `SetXYScale` (b: x low, y high).
const OP_BITMAP_SCALE: u32 = 42;
/// `sIconsLoaded = true`.
const OP_ICONS_LOADED: u32 = 43;

/// "%ld/%ld".
const FMT_PAIR: i64 = 0;
/// "+ %ld".
const FMT_BONUS: i64 = 1;
/// "%ld+%ld".
const FMT_SUM: i64 = 2;
/// "%ld".
const FMT_ONE: i64 = 3;
/// "".
const FMT_EMPTY: i64 = 4;

trait Numbered {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64;
    fn unit(&mut self) -> EeScreensHudUnit;
    /// The text the numbered operations share, and whether a cost took it.
    fn held(&mut self) -> &mut Option<BoxText>;

    fn a(&mut self, op: u32, a: i64) -> i64 {
        self.op(op, a, 0, 0)
    }
    fn ab(&mut self, op: u32, a: i64, b: i64) -> i64 {
        self.op(op, a, b, 0)
    }
    /// The text formatted, unless the last call on the bar left it there.
    fn hold(&mut self, text: BoxText) {
        if self.held().replace(text) == Some(text) {
            return;
        }
        let (format, a, b) = match text {
            BoxText::Pair(a, b) => (FMT_PAIR, a, b),
            BoxText::Bonus(a) => (FMT_BONUS, a, 0),
            BoxText::Sum(a, b) => (FMT_SUM, a, b),
            BoxText::One(a) => (FMT_ONE, a, 0),
            BoxText::Empty => (FMT_EMPTY, 0, 0),
        };
        self.op(OP_FORMAT, format, a.into(), b.into());
    }
    fn stretch(&mut self, icon: u32, sized_as: u32, cell: i64) {
        for cell in [cell, cell + 1] {
            self.op(OP_STRETCH, cell, number(BoxControl::Icon(sized_as)), number(BoxControl::Icon(icon)));
        }
    }
}

fn number(control: BoxControl) -> i64 {
    let index = |i: u32| i64::from(i as i32);
    match control {
        BoxControl::Icon(i) => CTL_ICON + index(i),
        BoxControl::Label(i) => CTL_LABEL + index(i),
        BoxControl::Bar(BoxBar::HitPoints) => CTL_LEFT_BAR,
        BoxControl::Bar(BoxBar::Middle) => CTL_MIDDLE_BAR,
        BoxControl::Bar(BoxBar::Third) => CTL_THIRD_BAR,
        BoxControl::Bar(BoxBar::Fourth) => CTL_FOURTH_BAR,
        BoxControl::Portrait => CTL_PORTRAIT,
        BoxControl::Name => CTL_NAME,
        BoxControl::Civilization => CTL_CIV,
        BoxControl::ArmorTitle => CTL_ARMOR_TITLE,
    }
}

fn field(which: IconCount) -> i64 {
    match which {
        IconCount::All => FIELD_COUNT,
        IconCount::Armor => FIELD_ARMOR_COUNT,
    }
}

fn line_number(line: BarLine) -> i64 {
    match line {
        BarLine::Value => 0,
        BarLine::Bonus => 1,
    }
}

impl<T: Numbered> StatusBoxHost for T {
    fn view(&mut self, _: bool, _: &World) -> EeScreensHudUnit {
        self.unit()
    }
    fn unit_name(&mut self, refresh: bool, _: &World) -> String {
        self.a(OP_NAME, refresh.into());
        String::new()
    }
    fn civilization_name(&mut self, _: &World) -> String {
        self.a(OP_CIV, 0);
        String::new()
    }
    fn armor(&mut self, kind: u32, _: &World) -> ArmorValues {
        ArmorValues {
            stat: f32::from_bits(self.ab(OP_ARMOR, kind.into(), 0) as u32),
            class: self.ab(OP_ARMOR, kind.into(), 1) as i32,
            stats_class: self.ab(OP_ARMOR, kind.into(), 2) as i32,
        }
    }
    fn unit_type(&mut self, _: &World) -> Option<ClassId> {
        Some(ClassId::new(self.a(OP_UNIT_TYPE, 0) as u16))
    }
    fn count_queued(&mut self, unit_type: ClassId, improvement: EEImprovementKind, _: &World) -> i64 {
        self.ab(OP_COUNT_QUEUED, unit_type.raw().into(), improvement as i64)
    }
    fn in_cinematic(&mut self, _: &World) -> bool {
        self.a(OP_IN_CINEMATIC, 0) != 0
    }

    fn count(&mut self, which: IconCount) -> u32 {
        self.a(OP_GET, field(which)) as u32
    }
    fn set_count(&mut self, which: IconCount, count: u32) {
        self.ab(OP_SET, field(which), (count as i32).into());
    }
    fn resource_shown(&mut self) -> bool {
        self.a(OP_GET, FIELD_RESOURCE_SHOWN) != 0
    }
    fn set_resource_shown(&mut self, shown: bool) {
        self.ab(OP_SET, FIELD_RESOURCE_SHOWN, shown.into());
    }
    fn attribute_icon(&mut self, slot: usize) -> Option<u32> {
        match self.a(OP_GET, FIELD_ATTRIBUTES + slot as i64) {
            -1 => None,
            icon => Some(icon as u32),
        }
    }
    fn set_attribute_icon(&mut self, slot: usize, icon: Option<u32>) {
        self.ab(OP_SET, FIELD_ATTRIBUTES + slot as i64, icon.map_or(-1, i64::from));
    }

    fn present(&mut self, control: BoxControl) -> bool {
        self.a(OP_PRESENT, number(control)) != 0
    }
    fn shown(&mut self, control: BoxControl) -> bool {
        self.a(OP_MODE, number(control)) != 0
    }
    fn show(&mut self, control: BoxControl, shown: bool) {
        self.ab(OP_SET_MODE, number(control), shown.into());
    }
    fn text_differs(&mut self, control: BoxControl, _: &str) -> bool {
        self.a(OP_TEXT_DIFFERS, number(control)) != 0
    }
    fn set_text(&mut self, control: BoxControl, _: &str) {
        self.a(OP_SET_TEXT, number(control));
    }
    fn improvement(&mut self, control: BoxControl) -> Option<EEImprovementKind> {
        EEImprovementKind::from_id(self.a(OP_ATTRIBUTE, number(control)) as u32)
    }
    fn set_improvement(&mut self, control: BoxControl, improvement: EEImprovementKind) {
        self.ab(OP_SET_ATTRIBUTE, number(control), improvement as i64);
    }
    fn set_queued(&mut self, control: BoxControl, count: i64) {
        self.ab(OP_QUEUED, number(control), count);
    }
    fn set_cost_label(&mut self, icon: u32, label: Option<u32>) {
        let label = label.map_or(-1, |label| number(BoxControl::Label(label)));
        self.ab(OP_COST_LABEL, number(BoxControl::Icon(icon)), label);
    }
    fn set_cost(&mut self, control: BoxControl, text: BoxText) {
        self.hold(text);
        self.a(OP_UPDATE_COST, number(control));
        *self.held() = None;
    }
    fn set_face(&mut self, icon: u32, sized_as: u32, cell: usize) {
        let cell = cell as i64;
        self.stretch(icon, sized_as, cell);
        for pressed in [0, 1] {
            self.op(OP_SET_BITMAP, number(BoxControl::Icon(icon)), pressed, cell + pressed);
        }
    }
    fn update_face(&mut self, icon: u32, cell: usize) {
        let (cell, control) = (cell as i64, number(BoxControl::Icon(icon)));
        self.stretch(icon, icon, cell);
        for pressed in [0, 1] {
            if self.op(OP_BITMAP_IS, control, pressed, cell + pressed) == 0 {
                self.op(OP_SET_BITMAP, control, pressed, cell + pressed);
            }
        }
    }
    fn set_help(&mut self, bar: BoxBar, string: u32) {
        self.ab(OP_STRING_ID, number(BoxControl::Bar(bar)), string.into());
    }

    fn set_bar_face(&mut self, bar: BoxBar, face: BarFace) {
        let control = number(BoxControl::Bar(bar));
        self.ab(OP_BAR_ICON, control, face.cell as i64);
        if let Some(color) = face.color {
            self.ab(OP_BAR_COLOR, control, color as i64);
        }
        self.set_bar_range(bar, face.max);
        self.set_bar_value(bar, face.current);
        if bar == BoxBar::HitPoints {
            self.a(OP_DIRTY, control);
        }
    }
    fn set_bar_range(&mut self, bar: BoxBar, max: i32) {
        self.ab(OP_BAR_RANGE, number(BoxControl::Bar(bar)), max.into());
    }
    fn set_bar_value(&mut self, bar: BoxBar, value: i32) {
        self.ab(OP_BAR_VALUE, number(BoxControl::Bar(bar)), value.into());
    }
    fn enable_bar(&mut self, bar: BoxBar, enabled: bool) {
        self.ab(OP_BAR_ENABLED, number(BoxControl::Bar(bar)), enabled.into());
    }
    fn bar_line_differs(&mut self, bar: BoxBar, line: BarLine, text: BoxText) -> bool {
        self.hold(text);
        self.ab(OP_VALUE_DIFFERS, number(BoxControl::Bar(bar)), line_number(line)) != 0
    }
    fn set_bar_line(&mut self, bar: BoxBar, line: BarLine, _: BoxText) {
        self.ab(OP_SET_VALUE, number(BoxControl::Bar(bar)), line_number(line));
    }

    fn show_portrait(&mut self, _: &World) {
        self.a(OP_PORTRAIT, 1);
    }
    fn update_portrait(&mut self, _: &World) {
        self.a(OP_PORTRAIT_UPDATE, 0);
    }
    fn clear_portrait(&mut self, _: &World) {
        self.a(OP_PORTRAIT, 0);
    }
    fn show_background(&mut self, id: u32, shown: bool) {
        self.ab(OP_BACKGROUND, id.into(), shown.into());
    }
    fn report_too_many(&mut self, which: IconCount) {
        let line = match which {
            IconCount::All => 708,
            IconCount::Armor => 367,
        };
        self.a(OP_VERIFY, line);
    }
}

/// The golden's host: each op's answer as the driver recorded it, the view's bytes for `unit`.
struct Replay<'a> {
    ops: std::vec::IntoIter<(u32, i64, i64, i64, i64)>,
    views: std::vec::IntoIter<EeScreensHudUnit>,
    line: &'a str,
    held: Option<BoxText>,
}

impl Numbered for Replay<'_> {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        let (o, ea, eb, ec, r) = self.ops.next().unwrap_or_else(|| panic!("extra op {op} {a} {b} {c}: {}", self.line));
        assert_eq!((o, ea, eb, ec), (op, a, b, c), "{}", self.line);
        r
    }
    fn unit(&mut self) -> EeScreensHudUnit {
        if let Some(o) = self.ops.next() {
            assert_eq!(o.0, 0, "view expected: {}", self.line);
        }
        self.views.next().expect("a view")
    }
    fn held(&mut self) -> &mut Option<BoxText> {
        &mut self.held
    }
}

/// The driver gave its buttons any of 16 improvements, but 13 is none and nothing sets it. An operation of the recording
/// that has it is read as one of the area effect: the box passes on what the button holds, whichever it is.
fn named_improvement(op: (u32, i64, i64, i64, i64)) -> (u32, i64, i64, i64, i64) {
    const NAMELESS: i64 = 13;
    let named = EEImprovementKind::kImprovementAreaEffect as i64;
    match op {
        (OP_ATTRIBUTE, a, b, c, NAMELESS) => (OP_ATTRIBUTE, a, b, c, named),
        (OP_COUNT_QUEUED, a, NAMELESS, c, r) => (OP_COUNT_QUEUED, a, named, c, r),
        op => op,
    }
}

/// Two f32s as one argument (`lo` in the low 32 bits).
fn pack(lo: f32, hi: f32) -> i64 {
    ((hi.to_bits() as u64) << 32 | lo.to_bits() as u64) as i64
}

/// `EEUIFMGStatusBox::LoadIcons`.
fn load_icons(h: &mut impl Numbered) {
    for i in 0..50 {
        h.a(OP_NEW_BITMAP, i);
    }
    h.a(OP_DESCRIPTION, 0);
    for t in 1..=3 {
        h.a(OP_LOAD_TEXTURE, t);
    }
    for (j, cell) in CELLS.iter().enumerate() {
        let (l, t) = cell.top_left;
        let (r, b) = cell.bottom_right;
        h.op(OP_SET_RECT, j as i64, pack(l, t), pack(r, b));
        let texture = cell_texture(j);
        let size = h.a(OP_TEXTURE_SIZE, texture);
        let width = (size >> 32) as i32 as f32;
        let height = size as i32 as f32;
        let top_left = pack(l / width, t / height);
        let bottom_right = pack(r / width, b / height);
        h.op(OP_BITMAP_TEXTURE, j as i64 | texture << 8, top_left, bottom_right);
        h.ab(OP_BITMAP_SCALE, j as i64, pack(cell.size.0 as f32 / width, cell.size.1 as f32 / height));
    }
    h.a(OP_ICONS_LOADED, 0);
}

fn decode_view(hex: &str) -> EeScreensHudUnit {
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    assert_eq!(bytes.len(), core::mem::size_of::<EeScreensHudUnit>());
    // The SC23 driver wrote little-endian fields plus C layout padding.
    // Decode only the fields and reject invalid bools before constructing
    // a Rust value. Padding bytes carry no information.
    use core::mem::offset_of;
    let word = |at: usize| -> [u8; 4] { bytes[at..at + 4].try_into().unwrap() };
    let flag = |at: usize| match bytes[at] {
        0 => false,
        1 => true,
        v => panic!("invalid HUD flag {v} at offset {at}"),
    };
    EeScreensHudUnit {
        category: ee_sim::unit_ids::EEUnitCategory::from_id(u32::from_le_bytes(word(offset_of!(
            EeScreensHudUnit,
            category
        ))))
        .unwrap(),
        unit_type: ClassId::new(u32::from_le_bytes(word(offset_of!(EeScreensHudUnit, unit_type))) as u16),
        class_hit_points: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_hit_points))),
        hit_points: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, hit_points))),
        max_hit_points: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, max_hit_points))),
        stats_class_hit_points: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_hit_points))),
        class_attack: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_attack))),
        stats_attack: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_attack))),
        stats_class_attack: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_attack))),
        class_range: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_range))),
        stats_range: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_range))),
        stats_class_range: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_range))),
        class_speed: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_speed))),
        stats_speed: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_speed))),
        stats_class_speed: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_speed))),
        class_area_effect: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_area_effect))),
        stats_area_effect: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_area_effect))),
        stats_class_area_effect: f32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_area_effect))),
        class_repair: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_repair))),
        stats_repair: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_repair))),
        stats_class_repair: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_repair))),
        upgrades_range: flag(offset_of!(EeScreensHudUnit, upgrades_range)),
        upgrades_area_effect: flag(offset_of!(EeScreensHudUnit, upgrades_area_effect)),
        upgrades_repair: flag(offset_of!(EeScreensHudUnit, upgrades_repair)),
        upgrades_armor: core::array::from_fn(|i| flag(offset_of!(EeScreensHudUnit, upgrades_armor) + i)),
        class_transport: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_transport))),
        class_flight_time: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_flight_time))),
        class_garrison: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, class_garrison))),
        friendly: flag(offset_of!(EeScreensHudUnit, friendly)),
        complex: flag(offset_of!(EeScreensHudUnit, complex)),
        complex_class_transport: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, complex_class_transport))),
        complex_class_garrison: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, complex_class_garrison))),
        cargo_room: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, cargo_room))),
        flight_time: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, flight_time))),
        stats_flight_time: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_flight_time))),
        stats_class_flight_time: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_flight_time))),
        power: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, power))),
        stats_power: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_power))),
        stats_class_power: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, stats_class_power))),
        garrison_count: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, garrison_count))),
        two_bars: flag(offset_of!(EeScreensHudUnit, two_bars)),
        resource_type: ResourceType::new(i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, resource_type)))),
        resource_amount: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, resource_amount))),
        carry_amount: i32::from_le_bytes(word(offset_of!(EeScreensHudUnit, carry_amount))),
        using_carbon: flag(offset_of!(EeScreensHudUnit, using_carbon)),
    }
}

#[test]
#[should_panic(expected = "invalid HUD flag")]
fn corrupt_bool_in_status_box_record_is_rejected() {
    let mut bytes = vec![0; core::mem::size_of::<EeScreensHudUnit>()];
    bytes[core::mem::offset_of!(EeScreensHudUnit, upgrades_armor) + 4] = 2;
    let hex = bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().concat();
    decode_view(&hex);
}

/// `golden_status_box.txt`: per case its calls (F fill, f fill without a unit, R refresh, Q queued counts, H
/// hide backgrounds, L load icons; e.g. "FR") and the host's ops `|op a b c answer` (a view: `|V hex`), from
/// the C++ golden driver (`build/sc23/box`) whose original side is the status box before hud.rs (efa5c5ad^).
#[test]
fn golden_status_box() {
    let world = &World::new();
    let text = include_str!("../golden_status_box.txt");
    let mut n = 0;
    for line in text.lines() {
        let mut parts = line.split('|');
        let call = parts.next().unwrap();
        let mut ops = vec![];
        let mut views = vec![];
        for p in parts {
            let f: Vec<&str> = p.split(' ').collect();
            if f[0] == "V" {
                views.push(decode_view(f[1]));
                ops.push((0, 0, 0, 0, 0));
            } else {
                let v: Vec<i64> = f.iter().map(|s| s.parse().unwrap()).collect();
                ops.push(named_improvement((v[0] as u32, v[1], v[2], v[3], v[4])));
            }
        }
        let mut h = Replay { ops: ops.into_iter(), views: views.into_iter(), line, held: None };
        for c in call.chars() {
            match c {
                'F' => fill(&mut h, true, world),
                'f' => fill(&mut h, false, world),
                'R' => refresh(&mut h, world),
                'Q' => update_queued_counts(&mut h, world),
                'H' => hide_backgrounds(&mut h),
                'L' => load_icons(&mut h),
                _ => panic!("call {c}"),
            }
        }
        assert!(h.ops.next().is_none(), "ops left: {line}");
        n += 1;
    }
    assert!(n >= 1200, "{n} cases");
}

#[derive(Default)]
struct Count(Vec<u32>, Option<BoxText>);

impl Numbered for Count {
    fn op(&mut self, op: u32, a: i64, _: i64, _: i64) -> i64 {
        self.0.push(op);
        match op {
            OP_TEXTURE_SIZE => 256 << 32 | 256,
            OP_GET if a >= FIELD_ATTRIBUTES => -1,
            _ => 0,
        }
    }
    fn unit(&mut self) -> EeScreensHudUnit {
        EeScreensHudUnit::default()
    }
    fn held(&mut self) -> &mut Option<BoxText> {
        &mut self.1
    }
}

#[test]
fn the_cells_textures_and_coordinates() {
    assert_eq!((0..50).filter(|&i| cell_texture(i) == 2).count(), 10);
    assert_eq!((0..50).filter(|&i| cell_texture(i) == 3).count(), 12);
    let mut h = Count::default();
    load_icons(&mut h);
    assert_eq!(h.0.iter().filter(|&&o| o == OP_NEW_BITMAP).count(), 50);
    assert_eq!(h.0.iter().filter(|&&o| o == OP_BITMAP_SCALE).count(), 50);
    assert_eq!(*h.0.last().unwrap(), OP_ICONS_LOADED);
    assert_eq!(pack(1.0, 2.0), (2.0f32.to_bits() as i64) << 32 | 1.0f32.to_bits() as i64);
}

#[test]
fn an_empty_fill_shows_only_the_last_panel() {
    let mut h = Count::default();
    fill(&mut h, false, &World::new());
    assert_eq!(h.0.iter().filter(|&&o| o == OP_BACKGROUND).count(), 5);
    assert_eq!(*h.0.last().unwrap(), OP_PORTRAIT);
    assert!(!h.0.contains(&OP_NAME));
}

#[test]
fn the_texts_of_the_labels() {
    for (text, want) in [
        (BoxText::Pair(3, 40), "3/40"),
        (BoxText::Bonus(2), "+ 2"),
        (BoxText::Sum(-1, 7), "-1+7"),
        (BoxText::One(12), "12"),
        (BoxText::Empty, ""),
    ] {
        assert_eq!(text.to_string(), want);
    }
}
