//! The bar of the selected units' icons.

use super::*;

/// One unit slot in [`HudUnitIconBar`].
#[derive(Clone, Debug)]
pub struct UnitIconSlot {
    pub icon: Option<image::Handle>,
    pub health: f32,
    pub marked: bool,
    /// Drawn at the icon's top left, as a button's count.
    pub number: Option<String>,
}

/// Click event emitted when a slot in [`HudUnitIconBar`] is clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitIconClick {
    pub slot: usize,
    pub right_button: bool,
    pub shift: bool,
    pub ctrl: bool,
}

#[derive(Default)]
struct HudUnitIconBarState {
    pressed_button: Option<mouse::Button>,
    modifiers: keyboard::Modifiers,
}

/// Selected-units icon strip (`EEUICUnitIconBar`, control 222): unit portrait icons with top HP bars and bevel frames.
pub struct HudUnitIconBar<'a, M> {
    pub(super) slots: Vec<UnitIconSlot>,
    frame: Option<image::Handle>,
    pub(super) icon_size: (f32, f32),
    spacing: f32,
    number_font: (iced_core::Font, f32, Option<f32>),
    pub(super) width: Length,
    pub(super) height: Length,
    pub(super) on_click: Option<Box<dyn Fn(UnitIconClick) -> M + 'a>>,
    on_shift_release: Option<Box<dyn Fn() -> M + 'a>>,
}

impl<'a, M> HudUnitIconBar<'a, M> {
    pub fn new(slots: Vec<UnitIconSlot>, frame: Option<image::Handle>, icon_size: (f32, f32), spacing: f32) -> Self {
        Self {
            slots,
            frame,
            icon_size,
            spacing: spacing.clamp(0.05, 1.0),
            number_font: (iced_core::Font::DEFAULT, 12.0, None),
            width: Length::Fill,
            height: Length::Fill,
            on_click: None,
            on_shift_release: None,
        }
    }

    pub fn on_click(mut self, handler: impl Fn(UnitIconClick) -> M + 'a) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    pub fn on_shift_release(mut self, handler: impl Fn() -> M + 'a) -> Self {
        self.on_shift_release = Some(Box::new(handler));
        self
    }

    /// The font and the size of the cards' numbers, and how far their shadow lies.
    pub fn number_font(mut self, font: iced_core::Font, size: f32, shadow: Option<f32>) -> Self {
        self.number_font = (font, size, shadow);
        self
    }

    fn slot_at(&self, bounds: Rectangle, pos: Point) -> Option<usize> {
        if self.slots.is_empty() || bounds.width <= 0.0 || bounds.height <= 0.0 || !bounds.contains(pos) {
            return None;
        }
        let icon_h = if self.icon_size.1 > 1.0 { self.icon_size.1 } else { bounds.height };
        let icon_w = if self.icon_size.0 > 1.0 { self.icon_size.0 } else { icon_h };
        let step = icon_w * self.spacing + 1.0;
        if step <= 0.0 {
            return None;
        }
        let idx = ((pos.x - bounds.x) / step).floor() as isize;
        (idx >= 0 && (idx as usize) < self.slots.len()).then_some(idx as usize)
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for HudUnitIconBar<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<HudUnitIconBarState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(HudUnitIconBarState::default())
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        let mut tag = ProbeTag { key: "hud_unit_icon_bar", label: String::new() };
        operation.custom(None, layout.bounds(), &mut tag);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<HudUnitIconBarState>();
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) = event {
            if state.modifiers.shift() && !mods.shift() {
                if let Some(release) = &self.on_shift_release {
                    shell.publish(release());
                }
            }
            state.modifiers = *mods;
        }
        let bounds = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(btn @ (mouse::Button::Left | mouse::Button::Right)))
                if self.on_click.is_some() && cursor.is_over(bounds) =>
            {
                state.pressed_button = Some(*btn);
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(btn @ (mouse::Button::Left | mouse::Button::Right)))
                if state.pressed_button == Some(*btn) =>
            {
                state.pressed_button = None;
                if let Some(pos) = cursor.position_over(bounds) {
                    if let Some(slot) = self.slot_at(bounds, pos) {
                        if let Some(on_click) = &self.on_click {
                            shell.publish(on_click(UnitIconClick {
                                slot,
                                right_button: *btn == mouse::Button::Right,
                                shift: state.modifiers.shift(),
                                ctrl: state.modifiers.control(),
                            }));
                        }
                    }
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &R,
    ) -> mouse::Interaction {
        if let Some(pos) = cursor.position_over(layout.bounds()) {
            if self.on_click.is_some() && self.slot_at(layout.bounds(), pos).is_some() {
                return mouse::Interaction::Pointer;
            }
        }
        mouse::Interaction::None
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };
        if self.slots.is_empty() || bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let icon_h = if self.icon_size.1 > 1.0 { self.icon_size.1 } else { bounds.height };
        let icon_w = if self.icon_size.0 > 1.0 { self.icon_size.0 } else { icon_h };
        let step = icon_w * self.spacing + 1.0;
        let draw_h = (bounds.height - 1.0).max(1.0);
        let offset = draw_h * 0.1;
        let black_h = (draw_h * 0.18 + offset).round();
        let bar_top = (bounds.y + draw_h * 0.09).ceil();
        let bar_bottom = (bounds.y + draw_h * 0.09 + offset).ceil().max(bar_top + 1.0);
        let bar_h = bar_bottom - bar_top;
        let icon_y = (bounds.y + black_h).round();
        let icon_draw_h = (icon_h - black_h + 1.0).max(1.0);
        let draw_w = icon_w + 1.0;

        // Pass 1: unit icons (`EEButtonObject` point-sampled, inclusive `+1.0` bitmap span).
        for (i, slot) in self.slots.iter().enumerate() {
            let x = (bounds.x + i as f32 * step).round();
            if x >= bounds.x + bounds.width {
                break;
            }
            if let Some(handle) = &slot.icon {
                let rect = Rectangle { x, y: icon_y, width: draw_w, height: icon_draw_h };
                let picture = image::Image::new(handle.clone()).filter_method(image::FilterMethod::Nearest).snap(true);
                renderer.draw_image(picture, rect, clip);
            }
        }

        // Pass 2: crisp pixel-snapped black/red/green HP bar strips on top of each icon.
        renderer.with_layer(clip, |renderer| {
            for (i, slot) in self.slots.iter().enumerate() {
                let x = (bounds.x + i as f32 * step).round();
                if x >= bounds.x + bounds.width {
                    break;
                }
                let hp = slot.health.clamp(0.0, 1.0);
                let black_rect = Rectangle { x, y: bounds.y, width: draw_w, height: black_h };
                renderer.fill_quad(
                    renderer::Quad { bounds: black_rect, ..renderer::Quad::default() },
                    Background::Color(Color::BLACK),
                );
                let bar_left = (x + icon_w * 0.1).round();
                let bar_right = (x + icon_w * 0.9).round() + 1.0;
                let bar_total = (bar_right - bar_left).max(0.0);
                let green_w = (bar_total * hp).round();
                let red_w = (bar_total - green_w).max(0.0);
                if red_w > 0.5 {
                    let red_rect = Rectangle { x: bar_left + green_w, y: bar_top, width: red_w, height: bar_h };
                    renderer.fill_quad(
                        renderer::Quad { bounds: red_rect, ..renderer::Quad::default() },
                        Background::Color(Color::from_rgb8(255, 0, 0)),
                    );
                }
                if green_w > 0.5 {
                    let green_rect = Rectangle { x: bar_left, y: bar_top, width: green_w, height: bar_h };
                    renderer.fill_quad(
                        renderer::Quad { bounds: green_rect, ..renderer::Quad::default() },
                        Background::Color(Color::from_rgb8(0, 255, 0)),
                    );
                }
            }
        });

        // Pass 3: bevel frame overlay + optional red selection outline.
        renderer.with_layer(clip, |renderer| {
            for (i, slot) in self.slots.iter().enumerate() {
                let x = (bounds.x + i as f32 * step).round();
                if x >= bounds.x + bounds.width {
                    break;
                }
                let frame_rect = Rectangle { x, y: bounds.y, width: draw_w, height: icon_h + 1.0 };
                if let Some(frame) = &self.frame {
                    let picture =
                        image::Image::new(frame.clone()).filter_method(image::FilterMethod::Linear).snap(true);
                    renderer.draw_image(picture, frame_rect, clip);
                }
                if slot.marked {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: frame_rect,
                            border: Border { color: Color::from_rgb8(255, 0, 0), width: 1.0, radius: 0.0.into() },
                            ..renderer::Quad::default()
                        },
                        Background::Color(Color::TRANSPARENT),
                    );
                }
            }
        });

        // Pass 4: the cards' numbers, each within the part of its card that the next one leaves.
        if self.slots.iter().all(|slot| slot.number.is_none()) {
            return;
        }
        let (font, size, shadow) = self.number_font;
        renderer.with_layer(clip, |renderer| {
            for (i, slot) in self.slots.iter().enumerate() {
                let Some(number) = &slot.number else { continue };
                let x = (bounds.x + i as f32 * step).round();
                let width = if i + 1 < self.slots.len() { step.min(icon_w) } else { icon_w };
                let Some(clip) = clip.intersection(&Rectangle { x, width, ..bounds }) else { break };
                let text = iced_core::Text {
                    content: number.clone(),
                    // (at its left, on one line however narrow the icon is)
                    bounds: Size::new(f32::INFINITY, bounds.height),
                    size: Pixels(size),
                    line_height: text::LineHeight::default(),
                    font,
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                };
                let pos = Point::new(x + 3.0, bounds.y + 1.0);
                if let Some(shadow) = shadow {
                    renderer.fill_text(text.clone(), Point::new(pos.x + shadow, pos.y + shadow), Color::BLACK, clip);
                }
                renderer.fill_text(text, pos, Color::WHITE, clip);
            }
        });
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<HudUnitIconBar<'a, M>> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: HudUnitIconBar<'a, M>) -> Self {
        Element::new(w)
    }
}
