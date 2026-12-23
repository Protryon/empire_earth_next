//! The engine's shutdown list and the system's language.

/// What the start-up registered to run at the program's end. The program's entry owns it.
#[derive(Default)]
pub struct Shutdown(Vec<Box<dyn FnOnce()>>);

impl Shutdown {
    /// Adds `function`, to run once, before everything added so far.
    pub fn register(&mut self, function: impl FnOnce() + 'static) {
        self.0.push(Box::new(function));
    }

    /// Runs the registered closures, last first.
    pub fn run(mut self) {
        while let Some(function) = self.0.pop() {
            function();
        }
    }
}

/// The system's language id (a Win32 LANGID).
pub fn os_language() -> u16 {
    crate::plat_core::message::system_language_id()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn shutdown_consumes_each_registered_context_once() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut shutdown = Shutdown::default();
        shutdown.register(move || tx.send(()).unwrap());
        shutdown.run();
        assert_eq!(rx.recv(), Ok(()));
        assert!(rx.recv().is_err());
    }

    #[test]
    fn shutdown_runs_last_first() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut shutdown = Shutdown::default();
        for n in 1..=3 {
            let calls = Rc::clone(&calls);
            shutdown.register(move || calls.borrow_mut().push(n));
        }
        shutdown.run();
        assert_eq!(*calls.borrow(), [3, 2, 1]);
    }

    /// Two lists share nothing: running one leaves the other's closures alone.
    #[test]
    fn another_lists_shutdown_does_not_run_this_lists_functions() {
        let ran = Rc::new(RefCell::new(0));
        let mut mine = Shutdown::default();
        let count = Rc::clone(&ran);
        mine.register(move || *count.borrow_mut() += 1);
        Shutdown::default().run();
        assert_eq!(*ran.borrow(), 0);
        mine.run();
        assert_eq!(*ran.borrow(), 1);
    }
}
