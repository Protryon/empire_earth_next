//! Simulated projectile units are independent of the effect-store flights.
//! The launcher class selects upgrades even after its owner changes class.
use super::{BTreeMap, ClassId, FsFile, FsWrite, MemoryBuffer, PlayerId, SavedUnitId, UnitArchive, UnitsById, World};
use crate::{unit_ids::EEUnitCategory, world::Unit};
use ee_base::{fs::Error::Failed, math::types::Ge3DPoint};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Launches(BTreeMap<SavedUnitId, Launch>);

#[derive(Clone, Debug, PartialEq)]
struct Launch {
    owner: Option<SavedUnitId>,
    time: i32,
    start: Ge3DPoint,
    definition: Definition,
}

#[derive(Clone, Debug, PartialEq)]
struct Definition {
    launcher: ClassId,
    kind: ClassId,
    category: EEUnitCategory,
    delay: i32,
    gravity: f32,
    speeds: [f32; 2],
}

impl Definition {
    fn capture(world: &World, player: PlayerId, class: ClassId, launcher: ClassId) -> Result<Self, &'static str> {
        let shot = &world.class(class).ok_or("missing projectile class")?.fields;
        let source = &world.class(launcher).ok_or("missing launcher class")?.fields;
        let seat = world.player(player).ok_or("missing projectile player")?;
        // pm_flight reads the launcher's speed, falling back to the
        // projectile's own upgrade. Missing upgrades contribute zero.
        let speeds = [source.unit_type, shot.unit_type].map(|kind| {
            seat.objects
                .upgrades
                .get(kind.index())
                .and_then(|&h| world.upgrade(h))
                .map_or(0., |s| s.fields.launch_speed)
        });
        Ok(Self {
            launcher,
            kind: source.unit_type,
            category: source.category,
            delay: source.missile_delay_time,
            gravity: shot.acceleration,
            speeds,
        })
    }
}

impl Launches {
    pub(super) fn capture(
        &mut self,
        world: &World,
        ids: &UnitsById,
        id: SavedUnitId,
        unit: &Unit,
    ) -> Result<(), &'static str> {
        let cx = &unit.complex;
        let Some(launcher) = cx.launcher_class else { return Ok(()) };
        let owner = cx
            .owner
            .map(|key| {
                let handle = world.units().key_of(key).ok_or("stale projectile owner")?;
                ids.saved(world, handle).map_err(|_| "unregistered projectile owner")
            })
            .transpose()?;
        let class = unit.unit.unit_class.ok_or("missing projectile class")?;
        let definition = Definition::capture(world, id.player().ok_or("unknown projectile player")?, class, launcher)?;
        self.0.insert(id, Launch { owner, time: cx.flight_time, start: cx.projectile_start, definition });
        Ok(())
    }

    pub(super) fn present(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.values().filter_map(|launch| launch.owner)
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        for (&id, launch) in &self.0 {
            let row = archive.rows.get(&id).ok_or("missing projectile unit")?;
            let class = row.binding.class.as_ref().ok_or("missing projectile class")?;
            let p = launch.start;
            if archive.player.is_some()
                || row.idle.is_none()
                || (row.is_ghost() && !row.retired)
                || !matches!(
                    class.category,
                    EEUnitCategory::kUnitCategoryProjectile | EEUnitCategory::kUnitCategoryBomb
                )
                || ![p.x, p.y, p.z, launch.definition.gravity].into_iter().all(f32::is_finite)
                || !launch.definition.speeds.into_iter().all(f32::is_finite)
            {
                return Err("invalid projectile unit");
            }
            if let Some(owner) = launch.owner {
                // A calamity drop or meteor sets both the launcher class
                // and the owner to the new projectile before assigning its
                // attack goal. Its self-reference is a real retained hold.
                let source = &launch.definition;
                if id == owner
                    && (source.launcher != class.id || source.kind != class.kind || source.category != class.category)
                {
                    return Err("invalid projectile owner");
                }
                if archive.rows.get(&owner).is_none_or(|row| row.idle.is_none()) {
                    return Err("invalid projectile owner");
                }
            }
        }
        Ok(())
    }

    pub(super) fn check_content(&self, world: &World, archive: &UnitArchive) -> Result<(), &'static str> {
        for (id, launch) in &self.0 {
            let b = &archive.rows[id].binding;
            let class = b.class.as_ref().ok_or("missing projectile class")?;
            if Definition::capture(world, b.owner, class.id, launch.definition.launcher)? != launch.definition {
                return Err("changed launch definition");
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, prior: &Self) -> bool {
        prior.0.iter().all(|(id, old)| self.0.get(id).is_some_and(|shot| shot.owner == old.owner))
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&id, launch) in &self.0 {
            let shot = ids.resolve(id).expect("installed projectile");
            let owner = launch.owner.map(|saved| ids.resolve(saved).expect("installed projectile owner"));
            let units = world.units_mut();
            let cx = &mut units.get_mut(shot).unwrap().complex;
            cx.launcher_class = Some(launch.definition.launcher);
            cx.projectile_start = launch.start;
            cx.flight_time = launch.time;
            cx.owner = owner;
            if let Some(target) = owner.filter(|_| prior.is_none_or(|p| !p.0.contains_key(&id))) {
                units.add_holder(target).unwrap();
            }
        }
    }

    pub(super) fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        f.write_u32(self.0.len() as u32)?;
        for (&id, launch) in &self.0 {
            let d = &launch.definition;
            f.write_u32(id.raw())?;
            f.write_u16(d.launcher.raw())?;
            f.write_u32(d.kind.raw().into())?;
            f.write_u32(d.category as u32)?;
            f.write_i32(d.delay)?;
            f.write_f32(d.gravity)?;
            for speed in d.speeds {
                f.write_f32(speed)?;
            }
            f.write_i32(launch.time)?;
            ee_data::value_codecs::point_3d_save(&launch.start, f)?;
            f.write_u32(launch.owner.map_or(u32::MAX, SavedUnitId::raw))?;
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer, rows: usize) -> ee_base::fs::Result<Self> {
        let count = f.read_u32()? as usize;
        if count == 0 || count > rows {
            return Err(Failed);
        }
        let mut launches = Self::default();
        for _ in 0..count {
            let id = SavedUnitId::new(f.read_u32()?);
            if launches.0.last_key_value().is_some_and(|(&last, _)| last >= id) {
                return Err(Failed);
            }
            let definition = Definition {
                launcher: ClassId::new(f.read_u16()?),
                kind: ClassId::from_record(f.read_i32()?).ok_or(Failed)?,
                category: EEUnitCategory::from_id(f.read_u32()?).ok_or(Failed)?,
                delay: f.read_i32()?,
                gravity: f.read_f32()?,
                speeds: [f.read_f32()?, f.read_f32()?],
            };
            let time = f.read_i32()?;
            let start = ee_data::value_codecs::point_3d_load(f)?;
            let owner = f.read_u32()?;
            let owner = (owner != u32::MAX).then_some(SavedUnitId::new(owner));
            launches.0.insert(id, Launch { owner, time, start, definition });
        }
        Ok(launches)
    }
}
