//! The game's message threads: a `std::thread` with its queue of posted messages (the old `TSThread`) and its
//! scheduling priority.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{JoinHandle, ThreadId};
use std::time::Duration;

use super::Error;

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
    const ALL: [ThreadPriority; 7] = [
        ThreadPriority::Idle,
        ThreadPriority::Lowest,
        ThreadPriority::BelowNormal,
        ThreadPriority::Normal,
        ThreadPriority::AboveNormal,
        ThreadPriority::Highest,
        ThreadPriority::TimeCritical,
    ];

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

    fn index(self) -> u8 {
        self as u8
    }

    fn of_index(index: u8) -> Self {
        Self::ALL[usize::from(index)]
    }
}

/// The quit message (Win32's `WM_QUIT`).
pub const MESSAGE_QUIT: u32 = 0x12;
/// The first of the game's own messages (Win32's `WM_USER`).
pub const MESSAGE_USER: u32 = 0x400;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A message posted to a thread: its id and two parameters (often addresses, which the receiver owns).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Posted {
    pub message: u32,
    pub first: usize,
    pub second: usize,
}

/// What a priority change needs to reach another thread.
#[derive(Default)]
struct Native {
    join: Option<JoinHandle<()>>,
    /// The kernel's thread id, once the thread runs (Linux).
    #[cfg(target_os = "linux")]
    tid: Option<rustix::thread::Pid>,
}

/// What waits for a thread.
#[derive(Default)]
struct Queue {
    posted: VecDeque<Posted>,
    /// The ids of the messages posted with `queue`.
    ids: VecDeque<u32>,
}

/// A thread of the game: the messages that wait for it, its name and priority.
pub struct MessageThread {
    queue: Mutex<Queue>,
    /// signalled by every post
    arrived: Condvar,
    name: Mutex<String>,
    id: OnceLock<ThreadId>,
    priority: AtomicU8,
    native: Mutex<Native>,
}

impl Default for MessageThread {
    fn default() -> Self {
        Self::new()
    }
}

impl MessageThread {
    /// The messages of a thread that runs already, or of one that is not started yet.
    pub fn new() -> Self {
        MessageThread {
            queue: Mutex::default(),
            arrived: Condvar::new(),
            name: Mutex::default(),
            id: OnceLock::new(),
            priority: AtomicU8::new(ThreadPriority::Normal.index()),
            native: Mutex::default(),
        }
    }

    /// Starts `body` on a new thread (`stack` bytes, 0 for the default). The thread runs on when its last owner drops
    /// the object.
    pub fn spawn(stack: u32, body: impl FnOnce() + Send + 'static) -> Result<Arc<Self>, Error> {
        Self::spawn_with(stack, |_| {}, body)
    }

    /// As [`MessageThread::spawn`], with `publish` given the object before the thread starts (a worker may read where
    /// its creator keeps it at once).
    pub fn spawn_with(
        stack: u32,
        publish: impl FnOnce(&Arc<Self>),
        body: impl FnOnce() + Send + 'static,
    ) -> Result<Arc<Self>, Error> {
        let thread = Arc::new(Self::new());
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

    /// Posts a message; `queue` also queues its id.
    pub fn post(&self, message: u32, first: usize, second: usize, queue: bool) {
        let mut waiting = lock(&self.queue);
        waiting.posted.push_back(Posted { message, first, second });
        if queue {
            waiting.ids.push_back(message);
        }
        drop(waiting);
        self.arrived.notify_all();
    }

    /// Waits until a posted message is there to [`receive`](Self::receive), at most for `limit`. Window events do not
    /// end the wait.
    pub fn wait_posted(&self, limit: Duration) {
        let queue = lock(&self.queue);
        let waited = self.arrived.wait_timeout_while(queue, limit, |queue| queue.posted.is_empty());
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }

    /// Takes one posted message, else (on the window thread) dispatches one window event: the message (all zero
    /// after a dispatched event), or [`Error::NotFound`]. A posted message counts when it is [`MESSAGE_QUIT`] or a
    /// [`MESSAGE_USER`] one; anything else counts only while queued ids are left. Every receive drops one queued id.
    pub fn receive(&self) -> Result<Posted, Error> {
        let mut queue = lock(&self.queue);
        let taken = queue.posted.pop_front();
        if taken.is_none() {
            // The event's handlers may post here.
            drop(queue);
            if !super::pump_event() {
                return Err(Error::NotFound);
            }
            queue = lock(&self.queue);
        }
        let message = taken.unwrap_or_default();
        let own = taken.is_some() && (message.message == MESSAGE_QUIT || message.message >= MESSAGE_USER);
        let queued = queue.ids.pop_front().is_some();
        if own || queued {
            Ok(message)
        } else {
            Err(Error::NotFound)
        }
    }

    /// Stores the name (shown nowhere; spawned threads are named at their start).
    pub fn set_name(&self, name: &str) {
        *lock(&self.name) = name.to_owned();
    }
    pub fn name(&self) -> String {
        lock(&self.name).clone()
    }

    pub fn priority(&self) -> ThreadPriority {
        ThreadPriority::of_index(self.priority.load(Relaxed))
    }

    /// Sets the scheduling priority, as far as the system lets an unprivileged
    /// process: on Windows, the thread's priority; on Linux, a nice value (raising one may be refused); on macOS,
    /// a QoS class, which only the thread itself can set (applied now when it is the calling thread, else at its
    /// start).
    pub fn set_priority(&self, value: ThreadPriority) {
        self.priority.store(value.index(), Relaxed);
        if self.is_current() {
            os::apply_current(value);
            return;
        }
        let native = lock(&self.native);
        #[cfg(target_os = "linux")]
        if let Some(tid) = native.tid {
            os::apply_tid(tid, value);
        }
        #[cfg(windows)]
        if let Some(join) = &native.join {
            os::apply_join(join, value);
        }
        drop(native);
    }

    /// The start of a spawned thread, on it: its id known, its priority applied.
    fn started(&self) {
        let _ = self.id.set(std::thread::current().id());
        #[cfg(target_os = "linux")]
        {
            lock(&self.native).tid = Some(rustix::thread::gettid());
        }
        let value = self.priority();
        if value != ThreadPriority::Normal {
            os::apply_current(value);
        }
    }

    /// Starts `body` on this object's thread.
    fn start(self: &Arc<Self>, stack: u32, body: Box<dyn FnOnce() + Send + 'static>) -> Result<(), Error> {
        let mut builder = std::thread::Builder::new();
        let name = self.name();
        if !name.is_empty() {
            builder = builder.name(name);
        }
        if stack != 0 {
            builder = builder.stack_size((stack.max(65536) as usize).next_multiple_of(65536));
        }
        let child = Arc::clone(self);
        let join = builder
            .spawn(move || {
                child.started();
                drop(child);
                os::with_com(body);
            })
            .map_err(|e| Error::Spawn(e.kind()))?;
        let _ = self.id.set(join.thread().id());
        lock(&self.native).join = Some(join);
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod os {
    use super::ThreadPriority;
    use rustix::thread::{gettid, Pid};

    /// The nice value for a priority.
    pub fn nice_of(priority: ThreadPriority) -> i32 {
        match priority {
            ThreadPriority::Idle => 19,
            ThreadPriority::TimeCritical => -10,
            other => -other.level() * 2,
        }
    }

    pub fn apply_tid(tid: Pid, priority: ThreadPriority) {
        // A per-thread nice value: lowering always works, raising above the start value needs privileges (ignored).
        // A thread that has ended makes it fail harmlessly.
        let _ = rustix::process::setpriority_process(Some(tid), nice_of(priority));
    }

    pub fn apply_current(priority: ThreadPriority) {
        apply_tid(gettid(), priority);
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
    use std::os::windows::io::AsRawHandle;
    use std::thread::JoinHandle;
    use windows_sys::Win32::System::Com::{CoInitialize, CoUninitialize};
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};

    pub fn apply_current(priority: ThreadPriority) {
        // SAFETY: the calling thread's pseudo-handle.
        unsafe {
            SetThreadPriority(GetCurrentThread(), priority.level());
        }
    }

    pub fn apply_join(join: &JoinHandle<()>, priority: ThreadPriority) {
        // SAFETY: the handle of a thread that the borrowed JoinHandle keeps open.
        unsafe {
            SetThreadPriority(join.as_raw_handle(), priority.level());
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
    fn receive_counts_quit_and_user_messages_or_queued_ids() {
        let t = MessageThread::new();
        assert_eq!(t.receive(), Err(Error::NotFound));
        t.post(0x11, 0, 0, false);
        assert_eq!(t.receive(), Err(Error::NotFound));
        t.post(0x11, 0, 0, true);
        assert_eq!(t.receive(), Ok(Posted { message: 0x11, first: 0, second: 0 }));
        t.post(MESSAGE_USER + 1, 3, 4, false);
        assert_eq!(t.receive(), Ok(Posted { message: 0x401, first: 3, second: 4 }));
        t.post(MESSAGE_QUIT, 0, 0, false);
        assert_eq!(t.receive().map(|p| p.message), Ok(MESSAGE_QUIT));
    }

    #[test]
    fn a_wait_ends_with_a_post() {
        let t = MessageThread::new();
        t.post(MESSAGE_USER, 0, 0, true);
        t.wait_posted(Duration::MAX); // at once: the message is there
        assert!(t.receive().is_ok());
        t.wait_posted(Duration::from_millis(1));
        assert_eq!(t.receive(), Err(Error::NotFound));
        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| {
                t.wait_posted(Duration::MAX);
                t.receive()
            });
            t.post(MESSAGE_USER + 1, 3, 4, true);
            assert_eq!(waiter.join().unwrap(), Ok(Posted { message: 0x401, first: 3, second: 4 }));
        });
    }

    #[test]
    fn a_spawned_thread_is_published_before_it_runs_and_receives_its_messages() {
        let (publish, published) = std::sync::mpsc::channel();
        let (send, got) = std::sync::mpsc::channel();
        let worker = MessageThread::spawn_with(
            64 * 1024,
            |thread| publish.send(Arc::clone(thread)).unwrap(),
            move || {
                let me: Arc<MessageThread> = published.try_recv().expect("published before it runs");
                assert!(me.is_current());
                loop {
                    me.wait_posted(Duration::MAX);
                    match me.receive() {
                        Ok(Posted { message: MESSAGE_QUIT, .. }) => break,
                        posted => send.send(posted).unwrap(),
                    }
                }
            },
        )
        .unwrap();
        assert!(!worker.is_current());
        worker.post(MESSAGE_USER + 2, 7, 8, true);
        worker.post(MESSAGE_QUIT, 0, 0, true);
        assert_eq!(got.recv(), Ok(Ok(Posted { message: 0x402, first: 7, second: 8 })));
        assert!(got.recv().is_err(), "the thread ended");
    }

    #[test]
    fn a_priority_is_kept() {
        // a thread not started yet: the value is only kept (applied at its start)
        let t = MessageThread::new();
        assert_eq!(t.priority(), ThreadPriority::Normal);
        t.set_priority(ThreadPriority::BelowNormal);
        assert_eq!(t.priority(), ThreadPriority::BelowNormal);
        t.set_priority(ThreadPriority::TimeCritical);
        assert_eq!(t.priority(), ThreadPriority::TimeCritical);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_nice_values() {
        assert_eq!(os::nice_of(ThreadPriority::Idle), 19);
        assert_eq!(os::nice_of(ThreadPriority::BelowNormal), 2);
        assert_eq!(os::nice_of(ThreadPriority::TimeCritical), -10);
    }
}
