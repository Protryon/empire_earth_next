//! Main game form keys, in the order the desktop form installs them.
//! An input host supplies physical keys and modifiers. The same events
//! also drive the buttons on the form.
use super::{Behavior, MainGameEvent as Event, QuickSave};
use ee_base::lle_enums::KeyCode as Key;

#[derive(Clone, Copy)]
pub(crate) struct Binding {
    pub key: Key,
    pub modifiers: [Option<Key>; 2],
    pub event: Event,
    pub release: bool,
    pub always: bool,
}

const fn press(key: Key, modifier: Option<Key>, event: Event) -> Binding {
    Binding { key, modifiers: [modifier, None], event, release: false, always: false }
}
pub(crate) const BEHAVIORS: &[Binding] = &[
    press(Key::S, Some(Key::Alt), Event::Behavior(Behavior::Scout)),
    press(Key::D, Some(Key::Alt), Event::Behavior(Behavior::StandGround)),
    press(Key::G, Some(Key::Alt), Event::Behavior(Behavior::Guard)),
    press(Key::A, Some(Key::Alt), Event::Behavior(Behavior::Aggressive)),
];
pub(crate) const HISTORY: &[Binding] = &[Binding { always: true, ..press(Key::Prior, None, Event::PreviousMessages) }];
pub(crate) const ORDERS: &[Binding] = &[
    press(Key::Delete, None, Event::Kill { all: false }),
    press(Key::Delete, Some(Key::Shift), Event::Kill { all: true }),
    // A Mac keyboard's delete key is Backspace.
    press(Key::Back, None, Event::Kill { all: false }),
    press(Key::Back, Some(Key::Shift), Event::Kill { all: true }),
    press(Key::Add, None, Event::Speed { faster: true }),
    press(Key::Subtract, None, Event::Speed { faster: false }),
    press(Key::Escape, None, Event::Escape),
    press(Key::Return, None, Event::Chat),
    press(Key::NumpadEnter, None, Event::Chat),
];
pub(crate) const FOLLOW: &[Binding] = &[press(Key::Period, None, Event::Follow)];
pub(crate) const FLARE: &[Binding] = &[press(Key::F, Some(Key::Alt), Event::Flare)];
pub(crate) const ATTACK: &[Binding] = &[
    Binding { modifiers: [Some(Key::Control), Some(Key::Alt)], ..press(Key::Z, None, Event::Attack { allies: false }) },
    Binding {
        modifiers: [Some(Key::Control), Some(Key::Shift)],
        ..press(Key::Z, None, Event::Attack { allies: true })
    },
];
pub(crate) const CAMERA: &[Binding] = &[
    press(Key::F1, None, Event::EnterEditor),
    press(Key::F2, None, Event::Perspective),
    press(Key::F3, None, Event::Pause),
];
pub(crate) const GAME: &[Binding] = &[
    press(Key::F4, None, Event::QuickSave),
    press(Key::F4, Some(Key::Shift), Event::QuickLoad(QuickSave::Last)),
    press(Key::F4, Some(Key::Control), Event::QuickLoad(QuickSave::Auto)),
    press(Key::F5, None, Event::ToggleHidden),
    Binding { release: true, ..press(Key::F10, None, Event::Options) },
    press(Key::F11, None, Event::ToggleClock),
];

pub(crate) fn lookup(code: &str, shift: bool, ctrl: bool, alt: bool) -> Option<Binding> {
    let key = match code {
        "KeyS" => Key::S,
        "KeyD" => Key::D,
        "KeyG" => Key::G,
        "KeyA" => Key::A,
        "KeyF" => Key::F,
        "KeyZ" => Key::Z,
        "PageUp" => Key::Prior,
        "Delete" => Key::Delete,
        "Backspace" => Key::Back,
        "NumpadAdd" => Key::Add,
        "NumpadSubtract" => Key::Subtract,
        "Escape" => Key::Escape,
        "Enter" => Key::Return,
        "NumpadEnter" => Key::NumpadEnter,
        "Period" => Key::Period,
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F10" => Key::F10,
        "F11" => Key::F11,
        _ => return None,
    };
    [BEHAVIORS, HISTORY, ORDERS, FOLLOW, FLARE, ATTACK, CAMERA, GAME].into_iter().flatten().find_map(|b| {
        let enabled = |k| b.modifiers.contains(&Some(k));
        (b.key == key
            && (b.always
                || (enabled(Key::Shift) == shift && enabled(Key::Control) == ctrl && enabled(Key::Alt) == alt)))
            .then_some(*b)
    })
}

#[test]
fn device_keys_choose_the_desktop_action() {
    let lookup = |code: &str, shift, ctrl, alt, released| {
        lookup(code, shift, ctrl, alt).filter(|b| b.release == released).map(|b| b.event)
    };
    for key in ["Delete", "Backspace"] {
        for all in [false, true] {
            assert_eq!(lookup(key, all, false, false, false), Some(Event::Kill { all }));
        }
    }
    assert_eq!(lookup("F4", false, true, false, false), Some(Event::QuickLoad(QuickSave::Auto)));
    assert_eq!(lookup("F10", false, false, false, false), None);
    assert_eq!(lookup("F10", false, false, false, true), Some(Event::Options));
    assert_eq!(lookup("PageUp", false, false, false, false), Some(Event::PreviousMessages));
    assert_eq!(lookup("KeyF", false, false, true, false), Some(Event::Flare));
    assert_eq!(lookup("KeyF", false, false, false, false), None);
}
