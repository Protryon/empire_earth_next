//! Hosts the game on one browser canvas. JavaScript only owns browser events,
//! the static shell, and the asynchronous message channels.
use crate::{
    assets::Assets,
    game::{Game, Modifiers},
    gpu::Gpu,
    scene,
    textures::Textures,
};
use ee_web_api::Response;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct Client {
    game: Game,
    gpu: Gpu,
    textures: Textures,
}

#[wasm_bindgen]
pub async fn start(
    canvas: HtmlCanvasElement,
    catalog: String,
    root: String,
    decode: js_sys::Function,
    high: bool,
    gl: bool,
) -> Result<Client, JsValue> {
    std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
    let assets: Assets = serde_json::from_str(&catalog).map_err(|e| e.to_string())?;
    let gpu = Gpu::new(canvas, gl).await?;
    Ok(Client { game: Game::new(assets), gpu, textures: Textures::new(decode, high, root) })
}

#[wasm_bindgen]
impl Client {
    pub fn receive(&mut self, reply: &str, models: &[u8]) -> Result<(), JsValue> {
        let state: Response = serde_json::from_str(reply).map_err(|e| {
            serde_json::from_str::<serde_json::Value>(reply)
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_owned))
                .unwrap_or_else(|| e.to_string())
        })?;
        self.game.receive(state, models)?;
        Ok(())
    }

    pub fn save_view(&self) -> String {
        self.game.save_view()
    }
    pub fn restore_view(&mut self, saved: &str) -> bool {
        self.game.restore_view(saved)
    }
    pub fn request(&mut self, ticks: u8) -> String {
        serde_json::to_string(&self.game.request(ticks)).unwrap()
    }
    pub fn has_orders(&self) -> bool {
        !self.game.orders.is_empty()
    }
    pub fn has_intent(&self) -> bool {
        self.game.drag.is_some() || !self.game.intent.is_empty()
    }
    pub fn backend(&self) -> String {
        self.gpu.backend.to_string()
    }
    pub fn stats(&self) -> Vec<u32> {
        self.textures.stats().into()
    }
    pub fn hud(&self) -> String {
        self.game.hud(&self.textures.root)
    }
    pub fn notice(&mut self) -> String {
        std::mem::take(&mut self.game.notice)
    }
    pub fn sound(&mut self) -> String {
        std::mem::take(&mut self.game.sound)
    }
    pub fn minimap(&self) -> Vec<u8> {
        self.game.minimap()
    }
    pub fn viewport(&self) -> Vec<f32> {
        self.game.viewport()
    }
    pub fn high(&mut self, enabled: bool) {
        self.textures.select(enabled);
        self.game.dirty = true;
    }

    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        self.game.camera.size = [width.max(1) as f32, height.max(1) as f32];
        self.gpu.resize((width as f32 * scale) as u32, (height as f32 * scale) as u32);
        self.game.dirty = true;
    }

    pub fn point(&mut self, x: f32, y: f32) {
        self.game.point([x, y])
    }
    pub fn press(&mut self, x: f32, y: f32, right: bool, shift: bool, ctrl: bool) {
        self.game.press([x, y], right, Modifiers { shift, ctrl })
    }
    pub fn release(&mut self, x: f32, y: f32, shift: bool, ctrl: bool, double: bool) {
        self.game.release([x, y], Modifiers { shift, ctrl }, double)
    }
    pub fn action(&mut self, key: &str, value: u32, shift: bool, ctrl: bool) {
        self.game.action(key, value, Modifiers { shift, ctrl })
    }
    pub fn key(&mut self, code: &str, shift: bool, ctrl: bool, alt: bool) -> bool {
        self.game.key(code, Modifiers { shift, ctrl }, alt)
    }
    pub fn pan(&mut self, x: f32, y: f32) {
        self.game.follow = None;
        self.game.camera.pan(&self.game.terrain, x, y);
        self.game.dirty = true;
    }
    pub fn zoom(&mut self, x: f32, y: f32, steps: f32) {
        self.game.camera.wheel(&self.game.terrain, [x, y], steps);
        self.game.dirty = true;
    }
    pub fn rotate(&mut self, radians: f32) {
        self.game.camera.turn(radians);
        self.game.dirty = true;
    }
    pub fn mini(&mut self, x: f32, y: f32, order: bool, shift: bool) {
        let p = self.game.from_mini([x, y]);
        if order {
            self.game.context(p, None, Modifiers { shift, ctrl: false })
        } else {
            self.game.follow = None;
            self.game.camera.jump(&self.game.terrain, p);
            self.game.dirty = true;
        }
    }

    pub fn draw(&mut self, seconds: f32) -> Result<bool, JsValue> {
        if self.game.terrain.side == 0 {
            return Ok(false);
        }
        if let Some(ping) = &mut self.game.ping {
            self.game.dirty = true;
            ping.remaining -= seconds;
            if ping.remaining <= 0. {
                self.game.ping = None
            }
        }
        self.game.dirty |= self.textures.upload(&self.gpu);
        if !self.game.dirty {
            return Ok(false);
        }
        let list = scene::build(&self.game);
        self.textures.prioritize(&self.game.assets, &list);
        let rendered = self.gpu.draw(&list, |key| self.textures.get(key))?;
        self.game.dirty = !rendered;
        Ok(rendered)
    }
}
