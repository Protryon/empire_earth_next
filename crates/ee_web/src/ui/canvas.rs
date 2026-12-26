//! Present the same Iced layers on WebGPU or the desktop software test renderer.
mod surface;
use crate::gpu::Graphics;
use ee_base::plat_ui::event::{self as input, KeyEvent, Modifiers};
use ee_game::iced_ui::ScreenId;
use ee_iced::iced_renderer::Renderer;
use ee_iced::{overlay::Session, Layer};
use iced_core::{mouse, Color, Event, Font, Pixels, Point, Rectangle, Size};
use iced_graphics::Viewport;
use surface::Surface;
use tiny_skia::{Mask, Pixmap};
use wasm_bindgen::{Clamped, JsValue};
use web_sys::{CanvasRenderingContext2d, ImageData};

pub(super) struct Canvas {
    pub session: Session<ScreenId>,
    pub position: Point,
    pub shift: bool,
    pub size: Size,
    pub dirty: bool,
    physical: Size<u32>,
    renderer: Renderer,
    surface: Option<Surface>,
    target: CanvasRenderingContext2d,
    pixels: Pixmap,
    overlay: Option<Pixmap>,
    mask: Mask,
}

impl Canvas {
    pub fn graphics(&self) -> Option<&Graphics> {
        self.surface.as_ref().map(|s| &s.graphics)
    }

    pub fn new(target: CanvasRenderingContext2d, graphics: Option<&Graphics>) -> Self {
        let (surface, renderer) = match graphics.and_then(Surface::new) {
            Some((s, r)) => (Some(s), Renderer::Primary(r)),
            None => (None, Renderer::Secondary(iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0)))),
        };
        Self {
            session: Session::default(),
            shift: false,
            position: Point::new(-1., -1.),
            size: Size::new(1., 1.),
            physical: Size::new(1, 1),
            renderer,
            surface,
            target,
            pixels: Pixmap::new(1, 1).unwrap(),
            overlay: None,
            mask: Mask::new(1, 1).unwrap(),
            dirty: true,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32, logical: Size) -> Result<(), JsValue> {
        if width == 0 || height == 0 {
            return Err("Invalid screen size".into());
        }
        self.size = logical;
        self.physical = Size::new(width, height);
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
        let (w, h) = (self.physical.width, self.physical.height);
        let viewport = Viewport::with_physical_size(self.physical, h as f32 / self.size.height);
        let frame = self.surface.as_mut().and_then(|s| s.frame(w, h));
        let all = Rectangle::with_size(self.size);
        let pixels = &mut self.pixels;
        let mask = &mut self.mask;
        let overlay = &mut self.overlay;
        if frame.is_none() {
            if self.surface.take().is_some() {
                self.renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0)));
            }
            if (pixels.width(), pixels.height()) != (w, h) {
                *overlay = None;
                *pixels = Pixmap::new(w, h).ok_or("Invalid screen size")?;
                *mask = Mask::new(w, h).ok_or("Invalid screen size")?;
            }
            if layers.len() > 1 && overlay.is_none() {
                *overlay = Some(Pixmap::new(w, h).ok_or("Invalid overlay size")?);
            }
        }
        let messages = self.session.run(
            &mut self.renderer,
            self.size,
            self.position,
            layers,
            &mut iced_core::clipboard::Null,
            |renderer, index| {
                let renderer = match renderer {
                    Renderer::Primary(r) => {
                        let (_, view, format) = frame.as_ref().expect("current surface");
                        r.present((index == 0).then_some(Color::TRANSPARENT), *format, view, &viewport);
                        return;
                    }
                    Renderer::Secondary(r) => r,
                };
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
        let stride = w as usize * 4;
        let mut present = |src: u32, y: u32, height: u32| -> Result<(), JsValue> {
            if height == 0 {
                return Ok(());
            }
            if let Some(s) = &self.surface {
                let (src, y, w, h) = (src as f64, y as f64, w as f64, height as f64);
                self.target.clear_rect(0., y, w, h);
                return self.target.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                    &s.canvas, 0., src, w, h, 0., y, w, h,
                );
            }
            let rows = &mut pixels.data_mut()[src as usize * stride..(src + height) as usize * stride];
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
            present(0, 0, top)?;
            present(h - bottom, actual - bottom, bottom)?;
        } else {
            present(0, 0, h)?;
        }
        if let Some((frame, _, _)) = frame {
            frame.present();
        }
        Ok(messages)
    }
}
