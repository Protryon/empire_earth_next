//! The gameplay random draws of a World: the generator every machine steps alike, and the trace a host can ask for.

use ee_base::random::RandomStream;

/// One draw, as the trace reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    /// The generator's state after the draw.
    pub seed: u32,
    pub game_ms: i32,
    /// The unit whose turn it is, or 0 outside the unit sweep.
    pub unit: u32,
}

/// Where a host wants the draws reported. It gets each one before the next and only looks: false ends the trace.
pub type DrawTrace = Box<dyn FnMut(Draw) -> bool + Send>;

/// Test only: runs after a draw, with the World that drew.
#[cfg(any(test, feature = "test-rng"))]
type DrawObserver = std::sync::Arc<dyn Fn(u32, &mut crate::World) + Send + Sync>;

#[derive(Default)]
pub(crate) struct GameplayRandom {
    stream: RandomStream,
    trace: Option<DrawTrace>,
    unit: u32,
    #[cfg(any(test, feature = "test-rng"))]
    observer: Option<DrawObserver>,
}

impl std::fmt::Debug for GameplayRandom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GameplayRandom").field("seed", &self.stream.seed()).finish_non_exhaustive()
    }
}

impl crate::World {
    /// The next gameplay draw, in [0, 1).
    pub fn draw(&mut self) -> f32 {
        let value = self.random.stream.generate();
        let seed = self.random.stream.seed();
        if self.random.trace.is_some() {
            self.trace_draw(seed);
        }
        #[cfg(any(test, feature = "test-rng"))]
        if let Some(observer) = self.random.observer.clone() {
            observer(seed, self);
        }
        value
    }

    /// The next gameplay draw as an integer in `min..=max`.
    pub fn draw_int(&mut self, min: i32, max: i32) -> i32 {
        RandomStream::integer_from_draw(self.draw(), min, max)
    }

    /// Draws before the clock is published and after it is retired are not reported.
    #[inline(never)]
    fn trace_draw(&mut self, seed: u32) {
        let Some(game_ms) = self.published_game_ms() else { return };
        let random = &mut self.random;
        let draw = Draw { seed, game_ms, unit: random.unit };
        if !random.trace.as_mut().is_none_or(|trace| trace(draw)) {
            random.trace = None;
        }
    }

    /// Report every draw from now on. It replaces an earlier trace.
    pub fn trace_draws(&mut self, trace: Option<DrawTrace>) {
        self.random.trace = trace;
    }

    /// Name the unit whose draws follow, for the trace.
    pub fn label_draws(&mut self, unit: u32) {
        self.random.unit = unit;
    }

    pub fn draw_label(&self) -> u32 {
        self.random.unit
    }

    /// Sample alongside the clock, checksums and other saved World fields.
    pub fn gameplay_seed(&self) -> u32 {
        self.random.stream.seed()
    }

    /// A copy of the generator, to look ahead of the World's draws.
    pub(crate) fn gameplay_stream(&self) -> RandomStream {
        self.random.stream
    }

    /// Only an exclusive simulation edit may install a validated save word.
    /// A zero seed is valid, and restoring it leaves the trace in place.
    pub fn restore_gameplay_seed(&mut self, seed: u32) {
        self.random.stream.set_seed(seed);
    }

    /// Whether something in a test runs with each draw.
    pub(crate) fn draws_observed(&self) -> bool {
        #[cfg(any(test, feature = "test-rng"))]
        {
            self.random.observer.is_some()
        }
        #[cfg(not(any(test, feature = "test-rng")))]
        {
            false
        }
    }

    /// Run `observer` after every draw, with the seed it left and this World. The one installed when
    /// a draw is made sees that draw, even if it removes or replaces itself.
    #[cfg(any(test, feature = "test-rng"))]
    pub fn observe_draws(&mut self, observer: impl Fn(u32, &mut crate::World) + Send + Sync + 'static) {
        self.random.observer = Some(std::sync::Arc::new(observer));
    }

    #[cfg(any(test, feature = "test-rng"))]
    pub fn ignore_draws(&mut self) {
        self.random.observer = None;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{mpsc, Arc};

    use ee_base::random::LcgRandom;

    use crate::World;

    #[test]
    fn an_observer_sees_the_draw_it_was_installed_for_and_can_reseed_the_next() {
        let mut world = World::new();
        let mut expected = LcgRandom::default();
        assert_eq!(world.draw(), expected.generate());
        world.observe_draws(|seed, world| {
            assert_eq!(world.gameplay_seed(), seed);
            world.observe_draws(|_, _| panic!("a replacement observed the draw before it"));
            world.restore_gameplay_seed(0);
        });
        assert!(world.draws_observed());
        assert_eq!(world.draw(), expected.generate());
        assert_eq!(world.gameplay_seed(), 0);
    }

    #[test]
    fn an_observer_can_remove_itself_after_seeing_the_advanced_seed() {
        let seen = Arc::new(AtomicU32::new(0));
        let mut world = World::new();
        let last = seen.clone();
        world.observe_draws(move |seed, world| {
            last.store(seed, Ordering::Relaxed);
            world.ignore_draws();
        });
        world.draw();
        let first = world.gameplay_seed();
        world.draw();
        assert_ne!(world.gameplay_seed(), first);
        assert_eq!(seen.load(Ordering::Relaxed), first);
    }

    #[test]
    fn a_trace_reports_published_draws_until_it_has_enough_and_never_changes_the_series() {
        let mut world = World::new();
        let mut expected = LcgRandom::default();
        let (send, draws) = mpsc::channel();
        world.trace_draws(Some(Box::new(move |draw| {
            send.send(draw).unwrap();
            draw.unit != 9
        })));
        assert_eq!(world.draw(), expected.generate());
        assert!(draws.try_recv().is_err(), "the clock was not published");
        world.publish_clock();
        assert!(!world.draws_observed());
        assert_eq!(world.draw(), expected.generate());
        assert_eq!(draws.recv().unwrap(), super::Draw { seed: expected.seed, game_ms: 0, unit: 0 });
        world.label_draws(9);
        assert_eq!(world.draw(), expected.generate());
        assert_eq!(draws.recv().unwrap().unit, 9);
        assert_eq!(world.draw(), expected.generate());
        assert!(draws.recv().is_err(), "the trace was dropped when it returned false");
    }
}
