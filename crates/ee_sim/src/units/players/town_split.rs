//! Live player town slots and construction staging for saved towns.
use crate::cp::town::EeTownFields;
use crate::ids::{PlayerHandle, PlayerId, TownHandle};
#[cfg(test)]
use crate::units::save_prim::{FilePrims, Primitive, SaveIo};
use crate::units::town_save::{SavedTown, TownHost};

#[cfg(test)]
pub trait TownSplitHost {
    fn player(&self, index: PlayerId) -> Option<PlayerHandle>;
    fn counter(&self) -> i32;
    fn players(&self) -> u32;
    fn area(&self, town: TownHandle) -> Vec<u8>;
    fn debug(&mut self, text: &str);
    fn snapshot(&self, owner: PlayerHandle, index: usize) -> SavedTown;
    fn edit_fields(&mut self, town: TownHandle, edit: impl FnOnce(&mut EeTownFields));
    fn create(&mut self, player: PlayerHandle, id: i32) -> TownHandle;
    fn restore_area(&mut self, town: TownHandle, bytes: &[u8]) -> bool;
    fn delete(&mut self, town: TownHandle);
    fn register_area(&mut self, town: TownHandle);
    fn file(&mut self) -> impl FilePrims + SaveIo;
    fn read_towns<R>(&self, player: PlayerHandle, read: impl FnOnce(&[Option<TownHandle>]) -> R) -> R;
    fn edit_towns(&mut self, player: PlayerHandle, edit: impl FnOnce(&mut Vec<Option<TownHandle>>));
}

/// Created towns stay private until every saved area has been restored.
#[cfg(test)]
pub struct TownSplit<H: TownSplitHost> {
    pub h: H,
    pub made: Vec<TownHandle>,
}

pub(super) fn saved_town(f: &EeTownFields, hull: Vec<(i32, i32)>) -> SavedTown {
    SavedTown {
        id: f.town_id,
        hull,
        counters: [
            f.value as i32,
            f.num_walls,
            f.l80,
            f.num_wonders,
            f.num_docks,
            f.num_airports,
            f.num_units,
            f.reach,
        ],
        near_water: f.near_water,
        near_map_edge: f.near_map_edge,
        continent: i32::from(f.continent),
        area: Vec::new(),
    }
}

fn snapshot(world: &crate::World, handle: TownHandle) -> SavedTown {
    let town = world.towns().get(handle).expect("live town");
    let hull = town.area.area.hull_points().iter().map(|pt| (pt.x, pt.y)).collect();
    saved_town(&town.town, hull)
}

fn restore_fields(town: &mut EeTownFields, io: &SavedTown) {
    town.value = io.counters[0] as u32;
    town.num_walls = io.counters[1];
    town.l80 = io.counters[2];
    town.num_wonders = io.counters[3];
    town.num_docks = io.counters[4];
    town.num_airports = io.counters[5];
    town.num_units = io.counters[6];
    town.reach = io.counters[7];
    town.near_water = io.near_water;
    town.near_map_edge = io.near_map_edge;
}

#[cfg(test)]
impl<H: TownSplitHost> TownSplit<H> {
    pub fn new(h: H) -> Self {
        TownSplit { h, made: Vec::new() }
    }

    fn handle(&mut self, player: PlayerId, index: usize) -> Option<TownHandle> {
        let p = self.h.player(player).expect("a town's player");
        self.h.read_towns(p, |towns| towns.get(index).copied().flatten())
    }
}
#[cfg(test)]
impl<H: TownSplitHost> SaveIo for TownSplit<H> {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        self.h.file().transfer(field)
    }
}
#[cfg(test)]
impl<H: TownSplitHost> FilePrims for TownSplit<H> {
    fn read_bytes(&mut self, data: &mut [u8]) -> ee_base::fs::Result<usize> {
        self.h.file().read_bytes(data)
    }
    fn write_bytes(&mut self, data: &[u8]) -> ee_base::fs::Result<usize> {
        self.h.file().write_bytes(data)
    }
}
#[cfg(test)]
impl<H: TownSplitHost> TownHost for TownSplit<H> {
    fn occupied(&mut self, player: PlayerId) -> Vec<usize> {
        let Some(p) = self.h.player(player) else { return Vec::new() };
        self.h.read_towns(p, |towns| towns.iter().enumerate().filter_map(|(i, t)| t.map(|_| i)).collect())
    }
    fn snapshot(&mut self, player: PlayerId, index: usize) -> SavedTown {
        self.h.snapshot(self.h.player(player).expect("a town's player"), index)
    }
    fn stage(&mut self, player: PlayerId, saved: &SavedTown) -> bool {
        let town = self.h.create(self.h.player(player).expect("a town's player"), saved.id);
        if !self.h.restore_area(town, &saved.area) {
            self.h.delete(town);
            return false;
        }
        self.h.edit_fields(town, |fields| {
            fields.continent = saved.continent as u16;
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
    fn commit(&mut self, player: PlayerId) {
        let p = self.h.player(player).expect("a town's player");
        for t in self.made.drain(..) {
            self.h.register_area(t);
            self.h.edit_towns(p, |towns| towns.push(Some(t)));
        }
    }
    fn restore(&mut self, player: PlayerId, index: usize, saved: &SavedTown) {
        let town = self.handle(player, index).expect("live town");
        self.h.edit_fields(town, |f| {
            f.town_id = saved.id;
            restore_fields(f, saved);
        });
    }
    fn reorder(&mut self, player: PlayerId, order: &[usize]) {
        let p = self.h.player(player).expect("a town's player");
        self.h.edit_towns(p, |towns| {
            *towns = order.iter().map(|&i| towns.get(i).copied().flatten()).collect();
        });
    }
    fn debug(&mut self, text: &str) {
        self.h.debug(text);
    }
}

fn slots(world: &crate::World, player: PlayerHandle) -> &[Option<TownHandle>] {
    &world.player_by_handle(player).and_then(|p| p.lists.as_deref()).expect("live town owner").towns
}

/// Restart each occupied town after FinishLoad. Near-water checks only
/// update the town record, so the player's slot order stays fixed.
pub(super) fn restart(world: &mut crate::World, player: PlayerHandle) {
    for index in (0..slots(world, player).len()).rev() {
        if let Some(town) = slots(world, player)[index] {
            crate::cp::town_world::update_near_water_in(world, town);
        }
    }
}

fn slots_mut(world: &mut crate::World, player: PlayerHandle) -> &mut Vec<Option<TownHandle>> {
    &mut world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live town owner").towns
}

/// Copy fields, hulls and area payloads together. Neither game records nor
/// the World borrow need to outlive the snapshot when file IO starts.
pub(super) fn archive(world: &crate::World) -> (i32, Vec<Vec<SavedTown>>) {
    use super::player::PlayerQuery;
    use super::player_views::{PlayerAt, Players};

    let counter = world.area_ids.town;
    // Preserve holes, including the neutral slot, in the saved seat order.
    let players = (0..Players.read(world, None))
        .map(|index| {
            let player = PlayerAt(index).read(world, None);
            let Some(lists) = world.player_by_handle(player).and_then(|p| p.lists.as_deref()) else {
                return Vec::new();
            };
            lists
                .towns
                .iter()
                .flatten()
                .map(|&handle| {
                    let mut row = snapshot(world, handle);
                    row.area = crate::astar::cm_io::area_bytes(world, handle);
                    row
                })
                .collect()
        })
        .collect();
    (counter, players)
}

/// A staged town has never owned a patrol group. The area decoder only
/// changes its geometry, so rolling back cannot release any unit references.
pub(super) struct TownRepair<'w> {
    world: &'w mut crate::World,
    player: PlayerHandle,
    made: Vec<TownHandle>,
    pub(super) diagnostic: Option<String>,
}

impl<'w> TownRepair<'w> {
    pub(super) fn new(world: &'w mut crate::World, player: PlayerHandle) -> Self {
        Self { world, player, made: Vec::new(), diagnostic: None }
    }
}

/// During native setup the continent manager is still private. File its
/// player areas only once, with the serials from the enclosing CMRG block.
pub(super) fn stage_native(
    world: &mut crate::World,
    owner: PlayerHandle,
    towns: &[SavedTown],
) -> Result<(), &'static str> {
    let mut repair = TownRepair::new(world, owner);
    let player =
        repair.world.player_by_handle(owner).map(crate::world::Player::player_id).ok_or("missing native town owner")?;
    for town in towns {
        if !repair.stage(player, town) {
            repair.discard();
            return Err("invalid native town area");
        }
    }
    slots_mut(repair.world, owner).extend(repair.made.drain(..).map(Some));
    Ok(())
}

impl TownHost for TownRepair<'_> {
    fn occupied(&mut self, _: PlayerId) -> Vec<usize> {
        slots(self.world, self.player).iter().enumerate().filter_map(|(i, h)| h.is_some().then_some(i)).collect()
    }
    fn snapshot(&mut self, _: PlayerId, index: usize) -> SavedTown {
        snapshot(self.world, slots(self.world, self.player)[index].expect("an occupied town slot"))
    }
    fn stage(&mut self, _: PlayerId, saved: &SavedTown) -> bool {
        use crate::astar::objects::PlayerArea;
        let handle = EeTownFields::allocate(self.world, Some(self.player));
        if !crate::astar::cm_io::read_area_bytes_in(self.world, handle, &saved.area) {
            self.world.towns_mut().remove_town(handle);
            return false;
        }
        crate::astar::objects::with_town_fields_mut_in(self.world, handle, |fields| {
            fields.town_id = saved.id;
            fields.continent = saved.continent as u16;
            restore_fields(fields, saved);
        })
        .expect("new town");
        self.made.push(handle);
        true
    }
    fn discard(&mut self) {
        for town in self.made.drain(..) {
            self.world.towns_mut().remove_town(town);
        }
    }
    fn commit(&mut self, _: PlayerId) {
        for town in self.made.drain(..) {
            crate::astar::cm_passes::register_player_area(self.world, town.into());
            slots_mut(self.world, self.player).push(Some(town));
        }
    }
    fn restore(&mut self, _: PlayerId, index: usize, saved: &SavedTown) {
        let handle = slots(self.world, self.player)[index];
        crate::astar::objects::with_town_fields_mut_in(self.world, handle, |fields| {
            fields.town_id = saved.id;
            restore_fields(fields, saved);
        })
        .expect("live town");
    }
    fn reorder(&mut self, _: PlayerId, order: &[usize]) {
        let towns = slots_mut(self.world, self.player);
        *towns = order.iter().map(|&i| towns[i]).collect();
    }
    fn debug(&mut self, text: &str) {
        self.diagnostic = Some(text.to_owned());
    }
}

#[cfg(test)]
#[path = "town_split_tests.rs"]
mod tests;

// The standalone driver is excluded from the lib test build. Run its town
// codec here against the same live allocator and geometry decoder.
#[cfg(test)]
#[path = "../driver/offline_towns.rs"]
mod portable;
#[cfg(test)]
#[path = "../driver/offline_sections.rs"]
mod sections;
