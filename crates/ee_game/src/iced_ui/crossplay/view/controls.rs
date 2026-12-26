//! Route game-window input through the same camera, selection and command
//! handlers used by the canvas. The Iced HUD gets first use of its panels.
use super::{Dialog, Input, Intent, Message, View};
use ee_iced::Overlay;
use ee_play::game::{Game, Modifiers};
use iced_core::{
    keyboard::{self, key::Named, Key},
    mouse, Event, Point, Rectangle,
};
use std::time::{Duration, Instant};

pub(super) struct Controls {
    pub focused: bool,
    pub hit: Vec<Rectangle>,
    arrows: [bool; 4],
    modifiers: keyboard::Modifiers,
    last_click: Option<(Point, Instant)>,
    pan: Option<Point>,
    panel: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            focused: true,
            hit: Vec::new(),
            arrows: [false; 4],
            modifiers: keyboard::Modifiers::empty(),
            last_click: None,
            pan: None,
            panel: false,
        }
    }
}

impl Controls {
    pub fn move_camera(&mut self, game: &mut Game, seconds: f32) {
        let [left, right, up, down] = self.arrows.map(u8::from).map(f32::from);
        if left != right || up != down {
            game.follow = None;
            game.camera.pan(&game.terrain, (right - left) * 700. * seconds, (down - up) * 700. * seconds);
        }
    }

    pub(super) fn mods(&self) -> Modifiers {
        Modifiers { shift: self.modifiers.shift(), ctrl: self.modifiers.control() }
    }

    fn point(&mut self, game: &mut Game, p: Point) {
        if let Some(last) = &mut self.pan {
            game.follow = None;
            game.camera.pan(&game.terrain, last.x - p.x, last.y - p.y);
            *last = p;
        }
        game.point([p.x, p.y]);
    }

    fn mouse(&mut self, game: &mut Game, point: Point, event: &mouse::Event) -> bool {
        let [x, y] = [point.x, point.y];
        let at = [x, y];
        use mouse::{Button, Event as M, ScrollDelta};
        if self.panel {
            if matches!(event, M::ButtonReleased(_)) {
                self.panel = false;
            }
            return true;
        }
        if game.drag.is_none() && self.pan.is_none() && crate::iced_ui::hud::is_point_in_rects(point, &self.hit) {
            self.panel = matches!(event, M::ButtonPressed(_));
            return true;
        }
        match event {
            M::WheelScrolled { delta } => {
                let steps = match delta {
                    ScrollDelta::Lines { y, .. } => *y,
                    ScrollDelta::Pixels { y, .. } => y / 48.,
                };
                if self.modifiers.shift() {
                    game.camera.turn(steps * 0.15);
                } else {
                    game.camera.wheel(&game.terrain, at, steps);
                }
            }
            M::ButtonPressed(Button::Left | Button::Right) => {
                let right = matches!(event, M::ButtonPressed(Button::Right));
                game.press(at, right, self.mods());
            }
            M::ButtonPressed(Button::Middle) => self.pan = Some(point),
            M::ButtonReleased(Button::Middle) => self.pan = None,
            M::ButtonReleased(Button::Left) => {
                let double = self.last_click.is_some_and(|(prev, time)| {
                    prev.distance(point) < 6. && time.elapsed() < Duration::from_millis(350)
                });
                self.last_click = Some((point, Instant::now()));
                game.release(at, self.mods(), double);
            }
            _ => {}
        }
        false
    }
}

fn arrow(key: &Key) -> Option<usize> {
    [Named::ArrowLeft, Named::ArrowRight, Named::ArrowUp, Named::ArrowDown].iter().position(|k| key == &Key::Named(*k))
}

fn command_key(key: &Key) -> Option<String> {
    Some(match key {
        Key::Named(Named::Tab) => "Tab".to_owned(),
        Key::Named(Named::F5) => "F5".to_owned(),
        Key::Named(Named::F11) => "F11".to_owned(),
        Key::Named(Named::Home) => "Home".to_owned(),
        Key::Named(Named::Space) => "Space".to_owned(),
        Key::Character(c) if c.len() == 1 => match c.as_bytes()[0] {
            b'0'..=b'9' => format!("Digit{c}"),
            b'a'..=b'z' | b'A'..=b'Z' => format!("Key{}", c.to_ascii_uppercase()),
            b',' => "Comma".to_owned(),
            b'.' => "Period".to_owned(),
            b';' => "Semicolon".to_owned(),
            b'\'' => "Quote".to_owned(),
            b'`' => "Backquote".to_owned(),
            b'\\' => "Backslash".to_owned(),
            b'/' => "Slash".to_owned(),
            _ => return None,
        },
        _ => return None,
    })
}

impl View {
    fn key(&mut self, key: &Key, repeat: bool) -> bool {
        if self.match_forms.active.is_some() && self.dialog.is_none() {
            if matches!(key, Key::Named(Named::Escape)) && !repeat {
                self.match_forms.cancel();
                return false;
            }
            return true;
        }
        if self.showing_summary {
            if matches!(key, Key::Named(Named::Escape | Named::Enter)) && !repeat {
                self.session.exit();
                return false;
            }
            return true;
        }
        if matches!(key, Key::Named(Named::Escape)) && !repeat {
            if self.dialog.is_some() {
                self.answer(false);
            } else if self.reading {
                self.reading = false;
            } else if self.composing {
                self.composing = false;
            } else if self.menu {
                self.menu = false;
            } else if let Some(game) = &mut self.game {
                if game.drag.is_some() || !game.intent.is_empty() {
                    game.cancel();
                } else if !self.hud.close_panel() {
                    self.intent(Intent::Menu);
                }
            }
            return false;
        }
        if self.dialog.is_some() {
            if matches!(key, Key::Named(Named::Enter)) && !repeat && !matches!(self.dialog, Some(Dialog::Loading)) {
                self.answer(true);
                return false;
            }
            return true;
        }
        if self.reading {
            return true;
        }
        if self.composing {
            if matches!(key, Key::Named(Named::Tab)) {
                let next = self.chat.recipient().cycled(self.controls.modifiers.shift());
                self.chat.update(crate::iced_ui::chat_input::Message::SelectRecipient(next));
                return false;
            }
            return true;
        }
        if let Key::Named(Named::F3) = key {
            if !repeat {
                self.send(Input::Pause(!self.paused));
            }
            return false;
        }
        if self.menu {
            return true;
        }
        if let Some(i) = arrow(key) {
            self.controls.arrows[i] = true;
        } else if !repeat {
            match key {
                Key::Named(Named::F10) => self.intent(Intent::Menu),
                Key::Named(Named::Delete) => self.intent(Intent::Disband),
                Key::Named(Named::Enter) => self.intent(Intent::Chat),
                _ => {
                    if let (Some(game), Some(code)) = (&mut self.game, command_key(key)) {
                        if !self.hud.shortcut(&code) {
                            game.key(&code, self.controls.mods(), self.controls.modifiers.alt());
                        }
                    }
                }
            }
        }
        false
    }

    pub(super) fn handle(
        &mut self,
        events: Vec<(Event, Option<Point>)>,
        pointer: Point,
        overlay: &mut Overlay<Message, super::ScreenId>,
    ) {
        for (event, at) in events {
            let point = at.unwrap_or(pointer);
            let offer = match &event {
                Event::Window(iced_core::window::Event::Unfocused) => {
                    self.controls = Controls { focused: false, ..Default::default() };
                    if let Some(game) = &mut self.game {
                        game.drag = None;
                    }
                    true
                }
                Event::Window(iced_core::window::Event::Focused) => {
                    self.controls.focused = true;
                    true
                }
                Event::Keyboard(keyboard::Event::ModifiersChanged(value)) => {
                    self.controls.modifiers = *value;
                    true
                }
                Event::Keyboard(keyboard::Event::KeyPressed { key, repeat, modifiers, .. }) => {
                    self.controls.modifiers = *modifiers;
                    self.key(key, *repeat)
                }
                Event::Keyboard(keyboard::Event::KeyReleased { key, modifiers, .. }) => {
                    self.controls.modifiers = *modifiers;
                    if let Some(i) = arrow(key) {
                        self.controls.arrows[i] = false;
                    }
                    true
                }
                Event::Mouse(e)
                    if !self.ended
                        && !self.menu
                        && !self.composing
                        && !self.reading
                        && self.match_forms.active.is_none()
                        && self.dialog.is_none() =>
                {
                    self.game.as_mut().is_some_and(|game| self.controls.mouse(game, point, e))
                }
                _ => true,
            };
            if offer {
                if at.is_some() {
                    overlay.push_at([event], point);
                } else {
                    overlay.push(event);
                }
            }
        }
        if !self.ended && self.dialog.is_none() && !self.composing && !self.reading && !self.menu {
            if let Some(game) = &mut self.game {
                self.controls.point(game, pointer);
            }
        }
    }
}
