//! Herd fields are checkpointed after pointer repair. Keep the player's
//! traversal order and exact territory, including its registered serial.
//! Members, leader and prey own independent references, even when aliased.
use super::{FsFile, FsWrite, MemoryBuffer, PlayerId, SavedUnitId, UnitArchive, UnitsById, World};
use crate::{
    astar::{
        cm_io,
        world_view::{search_terrain, search_terrain_mut},
    },
    cp::herd::{EeHerdFields, NO_UNIT},
    ids::{AreaRef, HerdHandle, StatsHandle},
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
        a.mHasParentalVengeance,
        a.mHasGroupAttack,
        a.mHasGroupFlee,
        a.mB83,
        a.mB84,
        a.mBreeds,
        a.mIsPredator,
        a.mHasLeader,
        a.mB88,
        a.mB89,
    ]
    .into_iter()
    .enumerate()
    .fold(0, |bits, (i, b)| bits | (u32::from(b) << i));
    [
        a.mF28.to_bits(),
        a.mL2C as u32,
        a.mNewbornGrowth.to_bits(),
        a.mGrowthStep.to_bits(),
        a.mUnitType as u32,
        a.mAnimalID as u32,
        a.mMinHerdSize as u32,
        a.mMaxHerdSize as u32,
        a.mMinBirthInterval as u32,
        a.mMaxBirthInterval as u32,
        a.mMinHuntInterval as u32,
        a.mMaxHuntInterval as u32,
        a.mMinTerritoryMargin as u32,
        a.mMaxTerritoryMargin as u32,
        a.mMinGrazeTime as u32,
        a.mMaxGrazeTime as u32,
        a.mHerdRadius as u32,
        a.mGrowInterval as u32,
        a.mMinRestInterval as u32,
        a.mMaxRestInterval as u32,
        a.mMinFollowInterval as u32,
        a.mMaxFollowInterval as u32,
        bits,
    ]
}

fn handles(world: &World, owner: PlayerId) -> &[Option<HerdHandle>] {
    world.player(owner).and_then(|p| p.lists.as_deref()).map_or(&[], |l| &l.herds)
}

impl Group {
    fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        let f = &self.fields;
        f.mLists.units.iter().copied().chain([f.mLeader, f.mTarget]).filter(|&id| id != NO_UNIT).map(SavedUnitId::new)
    }

    fn check(&self, world: &World, archive: &UnitArchive) -> Result<(), &'static str> {
        if world.player(self.owner).is_none() {
            return Err("missing herd player");
        }
        let h = world.data().animal_handle(self.fields.mAnimalID as i32);
        if world.data().animal_fields(h).map(animal) != Some(self.animal) {
            return Err("different herd animal");
        }
        for &raw in &self.fields.mLists.units {
            let row = &archive.rows[&SavedUnitId::new(raw)];
            let class = row.binding.class.as_ref().and_then(|c| world.class(c.id)).ok_or("missing herd class")?;
            if class.fields.mAnimalID as u32 != self.fields.mAnimalID {
                return Err("different herd class");
            }
            match self.fields.mLists.media.get(&raw) {
                Some(1)
                    if row
                        .stats(world)?
                        .and_then(|s| world.upgrade(s.raw_u64()))
                        .is_none_or(|s| s.model_handle() == 0) =>
                {
                    return Err("missing herd model")
                }
                Some(2) if world.data().animal_media(h).unwrap_or(0) == 0 => return Err("missing animal media"),
                _ => {}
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
                || world.units().iter().any(|(_, u)| u.rts.mPlayer == Some(seat) && u.complex.mHerd.is_some())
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
                let mut f = world.areas().herd_fields(handle).ok_or("missing herd")?.clone();
                if !seen.insert(handle)
                    || f.mPlayer != player.as_handle()
                    || f.mPathRequest != 0
                    || f.mLists.loaded_tiles.is_some()
                    || f.mAnimal != world.data().animal_handle(f.mAnimalID as i32)
                {
                    return Err("invalid or pending herd");
                }
                let data = world.data().animal_fields(f.mAnimal).ok_or("missing herd animal")?;
                for &member in &f.mLists.units {
                    if links.insert(member, handle).is_some() {
                        return Err("duplicate herd member");
                    }
                    let u = crate::units::ffi::resolve_unit_in(world, member).ok_or("missing herd member")?;
                    if u.unit
                        .mUnitClass
                        .and_then(|id| world.class(id))
                        .is_none_or(|c| c.fields.mAnimalID as u32 != f.mAnimalID)
                    {
                        return Err("wrong herd animal");
                    }
                }
                for (&id, media) in &mut f.mLists.media {
                    let u = crate::units::ffi::resolve_unit_in(world, id).ok_or("missing herd media owner")?;
                    *media = if *media == 0 {
                        0
                    } else if world
                        .upgrade(StatsHandle::opt_u64(u.unit.mStats))
                        .is_some_and(|s| s.model_handle() == *media)
                    {
                        1
                    } else if world.data().animal_media(f.mAnimal) == Some(*media as usize) {
                        2
                    } else {
                        return Err("unknown herd media");
                    };
                }
                let area = cm_io::area_bytes(world, handle);
                let serial = cm_io::herd_serial(&area).ok_or("invalid herd territory")?;
                if serial != 0
                    && terrain
                        .is_none_or(|t| t.tables().area(serial) != HerdHandle::from_u64(handle).map(AreaRef::Herd))
                {
                    return Err("unregistered herd territory");
                }
                f.mPlayer = 0;
                f.mAnimal = 0;
                let graze_bound = terrain.is_some_and(|t| t.tables().area(f.mGrazeAreaID).is_some());
                groups.push(Group { owner, animal: animal(data), serial, graze_bound, area, fields: f });
            }
        }
        if seen.len() != world.areas().herd_count()
            || world
                .units()
                .iter()
                .any(|(_, u)| HerdHandle::opt_u64(u.complex.mHerd) != links.get(&u.rts.mUnitID).copied().unwrap_or(0))
        {
            return Err("inconsistent herd links");
        }
        if terrain.is_some_and(|t| {
            t.tables().areas.iter().filter(|e| seen.contains(&e.area.raw_u64())).count()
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
                || !owners.insert((group.owner, f.mID))
                || (group.serial != 0 && !serials.insert(group.serial))
                || f.mAnimalID != group.animal[5]
                || !f.mFB8.is_finite()
                || f.mNumYoung < 0
                || f.mNumYoung as usize > f.mLists.units.len()
                || (f.mLeader != NO_UNIT && !f.mLists.units.contains(&f.mLeader))
            {
                return Err("inconsistent herd record");
            }
            last = Some(group.owner);
            for id in group.targets() {
                if archive.rows.get(&id).is_none_or(|r| !r.binding.stored || r.idle.is_none() || !r.valid) {
                    return Err("invalid herd target");
                }
            }
            for &raw in &f.mLists.units {
                if SavedUnitId::new(raw).player() != Some(group.owner) || !members.insert(raw) {
                    return Err("invalid herd member");
                }
            }
            if f.mLists.media.keys().any(|id| !f.mLists.units.contains(id)) {
                return Err("invalid herd media owner");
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
            let graze = group.fields.mGrazeAreaID;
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
                let (_, handle) = world.areas_mut().alloc_herd(9);
                assert!(cm_io::read_area_bytes_in(world, handle, &group.area), "validated herd territory");
                if group.serial != 0 {
                    search_terrain_mut(world).unwrap().tables_mut().add_area(group.serial, handle);
                }
                let mut fields = group.fields.clone();
                fields.mPlayer = world.player_handle(owner);
                fields.mAnimal = world.data().animal_handle(fields.mAnimalID as i32);
                for (&raw, media) in &mut fields.mLists.media {
                    *media = match *media {
                        0 => 0,
                        1 => {
                            let u = world.units().get(ids.resolve(SavedUnitId::new(raw)).unwrap()).unwrap();
                            world.upgrade(StatsHandle::opt_u64(u.unit.mStats)).unwrap().model_handle()
                        }
                        _ => world.data().animal_media(fields.mAnimal).unwrap() as u64,
                    };
                }
                *world.areas_mut().herd_fields_mut(handle).unwrap() = fields;
                world
                    .player_mut(owner)
                    .unwrap()
                    .lists
                    .get_or_insert_with(Default::default)
                    .herds
                    .push(handle.raw_u64());
                for id in group.targets() {
                    world.units_mut().add_holder(ids.resolve(id).unwrap()).unwrap();
                }
                Some(handle)
            } else {
                let slot = &mut index[owner.index()];
                let h = handles(world, owner)[*slot];
                *slot += 1;
                HerdHandle::from_u64(h)
            };
            for &raw in &group.fields.mLists.units {
                let key = ids.resolve(SavedUnitId::new(raw)).unwrap();
                world.units_mut().get_mut(key).unwrap().complex.mHerd = handle;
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
            file.write_u16(f.mID)?;
            file.write_u16(f.mContinent)?;
            file.write_u8(u8::from(f.mBreeds) | u8::from(f.mIsActive) << 1 | u8::from(group.graze_bound) << 2)?;
            for v in [
                f.mBounds2.mBottom,
                f.mBounds2.mLeft,
                f.mBounds2.mRight,
                f.mBounds2.mTop,
                f.mP94.mX,
                f.mP94.mY,
                f.mCenter.mX,
                f.mCenter.mY,
                f.mRadiusSquared,
                f.mNumYoung,
                f.mMaxUnits,
            ] {
                file.write_i32(v)?;
            }
            for v in [
                f.mLeader,
                f.mTarget,
                f.mFB8.to_bits(),
                f.mAnimalID,
                f.mGrazeAreaID,
                f.mState,
                f.mLC8,
                f.mBirthTimer,
                f.mFollowTime,
                f.mNextUpdateTime,
                f.mLD8,
                f.mChaseTime,
                f.mHuntTime,
                f.mLE4,
            ] {
                file.write_u32(v)?;
            }
            file.write_u32(f.mLists.units.len() as u32)?;
            for &raw in &f.mLists.units {
                file.write_u32(raw)?;
                file.write_u8(f.mLists.media.get(&raw).map_or(0, |source| *source as u8 + 1))?;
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
            let mut f = EeHerdFields { mID: file.read_u16()?, mContinent: file.read_u16()?, ..Default::default() };
            let flags = file.read_u8()?;
            if flags > 7 {
                return Err(Failed);
            }
            f.mBreeds = flags & 1 != 0;
            f.mIsActive = flags & 2 != 0;
            for v in [
                &mut f.mBounds2.mBottom,
                &mut f.mBounds2.mLeft,
                &mut f.mBounds2.mRight,
                &mut f.mBounds2.mTop,
                &mut f.mP94.mX,
                &mut f.mP94.mY,
                &mut f.mCenter.mX,
                &mut f.mCenter.mY,
                &mut f.mRadiusSquared,
                &mut f.mNumYoung,
                &mut f.mMaxUnits,
            ] {
                *v = file.read_i32()?;
            }
            f.mLeader = file.read_u32()?;
            f.mTarget = file.read_u32()?;
            f.mFB8 = file.read_f32()?;
            for v in [
                &mut f.mAnimalID,
                &mut f.mGrazeAreaID,
                &mut f.mState,
                &mut f.mLC8,
                &mut f.mBirthTimer,
                &mut f.mFollowTime,
                &mut f.mNextUpdateTime,
                &mut f.mLD8,
                &mut f.mChaseTime,
                &mut f.mHuntTime,
                &mut f.mLE4,
            ] {
                *v = file.read_u32()?;
            }
            let n = file.read_u32()? as usize;
            remaining = remaining.checked_sub(n).ok_or(Failed)?;
            for _ in 0..n {
                let id = file.read_u32()?;
                f.mLists.units.push(id);
                match file.read_u8()? {
                    0 => {}
                    tag @ 1..=3 => {
                        f.mLists.media.insert(id, u64::from(tag - 1));
                    }
                    _ => return Err(Failed),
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
