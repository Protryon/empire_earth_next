//! The data pre-loading thread's queue and media loader. The scheduler owns the
//! worker registration. The preloader and its waiters share its events. The
//! session's queue names the active worker.

use crate::preload_queue::{
    PreloadQueue, Worker, MESSAGE_LOAD_GAME, MESSAGE_LOAD_TECHNOLOGY, MESSAGE_QUEUE_DONE, MESSAGE_QUIT,
};
use ee_sim::units::graphics_needed::GraphicsNeeded;
use std::sync::Mutex;

use ee_base::ts::{Event, MessageThread, SCHEDULER};
use ee_base::util::fp;

#[derive(Clone, Copy)]
struct Dispatch<'a> {
    owner: &'static crate::sim_world::WorldCell,
    queue: &'a PreloadQueue,
}

pub(crate) fn shutdown(preload: &PreloadQueue) {
    if let Some(loader) = preload.shutdown() {
        loader.done.wait();
    }
}

/// The load's texts (ee/EEStringIDs.h): IDS_LOADING_GLOBAL_MEDIA, IDS_POPULATING_WORLD, IDS_LOADING_COMPLETE,
/// IDS_WAITING_FOR_PLAYERS, IDS_NO_NETWORK_PORT.
const IDS_LOADING_GLOBAL_MEDIA: i32 = 30291;
const IDS_POPULATING_WORLD: i32 = 30294;
const IDS_LOADING_COMPLETE: i32 = 30296;
const IDS_WAITING_FOR_PLAYERS: i32 = 30606;
const IDS_NO_NETWORK_PORT: u16 = 33186;

/// `EEDataPreLoading::LoadGameErrorDone`: tells the user interface that loading the game failed once the error box is closed.
fn load_game_error_done(_: &[u8]) {
    crate::ui_runtime::ui_objects::UiSignal::LoadErrorDismissed.post();
}

/// `kThreadMessageQuit` and the pre-loader's messages.
const MESSAGE_START_QUEUEING: u32 = 0x407;
const MESSAGE_FLUSH_QUEUE: u32 = 0x408;
/// `kSlotNone`
const SLOT_NONE: u8 = 0xff;
/// `kFPPrecision53`.
const FP_PRECISION_53: u32 = ee_base::lle_enums::FloatPrecision::Bits53 as u32;

/// The pre-loader's state that was its `mQuit`, `mQueueing` and `mQueue`.
struct State {
    quit: bool,
    queueing: bool,
    queue: Vec<(u32, usize, usize)>,
}

static STATE: Mutex<State> = Mutex::new(State { quit: false, queueing: false, queue: Vec::new() });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `HandleMessage`: quit, queueing on and the flush, a technology's graphics loaded, the game loaded, the queue's end
/// reported.
fn handle_message(dispatch: Dispatch<'_>, message: u32, parameter1: usize, parameter2: usize) {
    match message {
        MESSAGE_QUIT => state().quit = true,
        MESSAGE_START_QUEUEING => state().queueing = true,
        MESSAGE_FLUSH_QUEUE => flush_queue(dispatch),
        MESSAGE_LOAD_TECHNOLOGY => load_technology(dispatch.owner, parameter1, parameter2 as isize as i32),
        MESSAGE_LOAD_GAME => {
            if let Some(loader) = dispatch.queue.current() {
                load_game(dispatch.owner, &loader.thread, parameter1 != 0, parameter2 != 0);
            }
        }
        MESSAGE_QUEUE_DONE => {
            if let Some(loader) = dispatch.queue.current() {
                loader.queue_done.set();
            }
        }
        _ => {}
    }
}

/// `LoadGame`: the game world built from the current game options with the load progress, then loaded reported to
/// the host; on failure the game exits and shows the error.
fn load_game(
    owner: &'static crate::sim_world::WorldCell,
    thread: &MessageThread,
    skip_game_media: bool,
    clear_world: bool,
) {
    let error = crate::gamecpp::wstr::WStr::new();
    let options = owner.command(|sim_world| crate::gamecpp::global_objects::copy_lobby_options(owner, sim_world));
    let options = crate::gamecpp::OwnedPtr::new(options, crate::gamecpp::global_objects::delete_game_options);
    let priority = thread.priority();
    thread.set_priority(ee_base::ts::ThreadPriority::AboveNormal);
    // TEST ONLY: the fixture's start hold (the loading screen as it opens: no progress, no status yet)
    #[cfg(feature = "test_profile")]
    crate::fixture::scene::wait_load_hold(crate::fixture::scene::LoadPoint::Start);
    crate::ui_runtime::ui_objects::ui_set_load_progress(0.0);
    crate::ui_runtime::ui_objects::ui_set_loading_text(IDS_LOADING_GLOBAL_MEDIA);
    if !skip_game_media {
        crate::gamecpp::with_world_read_lock(|| crate::gamecpp::startup::load_media(&owner.graphics()));
    }
    let scope = crate::sim_world::WorldScope::write_guard();
    let load_type = crate::gamecpp::records::lobby_options(&owner.shared()).mLoadType as i64;
    let saved = load_type == 4 || load_type == 1 || load_type == 2;
    if saved {
        owner.command(|sim_world| {
            crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLoadingSavedGame = true)
        });
    }
    let state = crate::gamecpp::state::StagedGame::current();
    let created = if crate::gamecpp::net::global().is_unpublished_server() {
        // Nobody would answer the loaded game: it would wait on its loading screen for ever.
        let text = ee_base::util::strings::resource_string(IDS_NO_NETWORK_PORT).unwrap_or_default();
        crate::gamecpp::wstr::assign(error.0, text.as_bytes());
        None
    } else {
        owner.command(|sim_world| crate::gamecpp::state::create(owner, state, options.0, error.0, sim_world))
    };
    drop(scope);
    let launched = created.is_some();
    if let Some(launch) = created {
        if matches!(launch.start, crate::gamecpp::state::Start::New)
            && crate::gamecpp::records::options(options.0).mLoadType == 3
        {
            crate::gamecpp::state::set_default_scenario(&owner.shared());
        }
        if clear_world {
            // `gGraphics->PostReleaseScene()`
            #[cfg(not(test))]
            crate::gamecpp::scenario_host::graphics_post(0x504, 0);
            crate::gamecpp::render_to::post_queue_barrier_and_wait(crate::rts::graphics::GraphicsId::current());
            let _scope = crate::sim_world::WorldScope::write_guard();
            owner.command(|sim_world| crate::gamecpp::world::clear_g_world(owner, sim_world));
            owner.physics().clear_server_messages();
        }
        crate::ui_runtime::ui_objects::ui_set_load_progress(0.6);
        crate::ui_runtime::ui_objects::ui_set_loading_text(IDS_POPULATING_WORLD);
        owner.command(|sim_world| crate::gamecpp::world::start_game(owner, state, launch, sim_world));
        load_start_graphics(owner);
        crate::ui_runtime::ui_objects::ui_resume_graphics();
    }
    let scope = crate::sim_world::WorldScope::write_guard();
    crate::gamecpp::state::reset(state);
    if saved {
        owner.command(|sim_world| {
            crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLoadingSavedGame = false)
        });
    }
    drop(scope);
    if launched {
        let net = crate::gamecpp::net::global();
        if net.get(ee_net::net::ffi_comms::EeNetCommsField::IsMultiplayerSession) == 0 {
            crate::ui_runtime::ui_objects::ui_set_loading_text(IDS_LOADING_COMPLETE);
        } else {
            crate::ui_runtime::ui_objects::ui_set_loading_text(IDS_WAITING_FOR_PLAYERS);
        }
        crate::ui_runtime::ui_objects::ui_set_load_progress(1.0);
        // TEST ONLY: the fixture's load hold (every end on its loading screen, loaded, before it tells the server)
        #[cfg(feature = "test_profile")]
        crate::fixture::scene::wait_load_hold(crate::fixture::scene::LoadPoint::Loaded);
        // kMessageStartLoadingResponse {the client's send-to slot (the server's 0xfe), the local player's id, 0}
        let slot = if net.is_client() {
            // (a freed client: slot 0; the response below has no session to go through anyway)
            net.client.as_ref().and_then(|c| c.my_send_to_slot()).unwrap_or(0) as i64
        } else {
            0xfe
        };
        let id = owner.command(|sim_world| {
            let player = crate::gamecpp::map::local_player(sim_world);
            crate::gamecpp::player_id(player, sim_world)
        });
        let values = [slot, id, 0].map(crate::gamecpp::mrecord::EeGamecppMrValue::integer);
        let response = crate::gamecpp::mrecord::new_record(
            ee_sim::message_ids::EEMessageID::kMessageStartLoadingResponse as u8,
            &values,
        );
        net.local_input(response, SLOT_NONE).ok();
        if net.is_client() {
            crate::gamecpp::session_objs::with_current_client(|t| t.mHasLoaded = true);
        }
    } else {
        owner.command(crate::gamecpp::utilities::exit_game);
        crate::gamecpp::server_direct::error_display(
            &crate::gamecpp::wstr::bytes(error.0),
            Some(load_game_error_done),
            true,
        );
    }
    thread.set_priority(priority);
    drop(error);
    drop(options);
}

/// Load what the match shows first, on the loading screen: no thread waits for the World meanwhile.
fn load_start_graphics(owner: &crate::sim_world::WorldCell) {
    if ee_base::plat_core::sim::SIM_MODE.get() {
        return;
    }
    let rows = needed(owner, |needed| needed.match_start());
    let count = rows.len().max(1) as f32;
    for (index, row) in rows.into_iter().enumerate() {
        crate::preload_media::load_ahead(&owner.shared().graphics, row);
        crate::ui_runtime::ui_objects::ui_set_load_progress((0.96 + 0.04 * index as f32 / count).min(1.0));
    }
}

/// Load what a technology brings while it is researched.
fn load_technology(owner: &crate::sim_world::WorldCell, player: usize, technology: i32) {
    let Some(player) = u8::try_from(player).ok().and_then(ee_sim::ids::PlayerId::new) else { return };
    for row in needed(owner, |needed| needed.technology(player, technology)) {
        crate::preload_media::load_ahead(&owner.shared().graphics, row);
    }
}

/// The graphics a list finds, read from the World as it is now.
fn needed(
    owner: &crate::sim_world::WorldCell,
    list: impl FnOnce(&mut GraphicsNeeded<'_>),
) -> Vec<std::sync::Arc<ee_sim::geom::graphic_store::GraphicRow>> {
    owner.command(|sim_world| {
        let mut needed = GraphicsNeeded::new(sim_world);
        list(&mut needed);
        needed.finish()
    })
}

/// `FlushQueue`: queueing off, every queued message handled in order, the queue emptied.
fn flush_queue(dispatch: Dispatch<'_>) {
    let queue = {
        let mut s = state();
        s.queueing = false;
        std::mem::take(&mut s.queue)
    };
    for (message, parameter1, parameter2) in queue {
        handle_message(dispatch, message, parameter1, parameter2);
    }
}

/// `QueueMessage`: a message held for later; the flush message handles the queue now.
fn queue_message(dispatch: Dispatch<'_>, message: u32, parameter1: usize, parameter2: usize) {
    if message == MESSAGE_FLUSH_QUEUE {
        flush_queue(dispatch);
    } else {
        state().queue.push((message, parameter1, parameter2));
    }
}

/// One `Receive` of the thread: its result, the message and the two parameters.
fn receive(thread: &MessageThread) -> (i64, u32, usize, usize) {
    match thread.receive(&SCHEDULER) {
        Ok(m) => (0, m.message, m.first, m.second),
        Err(_) => (3, 0, 0, 0),
    }
}

/// `Main`: the thread drains its messages (queueing or handling each, 1 ms apart) until told to quit.
fn ee_preload_main(dispatch: Dispatch<'_>) {
    let Some(loader) = dispatch.queue.current() else { return };
    receive(&loader.thread);
    loader.created.set();
    fp::set_precision(FP_PRECISION_53);
    while !state().quit {
        loop {
            let (result, message, parameter1, parameter2) = receive(&loader.thread);
            if fp::precision() != FP_PRECISION_53 {
                fp::set_precision(FP_PRECISION_53);
            }
            if fp::rounding() != 0 {
                fp::round_to_nearest();
            }
            if result == 0 {
                if state().queueing {
                    queue_message(dispatch, message, parameter1, parameter2);
                } else {
                    handle_message(dispatch, message, parameter1, parameter2);
                }
            }
            ee_base::plat_core::time::sleep(1);
            if result != 0 {
                break;
            }
        }
    }
    loader.done.set();
}

pub fn ee_preload_start_queueing() {
    state().queueing = true;
}

/// Publish the worker before its first receive. The worker takes the same
/// mutex at startup. No scheduler or event wait holds this mutex.
pub fn ee_preload_construct(
    owner: &'static crate::sim_world::WorldCell,
    priority: ee_base::ts::ThreadPriority,
    _sim_world: &mut ee_sim::World,
) {
    use crate::gamecpp::gameops_direct::verify;
    let (created, done, queue_done) = (Event::new(true), Event::new(true), Event::new(true));
    ee_preload_reset();
    let loader = owner.preload.start(|| {
        let queue = owner.preload.clone();
        let thread = SCHEDULER
            .spawn(0, move || {
                ee_preload_main(Dispatch { owner, queue: &queue });
            })
            .map_err(|_| ())?;
        Ok(Worker { thread, created, done, queue_done })
    });
    let loader = match loader {
        Ok(loader) => loader,
        Err(()) => {
            verify(false, 65);
            return;
        }
    };
    loader.thread.set_priority(priority);
    loader.created.wait();
    loader.thread.set_name("DataPreLd");
}

/// Unregister the preloader that was shut down.
pub fn ee_preload_destruct(preload: &PreloadQueue) {
    let old = preload.current().and_then(|worker| preload.remove(&worker));
    if let Some(loader) = old {
        ee_preload_reset();
        let _ = SCHEDULER.unregister(&loader.thread);
    }
}

pub fn ee_preload_reset() {
    let mut s = state();
    s.quit = false;
    s.queueing = false;
    s.queue.clear();
}

/// `WaitForMessageQueue`: waits until the session's thread has handled every message posted so far -> the post's
/// result.
///
/// If the calling thread currently holds [`crate::sim_world::WorldCell`]'s write lock (as `leave_map` and
/// `reload_saved_game` do after pausing graphics and physics), temporarily releases it while waiting so queued
/// class/tech media messages on the pre-loader thread can acquire [`crate::sim_world::WorldCell`] without deadlocking.
pub fn ee_preload_wait_for_queue(queue: &PreloadQueue) -> i64 {
    let Some(loader) = queue.current() else {
        return i64::from(crate::preload_queue::POST_NOT_FOUND);
    };
    let (reads, writes) = crate::sim_world::held_depths();
    let suspend_write = writes > 0 && reads == 0;
    if suspend_write {
        crate::sim_world::write_unlock();
    }
    // Serialize admission with quit, without holding the registry while waiting.
    let result = i64::from(queue.barrier(&loader));
    if result == 0 {
        let ev = &loader.queue_done;
        ev.wait();
        ev.reset();
    }
    if suspend_write {
        crate::sim_world::write_lock();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_wait_rejects_a_missing_worker_before_releasing_any_locks() {
        assert_eq!(
            ee_preload_wait_for_queue(&PreloadQueue::default()),
            i64::from(crate::preload_queue::POST_NOT_FOUND)
        );
    }

    #[test]
    fn queue_wait_ignores_a_worker_from_another_session() {
        let first = PreloadQueue::default();
        let second = PreloadQueue::default();
        let scheduler = ee_base::ts::Scheduler::new();
        let thread = scheduler.register_current();
        let start = || {
            Ok::<_, ()>(Worker {
                thread: thread.clone(),
                created: Event::new(true),
                done: Event::new(true),
                queue_done: Event::new(true),
            })
        };
        let other = first.start(start).unwrap();
        assert_eq!(ee_preload_wait_for_queue(&second), i64::from(crate::preload_queue::POST_NOT_FOUND));
        // The first session's thread got no barrier: its own post is the next message.
        assert_eq!(first.load_game(true, false), crate::preload_queue::POST_OK);
        assert_eq!(thread.receive(&scheduler).unwrap().message, MESSAGE_LOAD_GAME);
        ee_preload_destruct(&second);
        assert!(first.current().is_some_and(|worker| std::sync::Arc::ptr_eq(&worker, &other)));
        scheduler.shutdown();
    }

    #[test]
    fn the_load_texts_are_the_resource_strings() {
        let text = |id: i32| ee_base::util::strings::resource_string(id as u16).unwrap();
        assert!(text(IDS_LOADING_GLOBAL_MEDIA).starts_with("Loading Global Media"));
        assert!(text(IDS_POPULATING_WORLD).starts_with("Populating World"));
        assert!(text(IDS_LOADING_COMPLETE).starts_with("Loading Complete"));
        assert!(text(IDS_WAITING_FOR_PLAYERS).starts_with("Waiting for players"));
        assert!(text(i32::from(IDS_NO_NETWORK_PORT)).starts_with("The game could not open its network port"));
    }

    /// One test: the state is the process's (tests run in parallel).
    #[test]
    fn queueing_holds_messages_and_quit_touches_no_cpp() {
        ee_preload_reset();
        ee_preload_start_queueing();
        assert!(state().queueing);
        let dispatch = Dispatch { owner: crate::sim_world::cell(), queue: &PreloadQueue::default() };
        queue_message(dispatch, 0x500, 1, 2);
        assert_eq!(state().queue, vec![(0x500, 1, 2)]);
        ee_preload_reset();
        assert!(state().queue.is_empty() && !state().queueing && !state().quit);
        handle_message(dispatch, 0x555, 0, 0);
        handle_message(dispatch, MESSAGE_QUIT, 0, 0);
        assert!(state().quit);
        ee_preload_reset();
    }
}
