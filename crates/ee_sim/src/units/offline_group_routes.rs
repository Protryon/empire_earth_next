//! Stable owners of graph searches submitted by active movement groups.
//! Request handles and manager IDs can change. The group map key controls
//! polling order and survives reload, as in the normal group save.
use super::sections::Reader;
use crate::{
    astar::request,
    ids::{PathRequestId, SavedUnitId},
    units::group_obj::PathRequest,
    world::unit::UnitsById,
    World,
};
use std::collections::{BTreeMap, BTreeSet};

type LiveRequests = Vec<(u32, PathRequestId)>;

#[derive(Default)]
pub(crate) struct GroupRoutes {
    next: i32,
    owners: BTreeMap<u32, Vec<i32>>,
}

impl GroupRoutes {
    pub fn capture(w: &World) -> Result<(Self, LiveRequests), &'static str> {
        let mut routes = Self::default();
        let mut handles = Vec::new();
        let mut seen = BTreeSet::new();
        for (_, p) in w.players() {
            let Some(lists) = &p.group_lists else {
                continue;
            };
            for &id in lists.running.iter().chain(&lists.pending) {
                if !seen.insert(id) {
                    continue;
                }
                let g = w.groups().get(id).ok_or("missing route group")?;
                for (&key, path) in &g.requests {
                    let key = u32::try_from(key).map_err(|_| "invalid group path key")?;
                    if path.flags_player != 0
                        || path.flags != [0; 17]
                        || path.l30 != 0
                        || routes.owners.insert(key, path.unit_ids.clone()).is_some()
                    {
                        return Err("unsupported group path metadata");
                    }
                    let (id, record) = path
                        .path
                        .and_then(|id| Some((id, request::get_in(w, id)?)))
                        .ok_or("missing live group path")?;
                    if record.r.flags_player != 0 || record.r.player != p.rts.mPlayerID as i32 {
                        return Err("invalid group path owner");
                    }
                    handles.push((key, id));
                }
            }
        }
        if !handles.is_empty() {
            routes.next =
                w.path_manager.as_ref().and_then(|pm| pm.request_cursor()).ok_or("missing group path manager")?;
            routes.bindings(w, false)?;
        }
        Ok((routes, handles))
    }

    // Each member is present in one route only. Resolve through the
    // installed roster, even when the group arena has a different order.
    fn bindings(&self, w: &World, install: bool) -> Result<BTreeMap<u32, u64>, &'static str> {
        let ids = UnitsById::read(w);
        let mut seen = BTreeSet::new();
        let mut groups = BTreeMap::new();
        for (&key, members) in &self.owners {
            if members.is_empty() || i64::from(key) >= i64::from(self.next) {
                return Err("invalid group path sequence");
            }
            let mut owner = None;
            for &id in members {
                let unit = ids.resolve(SavedUnitId::new(id as u32)).map_err(|_| "missing route member")?;
                let actor = w.units().get(unit).ok_or("missing route member")?;
                let group = actor.complex.mActiveGroup.ok_or("missing route membership")?.to_raw();
                // Selections checks both sides of every active link.
                if !seen.insert(id) || owner.replace(group).is_some_and(|prior| prior != group) {
                    return Err("inconsistent group path membership");
                }
            }
            let group = owner.ok_or("empty group path")?;
            let g = w.groups().get_raw(group).ok_or("missing route group")?;
            if install {
                if !g.requests.is_empty() {
                    return Err("destination already has group paths");
                }
            } else if g.requests.get(&i64::from(key)).is_none_or(|route| route.unit_ids != *members) {
                return Err("inconsistent group path membership");
            }
            groups.insert(key, group);
        }
        Ok(groups)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = self.next.to_le_bytes().to_vec();
        for (&key, members) in &self.owners {
            bytes.extend(key.to_le_bytes());
            bytes.extend((members.len() as u32).to_le_bytes());
            for id in members {
                bytes.extend(id.to_le_bytes());
            }
        }
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut input = Reader(bytes);
        let next = i32::from_le_bytes(input.read()?);
        let mut owners = BTreeMap::new();
        while !input.0.is_empty() {
            let key = u32::from_le_bytes(input.read()?);
            if owners.last_key_value().is_some_and(|(&last, _)| last >= key) {
                return Err("unordered group paths");
            }
            let mut members = Vec::new();
            for _ in 0..u32::from_le_bytes(input.read()?) {
                members.push(i32::from_le_bytes(input.read()?));
            }
            owners.insert(key, members);
        }
        if owners.is_empty() {
            return Err("empty group route archive");
        }
        Ok(Self { next, owners })
    }

    /// Reject stale holders or a mismatched graph before spending any
    /// request IDs. Re-resolve members during installation after callbacks.
    pub(crate) fn accepts(&self, world: &World, keys: &BTreeSet<u32>) -> bool {
        self.owners.keys().eq(keys) && self.bindings(world, true).is_ok()
    }

    pub fn install(self, w: &mut World, handles: &BTreeMap<u32, PathRequestId>) -> Result<(), &'static str> {
        if self.owners.keys().ne(handles.keys()) {
            return Err("group path set mismatch");
        }
        let groups = self.bindings(w, true)?;
        for (&key, &handle) in handles {
            let record = request::get_in(w, handle).ok_or("missing restored route")?;
            let player = w.groups().get_raw(groups[&key]).unwrap().player;
            if w.player_by_handle(player).is_none_or(|p| record.r.player != p.rts.mPlayerID as i32) {
                return Err("restored path player mismatch");
            }
        }
        if !w.path_manager.as_mut().is_some_and(|pm| pm.restore_request_cursor(self.next)) {
            return Err("invalid group path cursor");
        }
        for (key, unit_ids) in self.owners {
            let g = w.groups_mut().get_raw_mut(groups[&key]).unwrap();
            g.requests
                .insert(i64::from(key), PathRequest { path: Some(handles[&key]), unit_ids, ..Default::default() });
        }
        Ok(())
    }
}
