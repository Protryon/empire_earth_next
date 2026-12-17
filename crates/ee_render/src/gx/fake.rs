//! Test doubles: a [`Backend`] that records its calls and a [`Platform`] driven by fields.
#![allow(clippy::type_complexity)]

use ee_base::plat_winit::GameWindow;
use std::cell::RefCell;
use std::collections::HashMap;

use crate::gx::gx::*;
use crate::gx::modes::DisplayInfo;
use crate::gx::surface::SurfaceId;

#[derive(Default)]
pub struct FakePlatform {
    pub pixels: Option<(i32, i32)>,
    pub logical: Option<(i32, i32)>,
    pub env_vars: HashMap<String, String>,
    pub client: (i32, i32),
    pub logs: RefCell<Vec<String>>,
    pub now_ms: std::cell::Cell<u64>,
    pub now_us: std::cell::Cell<u64>,
    pub slept_us: RefCell<Vec<u64>>,
}

impl Platform for FakePlatform {
    fn env(&self, name: &str) -> Option<String> {
        self.env_vars.get(name).cloned()
    }
    fn log(&self, line: &str) {
        self.logs.borrow_mut().push(line.to_owned());
    }
    fn client_size(&self, _window: GameWindow) -> (i32, i32) {
        self.client
    }
    fn display_info(&self) -> DisplayInfo {
        DisplayInfo { logical: self.logical, pixels: self.pixels }
    }
    fn now_ms(&self) -> u64 {
        self.now_ms.get()
    }
    fn now_us(&self) -> u64 {
        self.now_us.get()
    }
    fn sleep_us(&self, microseconds: u64) {
        self.slept_us.borrow_mut().push(microseconds);
    }
    fn redirect_stderr(&self, _path: &str) {}
    fn install_wgpu_log(&self, _level: &str) {}
}

/// `FakePlatform` for the device tests in `gpu.rs`: the environment is empty and the window the zero-sized fake.
#[derive(Default)]
pub struct PlatformBase {
    pub pixels: Option<(i32, i32)>,
}

impl Platform for PlatformBase {
    fn env(&self, _name: &str) -> Option<String> {
        None
    }
    fn log(&self, line: &str) {
        crate::gx::plat::gx_log(line);
    }
    fn client_size(&self, _window: GameWindow) -> (i32, i32) {
        (0, 0)
    }
    fn display_info(&self) -> DisplayInfo {
        DisplayInfo { logical: None, pixels: self.pixels }
    }
    fn now_ms(&self) -> u64 {
        ee_base::plat_core::time::milliseconds64()
    }
    fn now_us(&self) -> u64 {
        0
    }
    fn sleep_us(&self, _microseconds: u64) {}
    fn redirect_stderr(&self, _path: &str) {}
    fn install_wgpu_log(&self, _level: &str) {}
}

#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Start,
    CreateTexture(SurfaceId, TextureDesc),
    Release(SurfaceId),
    WriteUniforms(u64, usize),
    UploadLevel(SurfaceId, u32, TexSize),
    ReadTexture(SurfaceId, TexSize),
    BeginPass(SurfaceId, Option<SurfaceId>),
    EndPass,
    Submit,
    DrawBlit(BlitDraw),
}

#[derive(Default)]
pub struct FakeBackend {
    pub calls: Vec<Call>,
    pub start_result: Option<GpuError>,
    pub info: AdapterInfo,
    pub uploads: HashMap<(SurfaceId, u32), Vec<u8>>,
    pub readback: HashMap<SurfaceId, ReadBack>,
    /// the uniform ring's bytes by offset
    pub uniforms: HashMap<u64, Vec<u8>>,
    pub refuse_texture: bool,
}

impl FakeBackend {
    pub fn count(&self, f: impl Fn(&Call) -> bool) -> usize {
        self.calls.iter().filter(|c| f(c)).count()
    }
}

impl Backend for FakeBackend {
    fn start(&mut self, _config: &GpuConfig) -> Result<AdapterInfo, GpuError> {
        self.calls.push(Call::Start);
        match self.start_result {
            Some(error) => Err(error),
            None => Ok(self.info.clone()),
        }
    }
    fn create_texture(&mut self, id: SurfaceId, desc: TextureDesc) -> bool {
        self.calls.push(Call::CreateTexture(id, desc));
        !self.refuse_texture
    }
    fn release_surface(&mut self, id: SurfaceId) {
        self.calls.push(Call::Release(id));
    }
    fn write_uniforms(&mut self, offset: u64, data: &[u8]) {
        self.calls.push(Call::WriteUniforms(offset, data.len()));
        self.uniforms.insert(offset, data.to_vec());
    }
    fn upload_level(&mut self, top: SurfaceId, mip: u32, size: TexSize, bgra: &[u8]) {
        self.calls.push(Call::UploadLevel(top, mip, size));
        self.uploads.insert((top, mip), bgra.to_vec());
    }
    fn read_texture(&mut self, id: SurfaceId, size: TexSize) -> ReadBack {
        self.calls.push(Call::ReadTexture(id, size));
        let bytes = size.width as usize * size.height as usize * 4;
        self.readback.remove(&id).unwrap_or(ReadBack::Pixels(vec![0xab; bytes]))
    }
    fn begin_pass(&mut self, target: SurfaceId, depth: Option<SurfaceId>) {
        self.calls.push(Call::BeginPass(target, depth));
    }
    fn end_pass(&mut self) {
        self.calls.push(Call::EndPass);
    }
    fn submit(&mut self) {
        self.calls.push(Call::Submit);
    }
    fn draw_blit(&mut self, draw: &BlitDraw) {
        self.calls.push(Call::DrawBlit(*draw));
    }
}
