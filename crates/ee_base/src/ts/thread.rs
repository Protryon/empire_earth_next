//! The game's message threads: a `std::thread` (or a registered existing thread) with two queues, the posted
//! messages and the queued message ids (the old `TSThread`), and its scheduling priority.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{JoinHandle, ThreadId};

use super::sync::ReentrantMutex;
use super::{Error, Scheduler};

/// Thread priorities, on the Win32 scale the game uses (`PLAT_PRIORITY_*`).
pub mod priority {
    pub const IDLE: i32 = -15;
    pub const LOWEST: i32 = -2;
    pub const BELOW_NORMAL: i32 = -1;
    pub const NORMAL: i32 = 0;
    pub const ABOVE_NORMAL: i32 = 1;
    pub const HIGHEST: i32 = 2;
    pub const TIME_CRITICAL: i32 = 15;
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
    tid: libc::pid_t,
}

/// A thread of the scheduler's registry: its message-id queue (under the message lock, which callers may hold too),
/// its posted messages, its name and priority.
pub struct MessageThread {
    message_lock: ReentrantMutex,
    messages: Mutex<VecDeque<u32>>,
    posted: Mutex<VecDeque<Posted>>,
    name: Mutex<String>,
    id: OnceLock<ThreadId>,
    priority: AtomicI32,
    native: Mutex<Native>,
}

impl MessageThread {
    pub(super) fn new(id: Option<ThreadId>) -> Self {
        let thread = MessageThread {
            message_lock: ReentrantMutex::new(),
            messages: Mutex::default(),
            posted: Mutex::default(),
            name: Mutex::default(),
            id: OnceLock::new(),
            priority: AtomicI32::new(priority::NORMAL),
            native: Mutex::default(),
        };
        if let Some(id) = id {
            let _ = thread.id.set(id);
        }
        thread
    }

    /// The thread's id (none before a spawned thread has started).
    pub fn id(&self) -> Option<ThreadId> {
        self.id.get().copied()
    }
    pub fn is_current(&self) -> bool {
        self.id() == Some(std::thread::current().id())
    }
    pub fn message_lock(&self) -> &ReentrantMutex {
        &self.message_lock
    }

    /// Posts a message; `queue` also queues its id (under the message lock).
    pub fn post(&self, message: u32, first: usize, second: usize, queue: bool) {
        lock(&self.posted).push_back(Posted { message, first, second });
        if queue {
            let _held = self.message_lock.lock();
            lock(&self.messages).push_back(message);
        }
    }

    /// Takes one posted message, else (on the window thread) dispatches one window event: the message (all zero
    /// after a dispatched event), or [`Error::NotFound`]. A posted message counts when it is [`MESSAGE_QUIT`] or a
    /// [`MESSAGE_USER`] one; anything else counts only while queued ids are left. Every receive drops one queued id.
    pub fn receive(&self, scheduler: &Scheduler) -> Result<Posted, Error> {
        let taken = lock(&self.posted).pop_front();
        if taken.is_none() && !scheduler.pump_here() {
            return Err(Error::NotFound);
        }
        let message = taken.unwrap_or_default();
        let _held = self.message_lock.lock();
        let mut messages = lock(&self.messages);
        let counts = (taken.is_some() && (message.message == MESSAGE_QUIT || message.message >= MESSAGE_USER))
            || !messages.is_empty();
        messages.pop_front();
        if counts {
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

    pub fn priority(&self) -> i32 {
        self.priority.load(Relaxed)
    }

    /// Sets the scheduling priority (a [`priority`] value, clamped), as far as the system lets an unprivileged
    /// process: on Windows, the thread's priority; on Linux, a nice value (raising one may be refused); on macOS,
    /// a QoS class, which only the thread itself can set (applied now when it is the calling thread, else at its
    /// start).
    pub fn set_priority(&self, value: i32) {
        let value = value.clamp(priority::IDLE, priority::TIME_CRITICAL);
        self.priority.store(value, Relaxed);
        if self.is_current() {
            os::apply_current(value);
            return;
        }
        let native = lock(&self.native);
        #[cfg(target_os = "linux")]
        if native.tid != 0 {
            os::apply_tid(native.tid, value);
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
        let mut native = lock(&self.native);
        #[cfg(target_os = "linux")]
        {
            native.tid = os::tid();
        }
        let value = self.priority();
        drop(native);
        if value != priority::NORMAL {
            os::apply_current(value);
        }
    }

    /// Starts `body` on a new thread for this registered object (`stack` bytes of stack, 0 for the default).
    pub(super) fn spawn(self: &Arc<Self>, stack: u32, body: Box<dyn FnOnce() + Send + 'static>) -> Result<(), Error> {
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
    /// The calling thread's kernel id.
    pub fn tid() -> libc::pid_t {
        // SAFETY: the gettid system call takes no arguments.
        unsafe { libc::syscall(libc::SYS_gettid) as libc::pid_t }
    }

    /// The nice value for a priority.
    pub fn nice_of(priority: i32) -> i32 {
        if priority <= super::priority::IDLE {
            19
        } else if priority >= super::priority::TIME_CRITICAL {
            -10
        } else {
            -priority * 2
        }
    }

    pub fn apply_tid(tid: libc::pid_t, priority: i32) {
        // A per-thread nice value: lowering always works, raising above the start value needs privileges (ignored).
        // SAFETY: setpriority takes plain integers; a thread that has ended makes it fail harmlessly.
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, tid as libc::id_t, nice_of(priority));
        }
    }

    pub fn apply_current(priority: i32) {
        apply_tid(tid(), priority);
    }

    pub fn with_com(body: Box<dyn FnOnce() + Send>) {
        body();
    }
}

#[cfg(target_vendor = "apple")]
mod os {
    pub fn apply_current(priority: i32) {
        use libc::qos_class_t::*;
        let class = if priority >= super::priority::HIGHEST {
            QOS_CLASS_USER_INTERACTIVE
        } else if priority >= super::priority::NORMAL {
            QOS_CLASS_USER_INITIATED
        } else if priority >= super::priority::LOWEST {
            QOS_CLASS_UTILITY
        } else {
            QOS_CLASS_BACKGROUND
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
    use std::os::windows::io::AsRawHandle;
    use std::thread::JoinHandle;
    use windows_sys::Win32::System::Com::{CoInitialize, CoUninitialize};
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};

    pub fn apply_current(priority: i32) {
        // SAFETY: the calling thread's pseudo-handle.
        unsafe {
            SetThreadPriority(GetCurrentThread(), priority);
        }
    }

    pub fn apply_join(join: &JoinHandle<()>, priority: i32) {
        // SAFETY: the handle of a thread that the borrowed JoinHandle keeps open.
        unsafe {
            SetThreadPriority(join.as_raw_handle(), priority);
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
    pub fn apply_current(_priority: i32) {}

    pub fn with_com(body: Box<dyn FnOnce() + Send>) {
        body();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receive_counts_quit_and_user_messages_or_queued_ids() {
        let scheduler = Scheduler::new();
        let t = MessageThread::new(None);
        assert_eq!(t.receive(&scheduler), Err(Error::NotFound));
        t.post(0x11, 0, 0, false);
        assert_eq!(t.receive(&scheduler), Err(Error::NotFound));
        t.post(0x11, 0, 0, true);
        assert_eq!(t.receive(&scheduler), Ok(Posted { message: 0x11, first: 0, second: 0 }));
        t.post(MESSAGE_USER + 1, 3, 4, false);
        assert_eq!(t.receive(&scheduler), Ok(Posted { message: 0x401, first: 3, second: 4 }));
        t.post(MESSAGE_QUIT, 0, 0, false);
        assert_eq!(t.receive(&scheduler).map(|p| p.message), Ok(MESSAGE_QUIT));
    }

    #[test]
    fn a_priority_is_kept_and_clamped() {
        // a thread not started yet: the value is only kept (applied at its start)
        let t = MessageThread::new(None);
        assert_eq!(t.priority(), priority::NORMAL);
        t.set_priority(priority::BELOW_NORMAL);
        assert_eq!(t.priority(), priority::BELOW_NORMAL);
        t.set_priority(99);
        assert_eq!(t.priority(), priority::TIME_CRITICAL);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_nice_values() {
        assert_eq!(os::nice_of(priority::IDLE), 19);
        assert_eq!(os::nice_of(priority::BELOW_NORMAL), 2);
        assert_eq!(os::nice_of(priority::TIME_CRITICAL), -10);
    }
}
