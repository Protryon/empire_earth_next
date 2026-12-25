//! The game's message threads: a `std::thread` with its queue of posted messages (the old `TSThread`); and the
//! scheduling priority that a thread gives itself.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;

/// A thread's scheduling priority, the seven levels the game asks for (Win32's thread priorities).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThreadPriority {
    Idle,
    Lowest,
    BelowNormal,
    #[default]
    Normal,
    AboveNormal,
    Highest,
    TimeCritical,
}

impl ThreadPriority {
    /// The level on Win32's scale (`THREAD_PRIORITY_*`: -15, -2, -1, 0, 1, 2, 15).
    pub const fn level(self) -> i32 {
        match self {
            ThreadPriority::Idle => -15,
            ThreadPriority::Lowest => -2,
            ThreadPriority::BelowNormal => -1,
            ThreadPriority::Normal => 0,
            ThreadPriority::AboveNormal => 1,
            ThreadPriority::Highest => 2,
            ThreadPriority::TimeCritical => 15,
        }
    }
}

/// Gives the calling thread a scheduling priority, as far as the system lets an unprivileged process: on Windows, the
/// thread's priority; on Linux, a nice value (raising one may be refused); on macOS, a QoS class. A thread starts with
/// [`ThreadPriority::Normal`], and only it can change its own.
pub fn set_priority(priority: ThreadPriority) {
    os::apply_current(priority);
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A named worker with a FIFO of requests. Workers that only need the
/// thread's identity use the default message type.
pub struct MessageThread<M = ()> {
    queue: Mutex<VecDeque<M>>,
    /// signalled by every post
    arrived: Condvar,
    /// What the system, a debugger and a crash report call it.
    name: String,
    id: OnceLock<ThreadId>,
}

impl<M: Send + 'static> MessageThread<M> {
    /// The messages of a thread called `name` that runs already, or that is not started yet.
    pub fn new(name: &str) -> Self {
        MessageThread { queue: Mutex::default(), arrived: Condvar::new(), name: name.to_owned(), id: OnceLock::new() }
    }

    /// Starts `body` on a new thread called `name` (`stack` bytes, 0 for the default). Linux shows the name's first 15
    /// bytes. The thread runs on when its last owner drops the object.
    pub fn spawn(name: &str, stack: u32, body: impl FnOnce() + Send + 'static) -> std::io::Result<Arc<Self>> {
        Self::spawn_with(name, stack, |_| {}, body)
    }

    /// As [`MessageThread::spawn`], with `publish` given the object before the thread starts (a worker may read where
    /// its creator keeps it at once).
    pub fn spawn_with(
        name: &str,
        stack: u32,
        publish: impl FnOnce(&Arc<Self>),
        body: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<Arc<Self>> {
        let thread = Arc::new(Self::new(name));
        publish(&thread);
        thread.start(stack, Box::new(body))?;
        Ok(thread)
    }

    /// The thread's id (none before a spawned thread has started).
    pub fn id(&self) -> Option<ThreadId> {
        self.id.get().copied()
    }
    pub fn is_current(&self) -> bool {
        self.id() == Some(std::thread::current().id())
    }

    /// Adds a request and wakes any waiters.
    pub fn post(&self, message: M) {
        lock(&self.queue).push_back(message);
        self.arrived.notify_all();
    }

    /// Waits until a posted message is there to [`receive`](Self::receive), at most for `limit`. Window events do not
    /// end the wait.
    pub fn wait_posted(&self, limit: Duration) {
        let queue = lock(&self.queue);
        let waited = self.arrived.wait_timeout_while(queue, limit, |queue| queue.is_empty());
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }

    /// Take the oldest request. On an empty queue the window thread may
    /// dispatch one event. A handler can post back for the next receive.
    pub fn receive(&self) -> Option<M> {
        let request = lock(&self.queue).pop_front();
        if request.is_none() {
            super::pump_event();
        }
        request
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Starts `body` on this object's thread.
    fn start(self: &Arc<Self>, stack: u32, body: Box<dyn FnOnce() + Send + 'static>) -> std::io::Result<()> {
        let mut builder = std::thread::Builder::new().name(self.name.clone());
        if stack != 0 {
            builder = builder.stack_size((stack.max(65536) as usize).next_multiple_of(65536));
        }
        let child = Arc::clone(self);
        let join = builder.spawn(move || {
            let _ = child.id.set(std::thread::current().id());
            drop(child);
            os::with_com(body);
        })?;
        let _ = self.id.set(join.thread().id());
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod os {
    use super::ThreadPriority;
    use rustix::thread::gettid;

    /// The nice value for a priority.
    pub fn nice_of(priority: ThreadPriority) -> i32 {
        match priority {
            ThreadPriority::Idle => 19,
            ThreadPriority::TimeCritical => -10,
            other => -other.level() * 2,
        }
    }

    pub fn apply_current(priority: ThreadPriority) {
        // A per-thread nice value: lowering always works, raising above the start value needs privileges (ignored).
        let _ = rustix::process::setpriority_process(Some(gettid()), nice_of(priority));
    }

    pub fn with_com(body: Box<dyn FnOnce() + Send>) {
        body();
    }
}

#[cfg(target_vendor = "apple")]
mod os {
    use super::ThreadPriority;

    pub fn apply_current(priority: ThreadPriority) {
        use libc::qos_class_t::*;
        let class = match priority {
            ThreadPriority::Highest | ThreadPriority::TimeCritical => QOS_CLASS_USER_INTERACTIVE,
            ThreadPriority::Normal | ThreadPriority::AboveNormal => QOS_CLASS_USER_INITIATED,
            ThreadPriority::Lowest | ThreadPriority::BelowNormal => QOS_CLASS_UTILITY,
            ThreadPriority::Idle => QOS_CLASS_BACKGROUND,
        };
        // SAFETY: sets the calling thread's QoS class; plain values.
        unsafe {
            libc::pthread_set_qos_class_self_np(class, 0);
        }
    }

    pub fn with_com(body: Box<dyn FnOnce() + Send>) {
        body();
    }
}

#[cfg(windows)]
mod os {
    use super::ThreadPriority;
    use windows_sys::Win32::System::Com::{CoInitialize, CoUninitialize};
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};

    pub fn apply_current(priority: ThreadPriority) {
        // SAFETY: the calling thread's pseudo-handle.
        unsafe {
            SetThreadPriority(GetCurrentThread(), priority.level());
        }
    }

    /// Runs `body` with COM initialised on the thread, as the engine's threads always had it.
    pub fn with_com(body: Box<dyn FnOnce() + Send>) {
        // SAFETY: COM initialisation of the calling thread, undone below when it succeeded.
        let initialized = unsafe { CoInitialize(std::ptr::null()) } >= 0;
        body();
        if initialized {
            // SAFETY: pairs the successful CoInitialize above.
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(not(any(windows, target_os = "linux", target_vendor = "apple")))]
mod os {
    pub fn apply_current(_priority: super::ThreadPriority) {}

    pub fn with_com(body: Box<dyn FnOnce() + Send>) {
        body();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_transfer_ownership_in_post_order() {
        let t = MessageThread::new("test");
        assert_eq!(t.receive(), None);
        t.post(String::from("first"));
        t.post(String::from("second"));
        assert_eq!(t.receive().as_deref(), Some("first"));
        assert_eq!(t.receive().as_deref(), Some("second"));
        assert_eq!(t.receive(), None);
    }

    #[test]
    fn a_wait_ends_with_a_post() {
        let t = MessageThread::new("test");
        t.post((0, 0));
        t.wait_posted(Duration::MAX);
        assert_eq!(t.receive(), Some((0, 0)));
        t.wait_posted(Duration::from_millis(1));
        assert_eq!(t.receive(), None);
        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| {
                t.wait_posted(Duration::MAX);
                t.receive()
            });
            t.post((3, 4));
            assert_eq!(waiter.join().unwrap(), Some((3, 4)));
        });
    }

    #[test]
    fn a_spawned_thread_is_published_before_it_runs_and_receives_its_messages() {
        enum Request {
            Text(String),
            Quit,
        }
        let (publish, published) = std::sync::mpsc::channel();
        let (send, got) = std::sync::mpsc::channel();
        let worker = MessageThread::spawn_with(
            "worker",
            64 * 1024,
            |thread| publish.send(Arc::clone(thread)).unwrap(),
            move || {
                let me: Arc<MessageThread<Request>> = published.try_recv().expect("published before it runs");
                assert!(me.is_current());
                assert_eq!((me.name(), std::thread::current().name()), ("worker", Some("worker")));
                loop {
                    me.wait_posted(Duration::MAX);
                    match me.receive().expect("sole receiver") {
                        Request::Quit => break,
                        Request::Text(text) => send.send(text).unwrap(),
                    }
                }
            },
        )
        .unwrap();
        assert!(!worker.is_current());
        worker.post(Request::Text(String::from("opened")));
        worker.post(Request::Quit);
        assert_eq!(got.recv().as_deref(), Ok("opened"));
        assert!(got.recv().is_err(), "the thread ended");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_thread_gives_itself_a_priority_and_no_other_thread() {
        let nice = || rustix::process::getpriority_process(Some(rustix::thread::gettid())).unwrap();
        let before = nice();
        std::thread::scope(|threads| {
            threads.spawn(|| {
                set_priority(ThreadPriority::Lowest);
                assert_eq!(nice(), before.max(4));
            });
        });
        assert_eq!(nice(), before);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_nice_values() {
        assert_eq!(os::nice_of(ThreadPriority::Idle), 19);
        assert_eq!(os::nice_of(ThreadPriority::BelowNormal), 2);
        assert_eq!(os::nice_of(ThreadPriority::TimeCritical), -10);
    }
}
