//! The towns' save host's compound operations as one-statement C++ operations (the world lane, round 2: were
//! EEPlayer.cpp's `EETownSaveHost` cases): the walks of town_save.rs keep asking `EE_UNITS_TOWN_GET`,
//! `EE_UNITS_TOWN_MAKE` and the like; in the game [`TownSplit`] makes each the C++ statements it was, the player's and
//! the town's resolution, the loops and the made towns' list in Rust, the town objects' reads and writes through the
//! player's body operations and the file's primitives
//! through save_prim.rs.

use crate::cp::town::EeTownFields;
use crate::units::player_lists::ListOp;
use crate::units::save_prim::FilePrims;
use crate::units::town_save::{
    EeUnitsTownIo, TownHost, EE_UNITS_TOWN_AREA, EE_UNITS_TOWN_GET, EE_UNITS_TOWN_HULL_POINT, EE_UNITS_TOWN_MAKE,
    EE_UNITS_TOWN_MAKE_COMMIT, EE_UNITS_TOWN_MAKE_DISCARD, EE_UNITS_TOWN_PLAYERS, EE_UNITS_TOWN_READ_BYTES,
    EE_UNITS_TOWN_REINDEX, EE_UNITS_TOWN_REORDER, EE_UNITS_TOWN_SET_SAVED, EE_UNITS_TOWN_SLOTS,
    EE_UNITS_TOWN_WRITE_BYTES,
};

// ---- the towns' host's own one-statement operations (EETownSaveHost; the object in `prim.i`, the answer too)
/// the context's player (`mPlayer`, 0 for the save's and the load's)
pub const EE_UNITS_TOWN_X_CONTEXT_PLAYER: i32 = 320;
/// `gWorld.mPlayers[player]`
pub const EE_UNITS_TOWN_X_WORLD_PLAYER: i32 = 321;
/// the context's area bytes cleared, town `prim.i`'s area written into them (`EEWriteAreaBytes`), their address and
/// size
pub const EE_UNITS_TOWN_X_AREA_CLEAR: i32 = 322;
pub const EE_UNITS_TOWN_X_AREA_DATA: i32 = 323;
pub const EE_UNITS_TOWN_X_AREA_SIZE: i32 = 324;
pub const EE_UNITS_TOWN_X_AREA_WRITE: i32 = 325;
/// the context's file (an `FSFile*`)
pub const EE_UNITS_TOWN_X_FILE: i32 = 326;

/// Save and restore a town without passing pointers into temporary byte buffers.
pub trait TownSplitHost {
    fn town(&mut self, op: i32, player: u32, index: u32, io: &mut EeUnitsTownIo) -> i32;
    fn fields(&self, town: u64) -> EeTownFields;
    fn edit_fields(&mut self, town: u64, edit: impl FnOnce(&mut EeTownFields));
    fn hull_count(&self, town: u64) -> u32;
    fn hull_point(&self, town: u64, index: usize) -> (i32, i32);
    fn create(&mut self, player: u64, id: i32) -> u64;
    fn restore_area(&mut self, town: u64, bytes: &[u8]) -> bool;
    fn delete(&mut self, town: u64);
    fn register_area(&mut self, town: u64);
    fn file(&mut self) -> Box<dyn FilePrims + '_>;
    /// one operation on the player's towns (`mTowns`: player_lists.rs)
    fn towns(&mut self, player: u64, op: ListOp) -> u64;
}

/// The made towns (`EE_UNITS_TOWN_MAKE` .. `COMMIT`) and the host.
pub struct TownSplit<H: TownSplitHost> {
    pub h: H,
    pub made: Vec<u64>,
}

fn restore_fields(town: &mut EeTownFields, io: &EeUnitsTownIo) {
    town.mValue = io.counters[0] as u32;
    town.mNumWalls = io.counters[1];
    town.mL80 = io.counters[2];
    town.mNumWonders = io.counters[3];
    town.mNumDocks = io.counters[4];
    town.mNumAirports = io.counters[5];
    town.mNumUnits = io.counters[6];
    town.mReach = io.counters[7];
    town.mNearWater = io.near_water != 0;
    town.mNearMapEdge = io.near_map_edge != 0;
}

impl<H: TownSplitHost> TownSplit<H> {
    pub fn new(h: H) -> Self {
        TownSplit { h, made: Vec::new() }
    }
    /// a one-statement operation on `object` (`prim.i`): its answer (`prim.i` out)
    fn ask(&mut self, op: i32, object: i64) -> i64 {
        let mut io = EeUnitsTownIo::default();
        io.prim.i = object;
        self.h.town(op, 0, 0, &mut io);
        io.prim.i
    }
    /// the context's player, else the world's player `index` (0 past the players)
    fn player(&mut self, index: u32) -> u64 {
        let p = self.ask(EE_UNITS_TOWN_X_CONTEXT_PLAYER, 0) as u64;
        if p != 0 {
            return p;
        }
        let mut io = EeUnitsTownIo::default();
        self.h.town(EE_UNITS_TOWN_PLAYERS, 0, 0, &mut io);
        if (index as i64) < io.prim.i {
            self.ask(EE_UNITS_TOWN_X_WORLD_PLAYER, index as i64) as u64
        } else {
            0
        }
    }
    /// the player's town in slot `index` (0 for none)
    fn town(&mut self, p: u64, index: u32) -> u64 {
        if p != 0 && u64::from(index) < self.h.towns(p, ListOp::Len) {
            self.h.towns(p, ListOp::At(index as usize))
        } else {
            0
        }
    }
}

impl<H: TownSplitHost> TownHost for TownSplit<H> {
    fn call(&mut self, op: i32, player: u32, index: u32, io: &mut EeUnitsTownIo) -> i32 {
        if crate::units::save_prim::is_primitive(op) {
            let mut file = self.h.file();
            return crate::units::save_prim::primitive(&mut *file, op, &mut io.prim);
        }
        match op {
            EE_UNITS_TOWN_SLOTS => {
                let p = self.player(player);
                if p != 0 {
                    self.h.towns(p, ListOp::Len) as i32
                } else {
                    0
                }
            }
            EE_UNITS_TOWN_GET => {
                let p = self.player(player);
                let town = self.town(p, index);
                if town == 0 {
                    return 0;
                }
                let fields = self.h.fields(town);
                io.id = fields.mTownID;
                io.points = self.h.hull_count(town);
                io.counters = [
                    fields.mValue as i32,
                    fields.mNumWalls,
                    fields.mL80,
                    fields.mNumWonders,
                    fields.mNumDocks,
                    fields.mNumAirports,
                    fields.mNumUnits,
                    fields.mReach,
                ];
                io.near_water = u8::from(fields.mNearWater);
                io.near_map_edge = u8::from(fields.mNearMapEdge);
                io.continent = i32::from(fields.mContinent);
                1
            }
            EE_UNITS_TOWN_HULL_POINT => {
                let p = self.player(player);
                let town = self.town(p, index);
                (io.x, io.y) = self.h.hull_point(town, io.prim.i as u32 as usize);
                0
            }
            EE_UNITS_TOWN_AREA => {
                let p = self.player(player);
                let town = self.town(p, index) as i64;
                self.ask(EE_UNITS_TOWN_X_AREA_CLEAR, 0);
                let mut tmp = EeUnitsTownIo {
                    prim: crate::units::player_save::EeUnitsPlayerSaveIo { i: town, ..Default::default() },
                    ..Default::default()
                };
                self.h.town(EE_UNITS_TOWN_X_AREA_WRITE, 0, 0, &mut tmp);
                io.bytes = tmp.bytes;
                0
            }
            EE_UNITS_TOWN_READ_BYTES => {
                let mut read: u32 = 0;
                let r = self.h.file().read_bytes(&mut io.bytes, &mut read);
                io.prim.i = read as i64;
                r
            }
            EE_UNITS_TOWN_WRITE_BYTES => {
                let mut written: u32 = 0;
                self.h.file().write_bytes(&io.bytes, &mut written)
            }
            EE_UNITS_TOWN_MAKE => {
                let p = self.player(player);
                let town = self.h.create(p, io.id);
                if !self.h.restore_area(town, &io.bytes) {
                    self.h.delete(town);
                    return 0;
                }
                self.h.edit_fields(town, |fields| {
                    fields.mContinent = io.continent as u16;
                    restore_fields(fields, io);
                });
                self.made.push(town);
                1
            }
            EE_UNITS_TOWN_MAKE_DISCARD => {
                for town in std::mem::take(&mut self.made) {
                    self.h.delete(town);
                }
                0
            }
            EE_UNITS_TOWN_MAKE_COMMIT => {
                let p = self.player(player);
                for town in std::mem::take(&mut self.made) {
                    self.h.register_area(town);
                    self.h.towns(p, ListOp::Add(town));
                }
                0
            }
            EE_UNITS_TOWN_SET_SAVED => {
                let p = self.player(player);
                let town = self.town(p, index);
                self.h.edit_fields(town, |fields| {
                    fields.mTownID = io.id;
                    restore_fields(fields, io);
                });
                0
            }
            // (the towns by id: written, never read; gone)
            EE_UNITS_TOWN_REINDEX => 0,
            EE_UNITS_TOWN_REORDER => {
                let p = self.player(player);
                let order: Vec<u64> = io.slots.iter().map(|&s| self.h.towns(p, ListOp::At(s as usize))).collect();
                self.h.towns(p, ListOp::Clear(false));
                for town in order {
                    self.h.towns(p, ListOp::Add(town));
                }
                0
            }
            _ => self.h.town(op, player, index, io),
        }
    }
}

/// The game's towns' host (player/tech round 12: was EEPlayer.cpp's `EETownSaveHost` and its context
/// `EETownSaveContext`): the id counter, the context's player and file, the area bytes, the debug lines; the player's
/// body host; the context's file.
#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::town_save::{EE_UNITS_TOWN_COUNTER, EE_UNITS_TOWN_DEBUG, EE_UNITS_TOWN_SET_COUNTER};
    use std::ffi::c_void;

    pub struct GameTowns {
        /// the save's and the load's `FSFile*`
        pub file: usize,
        /// RepairPointers' player
        pub player: u64,
        /// `EE_UNITS_TOWN_AREA`'s bytes
        pub area: Vec<u8>,
    }

    fn world_view<R: Default>(f: impl FnOnce(&crate::world::WorldView<'_>) -> R) -> R {
        crate::units::rec::with_read(|t| crate::world::WorldView::global(t).map_or_else(R::default, |w| f(&w)))
    }

    impl TownSplitHost for GameTowns {
        fn town(&mut self, op: i32, _player: u32, _index: u32, io: &mut EeUnitsTownIo) -> i32 {
            match op {
                EE_UNITS_TOWN_PLAYERS | EE_UNITS_TOWN_X_WORLD_PLAYER => {
                    io.prim.i = world_view(|w| {
                        if op == EE_UNITS_TOWN_PLAYERS {
                            w.num_players() as i64
                        } else {
                            w.player(io.prim.i as usize).map_or(0, |p| p.handle() as i64)
                        }
                    });
                }
                EE_UNITS_TOWN_COUNTER => {
                    io.prim.i = world_view(|w| w.fields().get().mTownIDCounter) as i64;
                }
                EE_UNITS_TOWN_SET_COUNTER => {
                    crate::units::rec::with_world_fields_mut(|wf| {
                        wf.mTownIDCounter = io.prim.i as i32;
                    });
                }
                EE_UNITS_TOWN_X_CONTEXT_PLAYER => io.prim.i = self.player as i64,
                EE_UNITS_TOWN_X_AREA_CLEAR => self.area.clear(),
                EE_UNITS_TOWN_X_AREA_WRITE => {
                    // SAFETY: town `prim.i` (an `EETown*`, its `EEAIArea` base first) is live
                    self.area = crate::astar::cm_io::area_bytes(io.prim.i as u64);
                    io.bytes = self.area.clone();
                }
                EE_UNITS_TOWN_X_AREA_DATA => io.prim.i = self.area.as_ptr() as i64,
                EE_UNITS_TOWN_X_AREA_SIZE => io.prim.i = self.area.len() as i64,
                EE_UNITS_TOWN_X_FILE => io.prim.i = self.file as i64,
                EE_UNITS_TOWN_DEBUG => {
                    // `ESDebugOut("%.*s", len, bytes)` (its 1023-byte cut)
                    ee_base::error::debug_out(&io.text);
                }
                _ => {}
            }
            0
        }
        fn fields(&self, town: u64) -> EeTownFields {
            crate::astar::objects::town_fields_get(town).expect("live town")
        }
        fn edit_fields(&mut self, town: u64, edit: impl FnOnce(&mut EeTownFields)) {
            crate::astar::objects::with_town_fields_mut(town, edit).expect("live town");
        }
        fn hull_count(&self, town: u64) -> u32 {
            crate::astar::objects::with_area(town, |area, _| area.hull_points().len() as u32).unwrap_or_default()
        }
        fn hull_point(&self, town: u64, index: usize) -> (i32, i32) {
            crate::astar::objects::with_area(town, |area, _| {
                let point = area.hull_points()[index];
                (point.x, point.y)
            })
            .expect("live town")
        }
        fn create(&mut self, player: u64, id: i32) -> u64 {
            crate::cp::town_game::new_town(player, id)
        }
        fn restore_area(&mut self, town: u64, bytes: &[u8]) -> bool {
            crate::astar::cm_io::read_area_bytes(town, bytes)
        }
        fn delete(&mut self, town: u64) {
            crate::cp::town_game::delete_town(town);
        }
        fn register_area(&mut self, town: u64) {
            crate::astar::cm_passes::register_player_area(town);
        }
        fn file(&mut self) -> Box<dyn FilePrims + '_> {
            Box::new(crate::units::save_prim::game::GameFile(self.file as *mut c_void))
        }
        fn towns(&mut self, player: u64, op: ListOp) -> u64 {
            crate::units::player_lists::player_op(player, crate::units::player_lists::EE_UNITS_LISTS_TOWNS, op)
        }
    }

    /// The towns' host of a save or a load (`file`), or of player `player`'s repair.
    pub fn host(file: usize, player: u64) -> TownSplit<GameTowns> {
        TownSplit::new(GameTowns { file, player, area: Vec::new() })
    }
}

#[cfg(test)]
#[path = "town_split_tests.rs"]
mod tests;
