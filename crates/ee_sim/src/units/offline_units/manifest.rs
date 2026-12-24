//! Pre-boarding orders. The carrier and each passenger can own separate
//! copies. Each copy retains its own carrier and its ordered passengers.
use crate::unit_ids::EEUnitGoalKind;
use crate::{
    ids::{SavedUnitId, UnitHandle},
    units::{load::Load, rust_goal::Held},
    world::unit::UnitsById,
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Manifest {
    pub container: SavedUnitId,
    pub units: Vec<SavedUnitId>,
    destination: [f32; 3],
    container_tile: (i32, i32),
    unit_tile: (i32, i32),
    distance: f32,
    upgrade: i32,
    cost: i32,
    valid: bool,
}

impl Manifest {
    pub fn capture(world: &World, ids: &UnitsById, kind: EEUnitGoalKind, load: &Load) -> Result<Self, &'static str> {
        if load.kind != kind || !load.unit_ids.is_empty() {
            return Err("unresolved load order");
        }
        let Held::Object(carrier) = load.container else { return Err("missing load carrier") };
        let saved = |handle: UnitHandle| ids.saved(world, handle).map_err(|_| "missing load participant");
        Ok(Self {
            container: saved(carrier)?,
            units: load.units.iter().copied().map(saved).collect::<Result<_, _>>()?,
            destination: load.destination,
            container_tile: load.container_tile,
            unit_tile: load.unit_tile,
            distance: load.distance,
            upgrade: load.upgrade_number(),
            cost: load.cost,
            valid: load.valid,
        })
    }
    pub fn validate(&self, owner: SavedUnitId, kind: EEUnitGoalKind) -> Result<(), &'static str> {
        let mut participants = BTreeSet::from([self.container]);
        if self.units.iter().any(|&unit| !participants.insert(unit)) || !participants.contains(&owner) {
            return Err("invalid boarding participants");
        }
        if !self.destination.into_iter().all(f32::is_finite)
            || !self.distance.is_finite()
            || self.distance < 0.
            || (kind == EEUnitGoalKind::kGoalLoadTransport && (self.valid || self.cost != 0 || self.upgrade != 0))
        {
            return Err("invalid boarding state");
        }
        Ok(())
    }
    pub fn bind(&self, world: &mut World, ids: &UnitsById, kind: EEUnitGoalKind, fresh: bool) -> Load {
        // Repeating the constructor here would re-sort appended passengers
        // and choose new rendezvous tiles from the current unit positions.
        let mut restore = |id| {
            let key = ids.resolve(id).expect("installed load participant");
            if fresh {
                world.units_mut().add_holder(key).expect("retained load participant");
            }
            world.units().key_of(key).expect("installed unit")
        };
        Load {
            kind,
            container: Held::Object(restore(self.container)),
            units: self.units.iter().copied().map(restore).collect(),
            unit_ids: Vec::new(),
            destination: self.destination,
            container_tile: self.container_tile,
            unit_tile: self.unit_tile,
            distance: self.distance,
            upgrade: Load::upgrade_from_number(self.upgrade),
            cost: self.cost,
            valid: self.valid,
        }
    }
    pub fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<u8> {
        f.write_u32(self.container.raw())?;
        f.write_u32(self.units.len().try_into().map_err(|_| Error::Failed)?)?;
        for id in &self.units {
            f.write_u32(id.raw())?;
        }
        for n in self.destination {
            f.write_f32(n)?;
        }
        for (x, y) in [self.container_tile, self.unit_tile] {
            f.write_i32(x)?;
            f.write_i32(y)?;
        }
        f.write_f32(self.distance)?;
        f.write_i32(self.upgrade)?;
        f.write_i32(self.cost)?;
        Ok(u8::from(self.valid) << 3)
    }
    pub fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<(Self, u8)> {
        let container = SavedUnitId::new(f.read_u32()?);
        let mut units = Vec::new();
        for _ in 0..f.read_u32()? {
            units.push(SavedUnitId::new(f.read_u32()?));
        }
        let destination = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
        let container_tile = (f.read_i32()?, f.read_i32()?);
        let unit_tile = (f.read_i32()?, f.read_i32()?);
        let distance = f.read_f32()?;
        let upgrade = f.read_i32()?;
        let cost = f.read_i32()?;
        let flags = f.read_u8()?;
        if flags & 0x30 != 0 {
            return Err(Error::Failed);
        }
        Ok((
            Self {
                container,
                units,
                destination,
                container_tile,
                unit_tile,
                distance,
                upgrade,
                cost,
                valid: flags & 8 != 0,
            },
            flags,
        ))
    }
}
