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
        Access::Connected(host) => {
            let (mut edit, mut result) = (Some(edit), None);
            host.commit(caller, &mut |world| result = Some(edit.take().unwrap()(world)));
            result.unwrap()
        }
        Access::Standalone(store) => store.update(edit),
        _ => panic!("expected a game session"),
    }
}

#[track_caller]
pub fn inspect<T>(session: &dyn GameWorld, read: impl FnOnce(&World) -> T) -> T {
    match session.access(Location::caller()) {
        Access::Standalone(store) => store.inspect(read),
        Access::Connected(host) => {
            let (mut read, mut result) = (Some(read), None);
            host.read(Location::caller(), &mut |world| result = Some(read.take().unwrap()(world)));
            result.unwrap()
        }
        _ => panic!("expected a game session"),
    }
}
