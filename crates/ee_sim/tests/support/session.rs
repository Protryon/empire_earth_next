//! Drive an edit at the test session boundary and dispatch committed records.
// Each test binary that includes this file uses only some of its helpers.
#![allow(dead_code)]
use ee_sim::world::game_hooks::{Access, GameWorld};
use ee_sim::World;
use std::panic::Location;

#[track_caller]
pub fn update<T>(session: &dyn GameWorld, edit: impl FnOnce(&mut World) -> T) -> T {
    let caller = Location::caller();
    match session.access(caller) {
        Access::Connected { store, sink } => {
            let (result, outputs) = store.commit_at(caller, edit);
            if let Some(outputs) = outputs {
                sink.deliver(outputs);
            }
            result
        }
        Access::Standalone(store) => store.update(edit),
        _ => panic!("expected a game session"),
    }
}

#[track_caller]
pub fn inspect<T>(session: &dyn GameWorld, read: impl FnOnce(&World) -> T) -> T {
    match session.access(Location::caller()) {
        Access::Standalone(store) | Access::Connected { store, .. } => store.inspect(read),
        _ => panic!("expected a game session"),
    }
}
