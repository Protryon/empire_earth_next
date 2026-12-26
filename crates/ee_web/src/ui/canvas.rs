//! Present the game's Iced layers through the renderer used by its desktop
//! pixel tests. This also works before a GPU is requested, and on WebGL 2.
use ee_base::plat_ui::event::{self as input, KeyEvent, Modifiers};
use ee_game::iced_ui::ScreenId;
use ee_iced::{overlay::Session, Layer};
use iced_core::{mouse, Color, Event, Font, Pixels, Point, Rectangle, Size};
use iced_graphics::Viewport;
use iced_tiny_skia::Renderer;
use tiny_skia::{Mask, Pixmap};
use wasm_bindgen::{Clamped, JsValue};
use web_sys::{CanvasRenderingContext2d, ImageData};

pub(super) struct Canvas {
    pub session: Session<ScreenId>,
    pub position: Point,
    pub shift: bool,
    pub size: Size,
    pub dirty: bool,
    renderer: Renderer,
    target: CanvasRenderingContext2d,
    pixels: Pixmap,
    overlay: Option<Pixmap>,
    mask: Mask,
}

impl Canvas {
    pub fn new(target: CanvasRenderingContext2d) -> Self {
        Self {
            session: Session::default(),
            shift: false,
            position: Point::new(-1., -1.),
            size: Size::new(1., 1.),
            renderer: Renderer::new(Font::DEFAULT, Pixels(16.0)),
            target,
            pixels: Pixmap::new(1, 1).unwrap(),
            overlay: None,
            mask: Mask::new(1, 1).unwrap(),
            dirty: true,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32, logical: Size) -> Result<(), JsValue> {
        self.size = logical;
        if self.pixels.width() != width || self.pixels.height() != height {
            self.overlay = None;
            self.pixels = Pixmap::new(width, height).ok_or("Invalid screen size")?;
            self.mask = Mask::new(width, height).ok_or("Invalid screen size")?;
        }
        self.dirty = true;
        Ok(())
    }

    pub fn mouse(&mut self, position: Point, button: i8, down: bool) {
        self.position = position;
        let button = match button {
            0 => mouse::Button::Left,
            1 => mouse::Button::Middle,
            2 => mouse::Button::Right,
            _ => return,
        };
        let event = if down { mouse::Event::ButtonPressed(button) } else { mouse::Event::ButtonReleased(button) };
        self.session.push_at([Event::Mouse(event)], position);
    }

    pub fn modifiers(&mut self, flags: u8) -> Modifiers {
        self.shift = flags & Modifiers::SHIFT.bits() != 0;
        let mut modifiers = Modifiers::empty();
        for flag in [Modifiers::SHIFT, Modifiers::CONTROL, Modifiers::ALT, Modifiers::GUI] {
            if flags & flag.bits() != 0 {
                modifiers.insert(flag);
            }
        }
        self.session
            .push(Event::Keyboard(iced_core::keyboard::Event::ModifiersChanged(ee_iced::events::modifiers(modifiers))));
        modifiers
    }

    pub fn key(&mut self, virtual_key: u32, text: &str, flags: u8, down: bool, repeat: bool) {
        let modifiers = self.modifiers(flags);
        let key = KeyEvent { scan_code: 0, virtual_key, repeat, modifiers };
        let event = if down { input::Event::KeyDown(key) } else { input::Event::KeyUp(key) };
        if let Some(event) = ee_iced::events::to_iced(&event) {
            self.session.push(event);
        }
        if down && !text.is_empty() {
            self.session.push(Event::InputMethod(iced_core::input_method::Event::Commit(text.into())));
        }
    }

    pub fn needs_draw(&self) -> bool {
        self.dirty || !self.session.static_layers_stand(self.position)
    }

    pub fn draw<M>(&mut self, layers: Vec<Layer<'_, M, Renderer, ScreenId>>) -> Result<Vec<M>, JsValue> {
        self.draw_to(layers, None)
    }

    pub fn draw_to<M>(
        &mut self,
        layers: Vec<Layer<'_, M, Renderer, ScreenId>>,
        hud_height: Option<u32>,
    ) -> Result<Vec<M>, JsValue> {
        self.dirty = false;
        let (w, h) = (self.pixels.width(), self.pixels.height());
        let viewport = Viewport::with_physical_size(Size::new(w, h), h as f32 / self.size.height);
        let all = Rectangle::with_size(self.size);
        let pixels = &mut self.pixels;
        let mask = &mut self.mask;
        let overlay = &mut self.overlay;
        if layers.len() > 1 && overlay.is_none() {
            *overlay = Some(Pixmap::new(w, h).ok_or("Invalid overlay size")?);
        }
        let messages = self.session.run(
            &mut self.renderer,
            self.size,
            self.position,
            layers,
            &mut iced_core::clipboard::Null,
            |renderer, index| {
                if index == 0 {
                    renderer.draw(&mut pixels.as_mut(), mask, &viewport, &[all], Color::TRANSPARENT);
                } else if let Some(layer) = overlay.as_mut() {
                    renderer.draw(&mut layer.as_mut(), mask, &viewport, &[all], Color::TRANSPARENT);
                    pixels.draw_pixmap(
                        0,
                        0,
                        layer.as_ref(),
                        &Default::default(),
                        tiny_skia::Transform::identity(),
                        None,
                    );
                }
            },
        );
        // Form 11 only draws in the top and bottom bands. The map between
        // them stays transparent. Anchor each band to its edge on phones so
        // that tall screens don't stretch the minimap and status controls.
        let present = |rows: &mut [u8], y: u32| -> Result<(), JsValue> {
            if rows.is_empty() {
                return Ok(());
            }
            // Iced's software buffer is premultiplied BGRA. ImageData uses straight RGBA.
            for px in rows.as_chunks_mut::<4>().0 {
                if px[3] == 0 {
                    continue;
                }
                px.swap(0, 2);
                let a = px[3];
                if a != 255 {
                    for c in &mut px[..3] {
                        *c = ((u16::from(*c) * 255 + u16::from(a) / 2) / u16::from(a)).min(255) as u8;
                    }
                }
            }
            let image = ImageData::new_with_u8_clamped_array(Clamped(rows), w)?;
            self.target.put_image_data(&image, 0., y as f64)
        };
        if let Some(actual) = hud_height {
            let top = h * 3 / 10;
            let bottom = h / 2;
            let stride = w as usize * 4;
            present(&mut pixels.data_mut()[..top as usize * stride], 0)?;
            present(&mut pixels.data_mut()[(h - bottom) as usize * stride..], actual - bottom)?;
        } else {
            present(pixels.data_mut(), 0)?;
        }
        Ok(messages)
    }
}
