//! Patrol numbers are shared by all players. The player list owns the route,
//! each listed point holds a backlink, and towns and goals add their own holds.
//! Point order is significant for both traversal and closest-point ties.
use super::{PlayerId, SavedUnitId, UnitArchive, UnitsById, World};
use crate::ids::PatrolGroupId;
use crate::units::{patrol_group::GroupFields, player_lists::PlayerList, select::EE_UNIT_TYPE_PATH_POINT};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
struct Route {
    fields: GroupFields,
    points: Vec<SavedUnitId>,
    // Towns are installed separately, before units. The numeric identifier
    // survives vacant slots, allocator changes and route number zero.
    towns: Vec<i32>,
    references: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Patrols {
    next: u32,
    lists: BTreeMap<PlayerId, Vec<Route>>,
}

fn town_handle(world: &World, seat: PlayerId, id: i32) -> Result<u64, &'static str> {
    let player = world.player(seat).ok_or("missing patrol owner")?;
    let lists = player.lists.as_deref().ok_or("missing patrol owner lists")?;
    let mut found = None;
    for &handle in &lists[PlayerList::Towns] {
        if handle == 0 {
            continue;
        }
        let town = &world.towns().get(handle).ok_or("missing patrol town")?.town;
        if town.mTownID != id {
            continue;
        }
        if town.mPlayer.raw() as u64 != player.as_handle() || found.is_some() {
            return Err("ambiguous patrol town");
        }
        found = Some(handle);
    }
    found.ok_or("missing patrol town")
}

impl Patrols {
    pub(super) fn present(&self) -> bool {
        self.next != 0 || !self.lists.is_empty()
    }

    pub(super) fn seats(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.lists.keys().copied()
    }

    pub(super) fn capture(world: &World, ids: &UnitsById, player: Option<PlayerId>) -> Result<Self, &'static str> {
        let groups = world.patrol_groups();
        let mut saved = Self::default();
        let mut seen = BTreeSet::new();
        let mut backlinks = 0;
        for (seat, p) in world.players().filter(|(seat, _)| player.is_none_or(|id| id == *seat)) {
            let Some(lists) = p.lists.as_deref() else { continue };
            let mut links = BTreeMap::<u64, Vec<i32>>::new();
            for &handle in &lists[PlayerList::Towns] {
                if handle == 0 {
                    continue;
                }
                let town = &world.towns().get(handle).ok_or("missing patrol town")?.town;
                if let Some(group) = town.mPatrolGroup {
                    if town_handle(world, seat, town.mTownID)? != handle {
                        return Err("mismatched patrol town");
                    }
                    links.entry(group.to_raw()).or_default().push(town.mTownID);
                }
            }
            for &raw in &lists[PlayerList::Patrols] {
                if player.is_some() {
                    return Err("patrols require a full unit archive");
                }
                if !seen.insert(raw) {
                    return Err("duplicate player patrol");
                }
                let route =
                    PatrolGroupId::from_raw(raw).and_then(|id| groups.get(id)).ok_or("missing player patrol")?;
                let mut points = Vec::new();
                for &handle in route.points() {
                    let point = world.units().get_by_handle(handle).ok_or("missing patrol point")?;
                    if point.complex.mPatrolGroup.map(|id| id.to_raw()) != Some(raw) || point.rts.mPlayer != Some(seat)
                    {
                        return Err("mismatched patrol point");
                    }
                    points.push(ids.saved(world, handle.raw_u64()).map_err(|_| "unknown patrol point")?);
                    backlinks += 1;
                }
                let fields =
                    GroupFields { id: route.id(), is_loop: route.is_loop(), is_town_patrol: route.is_town_patrol() };
                let references = route.references().try_into().map_err(|_| "too many patrol references")?;
                let mut towns = links.remove(&raw).unwrap_or_default();
                towns.sort_unstable();
                saved.lists.entry(seat).or_default().push(Route { fields, points, towns, references });
            }
            if !links.is_empty() {
                return Err("unlisted town patrol");
            }
        }
        if player.is_none() {
            if seen.len() != groups.len() {
                return Err("unlisted patrol route");
            }
            saved.next = groups.cursor();
        }
        if backlinks
            != world
                .units()
                .iter()
                .filter(|(_, u)| u.complex.mPatrolGroup.is_some() && player.is_none_or(|id| u.rts.mPlayer == Some(id)))
                .count()
        {
            return Err("unlisted patrol point");
        }
        Ok(saved)
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        if archive.player.is_some() && self.present() {
            return Err("partial archive contains patrols");
        }
        let mut routes = BTreeMap::new();
        let mut towns = BTreeSet::new();
        let mut points = BTreeMap::new();
        for (&owner, list) in &self.lists {
            for route in list {
                let id = route.fields.id;
                if id >= self.next
                    || route.points.is_empty()
                    || routes.insert(id, (owner, route, 1 + route.points.len() + route.towns.len())).is_some()
                {
                    return Err("invalid patrol route");
                }
                if !route.towns.is_sorted() || route.towns.iter().any(|&town| town <= 0 || !towns.insert(town)) {
                    return Err("invalid patrol town");
                }
                for &point in &route.points {
                    let row = archive.rows.get(&point).ok_or("missing patrol point")?;
                    if point.player() != Some(owner)
                        || row.binding.owner != owner
                        || row.idle.is_none()
                        || row.binding.class.as_ref().is_none_or(|class| class.kind != EE_UNIT_TYPE_PATH_POINT as u32)
                        || points.insert(point, id).is_some()
                    {
                        return Err("invalid patrol point");
                    }
                }
            }
        }
        for (actor, goal) in archive.patrol_goals() {
            let (owner, _, holds) = routes.get_mut(&goal.route).ok_or("missing goal patrol")?;
            if actor.player() != Some(*owner)
                || goal.target.is_some_and(|point| points.get(&point) != Some(&goal.route))
            {
                return Err("mismatched patrol goal");
            }
            *holds += 1;
        }
        if routes.values().any(|(_, route, holds)| *holds != route.references as usize) {
            return Err("unaccounted patrol references");
        }
        Ok(())
    }

    pub(super) fn preflight(&self, world: &World) -> Result<(), &'static str> {
        if !world.patrol_groups().is_empty()
            || world.patrol_groups().cursor() != 0
            || world
                .players()
                .any(|(_, p)| p.lists.as_deref().is_some_and(|lists| !lists[PlayerList::Patrols].is_empty()))
        {
            return Err("destination patrols already initialized");
        }
        if self.seats().any(|seat| world.player(seat).and_then(|p| p.lists.as_deref()).is_none()) {
            return Err("missing patrol owner lists");
        }
        for (&seat, routes) in &self.lists {
            for &id in routes.iter().flat_map(|route| &route.towns) {
                let handle = town_handle(world, seat, id)?;
                if world.towns().get(handle).unwrap().town.mPatrolGroup.is_some() {
                    return Err("town already has a patrol");
                }
            }
        }
        Ok(())
    }

    pub(super) fn apply(&self, world: &mut World, ids: &UnitsById) {
        world.patrol_groups_mut().restore_cursor(self.next);
        for (&seat, list) in &self.lists {
            for route in list {
                let keys = route.points.iter().map(|&point| ids.resolve(point).expect("installed patrol point"));
                let handles = keys.clone().map(|key| world.units().key_of(key).unwrap()).collect();
                let group = world.patrol_groups_mut().restore_listed(route.fields, handles);
                world.player_mut(seat).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Patrols].push(group.to_raw());
                for &id in &route.towns {
                    let handle = town_handle(world, seat, id).expect("validated patrol town");
                    world.towns_mut().get_mut(handle).unwrap().town.mPatrolGroup = Some(group);
                    world.patrol_groups_mut().get_mut(group).unwrap().retain();
                }
                for key in keys {
                    world.units_mut().get_mut(key).unwrap().complex.mPatrolGroup = Some(group);
                }
            }
        }
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> Result<(), &'static str> {
        self.encode(file).map_err(|_| "cannot write patrol routes")
    }

    fn encode(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        file.write_u32(self.next)?;
        file.write_u8(self.lists.len() as u8)?;
        for (&owner, list) in &self.lists {
            file.write_u8(owner.raw())?;
            file.write_u32(list.len() as u32)?;
            for route in list {
                file.write_u32(route.fields.id)?;
                file.write_u8(
                    u8::from(route.fields.is_loop)
                        | (u8::from(route.fields.is_town_patrol) << 1)
                        | (u8::from(!route.towns.is_empty()) << 2),
                )?;
                file.write_u32(route.references)?;
                file.write_u32(route.points.len() as u32)?;
                for point in &route.points {
                    file.write_u32(point.raw())?;
                }
                if !route.towns.is_empty() {
                    file.write_u32(route.towns.len() as u32)?;
                    for &town in &route.towns {
                        file.write_i32(town)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, rows: usize) -> Result<Self, &'static str> {
        let next = file.read_u32().map_err(|_| "missing patrol cursor")?;
        let seats = file.read_u8().map_err(|_| "missing patrol list count")?;
        if next == 0 {
            return Err("invalid patrol cursor");
        }
        let mut lists = BTreeMap::new();
        let mut remaining = rows;
        for _ in 0..seats {
            let owner =
                PlayerId::new(file.read_u8().map_err(|_| "missing patrol owner")?).ok_or("invalid patrol owner")?;
            let count = file.read_u32().map_err(|_| "missing patrol count")? as usize;
            if count == 0 || count > remaining || lists.last_key_value().is_some_and(|(&last, _)| last >= owner) {
                return Err("invalid patrol list");
            }
            let mut list = Vec::new();
            for _ in 0..count {
                let id = file.read_u32().map_err(|_| "missing patrol ID")?;
                let flags = file.read_u8().map_err(|_| "missing patrol flags")?;
                let references = file.read_u32().map_err(|_| "missing patrol references")?;
                let n = file.read_u32().map_err(|_| "missing patrol length")? as usize;
                if flags > 7 || n == 0 || n > remaining {
                    return Err("invalid patrol data");
                }
                remaining -= n;
                let fields = GroupFields { id, is_loop: flags & 1 != 0, is_town_patrol: flags & 2 != 0 };
                let mut points = Vec::new();
                for _ in 0..n {
                    points.push(SavedUnitId::new(file.read_u32().map_err(|_| "missing patrol point")?));
                }
                let mut towns = Vec::new();
                if flags & 4 != 0 {
                    let count = file.read_u32().map_err(|_| "missing patrol town count")?;
                    if count == 0 || count >= references {
                        return Err("invalid patrol town count");
                    }
                    for _ in 0..count {
                        towns.push(file.read_i32().map_err(|_| "missing patrol town")?);
                    }
                }
                list.push(Route { fields, points, towns, references });
            }
            lists.insert(owner, list);
        }
        Ok(Self { next, lists })
    }
}
