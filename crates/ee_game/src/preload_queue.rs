//! The live preloader's TS queue. The game starts and drains the worker.
//! Both gameplay and UI posts enter that same queue, serialized with quit.
use ee_base::ts::{Event, MessageThread};
use ee_sim::world::preload::PreloadPost;
use std::sync::{Arc, Mutex};

pub const MESSAGE_QUIT: u32 = 0x401;
pub const MESSAGE_QUEUE_DONE: u32 = 0x40c;
pub const MESSAGE_LOAD_GAME: u32 = 0x402;
pub const MESSAGE_LOAD_TECHNOLOGY: u32 = 0x40a;

enum Post {
    LoadGame { skip_media: bool, clear_world: bool },
    Media(PreloadPost),
    Barrier,
}

pub struct Worker {
    pub thread: Arc<MessageThread>,
    pub created: Event,
    pub done: Event,
    pub queue_done: Event,
}

struct Active {
    worker: Arc<Worker>,
    stopping: bool,
}

#[derive(Default)]
pub struct PreloadQueue(Mutex<Option<Active>>);

impl std::fmt::Debug for PreloadQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreloadQueue").finish_non_exhaustive()
    }
}

impl PreloadQueue {
    /// The worker's first current() must wait until its events are published.
    pub fn start<E>(&self, start: impl FnOnce() -> Result<Worker, E>) -> Result<Arc<Worker>, E> {
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let worker = Arc::new(start()?);
        *slot = Some(Active { worker: worker.clone(), stopping: false });
        Ok(worker)
    }
    pub fn current(&self) -> Option<Arc<Worker>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.worker.clone())
    }
    /// Forget `worker` unless another has replaced it.
    pub fn remove(&self, worker: &Arc<Worker>) -> Option<Arc<Worker>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take_if(|s| Arc::ptr_eq(&s.worker, worker)).map(|s| s.worker)
    }
    pub fn shutdown(&self) -> Option<Arc<Worker>> {
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let active = slot.as_mut()?;
        if !active.stopping {
            active.stopping = true;
            active.worker.thread.post(MESSAGE_QUIT, 0, 0, true);
        }
        Some(active.worker.clone())
    }
    /// Whether a worker took it.
    pub fn load_game(&self, skip_media: bool, clear_world: bool) -> bool {
        self.admit(None, Post::LoadGame { skip_media, clear_world })
    }
    pub fn post_media(&self, post: PreloadPost) {
        self.admit(None, Post::Media(post));
    }
    /// Whether `worker` still runs and took it.
    pub fn barrier(&self, worker: &Arc<Worker>) -> bool {
        self.admit(Some(worker), Post::Barrier)
    }
    fn admit(&self, expected: Option<&Arc<Worker>>, post: Post) -> bool {
        let (message, first, second) = match post {
            Post::LoadGame { skip_media, clear_world } => {
                (MESSAGE_LOAD_GAME, usize::from(skip_media), usize::from(clear_world))
            }
            Post::Media(PreloadPost { player, technology }) => {
                (MESSAGE_LOAD_TECHNOLOGY, player as isize as usize, technology.raw() as isize as usize)
            }
            Post::Barrier => (MESSAGE_QUEUE_DONE, 0, 0),
        };
        let slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(active) = slot.as_ref() else { return false };
        if active.stopping || expected.is_some_and(|worker| !Arc::ptr_eq(&active.worker, worker)) {
            return false;
        }
        active.worker.thread.post(message, first, second, true);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_posts_barrier_and_quit_share_order_and_identity() {
        let queue = PreloadQueue::default();
        let thread = Arc::new(MessageThread::new("test"));
        let start = || {
            Ok::<Worker, ()>(Worker {
                thread: thread.clone(),
                created: Event::new(true),
                done: Event::new(true),
                queue_done: Event::new(true),
            })
        };
        let first = queue.start(start).unwrap();
        queue.post_media(PreloadPost { player: -1, technology: ee_sim::ids::TechnologyId::new(-2) });
        assert!(queue.load_game(true, false));
        assert!(queue.barrier(&first));
        queue.shutdown().unwrap();
        queue.shutdown().unwrap();
        assert!(!queue.load_game(false, true));
        let second = queue.start(start).unwrap();
        assert!(queue.remove(&first).is_none());
        assert!(!queue.barrier(&first));
        assert!(queue.barrier(&second));
        for (id, a, b) in [
            (0x40a, usize::MAX, usize::MAX - 1),
            (0x402, 1, 0),
            (MESSAGE_QUEUE_DONE, 0, 0),
            (MESSAGE_QUIT, 0, 0),
            (MESSAGE_QUEUE_DONE, 0, 0),
        ] {
            let posted = thread.receive().unwrap();
            assert_eq!((posted.message, posted.first, posted.second), (id, a, b));
        }
        assert!(queue.remove(&second).is_some());
        assert!(queue.current().is_none());
    }
}
