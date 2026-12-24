//! What a pass draws into: the frame's colour and depth targets on the device ([`crate::renderer::display`] makes them,
//! `System::draw_into_frame` hands them out).

use super::commands::FrameCommands;

/// The device, the frame's views and their size.
pub struct FrameTargets<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub color: &'a wgpu::TextureView,
    pub color_format: wgpu::TextureFormat,
    pub depth: Option<&'a wgpu::TextureView>,
    /// the targets' size in texels
    pub physical: (u32, u32),
    /// the frame's size in the game's pixels (smaller under a render scale)
    pub logical: (u32, u32),
    pub commands: &'a FrameCommands,
}

/// The depth format of the frame's depth target.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
