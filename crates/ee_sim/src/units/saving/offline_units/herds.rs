//! Herd fields are checkpointed after pointer repair. Keep the player's
//! traversal order and exact territory, including its registered serial.
//! Members, leader and prey own independent references, even when aliased.
use super::{FsFile, FsWrite, MemoryBuffer, PlayerId, SavedUnitId, UnitArchive, UnitsById, World};
use crate::{
    astar::{
        cm_io,
        world_view::{search_terrain, search_terrain_mut},
    },
    cp::herd::EeHerdFields,
    ids::{AreaRef, HerdHandle},
    units::obj_fields::ImageLink,
};
use ee_base::fs::{self, Error::Failed};
use ee_data::tables::EeDataAnimalFields;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Herds {
    counter: u16,
    groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    owner: PlayerId,
    animal: [u32; 23],
    serial: u32,
    graze_bound: bool,
    area: Vec<u8>,
    // Player and animal handles cleared. Media values are source tags.
    fields: EeHerdFields,
}

fn animal(a: EeDataAnimalFields) -> [u32; 23] {
    let bits = [
        a.has_parental_vengeance,
        a.has_group_attack,
        a.has_group_flee,
        a.b83,
        a.b84,
        a.breeds,
        a.is_predator,
        a.has_leader,
        a.b88,
        a.b89,
    ]
    .into_iter()
    .enumerate()
    .fold(0, |bits, (i, b)| bits | (u32::from(b) << i));
    [
        a.f28.to_bits(),
        a.l2c as u32,
        a.newborn_growth.to_bits(),
        a.growth_step.to_bits(),
        a.unit_type as u32,
        a.animal_id as u32,
        a.min_herd_size as u32,
        a.max_herd_size as u32,
        a.min_birth_interval as u32,
        a.max_birth_interval as u32,
        a.min_hunt_interval as u32,
        a.max_hunt_interval as u32,
        a.min_territory_margin as u32,
        a.max_territory_margin as u32,
        a.min_graze_time as u32,
        a.max_graze_time as u32,
        a.herd_radius as u32,
        a.grow_interval as u32,
        a.min_rest_interval as u32,
        a.max_rest_interval as u32,
        a.min_follow_interval as u32,
        a.max_follow_interval as u32,
        bits,
    ]
}

fn handles(world: &World, owner: PlayerId) -> &[Option<HerdHandle>] {
    world.player(owner).and_then(|p| p.lists.as_deref()).map_or(&[], |l| &l.herds)
}

impl Group {
    fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        let f = &self.fields;
        f.lists.member_ids().chain(f.leader).chain(f.target)
    }

    fn check(&self, world: &World, archive: &UnitArchive) -> Result<(), &'static str> {
        if world.player(self.owner).is_none() {
            return Err("missing herd player");
        }
        let h = world.data().animal_handle(self.fields.animal_id as i32);
        if world.data().animal_fields(h).map(animal) != Some(self.animal) {
            return Err("different herd animal");
        }
        for &member in &self.fields.lists.units {
            let id = member.ok_or("missing herd member")?;
            let row = archive.rows.get(&id).ok_or("invalid herd member")?;
            let class = row.binding.class.as_ref().and_then(|c| world.class(c.id)).ok_or("missing herd class")?;
            if class.fields.animal_id as u32 != self.fields.animal_id {
                return Err("different herd class");
            }
        }
        Ok(())
    }
}

impl Herds {
    pub(super) fn present(&self) -> bool {
        self.counter != 0 || !self.groups.is_empty()
    }

    pub(super) fn seats(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.groups.iter().map(|g| g.owner)
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.groups.iter().flat_map(Group::targets)
    }

    pub(super) fn capture(world: &World, player: Option<PlayerId>) -> Result<Self, &'static str> {
        if let Some(seat) = player {
            if !handles(world, seat).is_empty()
                || world.units().iter().any(|(_, u)| u.rts.player == Some(seat) && u.complex.herd.is_some())
            {
                return Err("herds require a full roster");
            }
            return Ok(Self::default());
        }
        let mut links = BTreeMap::new();
        let mut groups = Vec::new();
        let mut seen = BTreeSet::new();
        let terrain = search_terrain(world);
        for (owner, player) in world.players() {
            for &handle in handles(world, owner) {
                let handle = handle.ok_or("missing herd")?;
                let mut f = world.areas().herd_fields(handle).ok_or("missing herd")?.clone();
                if !seen.insert(handle)
                    || f.player != ImageLink::to(player.key())
                    || f.path_request.is_some()
                    || f.lists.loaded_tiles.is_some()
                    || f.animal != world.data().animal_handle(f.animal_id as i32)
                {
                    return Err("invalid or pending herd");
                }
                let data = world.data().animal_fields(f.animal).ok_or("missing herd animal")?;
                for &member in &f.lists.units {
                    let member = member.ok_or("missing herd member")?;
                    if links.insert(member, handle).is_some() {
                        return Err("duplicate herd member");
                    }
                    let u = crate::units::ffi::resolve_unit_in(world, member.raw()).ok_or("missing herd member")?;
                    if u.unit
                        .unit_class
                        .and_then(|id| world.class(id))
                        .is_none_or(|c| c.fields.animal_id as u32 != f.animal_id)
                    {
                        return Err("wrong herd animal");
                    }
                }
                let area = cm_io::area_bytes(world, handle);
                let serial = cm_io::herd_serial(&area).ok_or("invalid herd territory")?;
                if serial != 0 && terrain.is_none_or(|t| t.tables().area(serial) != Some(AreaRef::Herd(handle))) {
                    return Err("unregistered herd territory");
                }
                f.player = ImageLink::None;
                f.animal = 0;
                let graze_bound = terrain.is_some_and(|t| t.tables().area(f.graze_area_id).is_some());
                groups.push(Group { owner, animal: animal(data), serial, graze_bound, area, fields: f });
            }
        }
        if seen.len() != world.areas().herd_count()
            || world.units().iter().any(|(_, u)| u.complex.herd != links.get(&SavedUnitId::new(u.rts.unit_id)).copied())
        {
            return Err("inconsistent herd links");
        }
        if terrain.is_some_and(|t| {
            t.tables().areas.iter().filter(|e| e.area.herd().is_some_and(|h| seen.contains(&h))).count()
                != groups.iter().filter(|g| g.serial != 0).count()
        }) {
            return Err("duplicate herd serial");
        }
        Ok(Self { counter: world.area_ids.herd, groups })
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        if self.present() && archive.player.is_some() {
            return Err("partial herd section");
        }
        let mut owners = BTreeSet::new();
        let mut serials = BTreeSet::new();
        let mut members = BTreeSet::new();
        let mut last = None;
        for group in &self.groups {
            let f = &group.fields;
            if last.is_some_and(|id| id > group.owner)
                || !owners.insert((group.owner, f.id))
                || (group.serial != 0 && !serials.insert(group.serial))
                || f.animal_id != group.animal[5]
                || !f.fb8.is_finite()
                // Removing an animal changes membership immediately. The
                // growth pass recounts the young at the next herd update.
                || f.num_young < 0
                || (f.num_young > f.max_units && f.num_young as usize > f.lists.units.len())
                || f.leader.is_some_and(|leader| !f.lists.units.contains(&Some(leader)))
            {
                return Err("inconsistent herd record");
            }
            last = Some(group.owner);
            for id in group.targets() {
                if archive.rows.get(&id).is_none_or(|r| !r.binding.stored || r.idle.is_none() || !r.valid) {
                    return Err("invalid herd target");
                }
            }
            for &member in &f.lists.units {
                let id = member.ok_or("invalid herd member")?;
                if id.player() != Some(group.owner) || !members.insert(id) {
                    return Err("invalid herd member");
                }
            }
        }
        Ok(())
    }

    pub(super) fn preflight(
        &self,
        world: &World,
        archive: &UnitArchive,
        prior: Option<&Self>,
    ) -> Result<(), &'static str> {
        if prior.is_some_and(Self::present) {
            return if prior == Some(self) { Ok(()) } else { Err("destination herd mismatch") };
        }
        if world.areas().herd_count() != 0
            || world.area_ids.herd != 0
            || world.players().any(|(id, _)| !handles(world, id).is_empty())
        {
            return Err("destination herds occupied");
        }
        let serials = self.groups.iter().map(|g| g.serial).filter(|&id| id != 0).collect::<BTreeSet<_>>();
        for group in &self.groups {
            group.check(world, archive)?;
            // A missing graze area falls back to the unit's tile, which
            // changes both the next goal and the random draws it consumes.
            let graze = group.fields.graze_area_id;
            let bound =
                serials.contains(&graze) || search_terrain(world).is_some_and(|t| t.tables().area(graze).is_some());
            if bound != group.graze_bound {
                return Err("herd graze area mismatch");
            }
            if group.serial != 0
                && search_terrain(world).is_none_or(|t| t.tables().areas.iter().any(|e| e.serial == group.serial))
            {
                return Err("conflicting herd serial");
            }
        }
        Ok(())
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        let fresh = !prior.is_some_and(Self::present);
        let mut index = [0; PlayerId::MAX_SLOTS];
        for group in &self.groups {
            let owner = group.owner;
            let handle = if fresh {
                let (_, handle) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
                assert!(cm_io::read_area_bytes_in(world, handle, &group.area), "validated herd territory");
                if group.serial != 0 {
                    search_terrain_mut(world).unwrap().tables_mut().add_area(group.serial, handle);
                }
                let mut fields = group.fields.clone();
                fields.player = ImageLink::to(world.player_key(owner));
                fields.animal = world.data().animal_handle(fields.animal_id as i32);
                *world.areas_mut().herd_fields_mut(handle).unwrap() = fields;
                world.player_mut(owner).unwrap().lists.get_or_insert_with(Default::default).herds.push(Some(handle));
                for id in group.targets() {
                    world.units_mut().add_holder(ids.resolve(id).unwrap()).unwrap();
                }
                Some(handle)
            } else {
                let slot = &mut index[owner.index()];
                let h = handles(world, owner)[*slot];
                *slot += 1;
                h
            };
            for id in group.fields.lists.member_ids() {
                let key = ids.resolve(id).unwrap();
                world.units_mut().get_mut(key).unwrap().complex.herd = handle;
            }
        }
        world.area_ids.herd = self.counter;
    }
}

impl Herds {
    pub(super) fn write(&self, file: &mut MemoryBuffer) -> fs::Result<()> {
        file.write_u16(self.counter)?;
        file.write_u32(u32::try_from(self.groups.len()).map_err(|_| Failed)?)?;
        for group in &self.groups {
            file.write_u8(group.owner.raw())?;
            for value in group.animal {
                file.write_u32(value)?;
            }
            let f = &group.fields;
            file.write_u16(f.id)?;
            file.write_u16(f.continent)?;
            file.write_u8(u8::from(f.breeds) | u8::from(f.is_active) << 1 | u8::from(group.graze_bound) << 2)?;
            for v in [
                f.bounds2.bottom,
                f.bounds2.left,
                f.bounds2.right,
                f.bounds2.top,
                f.p94.x,
                f.p94.y,
                f.center.x,
                f.center.y,
                f.radius_squared,
                f.num_young,
                f.max_units,
            ] {
                file.write_i32(v)?;
            }
            for v in [
                SavedUnitId::to_record(f.leader) as u32,
                SavedUnitId::to_record(f.target) as u32,
                f.fb8.to_bits(),
                f.animal_id,
                f.graze_area_id,
                f.state,
                f.lc8,
                f.birth_timer,
                f.follow_time,
                f.next_update_time,
                f.ld8,
                f.chase_time,
                f.hunt_time,
                f.le4,
            ] {
                file.write_u32(v)?;
            }
            file.write_u32(f.lists.units.len() as u32)?;
            for &id in &f.lists.units {
                file.write_u32(id.ok_or(Failed)?.raw())?;
                file.write_u8(0)?;
            }
            file.write_u32(u32::try_from(group.area.len()).map_err(|_| Failed)?)?;
            file.write_value(&group.area)?;
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, mut remaining: usize) -> fs::Result<Self> {
        let counter = file.read_u16()?;
        let count = file.read_u32()?;
        if count == 0 && counter == 0 {
            return Err(Failed);
        }
        let mut groups = Vec::new();
        for _ in 0..count {
            let owner = PlayerId::new(file.read_u8()?).ok_or(Failed)?;
            let mut animal = [0; 23];
            for v in &mut animal {
                *v = file.read_u32()?;
            }
            let mut f = EeHerdFields { id: file.read_u16()?, continent: file.read_u16()?, ..Default::default() };
            let flags = file.read_u8()?;
            if flags > 7 {
                return Err(Failed);
            }
            f.breeds = flags & 1 != 0;
            f.is_active = flags & 2 != 0;
            for v in [
                &mut f.bounds2.bottom,
                &mut f.bounds2.left,
                &mut f.bounds2.right,
                &mut f.bounds2.top,
                &mut f.p94.x,
                &mut f.p94.y,
                &mut f.center.x,
                &mut f.center.y,
                &mut f.radius_squared,
                &mut f.num_young,
                &mut f.max_units,
            ] {
                *v = file.read_i32()?;
            }
            f.leader = SavedUnitId::from_record(file.read_i32()?);
            f.target = SavedUnitId::from_record(file.read_i32()?);
            f.fb8 = file.read_f32()?;
            for v in [
                &mut f.animal_id,
                &mut f.graze_area_id,
                &mut f.state,
                &mut f.lc8,
                &mut f.birth_timer,
                &mut f.follow_time,
                &mut f.next_update_time,
                &mut f.ld8,
                &mut f.chase_time,
                &mut f.hunt_time,
                &mut f.le4,
            ] {
                *v = file.read_u32()?;
            }
            let n = file.read_u32()? as usize;
            remaining = remaining.checked_sub(n).ok_or(Failed)?;
            for _ in 0..n {
                let id = SavedUnitId::from_record(file.read_i32()?).ok_or(Failed)?;
                f.lists.units.push(Some(id));
                // Older checkpoints name the media that the animal held here.
                if file.read_u8()? > 3 {
                    return Err(Failed);
                }
            }
            let size = file.read_u32()? as usize;
            if size > file.contents().len().saturating_sub(file.position() as usize) {
                return Err(Failed);
            }
            let mut area = vec![0; size];
            file.read_value(&mut area)?;
            let serial = cm_io::herd_serial(&area).ok_or(Failed)?;
            groups.push(Group { owner, animal, serial, graze_bound: flags & 4 != 0, area, fields: f });
        }
        Ok(Self { counter, groups })
    }
}
