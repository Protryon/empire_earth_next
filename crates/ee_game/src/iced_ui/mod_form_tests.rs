use super::*;
use ee_mods::ui::art::Art;
use ee_mods::ui::{Edge, Place};
use iced_core::Settings;
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

fn at([left, top, right, bottom]: [f32; 4]) -> Place {
    let [left, right, top, bottom] = [left, right, top, bottom].map(Edge::After);
    Place { left, right, top, bottom }
}

/// Eight columns of 8 pixels, each redder than the last, over a green lower half.
fn read(name: &str) -> Result<Rgba, String> {
    if name != "stripes" {
        return Err(format!("no texture {name}"));
    }
    let pixel = |x: u32, y: u32| if y < 32 { [(x / 8 * 32) as u8, 0, 0, 255] } else { [0, 255, 0, 255] };
    let pixels = (0..64).flat_map(|y| (0..64).flat_map(move |x| pixel(x, y))).collect();
    Ok(Rgba { width: 64, height: 64, pixels, scale: 1 })
}

fn control(name: &str, kind: ControlKind, place: [f32; 4]) -> Control {
    let font = Font { size: 14, scales: true, ..Font::default() };
    let shown = Control { name: name.into(), kind, place: at(place), shown: true, font, ..Control::default() };
    Control { color: [255; 3], border: 2.0, behind_opacity: 0.5, range: [0, 100, 40, 5], ..shown }
}

fn screen() -> ModForm {
    theme::load_test_fonts();
    let mut art = control("Art", ControlKind::Art, [400.0, 300.0, 500.0, 340.0]);
    art.art = Some(Art::default());
    let controls = vec![
        control("Title", ControlKind::Label, [400.0, 200.0, 600.0, 230.0]),
        control("Buy", ControlKind::Button { blinks: false, stretches: false }, [400.0, 240.0, 500.0, 270.0]),
        control("Fair", ControlKind::CheckBox, [520.0, 240.0, 620.0, 270.0]),
        control("Amount", ControlKind::Slider { upright: false }, [400.0, 280.0, 600.0, 296.0]),
        art,
        control("Name", ControlKind::EditBox { numbers: false }, [400.0, 350.0, 600.0, 380.0]),
    ];
    let place = at([380.0, 180.0, 640.0, 400.0]);
    let backgrounds = vec![Background {
        place,
        kind: BackgroundKind::Plain,
        opacity: 1.0,
        color: [0, 0, 90],
        ..Background::default()
    }];
    let form =
        Form { name: "Market".into(), place, designed: (1024.0, 768.0), groups: 1, help_delay: 0.0, backgrounds };
    let made: &'static Made = Box::leak(Box::new(Made { forms: vec![form], controls, ..Made::default() }));
    let skins =
        Skins { panel: theme::synthetic_panel_skin(), controls: theme::synthetic_control_skins(), texture: read };
    let mut form = ModForm::new(made, skins, vec![]);
    form.set_shown(vec![shown(made, |_, _| {})]);
    form.set_window(SIZE);
    form
}

fn shown(made: &Made, change: impl Fn(&str, &mut Now)) -> Shown {
    let now = |(at, c): (usize, &Control)| {
        let mut now = Now { shown: true, range: c.range, tint: [1.0; 3], saturation: 1.0, ..Now::default() };
        now.text = if c.kind.shows_text() { c.name.clone() } else { String::new() };
        change(&c.name, &mut now);
        (at, now)
    };
    Shown { form: 0, controls: made.controls.iter().enumerate().map(now).collect() }
}

fn simulator(form: &ModForm) -> Simulator<'_, Message, iced_core::Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, form.view::<Cpu>(SIZE))
}

/// The actions of a click there.
fn click(form: &mut ModForm, x: f32, y: f32) -> Vec<Action> {
    let mut ui = simulator(form);
    ui.point_at(Point::new(x, y));
    ui.simulate(ee_iced::events::click_at(Point::new(x, y)));
    let messages: Vec<Message> = ui.into_messages().collect();
    messages.into_iter().flat_map(|m| form.update(m)).collect()
}

/// The form as it is drawn: 4 bytes a pixel.
fn picture(form: &ModForm) -> Vec<u8> {
    use iced_core::renderer::{Headless, Style};
    let mut r = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let cache = iced_test::runtime::user_interface::Cache::default();
    let mut ui = iced_test::runtime::UserInterface::build(form.view::<Cpu>(SIZE), SIZE, cache, &mut r);
    let style = Style { text_color: Color::WHITE };
    ui.draw(&mut r, &iced_core::Theme::Dark, &style, iced_core::mouse::Cursor::Unavailable);
    r.screenshot(Size::new(SIZE.width as u32, SIZE.height as u32), 1.0, Color::BLACK)
}

#[test]
fn a_click_tells_the_control_what_happened() {
    let mut form = screen();
    let of = |form: &mut ModForm, x, y| {
        click(form, x, y).into_iter().filter(|a| !matches!(a, Action::Did(_, Did::Over | Did::Out))).collect::<Vec<_>>()
    };
    assert_eq!(of(&mut form, 450.0, 255.0), [Action::Did(1, Did::Press), Action::Did(1, Did::Click((450.0, 255.0)))]);
    let slid = of(&mut form, 599.0, 288.0);
    assert!(slid.contains(&Action::Did(3, Did::Slide(100))), "{slid:?}");
    assert_eq!(of(&mut form, 700.0, 255.0), []);
}

#[test]
fn a_typed_text_stays_until_the_scripts_have_it() {
    let mut form = screen();
    let made = form.made;
    let edits = |form: &mut ModForm, text: &str| form.update(Message::Edit(5, text.into()));
    assert_eq!(edits(&mut form, "Ur"), [Action::Did(5, Did::Edit("Ur".into()))]);
    assert_eq!(edits(&mut form, "Uruk").len(), 1);
    let name = |form: &ModForm| form.now(5).unwrap().text.clone();
    let heard = |text: &'static str| {
        move |name: &str, now: &mut Now| {
            if name == "Name" {
                now.text = text.into();
            }
        }
    };
    form.set_shown(vec![shown(made, heard("Ur"))]);
    assert_eq!(name(&form), "Uruk");
    form.set_shown(vec![shown(made, heard("Uruk"))]);
    form.set_shown(vec![shown(made, heard("Babylon"))]);
    assert_eq!(name(&form), "Babylon");
}

#[test]
fn an_art_shows_the_right_end_of_what_is_filled() {
    let mut form = screen();
    let made = form.made;
    let layer = |cut: [f32; 4], x: f32, fill: f32| Layer {
        shape: Shape::Texture { texture: "stripes".into(), cut },
        name: String::new(),
        part: String::new(),
        at: [x, 0.0],
        size: Some([32.0, 20.0]),
        color: [1.0; 3],
        opacity: 1.0,
        saturation: 1.0,
        fill,
        round: false,
    };
    form.set_shown(vec![shown(made, |name, now| {
        if name == "Art" {
            // the second is mirrored
            now.layers = vec![layer([0.0, 0.0, 64.0, 32.0], 0.0, 0.5), layer([64.0, 0.0, 0.0, 32.0], 40.0, 1.0)];
            now.tint = [0.5, 1.0, 1.0];
        }
    })]);
    let drawn = picture(&form);
    let red = |x: usize| drawn[(310 * SIZE.width as usize + x) * 4];
    // the last column ends at the half that shows, at half its red
    assert!((100..=125).contains(&red(413)), "{}", red(413));
    assert!(red(420) < 20, "{}", red(420));
    assert!(red(441) > 90 && red(470) < 20, "{} {}", red(441), red(470));
}

#[test]
fn a_form_covers_its_part_of_the_window() {
    let form = screen();
    let [area] = areas(form.made, &form.shown, 2048.0, 768.0)[..] else { panic!("one form is open") };
    assert_eq!(area, [380.0 / 2048.0, 180.0 / 768.0, 640.0 / 2048.0, 400.0 / 768.0]);
}
