//! Hosts the game on one browser canvas. JavaScript only owns browser events,
//! the static shell, and the asynchronous message channels.
use crate::{
    assets::Assets,
    game::{Game, Modifiers},
    gpu::Gpu,
    scene,
    textures::Textures,
};
use ee_match_api::Response;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct Client {
    pub(crate) game: Game,
    gpu: Gpu,
    textures: Textures,
}

#[wasm_bindgen]
pub async fn start(
    canvas: HtmlCanvasElement,
    catalog: String,
    root: String,
    decode: js_sys::Function,
    display: &crate::gpu::Display,
) -> Result<Client, JsValue> {
    std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
    let assets: Assets = serde_json::from_str(&catalog).map_err(|e| e.to_string())?;
    let gpu = Gpu::new(canvas, display).await?;
    Ok(Client { game: Game::new(assets), gpu, textures: Textures::new(decode, root) })
}

#[wasm_bindgen]
impl Client {
    pub fn receive(&mut self, reply: &str, models: &[u8]) -> Result<bool, JsValue> {
        let state: Response = serde_json::from_str(reply).map_err(|e| {
            serde_json::from_str::<serde_json::Value>(reply)
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_owned))
                .unwrap_or_else(|| e.to_string())
        })?;
        self.game.receive(state, models)?;
        Ok(!self.game.frame.result.is_empty())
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
    pub fn backend(&self) -> String {
        self.gpu.backend.to_string()
    }
    pub fn stats(&self) -> Vec<u32> {
        self.textures.stats().into()
    }
    pub fn match_state(&self) -> String {
        self.game.match_state()
    }
    pub fn notice(&mut self) -> String {
        std::mem::take(&mut self.game.notice)
    }
    pub fn sound(&mut self) -> String {
        self.game.take_sound().and_then(|v| serde_json::to_string(&v).ok()).unwrap_or_default()
    }
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        self.game.camera.resize([width.max(1) as f32, height.max(1) as f32]);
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
    pub fn settings(&mut self, percent: u32, raw: &str) -> Result<(), JsValue> {
        use ee_game::menu::settings::{slider_factor, texture_resolution_of_line};
        let state: ee_game::iced_ui::settings::InitialState = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        self.game.camera.maximum_zoom_out(percent);
        self.game.camera_input.settings = ee_play::camera_input::Settings {
            side_scroll: slider_factor(state.side_scroll),
            grab_scroll: slider_factor(state.grab_scroll),
            sensitivity: slider_factor(state.mouse_sensitivity),
        };
        self.game.camera_input.clear();
        self.game.graphics = ee_play::game::Graphics::new(
            state.texture_filtering as u32,
            state.hidden_checks[0],
            state.shadows,
            state.hidden_checks[1],
            state.model_detail as i32,
        );
        let resolution = texture_resolution_of_line(state.texture_resolution as u32).unwrap_or(0);
        self.textures.select(resolution, !state.hidden_checks[2]);
        self.game.dirty = true;
        Ok(())
    }
    pub fn clear_keys(&mut self) {
        self.game.camera_input.clear();
    }
    pub fn move_camera(&mut self, seconds: f32) {
        self.game.move_camera(seconds);
    }
    pub fn grab(&mut self, dx: f32, dy: f32) {
        self.game.grab_camera([dx, dy]);
    }
    pub fn wheel(&mut self, x: f32, y: f32, steps: f32, shift: bool) {
        self.game.wheel_camera([x, y], steps, shift);
    }
    pub fn touch_move(&mut self, x: f32, y: f32, dx: f32, dy: f32, ratio: f32) {
        self.game.pan_camera([dx, dy]);
        if ratio > 0. && ratio != 1. {
            self.game.camera.wheel(&self.game.terrain, [x, y], ratio.ln() / 0.16);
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
        let rendered = self.gpu.draw(&list, self.game.graphics.sampling, |key| self.textures.get(key))?;
        self.game.dirty = !rendered;
        Ok(rendered)
    }
}
