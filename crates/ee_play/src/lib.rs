//! Match controls, camera, data presentation and graphics shared by the
//! desktop client and the browser. The host supplies input and a render target.
#![forbid(unsafe_code)]

pub mod assets;
pub mod camera;
pub mod camera_input;
pub mod game;
pub mod input;
mod match_state;
pub mod placement;
pub mod scene;
mod view;

#[path = "../../ee_web_probe/src/stream.rs"]
pub mod stream;

pub mod gpu;
