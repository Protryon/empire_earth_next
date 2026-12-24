//! What a frame hands the GPU, counted: its render passes and queue submits. On a tile-based GPU a pass loads its
//! targets into tile memory and stores them again, so their number is what the frame costs before it draws anything.

use std::cell::Cell;

/// Render passes begun and queue submits made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuCounts {
    pub passes: u64,
    pub submits: u64,
}

/// The frame's commands.
#[derive(Debug, Default)]
pub struct FrameCommands {
    counts: Cell<GpuCounts>,
}

impl FrameCommands {
    /// Submits `encoder`, which recorded one render pass.
    pub fn submit(&self, queue: &wgpu::Queue, encoder: wgpu::CommandEncoder) {
        queue.submit(Some(encoder.finish()));
        self.count(1, 1);
    }

    /// Render passes and submits made elsewhere (the copy to the window's image).
    pub fn count(&self, passes: u64, submits: u64) {
        let counts = self.counts.get();
        self.counts.set(GpuCounts { passes: counts.passes + passes, submits: counts.submits + submits });
    }

    /// The counts since the last call.
    pub fn take_counts(&self) -> GpuCounts {
        self.counts.take()
    }
}
