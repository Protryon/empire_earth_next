//! The game messages' wire codec (RUST_PLAN R5b.4, the first leaf of the world): the layout of every game message
//! (`EEMessage.cpp`'s 104 classes with a codec of their own, 107 message types), encoding and decoding by it, and the
//! box selection's compact unit list; and the engine messages' (`NEMessage.cpp`'s 26 classes) with the players' inputs
//! nested in the communications ticks.
//!
//! - `schema`: the member kinds and a class's layout;
//! - `classes`: the game messages' table (written once from the original bodies; now the format);
//! - `engine`: the engine messages: layout, flags, responses, labels (`NEMessage.cpp`; the players' inputs nested in
//!   the ticks);
//! - `codec`: plain values in, bytes out, and bytes in, member spans out;
//! - `units`: `CompressUnits`/`DecompressUnits`;
//! - `records`: the game's message types (`EEMRecord`): layout, flags, responses, labels;
//! - `execute`: the `Execute` bodies' decisions (the selection id check, the resources);
//! - `session`: the game's lock-step server and client (`EEServer.cpp`, `EEClient.cpp`, round 6): the connection
//!   handling, the lobby's slots, the votes, the migration, over one host;
//! - `bodies`: the record types' `Execute` bodies and the physics' two ways to run a message over the host's world
//!   calls, the unit orders through the units lane's bodies;
//! - `capture`: the simulation capture's sweep payloads;
//! - `decisions`: the capture's NMDC records, the decisions over edge values and the real players (TEST ONLY);
//! - `ffi`: the entry points.

#[cfg(not(test))]
pub(crate) mod ai_units;
pub mod batch;
pub mod bodies;
pub mod capture;
pub mod classes;
pub mod codec;
pub mod decisions;
pub mod engine;
pub mod execute;
pub mod ffi;
pub mod records;
pub mod schema;
pub mod session;
pub mod units;

#[cfg(test)]
mod tests {
    use crate::message_ids::GameMessageKind;
    use crate::netmsg::records::info;
    use crate::netmsg::schema::Kind;

    #[test]
    fn the_table_is_whole() {
        let mut names: Vec<_> = GameMessageKind::ALL.iter().map(|&kind| info(kind).class.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(
            names.len(),
            104 - 5 + 2,
            "the original's without the edict votes', and the port's (EEMComputerAI, EEMModCommand)"
        );
        // every class starts with the selection id, and each class but one imports what it exports
        for kind in GameMessageKind::ALL {
            let c = info(kind).class;
            assert_eq!(c.fields[0].name, "mFastSelectionID", "{}", c.name);
            assert_eq!(c.fields[0].kind, Kind::U8);
            if c.name != "EEMChangeFormation" {
                assert_eq!(c.import_fields, c.fields.len(), "{}", c.name);
            }
        }
    }

    #[test]
    fn known_sizes() {
        let classes = GameMessageKind::ALL.map(|kind| info(kind).class);
        let size = |name: &str| classes.iter().find(|c| c.name == name).unwrap().fixed_size();
        // the original ExportSize constants
        assert_eq!(size("EEMAttackUnit"), Some(11));
        assert_eq!(size("EEMBuildWall"), Some(29));
        assert_eq!(size("EEMPayTribute"), Some(26));
        assert_eq!(size("EEMChangeFormation"), Some(10));
        assert_eq!(size("EEMComputerAI"), Some(17), "port");
        assert_eq!(size("EEMSelectUnits"), None);
        assert_eq!(size("EEMFullPlayerInformation"), None);
    }
}
