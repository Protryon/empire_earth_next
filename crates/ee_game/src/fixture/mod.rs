//! The in-process UI fixture (TEST ONLY; on only with EE_TEST_UI): the test driver of tools/harness/fixture_game.py
//! (the gates) and posix_game.py. Every 250 ms a thread of its own
//!   - writes <dir>/ui-state.txt atomically with the visible navigation stack, widget probes and model data
//!     ("form <id>", "command <seq>", "pid <pid>", "stack <ids>", "mouseover <i>", "window <w> <h>",
//!     "combo <i> sel <s> lines <n> a|b|..", "check <i> <0|1>", "list <i> sel <s> lines
//!     <n> a|b|.."; the game telemetry: "game ms <t> ticks <n> over <0|1> players <n> map <0|1> local <i>", "comm ct
//!     <n> last <n> paused <0|1> multiplayer <0|1>", one "player <i> observer <0|1> result <r> population <n> victory
//!     <n> civ <locked> <chosen> stock <f>/<w>/<s>/<g>/<i>" per world player, "clock <num>/<den> ms <t> frames <n>",
//!     with a map "camera <x> <y> <z> target <x> <y> zoom <z> mode <m> valid <0|1> <0|1> size <n>"; the box
//!     selection's and the order's lines ([`boxsel`], [`orders`]) and the lobby's snapshot;
//!   - when <dir>/frame.request exists, removes it and writes the next presented frame to <dir>/frame.bmp;
//!   - executes the newest line of <dir>/test.command, "<seq> <op> <form> <a> [<b> [<c>]]", once per sequence
//!     number, only while <form> is on top: click, mselect, mcheck, mclick, mrange, medit, lselect, zoom, pointer
//!     (held ms milliseconds), lclick, key, wheel (the platform's events), iclick, itype, screenevent, chat, boxselect,
//!     cast ([`cast`]), effect and unit ([`effect`]), order, halt, freeze, camera and pan (the reference scenes' holds, [`scene`]), and the lobby* commands (run on the lobby's own loop); the verdict goes to
//!     stderr ("TEST UI ...").
//!
//! Screen commands use the iced navigation model and published widget probes. The fixture
//! host supplies game input, actions, picking, selection and lobby access. World views
//! supply simulation fields under the world read lock.

pub mod boxsel;
pub mod cast;
pub mod comms;
mod effect;
pub mod ffi;
pub mod force;
pub mod game;
pub mod host;
pub mod lobby;
pub mod orders;
pub mod poll;
pub mod scene;
pub mod text;

/// The input workers and the hooks that observe their results share
/// state only with the game in which they run.
#[derive(Default)]
pub(crate) struct Session {
    orders: orders::Orders,
    boxes: std::sync::OnceLock<Box<boxsel::Drags>>,
}

impl Session {
    fn boxes(&self) -> &boxsel::Drags {
        self.boxes.get_or_init(Box::default)
    }

    /// Ordinary games never allocate the drag state or decode the packets again.
    pub(crate) fn lasso(&self, ids: impl Iterator<Item = i64>) {
        if let Some(boxes) = self.boxes.get() {
            boxes.lasso(ids);
        }
    }
}

#[cfg(test)]
mod tests;
