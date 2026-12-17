//! Patrol numbers are shared by all players. The player list owns the route,
//! each listed point holds a backlink, and installed goals add their own holds.
//! Point order is significant for both traversal and closest-point ties.
use super::{PlayerId, SavedUnitId, UnitArchive, UnitsById, World};
use crate::units::{patrol_group::GroupFields, player_lists::PlayerList, select::EE_UNIT_TYPE_PATH_POINT};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
struct Route {
    fields: GroupFields,
    points: Vec<SavedUnitId>,
    references: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Patrols {
    next: u32,
    lists: BTreeMap<PlayerId, Vec<Route>>,
}

impl Patrols {
    pub(super) fn present(&self) -> bool {
        self.next != 0 || !self.lists.is_empty()
    }

    pub(super) fn seats(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.lists.keys().copied()
    }

    pub(super) fn capture(
        world: &World,
        ids: &UnitsById,
        player: Option<PlayerId>,
        // The route borrows its points. Only a goal targeting a point holds that unit.
        _extra: &mut BTreeMap<SavedUnitId, (u32, u32)>,
    ) -> Result<Self, &'static str> {
        let groups = world.patrol_groups();
        let mut saved = Self::default();
        let mut seen = BTreeSet::new();
        let mut backlinks = 0;
        for (seat, p) in world.players().filter(|(seat, _)| player.is_none_or(|id| id == *seat)) {
            let Some(lists) = p.lists.as_deref() else { continue };
            for &raw in &lists[PlayerList::Patrols] {
                if player.is_some() {
                    return Err("patrols require a full unit archive");
                }
                if !seen.insert(raw) {
                    return Err("duplicate player patrol");
                }
                let route = groups.get_raw(raw).ok_or("missing player patrol")?;
                let mut points = Vec::new();
                for &handle in route.points() {
                    let point = world.units().get_by_handle(handle).ok_or("missing patrol point")?;
                    if point.complex.mPatrolGroup.map(|id| id.to_raw()) != Some(raw) || point.rts.mPlayer != Some(seat)
                    {
                        return Err("mismatched patrol point");
                    }
                    points.push(ids.saved(world, handle).map_err(|_| "unknown patrol point")?);
                    backlinks += 1;
                }
                let fields =
                    GroupFields { id: route.id(), is_loop: route.is_loop(), is_town_patrol: route.is_town_patrol() };
                let references = route.references().try_into().map_err(|_| "too many patrol references")?;
                saved.lists.entry(seat).or_default().push(Route { fields, points, references });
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
        let mut points = BTreeMap::new();
        for (&owner, list) in &self.lists {
            for route in list {
                let id = route.fields.id;
                if id >= self.next
                    || route.points.is_empty()
                    || routes.insert(id, (owner, route, 1 + route.points.len())).is_some()
                {
                    return Err("invalid patrol route");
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
        Ok(())
    }

    pub(super) fn apply(&self, world: &mut World, ids: &UnitsById) {
        world.patrol_groups_mut().restore_cursor(self.next);
        for (&seat, list) in &self.lists {
            for route in list {
                let keys = route.points.iter().map(|&point| ids.resolve(point).expect("installed patrol point"));
                let handles = keys.clone().map(|key| world.units().handle_of(key).unwrap()).collect();
                let group = world.patrol_groups_mut().restore_listed(route.fields, handles);
                world.player_mut(seat).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Patrols].push(group.to_raw());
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
                file.write_u8(u8::from(route.fields.is_loop) | (u8::from(route.fields.is_town_patrol) << 1))?;
                file.write_u32(route.references)?;
                file.write_u32(route.points.len() as u32)?;
                for point in &route.points {
                    file.write_u32(point.raw())?;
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
                if flags > 3 || n == 0 || n > remaining {
                    return Err("invalid patrol data");
                }
                remaining -= n;
                let fields = GroupFields { id, is_loop: flags & 1 != 0, is_town_patrol: flags & 2 != 0 };
                let mut points = Vec::new();
                for _ in 0..n {
                    points.push(SavedUnitId::new(file.read_u32().map_err(|_| "missing patrol point")?));
                }
                list.push(Route { fields, points, references });
            }
            lists.insert(owner, list);
        }
        Ok(Self { next, lists })
    }
}
