//! The live preloader's TS queue. The game starts and drains the worker.
//! Both gameplay and UI posts enter that same queue, serialized with quit.
use ee_base::ts::{Event, MessageThread};
use ee_sim::world::preload::{MediaPost, PreloadPost};
use std::sync::{Arc, Mutex};

pub const MESSAGE_QUIT: u32 = 0x401;
/// A post's results: posted, or no running worker (`keseNotFound`).
pub const POST_OK: i32 = 0;
pub const POST_NOT_FOUND: i32 = 3;
pub const MESSAGE_QUEUE_DONE: u32 = 0x40c;
pub const MESSAGE_LOAD_GAME: u32 = 0x402;
pub const MESSAGE_LOAD_CLASS: u32 = 0x404;
pub const MESSAGE_UNLOAD_CLASS: u32 = 0x409;
pub const MESSAGE_LOAD_TECHNOLOGY: u32 = 0x40a;
pub const MESSAGE_UNLOAD_TECHNOLOGY: u32 = 0x40b;

fn media_message(kind: MediaPost) -> u32 {
    match kind {
        MediaPost::LoadClass => MESSAGE_LOAD_CLASS,
        MediaPost::UnloadClass => MESSAGE_UNLOAD_CLASS,
        MediaPost::LoadTechnology => MESSAGE_LOAD_TECHNOLOGY,
        MediaPost::UnloadTechnology => MESSAGE_UNLOAD_TECHNOLOGY,
    }
}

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
    pub fn remove(&self, key: usize) -> Option<Arc<Worker>> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take_if(|s| Arc::as_ptr(&s.worker) as usize == key)
            .map(|s| s.worker)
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
    pub fn load_game(&self, skip_media: bool, clear_world: bool) -> i32 {
        self.admit(None, Post::LoadGame { skip_media, clear_world })
    }
    pub fn post_media(&self, post: PreloadPost) {
        self.admit(None, Post::Media(post));
    }
    pub fn barrier(&self, worker: &Arc<Worker>) -> i32 {
        self.admit(Some(worker), Post::Barrier)
    }
    fn admit(&self, expected: Option<&Arc<Worker>>, post: Post) -> i32 {
        let (message, first, second) = match post {
            Post::LoadGame { skip_media, clear_world } => {
                (MESSAGE_LOAD_GAME, usize::from(skip_media), usize::from(clear_world))
            }
            Post::Media(PreloadPost { kind, player, value }) => {
                (media_message(kind), player as isize as usize, value as isize as usize)
            }
            Post::Barrier => (MESSAGE_QUEUE_DONE, 0, 0),
        };
        let slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(active) = slot.as_ref() else { return POST_NOT_FOUND };
        if active.stopping || expected.is_some_and(|worker| !Arc::ptr_eq(&active.worker, worker)) {
            return POST_NOT_FOUND;
        }
        active.worker.thread.post(message, first, second, true);
        POST_OK
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::ts::Scheduler;
    #[test]
    fn media_posts_barrier_and_quit_share_order_and_identity() {
        let queue = PreloadQueue::default();
        let scheduler = Scheduler::new();
        let thread = scheduler.register_current();
        let start = || {
            Ok::<Worker, ()>(Worker {
                thread: thread.clone(),
                created: Event::new(true),
                done: Event::new(true),
                queue_done: Event::new(true),
            })
        };
        let first = queue.start(start).unwrap();
        queue.post_media(PreloadPost { kind: MediaPost::UnloadClass, player: -1, value: -2 });
        assert_eq!(queue.load_game(true, false), POST_OK);
        assert_eq!(queue.barrier(&first), POST_OK);
        queue.shutdown().unwrap();
        queue.shutdown().unwrap();
        assert_eq!(queue.load_game(false, true), POST_NOT_FOUND);
        let second = queue.start(start).unwrap();
        assert!(queue.remove(Arc::as_ptr(&first) as usize).is_none());
        assert_eq!(queue.barrier(&first), POST_NOT_FOUND);
        assert_eq!(queue.barrier(&second), POST_OK);
        for (id, a, b) in [
            (0x409, usize::MAX, usize::MAX - 1),
            (0x402, 1, 0),
            (MESSAGE_QUEUE_DONE, 0, 0),
            (MESSAGE_QUIT, 0, 0),
            (MESSAGE_QUEUE_DONE, 0, 0),
        ] {
            let posted = thread.receive(&scheduler).unwrap();
            assert_eq!((posted.message, posted.first, posted.second), (id, a, b));
        }
        assert!(queue.remove(Arc::as_ptr(&second) as usize).is_some());
        assert!(queue.current().is_none());
        scheduler.shutdown();
    }
}
