//! A pass's pipelines by the states they are for. The ones a match is known to use are made before it draws
//! ([`Pipelines::prepare`], from `System::make_frame`): a pass's first pipeline takes its shaders' compilation too, up
//! to 0.36 s here, which the match's first frames used to show as a stop.
//!
//! A state that is in no list still works. Its pipeline is made when it is first drawn, and the game's log has a line
//! with it, so that the pass's list can be completed.

use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;
use std::time::Instant;

pub(super) struct Pipelines<K>(HashMap<K, wgpu::RenderPipeline>);

impl<K> Default for Pipelines<K> {
    fn default() -> Self {
        Pipelines(HashMap::new())
    }
}

impl<K: Copy + Debug + Eq + Hash> Pipelines<K> {
    /// The pipeline of `key` for a draw of the pass `name`, made now if nothing made it before.
    pub(super) fn for_draw(
        &mut self,
        name: &str,
        key: K,
        make: impl FnOnce(K) -> wgpu::RenderPipeline,
    ) -> wgpu::RenderPipeline {
        self.0
            .entry(key)
            .or_insert_with(|| {
                let started = Instant::now();
                let made = make(key);
                let ms = started.elapsed().as_secs_f64() * 1000.0;
                super::log::log_line(&format!("GX: {name} pipeline {key:?} made at its first draw in {ms:.1} ms"));
                made
            })
            .clone()
    }

    /// Makes the pipelines of `keys` that are not made yet; how many.
    pub(super) fn prepare(
        &mut self,
        keys: impl IntoIterator<Item = K>,
        make: impl Fn(K) -> wgpu::RenderPipeline,
    ) -> usize {
        let before = self.0.len();
        for key in keys {
            self.0.entry(key).or_insert_with(|| make(key));
        }
        self.0.len() - before
    }
}
