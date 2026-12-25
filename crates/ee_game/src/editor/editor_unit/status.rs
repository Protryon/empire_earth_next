//! Status panel shared by the editor renderer and the script adapter. The editor shows
//! the first two bars of the game status box and has no civilization line.
use crate::hud::status_box::{BoxBar, BoxControl};
use crate::iced_ui::hud::{Control, PortraitFace, StatusBarDetail};
use crate::iced_ui::hud_model::HudModel;

pub const SLOTS: u32 = 23;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnitStatus {
    pub shown: bool,
    pub name: String,
    pub portrait: PortraitFace,
    pub bars: [Option<StatusBarDetail>; 2],
    pub rows: [Option<Stat>; 9],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stat {
    pub icon: Option<usize>,
    pub value: String,
}

impl UnitStatus {
    pub(crate) fn read(model: &HudModel) -> Self {
        Self {
            shown: model.box_shown(BoxControl::Portrait),
            name: model.label(Control::UNIT_NAME).unwrap_or_default().into(),
            portrait: model.portrait.face,
            bars: [BoxBar::HitPoints, BoxBar::Middle]
                .map(BoxControl::Bar)
                .map(|bar| model.box_shown(bar).then(|| model.bar(Control::Box(bar))).flatten()),
            rows: std::array::from_fn(|i| {
                let icon = BoxControl::Icon(i as u32);
                model.box_shown(icon).then(|| Stat {
                    icon: model.attr_icons(Control::Box(icon)).0,
                    value: model.label(Control::Box(BoxControl::Label(i as u32))).unwrap_or_default().into(),
                })
            }),
        }
    }

    /// Left and top of a stat row plus its label width. The armor caption heads the second column.
    pub fn row_rect(row: usize) -> [usize; 3] {
        if row < 5 {
            [62, 634 + row * 20, 57]
        } else {
            [156, 654 + (row - 5) * 20, 48]
        }
    }
}

#[test]
fn the_editor_status_panel_keeps_the_two_bars_and_the_fixed_order_of_rows() {
    use crate::hud::status_box::{BoxBar, BoxControl};
    use crate::iced_ui::hud_model::{BarWrite, BoxWrite};
    let mut model = HudModel::default();
    let mut write = |slot, op| model.write_box(slot, op);
    write(BoxControl::Portrait, BoxWrite::Visible(true));
    write(BoxControl::Bar(BoxBar::HitPoints), BoxWrite::Visible(true));
    write(BoxControl::Bar(BoxBar::HitPoints), BoxWrite::Bar(BarWrite::Range(100)));
    write(BoxControl::Bar(BoxBar::HitPoints), BoxWrite::Bar(BarWrite::Value(37)));
    write(BoxControl::Bar(BoxBar::Middle), BoxWrite::Bar(BarWrite::Value(13)));
    write(BoxControl::Bar(BoxBar::Third), BoxWrite::Visible(true));
    write(BoxControl::Icon(5), BoxWrite::Visible(true));
    write(BoxControl::Icon(5), BoxWrite::Icon { pressed: false, cell: 42 });
    write(BoxControl::Icon(5), BoxWrite::CostLabel(Some(5)));
    write(BoxControl::Icon(5), BoxWrite::Cost("10+2".into()));
    model.set_label(Control::UNIT_NAME, "Citizen".into());
    let status = UnitStatus::read(&model);
    assert!(status.shown);
    assert_eq!(status.name, "Citizen");
    assert_eq!(status.bars[0].as_ref().unwrap().cur, 37);
    assert!(status.bars[1].is_none());
    assert_eq!(status.rows[5], Some(Stat { icon: Some(42), value: "10+2".into() }));
    assert_eq!(UnitStatus::row_rect(5), [156, 654, 48]);
    assert_eq!(UnitStatus::row_rect(8), [156, 714, 48]);
}
