//! The platform's input events (`ee_base::plat_ui::event`'s `PLAT_EVENT_*`, SDL's underneath) as iced events.
//!
//! Positions are not taken from the platform: the cursor is the game's own pointer, which the frame passes to
//! [`crate::Overlay::frame`] in the game's pixels (so it is exactly where the pointer is drawn, and the fixture's
//! pointer commands move it too). Keys and text are not converted yet: no iced screen takes the keyboard so far.

use iced_core::mouse;
use iced_core::Event;

/// `PLAT_EVENT_MOUSE_DOWN`, `_UP`, `_WHEEL` (ee_base/src/plat_ui/event.rs).
pub const PLAT_EVENT_MOUSE_DOWN: u32 = 14;
pub const PLAT_EVENT_MOUSE_UP: u32 = 15;
pub const PLAT_EVENT_MOUSE_WHEEL: u32 = 16;

/// The platform's mouse button (SDL's: 1 left, 2 middle, 3 right, 4 and 5 the side buttons).
fn button(platform: u32) -> mouse::Button {
    match platform {
        1 => mouse::Button::Left,
        2 => mouse::Button::Middle,
        3 => mouse::Button::Right,
        4 => mouse::Button::Back,
        5 => mouse::Button::Forward,
        other => mouse::Button::Other(other as u16),
    }
}

/// A platform mouse event (`event_type`, its button and wheel) as iced's; `None` for every other event.
pub fn mouse_event(event_type: u32, platform_button: u32, wheel: f32) -> Option<Event> {
    let event = match event_type {
        PLAT_EVENT_MOUSE_DOWN => mouse::Event::ButtonPressed(button(platform_button)),
        PLAT_EVENT_MOUSE_UP => mouse::Event::ButtonReleased(button(platform_button)),
        PLAT_EVENT_MOUSE_WHEEL => mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: wheel } },
        _ => return None,
    };
    Some(Event::Mouse(event))
}

/// A left click at `position` (the fixture's `iclick`): the cursor moves there, presses and releases.
pub fn click_at(position: iced_core::Point) -> [Event; 3] {
    [
        Event::Mouse(mouse::Event::CursorMoved { position }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_the_wheel_convert() {
        assert_eq!(mouse_event(14, 1, 0.0), Some(Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))));
        assert_eq!(mouse_event(15, 3, 0.0), Some(Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right))));
        assert_eq!(
            mouse_event(16, 0, -1.0),
            Some(Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 } }))
        );
        assert_eq!(mouse_event(13, 0, 0.0), None);
    }
}
