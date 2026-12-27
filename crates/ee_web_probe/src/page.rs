//! A canvas-hosted game pass followed by the desktop game's iced overlay.
mod upload;

use self::upload::{Picture, Uploader};
use crate::download;
use ee_iced::{Backdrop, Element, Layer, Overlay, ProbeWrap, Target};
use ee_play::stream::{Entry, Stream};
use iced_core::{mouse, Color, Event, Font, Point};
use iced_widget::{button, column, container, image, row, text};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{AbortController, HtmlCanvasElement};

// Keep the pass, shader and command recording identical to desktop. Only
// the vertex producer is a fixture, avoiding the world and simulation types.
#[allow(dead_code)]
#[path = "../../ee_render/src/renderer/commands.rs"]
mod commands;
#[path = "../../ee_render/src/renderer/quad.rs"]
mod quad;
#[allow(dead_code)]
#[path = "../../ee_render/src/renderer/targets.rs"]
mod targets;

const SIZE: (u32, u32) = (720, 288);

mod frame {
    pub struct FrameDesc;
    impl FrameDesc {
        // A colored backing plate around the streamed image.
        pub fn quad_vertices(&self) -> Vec<[f32; 6]> {
            [(30., 30.), (258., 30.), (258., 258.), (30., 30.), (258., 258.), (30., 258.)]
                .map(|(x, y)| [x / 360. - 1., 1. - y / 144., 0.36, 0.8, 0.67, 1.])
                .to_vec()
        }
    }
}

#[wasm_bindgen]
pub struct Probe {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    pass: quad::QuadPass,
    uploader: Uploader,
    overlay: Overlay<bool>,
    pointer: Point,
    stream: Rc<RefCell<Stream<Picture>>>,
    decode: js_sys::Function,
    entry: Rc<Entry>,
    root: String,
    abort: Option<AbortController>,
    drawn: &'static str,
    dirty: bool,
}

#[wasm_bindgen]
pub async fn start(
    canvas: HtmlCanvasElement,
    font: Vec<u8>,
    root: String,
    manifest: String,
    opt_in: bool,
    decode: js_sys::Function,
) -> Result<Probe, JsValue> {
    std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
    let entry: Entry = serde_json::from_str(&manifest).map_err(|e| e.to_string())?;
    let size = (canvas.width(), canvas.height());
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::BROWSER_WEBGPU,
        ..Default::default()
    });
    let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| e.to_string())?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })
        .await
        .map_err(|e| e.to_string())?;
    let (device, queue) =
        adapter.request_device(&wgpu::DeviceDescriptor::default()).await.map_err(|e| e.to_string())?;
    let config = surface.get_default_config(&adapter, size.0, size.1).ok_or("no WebGPU surface format")?;
    surface.configure(&device, &config);
    iced_graphics::text::font_system()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .load_font(std::borrow::Cow::Owned(font));
    Ok(Probe {
        adapter,
        uploader: Uploader::new(&device, &queue, config.format),
        device,
        queue,
        surface,
        config,
        pass: quad::QuadPass::default(),
        overlay: Overlay::new(Font::with_name("Liberation Sans"), 16.),
        pointer: Point::new(-1., -1.),
        stream: Rc::new(RefCell::new(Stream::new(opt_in, entry.upscale.is_some()))),
        decode,
        entry: Rc::new(entry),
        root,
        abort: None,
        drawn: "",
        dirty: true,
    })
}

fn controls(stream: &Stream<Picture>) -> Layer<'static, bool> {
    let active = stream.enabled();
    let variant = |high, title: &'static str| {
        let control = button(text(title).center().width(124.))
            .padding([10, 6])
            .style(if high == active { button::success } else { button::secondary })
            .on_press(high);
        ProbeWrap::new(if high { "4x" } else { "original" }, title, control)
    };
    let picture: Element<'static, bool> = if let Some(handle) = stream.current().and_then(Picture::handle) {
        image(handle).width(224.).height(224.).into()
    } else {
        container(text("")).width(224.).height(224.).into()
    };
    let status = match stream.status() {
        "loading" => "Fetching original…",
        "upgrading" => "Fetching 4×  ·  Original stays visible",
        "original-only" => "Original only  ·  No 4× variant",
        "fallback" => "Original kept  ·  Upgrade failed",
        "failed" => "Original unavailable  ·  Select to retry",
        "4x" => "4× in use",
        _ => "Original in use",
    };
    let dimensions = stream.current().map_or_else(String::new, |p| format!("{} × {} px", p.width, p.height));
    let details = column![
        text("Texture resolution").size(28),
        text(dimensions).color(Color::from_rgb8(171, 189, 197)),
        row![variant(false, "Original"), variant(true, "4×")].spacing(10),
        text(status).size(15).color(Color::from_rgb8(133, 225, 196)),
    ]
    .spacing(18);
    let element =
        container(row![picture, details].spacing(36).align_y(iced_core::Alignment::Center)).padding(32).into();
    Layer { key: 1, initial_focus: None, element }
}

impl Probe {
    fn pump(&mut self) -> Result<(), JsValue> {
        let Some(ticket) = self.stream.borrow_mut().request() else { return Ok(()) };
        let controller = AbortController::new()?;
        let signal = controller.signal();
        self.abort = Some(controller);
        let (stream, root, entry) = (Rc::clone(&self.stream), self.root.clone(), Rc::clone(&self.entry));
        let decode = self.decode.clone();
        let uploader = self.uploader.clone();
        spawn_local(async move {
            let result = async {
                let pixels = download::fetch(&root, &entry, ticket.tier, signal.clone(), decode).await?;
                uploader.upload(pixels, &signal).await
            }
            .await;
            stream.borrow_mut().complete(ticket, result.ok());
        });
        Ok(())
    }
}

#[wasm_bindgen]
impl Probe {
    pub fn pointer(&mut self, x: f32, y: f32, kind: u8) {
        self.pointer = Point::new(x, y);
        let event = match kind {
            1 => mouse::Event::ButtonPressed(mouse::Button::Left),
            2 => mouse::Event::ButtonReleased(mouse::Button::Left),
            _ => mouse::Event::CursorMoved { position: self.pointer },
        };
        self.overlay.push_at([Event::Mouse(event)], self.pointer);
        self.dirty = true;
    }

    pub fn button_center(&self, high: bool) -> Vec<f32> {
        let key = if high { "4x" } else { "original" };
        self.overlay
            .probed()
            .iter()
            .find(|p| p.key == key)
            .map(|p| {
                let center = p.bounds.center();
                vec![center.x, center.y]
            })
            .unwrap_or_default()
    }

    pub fn enabled(&self) -> bool {
        self.stream.borrow().enabled()
    }

    pub fn pixels(&self) -> Vec<u32> {
        self.stream.borrow().current().map(|p| vec![p.width, p.height]).unwrap_or_default()
    }

    pub fn writes(&self) -> u32 {
        self.stream.borrow().current().map_or(0, |p| p.writes)
    }

    pub fn status(&self) -> String {
        self.drawn.into()
    }

    pub fn draw(&mut self, width: u32, height: u32) -> Result<bool, JsValue> {
        self.pump()?;
        if (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.dirty = true;
        }
        let mut stream = self.stream.borrow_mut();
        if !self.dirty && stream.status() == self.drawn {
            return Ok(false);
        }
        let output = self.surface.get_current_texture().map_err(|e| e.to_string())?;
        let view = output.texture.create_view(&Default::default());
        let commands = commands::FrameCommands::default();
        let targets = targets::FrameTargets {
            device: &self.device,
            queue: &self.queue,
            color: &view,
            color_format: self.config.format,
            depth: None,
            physical: (width, height),
            logical: SIZE,
            commands: &commands,
        };
        targets.clear_frame(wgpu::Color { r: 0.074, g: 0.12, b: 0.15, a: 1. });
        assert_eq!(self.pass.draw(&frame::FrameDesc, &targets), 1);
        if let Some(picture) = stream.current() {
            self.uploader.draw(picture, &targets);
        }
        targets.submit();
        let target = Target {
            adapter: &self.adapter,
            device: &self.device,
            queue: &self.queue,
            view: &view,
            format: self.config.format,
            physical: (width, height),
            logical: SIZE,
        };
        self.overlay.sync_preload(1, stream.current().and_then(Picture::handle));
        let actions =
            self.overlay.frame(&target, self.pointer, Backdrop::Keep, None, &mut iced_core::clipboard::Null, |_| {
                vec![controls(&stream)]
            });
        output.present();
        self.drawn = stream.status();
        self.dirty = !actions.is_empty();
        for choice in actions {
            if stream.select(choice) {
                if let Some(controller) = self.abort.take() {
                    controller.abort();
                }
            }
        }
        Ok(true)
    }
}
