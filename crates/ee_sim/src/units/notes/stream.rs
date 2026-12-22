//! The record of one kind of unit call, held by the World whose units it describes. Only the outermost open call is
//! recorded: a call inside it reports events to it, and its own words are left out.
use std::cell::RefCell;
use std::sync::{Arc, Weak};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// One interval's digest, the open call, and the calls by kind since the start.
#[derive(Debug)]
pub(crate) struct CallNotes<const N: usize>(RefCell<State<N>>);

#[derive(Debug)]
struct State<const N: usize> {
    open: Option<Open>,
    digest: u64,
    calls: u32,
    tick: u32,
    kinds: [u32; N],
}

/// A call dropped without its end is gone as soon as another one asks.
#[derive(Debug)]
struct Open {
    call: Weak<()>,
    words: Vec<u32>,
}

/// The outermost call of its World. It borrows nothing, so it can stay open across edits.
#[derive(Debug)]
pub(crate) struct Call(Arc<()>);

/// The record of the interval that a call of a later tick closed, and every 20,000 ticks the counts. Both are sampled
/// before that call.
pub(crate) struct Output<const N: usize> {
    pub record: Option<(u32, u32, u64)>,
    pub counts: Option<[u32; N]>,
}

impl<const N: usize> Default for CallNotes<N> {
    fn default() -> Self {
        Self(RefCell::new(State { open: None, digest: FNV_OFFSET, calls: 0, tick: 0, kinds: [0; N] }))
    }
}

impl<const N: usize> CallNotes<N> {
    /// None inside another open call.
    pub(crate) fn enter(&self) -> Option<Call> {
        let mut state = self.0.borrow_mut();
        if state.open.as_ref().is_some_and(|open| open.call.strong_count() != 0) {
            return None;
        }
        let call = Arc::new(());
        state.open = Some(Open { call: Arc::downgrade(&call), words: Vec::new() });
        Some(Call(call))
    }

    /// Append to the open call, whichever utility opened it.
    pub(crate) fn event(&self, words: &[u32]) {
        if let Some(open) = self.0.borrow_mut().open.as_mut().filter(|open| open.call.strong_count() != 0) {
            open.words.extend_from_slice(words);
        }
    }

    pub(crate) fn push(&self, call: &Call, word: u32) {
        if let Some(open) = self.0.borrow_mut().open.as_mut().filter(|open| open.is(call)) {
            open.words.push(word);
        }
    }

    /// Fold the call's words, then `tail`. A call that a new game has replaced folds nothing.
    pub(crate) fn finish(&self, call: Call, tick: u32, tail: &[u32]) -> Output<N> {
        let state = &mut *self.0.borrow_mut();
        let mut output = Output { record: None, counts: None };
        let Some(Open { words, .. }) = state.open.take_if(|open| open.is(&call)) else { return output };
        if tick != state.tick {
            if state.calls != 0 {
                output.record = Some((state.tick, state.calls, state.digest));
            }
            if tick / 20_000 != state.tick / 20_000 {
                output.counts = Some(state.kinds);
            }
            state.digest = FNV_OFFSET;
            state.calls = 0;
            state.tick = tick;
        }
        if let Some(&kind) = words.first().or_else(|| tail.first()) {
            state.kinds[kind as usize % N] += 1;
        }
        for word in words.iter().chain(tail) {
            for byte in word.to_le_bytes() {
                state.digest ^= u64::from(byte);
                state.digest = state.digest.wrapping_mul(FNV_PRIME);
            }
        }
        state.calls += 1;
        output
    }
}

impl Open {
    fn is(&self, call: &Call) -> bool {
        std::ptr::eq(self.call.as_ptr(), Arc::as_ptr(&call.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nested_event_is_recorded_only_by_its_own_notes() {
        let notes = CallNotes::<128>::default();
        let other = CallNotes::<128>::default();
        let call = notes.enter().unwrap();
        assert!(notes.enter().is_none());
        notes.push(&call, 5);
        other.event(&[12]);
        notes.event(&[8]);
        notes.finish(call, 1, &[9]);
        notes.event(&[13]);
        let second = notes.enter().unwrap();
        notes.finish(second, 1, &[7]);
        let out = notes.finish(notes.enter().unwrap(), 20_000, &[1]);
        let mut hash = FNV_OFFSET;
        for word in [5u32, 8, 9, 7] {
            for byte in word.to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
            }
        }
        assert_eq!(out.record, Some((1, 2, hash)));
        let counts = out.counts.unwrap();
        assert_eq!((counts[5], counts[7], counts[1]), (1, 1, 0));
        assert_eq!(other.finish(other.enter().unwrap(), 2, &[3]).record, None);
    }

    #[test]
    fn an_abandoned_call_is_not_recorded_and_lets_the_next_one_open() {
        let notes = CallNotes::<64>::default();
        let abandoned = notes.enter().unwrap();
        notes.push(&abandoned, 9);
        drop(abandoned);
        notes.event(&[7]);
        let next = notes.enter().unwrap();
        assert!(notes.enter().is_none());
        assert_eq!(notes.finish(next, 1, &[2]).record, None);
        let digest = notes.finish(notes.enter().unwrap(), 2, &[]).record.unwrap().2;
        let mut expected = FNV_OFFSET;
        for byte in 2u32.to_le_bytes() {
            expected = (expected ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
        }
        assert_eq!(digest, expected);
    }
}
