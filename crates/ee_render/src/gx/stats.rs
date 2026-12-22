//! `EE_GX_STATS`: GX's summary every few scenes (the 3D draws' are the renderer's, `renderer::stats`).

/// What GX counts between two summaries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawStats {
    pub scenes: u32,
    pub clears: u32,
}

/// The summary line.
pub fn stats_line(s: &DrawStats) -> String {
    format!("GX stats: {} scenes, {} clears", s.scenes, s.clears)
}

/// The live objects: GX's surfaces and cached bind groups, wgpu-hal's raw objects (those of submissions in flight
/// included), the submissions the GPU has not finished and the presents so far.
pub fn live_line(surfaces: usize, presents: u64, acquire_failures: u64, live: &crate::gx::gx::LiveCounts) -> String {
    format!(
        "GX live: surfaces {}, cached bind groups {}; wgpu bind groups {}, textures {}, views {}, samplers {}, buffers {}; submissions in flight {}; presents {} (no image acquired {})",
        surfaces,
        live.cached_groups,
        live.bind_groups,
        live.textures,
        live.texture_views,
        live.samplers,
        live.buffers,
        live.in_flight,
        presents,
        acquire_failures
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_counts_scenes_and_clears() {
        assert_eq!(stats_line(&DrawStats { scenes: 3, clears: 7 }), "GX stats: 3 scenes, 7 clears");
    }
}
