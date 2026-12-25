//! Where the mods' buttons lie in the HUD, and the bar of the resources without the hidden ones.

use super::*;
use ee_mods::ui::hud::ButtonNow;
use ee_mods::ui::Picture;

const SIZES: [(f32, f32); 4] = [(800.0, 600.0), (1024.0, 768.0), (1920.0, 1080.0), (3440.0, 1440.0)];

fn button(line: Line, name: &str) -> LineButton {
    let picture = Picture { texture: "textures\\one_alert".to_string(), cut: [0, 0, 64, 64] };
    LineButton {
        name: name.to_string(),
        line,
        pictures: [picture.clone(), picture],
        help: 7,
        sound: String::new(),
        blink_rate: 500,
    }
}

fn with_buttons(line: Line, count: usize) -> Form11Db {
    let mut db = Form11Db::builtin();
    db.add_buttons(&(0..count).map(|n| button(line, &n.to_string())).collect::<Vec<_>>());
    db
}

fn pixels(db: &Form11Db, control: Control, size: (f32, f32)) -> [f32; 4] {
    db.controls.iter().find(|c| c.control == control).unwrap().layout_pixels(size)
}

#[test]
fn without_mods_nothing_is_added() {
    let db = with_buttons(Line::Alerts, 0);
    assert_eq!(db.controls, Form11Db::builtin().controls);
    assert!(db.controls.iter().all(|c| !matches!(c.control, Control::Mod(_))));
}

#[test]
fn the_buttons_of_a_line_stay_apart_and_in_reach() {
    for size in SIZES {
        for count in 1..=12 {
            let alerts = with_buttons(Line::Alerts, count);
            let mut right = pixels(&alerts, Control::CivBuilderAlert, size)[0];
            for at in 0..count {
                let place = pixels(&alerts, Control::Mod(at), size);
                assert!(place[2] <= right, "alert {at} of {count} at {size:?}: {place:?}, the one before at {right}");
                assert!(place[2] - place[0] >= 10.0 && place[0] > size.0 / 2.0, "{place:?} at {size:?}");
                right = place[0];
            }
            let bar = with_buttons(Line::TopBar, count);
            let mut left = pixels(&bar, Control::CivBuilder, size)[2];
            let title = pixels(&bar, Control::Title, size)[0];
            for at in 0..count {
                let place = pixels(&bar, Control::Mod(at), size);
                assert!(place[0] >= left, "button {at} of {count} at {size:?}: {place:?}, the one before at {left}");
                assert!(place[2] - place[0] >= 8.0 && place[2] <= title, "{place:?} at {size:?}");
                left = place[2];
            }
        }
    }
}

#[test]
fn a_few_buttons_have_the_distance_and_size_of_the_games_own() {
    let db = with_buttons(Line::Alerts, 4);
    let of = |control| db.controls.iter().find(|c| c.control == control).unwrap();
    let (last, other) = (of(Control::CivBuilderAlert), of(Control::BriefingAlert));
    let step = other.rect_frac[0] - last.rect_frac[0];
    for at in 0..4 {
        let made = of(Control::Mod(at));
        let left = last.rect_frac[0] - step * (at + 1) as f32;
        assert!((made.rect_frac[0] - left).abs() < 1e-5, "{:?}", made.rect_frac);
        assert_eq!((made.rect_frac[1], made.rect_frac[3]), (last.rect_frac[1], last.rect_frac[3]));
        assert_eq!((made.help_id, made.default_visible, made.group), (7, false, last.group));
        assert_eq!(made.normal.as_ref().unwrap().uv, [0, 0, 64, 64]);
    }
}

/// The bar as the game shows it.
fn full(db: &Form11Db) -> Snapshot {
    let shown = |id| db.backgrounds.iter().find(|b| b.id == id).map(|b| b.rect_frac);
    let ids = std::iter::once(Background::ResourceBar).chain(RESOURCE_CONTROLS.iter().map(|r| r.1));
    let backgrounds =
        ids.filter_map(|id| Some(LiveBackground { id, rect_frac: shown(id)?, across: None })).collect::<Vec<_>>();
    let controls = RESOURCE_CONTROLS.iter().filter_map(|&(control, _)| {
        let rect_frac = db.controls.iter().find(|c| c.control == control)?.rect_frac;
        Some(LiveControl { control, rect_frac, ..LiveControl::default() })
    });
    Snapshot { controls: controls.collect(), backgrounds, ..Snapshot::default() }
}

#[test]
fn the_bar_closes_up_over_hidden_resources() {
    let db = Form11Db::builtin();
    for size in SIZES {
        let whole = full(&db);
        assert_eq!((whole.controls.len(), whole.backgrounds.len()), (6, 7));
        let mut same = full(&db);
        same.hide_resources(&HudNow::default(), &db, size);
        assert_eq!((same.controls, same.backgrounds), (whole.controls.clone(), whole.backgrounds.clone()));

        for hidden in 1..64_u32 {
            let now = HudNow { hidden: std::array::from_fn(|at| hidden & 1 << at != 0), ..HudNow::default() };
            let mut left = full(&db);
            left.hide_resources(&now, &db, size);
            assert_eq!(left.controls.len(), 6 - hidden.count_ones() as usize);
            let lefts: Vec<f32> = left.controls.iter().map(|c| c.rect_frac[0]).collect();
            assert!(lefts.is_sorted(), "{lefts:?}");
            // what is left stands in the middle of the bar
            let bar = whole.backgrounds[0].rect_frac;
            if let Some(strip) = left.backgrounds.iter().find(|b| b.id == Background::ResourceBar) {
                let middle = |r: [f32; 4]| (r[0] + r[2]) / 2.0;
                assert!((middle(strip.rect_frac) - middle(bar)).abs() * size.0 <= 1.5, "{strip:?}");
                assert!(lefts.iter().all(|&l| l > strip.rect_frac[0] && l < strip.rect_frac[2]));
                assert!(strip.across.is_some());
            } else {
                assert_eq!(hidden, 63);
            }
            // and stone covers the rest from end to end
            let covers = |x: f32| left.backgrounds.iter().any(|b| b.rect_frac[0] <= x && b.rect_frac[2] >= x);
            let steps = size.0 as u32;
            let inside = (0..steps).map(|x| (x as f32 + 0.5) / size.0).filter(|&x| x > bar[0] && x < bar[2]);
            let gaps = inside.filter(|&x| !covers(x)).count();
            assert!(gaps <= 2, "{gaps} columns are bare at {size:?} with {hidden:b}");
        }
    }
}

/// A cinematic turns off the group of the standing controls (`hide_all_backgrounds`), and the mods' buttons with it.
#[test]
fn a_cinematic_hides_the_buttons_and_leaves_how_they_are() {
    use crate::hud::main_form::ControlGroup;
    use crate::iced_ui::hud_model::HudModel;

    let mut db = Form11Db::builtin();
    let buttons = [button(Line::Alerts, "Raid"), button(Line::TopBar, "Trade"), button(Line::Alerts, "Lowered")];
    db.add_buttons(&buttons);
    let buttons = [true, true, false].map(|shown| ButtonNow { shown, blinking: shown }).to_vec();
    let now = HudNow { buttons, ..HudNow::default() };
    let mut model = HudModel::default();
    let seen = |model: &HudModel| {
        let of = |at: usize| db.controls.iter().find(|c| c.control == Control::Mod(at)).unwrap();
        now.buttons.iter().enumerate().map(|(at, b)| model.button_visible(of(at), b.shown)).collect::<Vec<_>>()
    };
    assert_eq!(seen(&model), [true, true, false]);
    model.groups.insert(ControlGroup::Always as u32, false);
    assert_eq!(seen(&model), [false; 3]);
    model.groups.insert(ControlGroup::Always as u32, true);
    assert_eq!(seen(&model), [true, true, false]);
}
