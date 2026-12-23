//! The two selections and numbered saved groups have stable player slots.
//! Running then pending groups follow in command order. Every active member
//! must own its link back to the group before the checkpoint.
//! Neither a group arena key nor a formation registry handle crosses worlds.
use super::{attacks::Attack, group_lists::GroupLists, group_order::GroupOrder, UnitArchive};
use crate::ids::PlayerHandle;
use crate::{
    formations::units::{self as formations, EeFormationFields, FormationSource},
    ids::{GroupId, PlayerId, SavedUnitId},
    units::player_objects::{RtsUnitHandle, EE_UNITS_PLAYER_HOT_KEY_GROUPS},
    world::{group::GroupKind, unit::UnitsById, Player},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};
use std::collections::{BTreeMap, BTreeSet};

const SLOTS: usize = 2 + EE_UNITS_PLAYER_HOT_KEY_GROUPS;
const NONE: u8 = u8::MAX;
const OWNED: u8 = NONE - 1;
// EEU9 reserves the first index past the hot keys for an owned formation.
// EEUA needs that index for sharing with the first active group.
fn owned_tag(orders: bool) -> u8 {
    if orders {
        OWNED
    } else {
        SLOTS as u8
    }
}
type Counts = BTreeMap<i64, i64>;

fn handles(p: &Player) -> [u64; SLOTS] {
    let o = &p.objects;
    std::array::from_fn(|i| match i {
        0 => o.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw),
        1 => o.mSelectedGroup.map_or(0, crate::ids::GroupId::to_raw),
        _ => o.mGroups[i - 2].map_or(0, crate::ids::GroupId::to_raw),
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Missing,
    Owned(EeFormationFields),
    Shared(u8),
}

#[derive(Clone, Debug, PartialEq)]
struct Slot {
    order: Option<GroupOrder>,
    shape: Shape,
    members: Vec<SavedUnitId>,
    saved: u8,
    time: i32,
    sort: bool,
    flags: i32,
}

#[derive(Clone, Debug, PartialEq)]
struct Selection {
    views: [Option<SavedUnitId>; 2],
    lists: GroupLists,
    slots: Vec<Slot>,
}

impl Selection {
    fn extended(&self) -> bool {
        self.lists.extended() || self.slots.iter().any(|s| s.order.as_ref().is_some_and(|o| !o.destinations.is_empty()))
    }
    fn pristine(&self) -> bool {
        self.slots.len() == SLOTS
            && self.views == [None; 2]
            && self.slots.iter().all(|g| {
                g.members.is_empty()
                    && g.saved == NONE
                    && g.time == 0
                    && !g.sort
                    && g.flags == 0
                    && g.shape == Shape::Owned(EeFormationFields::default())
            })
    }

    fn retained(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.views.into_iter().flatten().chain(
            self.slots
                .iter()
                .flat_map(|g| g.members.iter().copied().chain(g.order.iter().flat_map(GroupOrder::targets))),
        )
    }

    fn capture(w: &World, p: &Player, ids: &UnitsById, with_group_routes: bool) -> Result<Option<Self>, &'static str> {
        let saved = |h| ids.saved(w, h).map_err(|_| "unresolved selection member");
        let view = |h| if h == 0 { Ok(None) } else { saved(h).map(Some) };
        let views = [view(p.objects.mViewedUnit.raw() as u64)?, view(p.objects.mSelectedViewedUnit.raw() as u64)?];
        let mut keys = handles(p).to_vec();
        let lists = p.group_lists.as_ref().map(|l| GroupLists::capture(l, &mut keys)).transpose()?.unwrap_or_default();
        // Two one-byte tags distinguish new and absent formations.
        if keys.len() > OWNED as usize {
            return Err("too many active groups");
        }
        if keys == [0; SLOTS] && views == [None; 2] {
            return Ok(None);
        }
        let mut seen = BTreeSet::new();
        let mut shapes = BTreeMap::new();
        let mut slots = Vec::with_capacity(keys.len());
        for (i, &key) in keys.iter().enumerate() {
            let group = w.groups().get_raw(key).ok_or("missing selection group")?;
            let active = i >= SLOTS;
            let expected = if active {
                (GroupKind::Active, 0)
            } else if i < 2 {
                (GroupKind::Selected, 0)
            } else {
                (GroupKind::Saved, i as i32 - 1)
            };
            if !seen.insert(key)
                || group.player != Some(p.handle())
                || (group.kind, group.index) != expected
                || group.references as usize
                    != 1 + if active { group.units.len() + usize::from(lists.finished(i - SLOTS)) } else { 0 }
                || (!active
                    && (group.goal.is_some() || !group.destinations.is_empty() || group.fields != Default::default()))
                || (!group.requests.is_empty() && (!active || !with_group_routes))
                || !group.u48.is_empty()
                || !group.u58.is_empty()
            {
                return Err("unsupported selection group");
            }
            let link = if group.saved_group == 0 {
                NONE
            } else {
                keys.iter().position(|&k| k == group.saved_group).ok_or("foreign saved selection")? as u8
            };
            let shape = match group.formation {
                None => Shape::Missing,
                Some(formation) => {
                    let (fields, references) = w.formations.snapshot(formation).ok_or("missing selection formation")?;
                    let (first, left) = shapes.entry(formation).or_insert((i as u8, references));
                    *left = left.checked_sub(1).ok_or("invalid formation reference count")?;
                    if *first == i as u8 {
                        Shape::Owned(fields)
                    } else {
                        Shape::Shared(*first)
                    }
                }
            };
            let mut counts = Counts::new();
            let mut members = Vec::new();
            let mut flags = 0;
            for &unit in &group.units {
                let id = saved(unit.raw_u64())?;
                if active
                    && w.units().get_by_handle(unit).and_then(|u| u.complex.mActiveGroup) != GroupId::from_raw(key)
                {
                    return Err("unlinked active member");
                }
                let class = w
                    .units()
                    .get_by_handle(unit)
                    .and_then(|u| u.unit.mUnitClass)
                    .and_then(|id| w.class(id))
                    .ok_or("missing selection class")?;
                flags |= class.fields.mKindFlags;
                *counts.entry(i64::from(class.fields.mUnitType as i32)).or_default() += 1;
                members.push(id);
            }
            if group.type_counts != counts || flags != group.kind_flags {
                return Err("stale selection cache");
            }
            let order = active.then(|| GroupOrder::capture(w, group, ids)).transpose()?;
            slots.push(Slot {
                order,
                members,
                shape,
                saved: link,
                time: group.change_time,
                sort: group.needs_sort,
                flags,
            });
        }
        if shapes.values().any(|&(_, left)| left != 0) {
            return Err("external formation references");
        }
        let selection = Self { views, lists, slots };
        Ok((!selection.pristine()).then_some(selection))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Selections(BTreeMap<PlayerId, Selection>);

impl Selections {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn has_orders(&self) -> bool {
        self.0.values().any(|s| s.slots.len() > SLOTS)
    }
    pub fn attacks(&self) -> impl Iterator<Item = (SavedUnitId, Attack)> + '_ {
        self.0.values().flat_map(|s| {
            s.slots.iter().filter_map(|slot| Some((*slot.members.first()?, slot.order.as_ref()?.attack()?)))
        })
    }
    pub fn patrol_goals(&self) -> impl Iterator<Item = (SavedUnitId, super::PatrolGoal)> + '_ {
        self.0.values().flat_map(|s| {
            s.slots.iter().filter_map(|slot| Some((*slot.members.first()?, slot.order.as_ref()?.patrol()?)))
        })
    }
    pub fn goal_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.values().flat_map(|s| s.slots.iter().filter_map(|slot| slot.order.as_ref()?.id()))
    }
    // In-place replacement cannot discard an active order without invoking
    // its cancellation callbacks. Reuse matching groups or install afresh.
    pub fn accepts(&self, current: &Self) -> bool {
        current.0.iter().all(|(seat, s)| s.slots.len() == SLOTS || self.0.get(seat) == Some(s))
    }
    pub fn seats(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.0.keys().copied()
    }

    pub fn capture(
        world: &World,
        ids: &UnitsById,
        player: Option<PlayerId>,
        extra: &mut BTreeMap<SavedUnitId, (u32, u32)>,
        with_group_routes: bool,
    ) -> Result<Self, &'static str> {
        if world.executing_local_selection {
            return Err("selection command in progress");
        }
        let mut result = Self::default();
        for (id, p) in world.players().filter(|(id, _)| player.is_none_or(|slot| slot == *id)) {
            if let Some(selection) = Selection::capture(world, p, ids, with_group_routes)? {
                if player.is_some() {
                    return Err("selection requires a complete roster");
                }
                for unit in selection.retained() {
                    let (count, _) = extra.get_mut(&unit).ok_or("missing selection reference")?;
                    *count = count.checked_sub(1).ok_or("missing selection reference")?;
                }
                result.0.insert(id, selection);
            }
        }
        let expected = result.0.values().flat_map(|s| &s.slots[SLOTS..]).map(|s| s.members.len()).sum::<usize>();
        let linked = world
            .units()
            .iter()
            .filter(|(_, u)| u.complex.mActiveGroup.is_some() && player.is_none_or(|seat| u.rts.mPlayer == Some(seat)))
            .count();
        if linked != expected {
            return Err("unowned active membership");
        }
        Ok(result)
    }

    pub fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        for (owner, selection) in &self.0 {
            if archive.player.is_some()
                || selection.pristine()
                || selection.retained().any(|id| !archive.rows.contains_key(&id))
            {
                return Err("invalid selection roster");
            }
            let mut joined = BTreeSet::new();
            for (i, g) in selection.slots.iter().enumerate() {
                if g.order.as_ref().is_some_and(|o| !o.valid(&g.members, selection.lists.finished(i - SLOTS))) {
                    return Err("invalid active order");
                }
                if let Some(a) = g.order.as_ref().and_then(GroupOrder::attack) {
                    if archive.rows[&a.target].idle.is_none() {
                        return Err("invalid group attack target");
                    }
                }
                if g.saved != NONE && (i >= 2 || !(2..SLOTS).contains(&(g.saved as usize))) {
                    return Err("invalid selection hot key");
                }
                match &g.shape {
                    Shape::Shared(n)
                        if *n as usize >= i || !matches!(selection.slots[*n as usize].shape, Shape::Owned(_)) =>
                    {
                        return Err("invalid shared formation")
                    }
                    Shape::Owned(f)
                        if !(0..8).contains(&f.mType)
                            || f.mMinRadius < 0.
                            || !f
                                .mOrientation
                                .iter()
                                .flatten()
                                .chain(&f.mCenter)
                                .chain([&f.mHeading, &f.mMinRadius])
                                .all(|v| v.is_finite()) =>
                    {
                        return Err("invalid selection formation")
                    }
                    _ => {}
                }
                let mut seen = BTreeSet::new();
                for member in &g.members {
                    let row = &archive.rows[member];
                    if row.binding.owner != *owner
                        || row.binding.class.is_none()
                        || row.idle.is_none()
                        || !seen.insert(member)
                        || (i >= SLOTS && !joined.insert(member))
                    {
                        return Err("invalid selection member");
                    }
                }
            }
        }
        Ok(())
    }

    pub fn check_content(&self, world: &World, archive: &UnitArchive) -> Result<(), &'static str> {
        for (id, s) in &self.0 {
            if world.player(*id).is_none() {
                return Err("missing selection owner");
            }
            for group in &s.slots {
                let mut flags = 0;
                for member in &group.members {
                    let class = archive.rows[member].binding.class.as_ref().expect("validated class");
                    flags |= world.class(class.id).ok_or("missing selection class")?.fields.mKindFlags;
                }
                if flags != group.flags {
                    return Err("changed selection flags");
                }
            }
        }
        Ok(())
    }

    pub fn restore(&self, w: &mut World, ids: &UnitsById, prior: &Self) {
        let seats = self.seats().chain(prior.seats()).collect::<BTreeSet<_>>();
        for seat in seats {
            let current = prior.0.get(&seat);
            let desired = self.0.get(&seat);
            if current == desired {
                // Row::apply clears counted attackers even for a reused order.
                for slot in desired.into_iter().flat_map(|s| &s.slots) {
                    if let Some(a) = slot.order.as_ref().and_then(GroupOrder::attack) {
                        a.restore_target_count(w, ids.resolve(a.target).unwrap());
                    }
                }
                continue;
            }
            // All releases are backed by validated membership and a separate
            // live roster hold. No release here can retire a unit or reenter.
            if let Some(old) = current {
                for member in old.retained() {
                    let key = ids.resolve(member).unwrap();
                    let left = w.units_mut().release_holder(key).unwrap();
                    assert!(left > 0);
                }
            }
            w.initialize_player_groups(seat);
            let mut keys = handles(w.player(seat).unwrap()).to_vec();
            let owner = w.player_handle(seat);
            if let Some(selection) = desired {
                for (i, slot) in selection.slots[SLOTS..].iter().enumerate() {
                    let order = slot.order.as_ref().unwrap();
                    let key = crate::units::group_obj::new_active_group(w, PlayerHandle::from_u64(owner));
                    let goal = order.bind(w, ids, &slot.members);
                    let group = w.groups_mut().get_mut(key).unwrap();
                    group.fields = order.fields;
                    group.goal = goal;
                    group.references += slot.members.len() as u32 + u32::from(selection.lists.finished(i));
                    group.destinations.clone_from(&order.destinations);
                    keys.push(key.to_raw());
                }
                selection.lists.restore(w.player_mut(seat).unwrap().group_lists.as_mut().unwrap(), &keys[SLOTS..]);
            }
            let mut retain = |member| {
                let key = ids.resolve(member).unwrap();
                w.units_mut().add_holder(key).unwrap();
                w.units().handle_of(key).unwrap()
            };
            let [view, network] = desired
                .map_or([None; 2], |s| s.views)
                .map(|id| RtsUnitHandle::from_raw(id.map_or(0, &mut retain) as usize));
            let p = w.player_mut(seat).unwrap();
            p.objects.mViewedUnit = view;
            p.objects.mSelectedViewedUnit = network;

            for (i, &key) in keys.iter().enumerate() {
                let slot = desired.map(|s| &s.slots[i]);
                let initial = Shape::Owned(EeFormationFields::default());
                match slot.map_or(&initial, |g| &g.shape) {
                    Shape::Owned(f) => {
                        let shape = formations::replace_group_in(
                            w,
                            crate::ids::GroupId::from_raw(key).unwrap(),
                            FormationSource::New(f.mType),
                        );
                        *formations::formation_fields_mut_in(w, shape) = *f;
                    }
                    Shape::Missing => {
                        formations::replace_group_in(
                            w,
                            crate::ids::GroupId::from_raw(key).unwrap(),
                            FormationSource::Shared(None),
                        );
                    }
                    Shape::Shared(index) => {
                        formations::replace_group_in(
                            w,
                            crate::ids::GroupId::from_raw(key).unwrap(),
                            FormationSource::FromGroup(crate::ids::GroupId::from_raw(keys[*index as usize]).unwrap()),
                        );
                    }
                }
                let mut members = Vec::new();
                let mut counts = Counts::new();
                for &id in slot.into_iter().flat_map(|g| &g.members) {
                    let unit = ids.resolve(id).unwrap();
                    w.units_mut().add_holder(unit).unwrap();
                    if i >= SLOTS {
                        w.units_mut().get_mut(unit).unwrap().complex.mActiveGroup = GroupId::from_raw(key);
                    }
                    let row = w.units().get(unit).unwrap();
                    let class = w.class(row.unit.mUnitClass.unwrap()).unwrap();
                    *counts.entry(i64::from(class.fields.mUnitType as i32)).or_default() += 1;
                    members.extend(row.key());
                }
                let group = w.groups_mut().get_raw_mut(key).unwrap();
                group.units = members;
                group.type_counts = counts;
                group.kind_flags = slot.map_or(0, |g| g.flags);
                group.needs_sort = slot.is_some_and(|g| g.sort);
                group.change_time = slot.map_or(0, |g| g.time);
                group.saved_group = slot.filter(|g| g.saved != NONE).map_or(0, |g| keys[g.saved as usize]);
            }
        }
    }

    pub fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        f.write_u8(self.0.len() as u8)?;
        let orders = self.has_orders();
        for (&seat, s) in &self.0 {
            f.write_u8(seat.raw())?;
            for view in s.views {
                f.write_u32(view.map_or(u32::MAX, SavedUnitId::raw))?;
            }
            let extended = s.extended();
            if orders {
                s.lists.write(f, s.slots.len() - SLOTS, extended)?;
            }
            for slot in &s.slots {
                if let Some(order) = &slot.order {
                    order.write(f, extended)?;
                }
                f.write_u8(slot.saved)?;
                f.write_i32(slot.time)?;
                f.write_i32(slot.flags)?;
                f.write_u8(u8::from(slot.sort))?;
                match &slot.shape {
                    Shape::Missing => f.write_u8(NONE)?,
                    Shape::Shared(index) => f.write_u8(*index)?,
                    Shape::Owned(shape) => {
                        f.write_u8(owned_tag(orders))?;
                        f.write_u8(shape.mType as u8)?;
                        f.write_u8(u8::from(shape.mB5C))?;
                        for &v in shape
                            .mOrientation
                            .iter()
                            .flatten()
                            .chain(&shape.mCenter)
                            .chain([&shape.mHeading, &shape.mMinRadius])
                        {
                            f.write_f32(v)?;
                        }
                    }
                }
                f.write_u32(slot.members.len() as u32)?;
                for id in &slot.members {
                    f.write_u32(id.raw())?;
                }
            }
        }
        Ok(())
    }
    pub fn read(f: &mut MemoryBuffer, rows: usize, orders: bool) -> ee_base::fs::Result<Self> {
        let flag = |f: &mut MemoryBuffer| match f.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Failed),
        };
        let mut result = Self::default();
        let n = f.read_u8()?;
        if n == 0 || n as usize > PlayerId::MAX_SLOTS {
            return Err(Error::Failed);
        }
        for _ in 0..n {
            let seat = PlayerId::new(f.read_u8()?).ok_or(Error::Failed)?;
            if result.0.last_key_value().is_some_and(|(&key, _)| seat <= key) {
                return Err(Error::Failed);
            }
            let views = [f.read_u32()?, f.read_u32()?].map(|id| (id != u32::MAX).then_some(SavedUnitId::new(id)));
            let (lists, active, extended) =
                if orders { GroupLists::read(f)? } else { (GroupLists::default(), 0, false) };
            let count = SLOTS + active;
            if count > OWNED as usize {
                return Err(Error::Failed);
            }
            let mut slots = Vec::with_capacity(count);
            for index in 0..count {
                let order = (index >= SLOTS).then(|| GroupOrder::read(f, extended, rows)).transpose()?;
                let saved = f.read_u8()?;
                let time = f.read_i32()?;
                let flags = f.read_i32()?;
                let sort = flag(f)?;
                let shape = match f.read_u8()? {
                    NONE => Shape::Missing,
                    tag if tag == owned_tag(orders) => {
                        let mut shape =
                            EeFormationFields { mType: i32::from(f.read_u8()?), mB5C: flag(f)?, ..Default::default() };
                        for v in shape
                            .mOrientation
                            .iter_mut()
                            .flatten()
                            .chain(&mut shape.mCenter)
                            .chain([&mut shape.mHeading, &mut shape.mMinRadius])
                        {
                            *v = f.read_f32()?;
                        }
                        Shape::Owned(shape)
                    }
                    index => Shape::Shared(index),
                };
                let count = f.read_u32()? as usize;
                if count > rows {
                    return Err(Error::Failed);
                }
                let mut members = Vec::with_capacity(count);
                for _ in 0..count {
                    members.push(SavedUnitId::new(f.read_u32()?));
                }
                slots.push(Slot { order, shape, members, saved, time, flags, sort });
            }
            let selection = Selection { views, lists, slots };
            if selection.extended() != extended {
                return Err(Error::Failed);
            }
            result.0.insert(seat, selection);
        }
        if result.has_orders() != orders {
            return Err(Error::Failed);
        }
        Ok(result)
    }
}
