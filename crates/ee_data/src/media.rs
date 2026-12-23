//! The media use count of the database objects that load their media on first use and release it with the last
//! user: the terrain table (its mesh textures), the sounds (their samples) and the songs (their scores).
//!
//! - **acquire**: the first user loads, and then the `after` step runs (the terrain attaches its textures to the
//!   mesh). A later user counts itself and waits until that is done. A failed load may reset the count (the scores).
//! - **release**: waits for a load to end. The last user's `unload` step runs (it may keep the use: a score the
//!   conductor cannot unload yet) and the count goes to 0; an earlier user counts down.
//! - **locked**: waits for a load to end and runs a step before anyone else loads or unloads (the setters that swap a
//!   loaded medium).
//!
//! Each medium has a lock of its own, for its count alone: no step runs under it, so a step may use other media, and
//! the count of its own.
//!
//! There is no use guard: a medium is acquired and released by separate calls (`load_media(true)` and
//! `load_media(false)` from different owners and frames), so nothing holds a scope across the use.

use std::sync::{Condvar, Mutex, MutexGuard};

/// A use count and what is being done to the medium (the classes' `mMediaCount` and `mIsLoading`).
#[derive(Debug, Default)]
pub struct MediaUse {
    state: Mutex<State>,
    /// Signalled when a step ends.
    ended: Condvar,
}

#[derive(Debug, Default)]
struct State {
    count: u32,
    step: Step,
}

/// The step that runs on the medium.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    None,
    /// The first user's load. Later users count themselves meanwhile.
    Load,
    /// An unload, or a step that must meet no other.
    Change,
}

impl MediaUse {
    pub fn count(&self) -> u32 {
        self.state().count
    }

    pub fn set_count(&self, count: u32) {
        self.state().count = count;
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wait_while(&self, busy: impl Fn(Step) -> bool) -> MutexGuard<'_, State> {
        self.ended.wait_while(self.state(), |state| busy(state.step)).unwrap_or_else(|e| e.into_inner())
    }

    /// The medium with no step running.
    fn idle(&self) -> MutexGuard<'_, State> {
        self.wait_while(|step| step != Step::None)
    }

    fn end_step(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.state();
        change(&mut state);
        state.step = Step::None;
        drop(state);
        self.ended.notify_all();
    }

    /// The first use loads: see the module. Returns the load's result (`Ok` for a later user).
    pub fn acquire<E>(
        &self,
        load: impl FnOnce() -> Result<(), E>,
        after: impl FnOnce(),
        reset_on_failure: bool,
    ) -> Result<(), E> {
        let mut state = self.wait_while(|step| step == Step::Change);
        let users = state.count;
        state.count = users.wrapping_add(1);
        if users != 0 {
            drop(state);
            drop(self.idle());
            return Ok(());
        }
        state.step = Step::Load;
        drop(state);
        let result = load();
        after();
        self.end_step(|state| {
            if result.is_err() && reset_on_failure {
                state.count = 0;
            }
        });
        result
    }

    /// The last use unloads: see the module.
    pub fn release(&self, unload: impl FnOnce() -> bool) {
        let mut state = self.idle();
        match state.count {
            0 => {}
            1 => {
                state.step = Step::Change;
                drop(state);
                let unloaded = unload();
                self.end_step(|state| {
                    if unloaded {
                        state.count = 0;
                    }
                });
            }
            n => state.count = n - 1,
        }
    }

    /// Waits for a load to end and runs `step`. Nobody loads or unloads the medium meanwhile.
    pub fn locked(&self, step: impl FnOnce()) {
        self.idle().step = Step::Change;
        step();
        self.end_step(|_| {});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    const SOON: Duration = Duration::from_millis(30);
    const LATE: Duration = Duration::from_secs(20);

    /// What the steps of a medium did. Each step also reads the count, which it could not under the medium's lock.
    #[derive(Default)]
    struct Log(MediaUse, RefCell<Vec<&'static str>>);

    impl Log {
        fn step(&self, name: &'static str) {
            self.0.count();
            self.1.borrow_mut().push(name);
        }
        fn load(&self, result: Result<(), u8>, reset: bool) -> Result<(), u8> {
            let load = || {
                self.step("load");
                result
            };
            self.0.acquire(load, || self.step("after"), reset)
        }
        fn unload(&self, done: bool) {
            self.0.release(|| {
                self.step("unload");
                done
            });
        }
        fn take(&self) -> (String, u32) {
            (self.1.take().join(" "), self.0.count())
        }
    }

    #[test]
    fn the_first_use_loads_and_the_last_unloads() {
        let media = Log::default();
        assert_eq!(media.load(Ok(()), false), Ok(()));
        assert_eq!(media.take(), ("load after".into(), 1));
        assert_eq!(media.load(Ok(()), false), Ok(()));
        assert_eq!(media.take(), ("".into(), 2));
        media.unload(true);
        assert_eq!(media.take(), ("".into(), 1));
        media.unload(true);
        assert_eq!(media.take(), ("unload".into(), 0));
        media.unload(true);
        assert_eq!(media.take(), ("".into(), 0));
    }

    #[test]
    fn a_failed_load_resets_the_count_when_asked_and_a_kept_unload_keeps_it() {
        let media = Log::default();
        assert_eq!(media.load(Err(9), true), Err(9));
        assert_eq!(media.take(), ("load after".into(), 0));
        assert_eq!(media.load(Err(9), false), Err(9));
        assert_eq!(media.take(), ("load after".into(), 1));
        media.unload(false);
        assert_eq!(media.take(), ("unload".into(), 1));
        media.unload(true);
        assert_eq!(media.take(), ("unload".into(), 0));
    }

    /// A step on its way in a thread of its own, until the test lets it end.
    struct Held {
        release: mpsc::Sender<()>,
        done: mpsc::Receiver<()>,
    }

    impl Held {
        /// `run` gets the step to run. It has begun when this returns.
        fn start(run: impl FnOnce(Box<dyn FnOnce()>) + Send + 'static) -> Self {
            let (begin, begun) = mpsc::channel();
            let (release, released) = mpsc::channel();
            let (end, done) = mpsc::channel();
            std::thread::spawn(move || {
                run(Box::new(move || {
                    begin.send(()).unwrap();
                    released.recv().unwrap();
                }));
                end.send(()).unwrap();
            });
            begun.recv_timeout(LATE).expect("the step begins");
            Held { release, done }
        }

        fn finish(self) {
            self.release.send(()).unwrap();
            self.done.recv_timeout(LATE).expect("the step ends");
        }
    }

    fn loading(usage: &Arc<MediaUse>) -> Held {
        let usage = usage.clone();
        Held::start(move |step| {
            let load = || {
                step();
                Ok::<(), ()>(())
            };
            usage.acquire(load, || {}, false).unwrap()
        })
    }

    /// `work` in a thread of its own; the receiver hears when it is done.
    fn aside(work: impl FnOnce() + Send + 'static) -> mpsc::Receiver<()> {
        let (end, done) = mpsc::channel();
        std::thread::spawn(move || {
            work();
            end.send(()).unwrap();
        });
        done
    }

    #[test]
    fn a_later_user_and_a_change_wait_while_the_first_loads() {
        let usage = Arc::new(MediaUse::default());
        let load = loading(&usage);
        let (second, third) = (usage.clone(), usage.clone());
        let user = aside(move || second.acquire(|| Err("loaded twice"), || {}, false).unwrap());
        let change = aside(move || third.locked(|| {}));
        assert!(user.recv_timeout(SOON).is_err() && change.recv_timeout(SOON).is_err());
        load.finish();
        user.recv_timeout(LATE).unwrap();
        change.recv_timeout(LATE).unwrap();
        assert_eq!(usage.count(), 2);
    }

    #[test]
    fn a_user_who_comes_during_the_unload_loads_again() {
        let usage = Arc::new(MediaUse::default());
        usage.acquire(|| Ok::<(), ()>(()), || {}, false).unwrap();
        let unloading = usage.clone();
        let unload = Held::start(move |step| {
            unloading.release(|| {
                step();
                true
            })
        });
        let (loaded, loads) = mpsc::channel();
        let next = usage.clone();
        let user = aside(move || next.acquire(|| loaded.send(()), || {}, false).unwrap());
        assert!(loads.recv_timeout(SOON).is_err());
        unload.finish();
        user.recv_timeout(LATE).unwrap();
        assert_eq!((loads.try_recv(), usage.count()), (Ok(()), 1));
    }

    /// All media shared one lock, which an unload held. An unload that released another medium waited, with the lock,
    /// for that medium's load, and the load could not end without the lock.
    #[test]
    fn an_unload_can_release_a_medium_that_is_loading() {
        let (outer, inner) = (Arc::new(MediaUse::default()), Arc::new(MediaUse::default()));
        outer.acquire(|| Ok::<(), ()>(()), || {}, false).unwrap();
        let load = loading(&inner);
        let (a, b) = (outer.clone(), inner.clone());
        let unload = aside(move || {
            a.release(|| {
                b.release(|| true);
                true
            })
        });
        assert!(unload.recv_timeout(SOON).is_err());
        load.finish();
        unload.recv_timeout(LATE).expect("the unload ends");
        assert_eq!((outer.count(), inner.count()), (0, 0));
    }
}
