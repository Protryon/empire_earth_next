//! Live player town slots and construction staging for saved towns.
use crate::cp::town::EeTownFields;
use crate::units::save_prim::{FilePrims, Primitive, SaveIo};
use crate::units::town_save::{SavedTown, TownHost};

pub trait TownSplitHost {
    fn player(&self, index: u32) -> u64;
    fn counter(&self) -> i32;
    fn set_counter(&mut self, counter: i32);
    fn players(&self) -> u32;
    fn area(&self, town: u64) -> Vec<u8>;
    fn debug(&mut self, text: &str);
    fn fields(&self, town: u64) -> EeTownFields;
    fn edit_fields(&mut self, town: u64, edit: impl FnOnce(&mut EeTownFields));
    fn hull(&self, town: u64) -> Vec<(i32, i32)>;
    fn create(&mut self, player: u64, id: i32) -> u64;
    fn restore_area(&mut self, town: u64, bytes: &[u8]) -> bool;
    fn delete(&mut self, town: u64);
    fn register_area(&mut self, town: u64);
    fn file(&mut self) -> impl FilePrims + SaveIo;
    fn read_towns<R>(&self, player: u64, read: impl FnOnce(&[u64]) -> R) -> R;
    fn edit_towns(&mut self, player: u64, edit: impl FnOnce(&mut Vec<u64>));
}

/// Created towns stay private until every saved area has been restored.
pub struct TownSplit<H: TownSplitHost> {
    pub h: H,
    pub made: Vec<u64>,
}

fn restore_fields(town: &mut EeTownFields, io: &SavedTown) {
    town.mValue = io.counters[0] as u32;
    town.mNumWalls = io.counters[1];
    town.mL80 = io.counters[2];
    town.mNumWonders = io.counters[3];
    town.mNumDocks = io.counters[4];
    town.mNumAirports = io.counters[5];
    town.mNumUnits = io.counters[6];
    town.mReach = io.counters[7];
    town.mNearWater = io.near_water;
    town.mNearMapEdge = io.near_map_edge;
}

impl<H: TownSplitHost> TownSplit<H> {
    pub fn new(h: H) -> Self {
        TownSplit { h, made: Vec::new() }
    }

    fn handle(&mut self, player: u32, index: usize) -> u64 {
        let p = self.h.player(player);
        self.h.read_towns(p, |towns| towns.get(index).copied().unwrap_or(0))
    }
}
impl<H: TownSplitHost> SaveIo for TownSplit<H> {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        self.h.file().transfer(field)
    }
}
impl<H: TownSplitHost> FilePrims for TownSplit<H> {
    fn read_bytes(&mut self, data: &mut [u8], read: &mut u32) -> i32 {
        self.h.file().read_bytes(data, read)
    }
    fn write_bytes(&mut self, data: &[u8], written: &mut u32) -> i32 {
        self.h.file().write_bytes(data, written)
    }
}
impl<H: TownSplitHost> TownHost for TownSplit<H> {
    fn counter(&self) -> i32 {
        self.h.counter()
    }
    fn set_counter(&mut self, counter: i32) {
        self.h.set_counter(counter)
    }
    fn players(&self) -> u32 {
        self.h.players()
    }
    fn occupied(&mut self, player: u32) -> Vec<usize> {
        let p = self.h.player(player);
        if p == 0 {
            return Vec::new();
        }
        self.h.read_towns(p, |towns| towns.iter().enumerate().filter_map(|(i, &t)| (t != 0).then_some(i)).collect())
    }
    fn snapshot(&mut self, player: u32, index: usize) -> SavedTown {
        let town = self.handle(player, index);
        let f = self.h.fields(town);
        SavedTown {
            id: f.mTownID,
            hull: self.h.hull(town),
            counters: [
                f.mValue as i32,
                f.mNumWalls,
                f.mL80,
                f.mNumWonders,
                f.mNumDocks,
                f.mNumAirports,
                f.mNumUnits,
                f.mReach,
            ],
            near_water: f.mNearWater,
            near_map_edge: f.mNearMapEdge,
            continent: i32::from(f.mContinent),
            area: Vec::new(),
        }
    }
    fn area(&mut self, player: u32, index: usize) -> Vec<u8> {
        let h = self.handle(player, index);
        self.h.area(h)
    }
    fn stage(&mut self, player: u32, saved: &SavedTown) -> bool {
        let town = self.h.create(self.h.player(player), saved.id);
        if !self.h.restore_area(town, &saved.area) {
            self.h.delete(town);
            return false;
        }
        self.h.edit_fields(town, |fields| {
            fields.mContinent = saved.continent as u16;
            restore_fields(fields, saved);
        });
        self.made.push(town);
        true
    }
    fn discard(&mut self) {
        for t in self.made.drain(..) {
            self.h.delete(t);
        }
    }
    fn commit(&mut self, player: u32) {
        let p = self.h.player(player);
        for t in self.made.drain(..) {
            self.h.register_area(t);
            self.h.edit_towns(p, |towns| towns.push(t));
        }
    }
    fn restore(&mut self, player: u32, index: usize, saved: &SavedTown) {
        let town = self.handle(player, index);
        self.h.edit_fields(town, |f| {
            f.mTownID = saved.id;
            restore_fields(f, saved);
        });
    }
    fn reorder(&mut self, player: u32, order: &[usize]) {
        let p = self.h.player(player);
        self.h.edit_towns(p, |towns| {
            *towns = order.iter().map(|&i| towns.get(i).copied().unwrap_or(0)).collect();
        });
    }
    fn debug(&mut self, text: &str) {
        self.h.debug(text);
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    #[derive(Default)]
    pub struct GameTowns {
        file: usize,
        player: u64,
        owners: [u64; crate::world::view::EE_WORLD_PLAYER_SLOTS],
        count: u32,
        counter: i32,
    }

    impl TownSplitHost for GameTowns {
        fn player(&self, index: u32) -> u64 {
            if self.player != 0 {
                return self.player;
            }
            self.owners.get(index as usize).copied().unwrap_or_default()
        }
        fn counter(&self) -> i32 {
            self.counter
        }
        fn set_counter(&mut self, counter: i32) {
            crate::units::rec::with_world_fields_mut(|w| w.mTownIDCounter = counter);
        }
        fn players(&self) -> u32 {
            self.count
        }
        fn area(&self, town: u64) -> Vec<u8> {
            crate::astar::cm_io::area_bytes(town)
        }
        fn debug(&mut self, text: &str) {
            ee_base::error::debug_out(text.as_bytes());
        }
        fn fields(&self, town: u64) -> EeTownFields {
            crate::astar::objects::town_fields_get(town).expect("live town")
        }
        fn edit_fields(&mut self, town: u64, edit: impl FnOnce(&mut EeTownFields)) {
            crate::astar::objects::with_town_fields_mut(town, edit).expect("live town");
        }

        fn hull(&self, town: u64) -> Vec<(i32, i32)> {
            crate::astar::objects::with_area(town, |area, _| area.hull_points().iter().map(|pt| (pt.x, pt.y)).collect())
                .unwrap_or_default()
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
        fn file(&mut self) -> impl FilePrims + SaveIo {
            crate::units::player_save::SaveCtx(self.file)
        }
        fn read_towns<R>(&self, player: u64, read: impl FnOnce(&[u64]) -> R) -> R {
            use crate::units::player_lists::{with_player_lists, PlayerList};
            with_player_lists(player, |l| read(&l[PlayerList::Towns])).expect("live town owner")
        }
        fn edit_towns(&mut self, player: u64, edit: impl FnOnce(&mut Vec<u64>)) {
            use crate::units::player_lists::{with_lists_mut, PlayerList};
            with_lists_mut(player, |l| edit(&mut l[PlayerList::Towns]))
        }
    }

    /// Snapshot the save header and player slots together before any file or town callbacks.
    pub fn writer(file: usize) -> TownSplit<GameTowns> {
        let mut game = GameTowns { file, ..Default::default() };
        crate::units::rec::with_read(|token| {
            if let Some(world) = crate::world::WorldView::global(token) {
                game.counter = world.fields().get().mTownIDCounter;
                let roster = world.rts();
                game.count = roster.get().mNumPlayers;
                game.owners = roster.get().mPlayers.map(|player| player as u64);
            }
        });
        TownSplit::new(game)
    }

    /// The towns' host of a load (`file`), or of player `player`'s repair.
    pub fn host(file: usize, player: u64) -> TownSplit<GameTowns> {
        TownSplit::new(GameTowns { file, player, ..Default::default() })
    }
}

#[cfg(test)]
#[path = "town_split_tests.rs"]
mod tests;
