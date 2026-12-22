//! `URandom` and `UMFloatToLong`: the engine's linear congruential generator with 32-bit state, and `lrintf`.
//!
//! The sequence must equal the C++ bit for bit (RUST_PLAN 2.1): `Generate` divides in `f64`, and the integer form
//! rounds with `lrintf` (round half to even).

/// The LCG constants of the C++ `URandom`.
const MULTIPLIER: u32 = 0x343fd;
const MODULUS: u32 = 0x8000_0000;
const INCREMENT: u32 = 0x269ec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct URandom {
    /// The current state (saved games and the replay traces carry it).
    pub seed: u32,
}

impl URandom {
    /// A generator; a seed of 0 becomes 1, as the C++ constructor does (`SetSeed` has no such fix-up).
    pub fn new(seed: u32) -> Self {
        URandom { seed: if seed == 0 { 1 } else { seed } }
    }

    /// The next value of the series.
    pub fn next_in_series(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT) % MODULUS;
        self.seed
    }

    /// `URandom::Generate()`: the next value in [0, 1).
    pub fn generate(&mut self) -> f32 {
        (f64::from(self.next_in_series()) / f64::from(MODULUS)) as f32
    }

    /// `URandom::Generate(min, max)`.
    pub fn generate_range(&mut self, min: f32, max: f32) -> f32 {
        self.generate() * (max - min) + min
    }

    /// `URandomIntegers::Generate`: integers in `min..=max` (the C++ takes `long`s).
    pub fn generate_int(&mut self, min: i32, max: i32) -> i32 {
        let limit = max.wrapping_add(1);
        let value = self.generate() * limit.wrapping_sub(min) as f32 + min as f32;
        let result = float_to_long(value);
        if result == limit {
            max
        } else {
            result
        }
    }
}

/// `UMFloatToLong`: `lrintf` in the default rounding mode (round half to even). Out-of-range values are the x86
/// conversion's "indefinite" value on Windows, but these never occur in the generator's arithmetic.
pub fn float_to_long(value: f32) -> i32 {
    crate::math::um::rint(value) as i32
}

/// The original `URandom`: the seed and the generator's own constants, which `generate` uses (always the constants
/// above in the game; a copy copies them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LcgRandom {
    pub seed: u32,
    pub multiplier: u32,
    pub modulus: u32,
    pub increment: u32,
}

impl Default for LcgRandom {
    fn default() -> Self {
        Self { seed: 1, multiplier: MULTIPLIER, modulus: MODULUS, increment: INCREMENT }
    }
}

impl LcgRandom {
    /// `NextInSeries`.
    pub fn next_in_series(&mut self) -> u32 {
        self.seed = self.multiplier.wrapping_mul(self.seed).wrapping_add(self.increment) % self.modulus;
        self.seed
    }

    /// `URandom::Generate()`: divide in double precision before rounding to float.
    pub fn generate(&mut self) -> f32 {
        self.next_in_series();
        (f64::from(self.seed) / f64::from(self.modulus)) as f32
    }

    /// `URandomIntegers::Generate(inMinimum, inMaximum)`: integers in `min..=max` (`long` arithmetic, `UMFloatToLong`).
    pub fn generate_int(&mut self, min: i32, max: i32) -> i32 {
        let limit = max.wrapping_add(1);
        let value = self.generate() * limit.wrapping_sub(min) as f32 + min as f32;
        let result = crate::math::um::rint(value) as i32;
        if result == limit {
            max
        } else {
            result
        }
    }
}

use std::sync::{Arc, Mutex};

/// A single game-owned stream. Save/load and every draw use the same state.
/// Tracing is specific to this stream and never intercepts other generators.
#[derive(Default)]
pub struct RandomStream {
    state: Mutex<StreamState>,
}

mod trace;
pub use trace::{DrawTrace, PublishedTime, UnitTrace};

#[cfg(any(test, feature = "test-rng"))]
type Observer = Arc<dyn Fn(&RandomStream, u32, &mut dyn std::any::Any) + Send + Sync>;
/// A test observer of every draw: the stream and the seed it drew.
#[cfg(any(test, feature = "test-rng"))]
pub type TraceObserver = Arc<dyn Fn(&RandomStream, u32) + Send + Sync>;

#[derive(Default)]
struct StreamState {
    generator: LcgRandom,
    trace: Option<Arc<Mutex<DrawTrace>>>,
    #[cfg(any(test, feature = "test-rng"))]
    observer: Option<Observer>,
}

impl std::fmt::Debug for RandomStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RandomStream").field("seed", &self.seed()).finish_non_exhaustive()
    }
}

impl RandomStream {
    pub fn seed(&self) -> u32 {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).generator.seed
    }

    pub fn set_seed(&self, seed: u32) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).generator.seed = seed;
    }

    /// Acquire once per sweep. A disabled trace costs no per-unit synchronization.
    pub fn trace_units(&self) -> Option<UnitTrace> {
        let trace = self.state.lock().unwrap_or_else(|e| e.into_inner()).trace.clone()?;
        Some(UnitTrace::enter(trace))
    }

    pub fn set_draw_trace(&self, trace: Option<DrawTrace>) {
        let next = trace.map(|t| Arc::new(Mutex::new(t)));
        let old = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut state.trace, next)
        };
        drop(old);
    }

    #[cfg(any(test, feature = "test-rng"))]
    pub fn set_trace(&self, observer: Option<TraceObserver>) {
        self.replace_observer(
            observer.map(|f| Arc::new(move |s: &RandomStream, seed, _: &mut dyn std::any::Any| f(s, seed)) as Observer),
        );
    }

    /// A test observer can edit the caller's context without acquiring a second borrow.
    #[cfg(any(test, feature = "test-rng"))]
    pub fn set_trace_in<T: 'static>(&self, f: impl Fn(&RandomStream, u32, &mut T) + Send + Sync + 'static) {
        self.replace_observer(Some(Arc::new(move |s, seed, context| {
            f(s, seed, context.downcast_mut().expect("draw context"))
        })));
    }

    #[cfg(any(test, feature = "test-rng"))]
    fn replace_observer(&self, observer: Option<Observer>) {
        let old = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut state.observer, observer)
        };
        drop(old);
    }

    /// Advance under an existing simulation borrow only when no draw can
    /// invoke a guest or record trace output. Checking and stepping together
    /// keeps a concurrent trace installation on one side of the draw.
    /// A refused draw leaves the seed untouched. The caller must release
    /// its borrow before retrying with [Self::generate].
    #[must_use]
    pub fn try_unobserved_draw(&self) -> Option<f32> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.trace.is_some() {
            return None;
        }
        #[cfg(any(test, feature = "test-rng"))]
        if state.observer.is_some() {
            return None;
        }
        Some(state.generator.generate())
    }

    /// Commit one step while the caller owns its simulation state. Deliver
    /// diagnostics after releasing the simulation borrow and before allowing
    /// the next step. The observer is the one installed at draw time.
    pub fn begin_draw(&self) -> (f32, DrawNotice<'_>) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let draw = state.generator.generate();
        let notice = DrawNotice {
            stream: self,
            seed: state.generator.seed,
            trace: state.trace.clone(),
            #[cfg(any(test, feature = "test-rng"))]
            observer: state.observer.clone(),
        };
        (draw, notice)
    }

    /// Run a draw observer against the caller's current simulation state.
    pub fn generate_in(&self, context: &mut dyn std::any::Any) -> f32 {
        let (draw, notice) = self.begin_draw();
        notice.deliver_in(context);
        draw
    }

    pub fn generate(&self) -> f32 {
        let (draw, notice) = self.begin_draw();
        notice.deliver();
        draw
    }

    pub fn generate_int(&self, min: i32, max: i32) -> i32 {
        Self::integer_from_draw(self.generate(), min, max)
    }

    /// Convert a committed gameplay draw with the same signed wrapping
    /// bounds and Windows rounding as [Self::generate_int].
    pub fn integer_from_draw(draw: f32, min: i32, max: i32) -> i32 {
        let limit = max.wrapping_add(1);
        let value = draw * limit.wrapping_sub(min) as f32 + min as f32;
        let result = crate::math::um::lrintf(value);
        if result == limit {
            max
        } else {
            result
        }
    }
}

/// The diagnostics for one already committed step. Delivery may reenter
/// the owning simulation, replace the active trace, or trigger another draw.
#[must_use = "deliver draw diagnostics after releasing the simulation borrow"]
pub struct DrawNotice<'a> {
    stream: &'a RandomStream,
    seed: u32,
    trace: Option<Arc<Mutex<DrawTrace>>>,
    #[cfg(any(test, feature = "test-rng"))]
    observer: Option<Observer>,
}

impl DrawNotice<'_> {
    /// Only an observer can enter the simulation again. A file trace
    /// writes the recorded seed and cannot replace the active session.
    pub fn may_reenter(&self) -> bool {
        #[cfg(any(test, feature = "test-rng"))]
        {
            self.observer.is_some()
        }
        #[cfg(not(any(test, feature = "test-rng")))]
        {
            false
        }
    }

    pub fn deliver(self) {
        self.deliver_in(&mut ());
    }
    pub fn deliver_in(self, _context: &mut dyn std::any::Any) {
        if let Some(trace) = self.trace {
            let active = trace.lock().unwrap_or_else(|e| e.into_inner()).record(self.seed);
            if !active {
                // Replacing a trace while the file was open must not cancel its successor.
                let mut state = self.stream.state.lock().unwrap_or_else(|e| e.into_inner());
                if state.trace.as_ref().is_some_and(|t| Arc::ptr_eq(t, &trace)) {
                    state.trace = None;
                }
            }
        }
        #[cfg(any(test, feature = "test-rng"))]
        if let Some(observer) = self.observer {
            observer(self.stream, self.seed, _context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLDEN: &str = include_str!("golden.txt");

    fn rows(tag: &str) -> Vec<Vec<&'static str>> {
        GOLDEN.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|t| t[0] == tag).collect()
    }

    #[test]
    fn generate_matches_the_cpp_bit_for_bit() {
        for t in rows("random") {
            let mut r = URandom::new(t[1].parse().unwrap());
            let mut hex = String::new();
            for _ in 0..20 {
                hex.push_str(&format!("{:08x}", r.generate().to_bits()));
            }
            assert_eq!(hex, t[2], "{t:?}");
            assert_eq!(r.seed.to_string(), t[3], "{t:?}");
        }
    }

    #[test]
    fn series_matches_the_cpp() {
        for t in rows("series") {
            let mut r = URandom::new(t[1].parse().unwrap());
            let hex: String = (0..20).map(|_| format!("{:08x}", r.next_in_series())).collect();
            assert_eq!(hex, t[2], "{t:?}");
        }
    }

    #[test]
    fn integers_match_the_cpp() {
        for t in rows("integers") {
            let seed: u32 = t[1].parse().unwrap();
            let mut r = URandom { seed: if seed == 0 { 1 } else { seed } };
            let values: String = (0..20).map(|_| format!("{},", r.generate_int(-5, 9))).collect();
            assert_eq!(values, t[2], "{t:?}");
        }
    }

    #[test]
    fn ranges_match_the_cpp() {
        for t in rows("range") {
            let mut r = URandom::new(t[1].parse().unwrap());
            let hex: String = (0..10).map(|_| format!("{:08x}", r.generate_range(2.5, 7.0).to_bits())).collect();
            assert_eq!(hex, t[2], "{t:?}");
        }
    }

    #[test]
    fn packet_keys_match_the_cpp() {
        for t in rows("keys") {
            let mut r = URandom::new(777);
            let keys: String = (0..30).map(|_| format!("{},", (r.generate() * 254.0 + 1.0) as u32 as u8)).collect();
            assert_eq!(keys, t[1], "{t:?}");
        }
    }

    #[test]
    fn seed_zero_is_one_but_set_seed_is_raw() {
        assert_eq!(URandom::new(0).seed, 1);
        let mut raw = URandom { seed: 0 };
        // the series from a raw 0 state is the C++'s too: no fix-up
        assert_eq!(raw.next_in_series(), 0x269ec3);
    }

    #[test]
    fn lrintf_rounds_half_to_even() {
        assert_eq!(float_to_long(0.5), 0);
        assert_eq!(float_to_long(1.5), 2);
        assert_eq!(float_to_long(2.5), 2);
        assert_eq!(float_to_long(-0.5), 0);
        assert_eq!(float_to_long(-1.5), -2);
        assert_eq!(float_to_long(2.4999), 2);
    }

    #[test]
    fn generate_int_clamps_the_top_edge() {
        let mut r = URandom::new(1);
        for _ in 0..1000 {
            let v = r.generate_int(3, 5);
            assert!((3..=5).contains(&v));
        }
    }

    #[test]
    fn a_borrowed_draw_defers_traced_steps_without_changing_the_series() {
        let stream = RandomStream::default();
        let mut expected = LcgRandom::default();
        assert_eq!(stream.try_unobserved_draw(), Some(expected.generate()));
        stream.set_trace(Some(Arc::new(|source, seed| {
            assert_eq!(source.seed(), seed);
            source.set_trace(None);
        })));
        assert_eq!(stream.try_unobserved_draw(), None);
        assert_eq!(stream.seed(), expected.seed);
        assert_eq!(stream.generate(), expected.generate());
        assert_eq!(stream.try_unobserved_draw(), Some(expected.generate()));

        let clock = Arc::new(PublishedTime::default());
        stream.set_draw_trace(Some(DrawTrace::new(Default::default(), 0, &clock)));
        assert_eq!(stream.try_unobserved_draw(), None);
        assert_eq!(stream.seed(), expected.seed);
        stream.set_draw_trace(None);
        assert_eq!(stream.try_unobserved_draw(), Some(expected.generate()));
        assert_eq!(stream.seed(), expected.seed);
    }

    #[test]
    fn deferred_diagnostics_keep_the_observer_chosen_at_draw_time() {
        let stream = RandomStream::default();
        let mut expected = LcgRandom::default();
        stream.set_trace(Some(Arc::new(|source, seed| {
            assert_eq!(source.seed(), seed);
            source.set_seed(0);
        })));
        let (draw, notice) = stream.begin_draw();
        assert!(notice.may_reenter());
        assert_eq!(draw, expected.generate());
        assert_eq!(stream.seed(), expected.seed);
        stream.set_trace(Some(Arc::new(|_, _| panic!("replacement observed an earlier draw"))));
        notice.deliver();
        assert_eq!(stream.seed(), 0);
    }

    #[test]
    fn trace_can_disable_itself_after_observing_the_advanced_seed() {
        let seen = Arc::new(Mutex::new(None));
        let seen_by_trace = seen.clone();
        let stream = RandomStream::default();
        stream.set_trace(Some(Arc::new(move |source, seed| {
            assert_eq!(source.seed(), seed);
            *seen_by_trace.lock().unwrap() = Some(seed);
            source.set_trace(None);
        })));
        stream.generate();
        let first = stream.seed();
        stream.generate();
        assert_ne!(stream.seed(), first);
        assert_eq!(*seen.lock().unwrap(), Some(first));
    }

    #[test]
    fn session_seed_restore_preserves_both_draw_forms_including_zero() {
        let stream = RandomStream::default();
        let other = RandomStream::default();
        let mut expected = LcgRandom { seed: 0, ..Default::default() };
        stream.set_seed(0);
        for _ in 0..200 {
            assert_eq!(stream.generate().to_bits(), expected.generate().to_bits());
            assert_eq!(stream.generate_int(-12, 15), expected.generate_int(-12, 15));
        }
        let saved = stream.seed();
        let next = stream.generate();
        stream.set_seed(saved);
        assert_eq!(stream.generate().to_bits(), next.to_bits());
        assert_eq!(other.seed(), 1);
    }

    #[test]
    fn physics_integer_draw_uses_the_engine_conversion_at_the_signed_boundary() {
        let stream = RandomStream::default();
        // A value rounded to 2^31 wraps on the engine's lrintf path.
        let near_limit = i32::MAX - 1;
        assert_eq!(stream.generate_int(near_limit, near_limit), i32::MIN);
    }

    #[test]
    fn the_cpp_record_draws_the_same_series() {
        let mut r = LcgRandom { seed: 1, multiplier: MULTIPLIER, modulus: MODULUS, increment: INCREMENT };
        let mut u = URandom::new(1);
        for _ in 0..100 {
            assert_eq!(r.generate().to_bits(), u.generate().to_bits());
        }
        for _ in 0..100 {
            assert_eq!(r.generate_int(-5, 17), u.generate_int(-5, 17));
        }
        assert_eq!(r.next_in_series(), u.next_in_series());
    }
}
