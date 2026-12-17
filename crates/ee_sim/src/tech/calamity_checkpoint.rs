//! Simulation-only checkpoints between ticks. The destination supplies
//! matching class data and the already restored units, including gameplay
//! changes such as sight bonuses. No Start, payment or media is replayed.

use super::{ActiveRecord, CalamityHead, EeCalamityFields, EeCalamityTile, INFECTIONS};
use crate::ids::{SavedUnitId, UnitId};
use crate::tech::{
    calamity_disease::ticking_helper,
    contagion_save::EeContagionHelperFields,
    contagion_store::{self, EeContagionManager},
};
use crate::World;
use ee_base::math::types::{Ge3DPoint, GeRectangle};
use std::collections::BTreeMap;

/// Cached checksum IDs stay in fields. A storm can bind before registration
/// so its current saved unit ID is independent of the cached target ID.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedCalamity {
    pub class_index: u32,
    pub kind: i32,
    pub fields: EeCalamityFields,
    pub target: Option<SavedUnitId>,
    pub caster: Option<SavedUnitId>,
    pub location: Ge3DPoint,
    pub rectangle: GeRectangle,
    pub tile: EeCalamityTile,
    pub generations: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedContagion {
    pub order: u32,
    pub fields: EeContagionHelperFields,
    pub units: Vec<SavedUnitId>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalamityCheckpoint {
    pub orders: Vec<SavedCalamity>,
    pub helpers: Vec<SavedContagion>,
    pub next_helper_id: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalamityCheckpointError {
    DestinationOccupied,
    MissingClass,
    InvalidOrder,
    UnregisteredUnit,
    MissingUnit(SavedUnitId),
    AmbiguousUnit(SavedUnitId),
    InvalidHelper(i32),
    PendingRepair,
    HolderOverflow,
    InvalidBytes,
    Oversized,
}

use CalamityCheckpointError as Error;

// Player buckets exclude dying units. Scan the arena once so a retained
// dying unit is still available and duplicate IDs cannot bind by chance.
struct UnitsById(BTreeMap<SavedUnitId, Option<UnitId>>);

impl UnitsById {
    fn read(world: &World) -> Self {
        let mut ids = BTreeMap::new();
        for (key, unit) in world.units().iter() {
            let id = SavedUnitId::new(unit.rts.mUnitID);
            if id.raw() != u32::MAX {
                ids.entry(id).and_modify(|slot| *slot = None).or_insert(Some(key));
            }
        }
        Self(ids)
    }

    fn resolve(&self, id: SavedUnitId) -> Result<UnitId, Error> {
        self.0.get(&id).ok_or(Error::MissingUnit(id))?.ok_or(Error::AmbiguousUnit(id))
    }

    fn saved(&self, world: &World, handle: u64) -> Result<SavedUnitId, Error> {
        let unit = world.units().get_by_handle(handle).ok_or(Error::UnregisteredUnit)?;
        if unit.rts.mUnitID == u32::MAX {
            return Err(Error::UnregisteredUnit);
        }
        let id = SavedUnitId::new(unit.rts.mUnitID);
        self.resolve(id)?;
        Ok(id)
    }
}

impl CalamityCheckpoint {
    /// Audio nodes and reserved visual IDs belong to the old presentation
    /// session. Reusing them could stop unrelated sounds or effects.
    pub fn capture(world: &World) -> Result<Self, Error> {
        if !world.contagions.calamity_indexes.is_empty() {
            return Err(Error::PendingRepair);
        }
        let db = &world.shared.environment.calamities;
        let classes = db.classes.read().unwrap();
        let rows = classes.as_deref().map(Vec::as_slice).unwrap_or_default();
        let active = db.active.read().unwrap();
        let ids = UnitsById::read(world);
        let link = |handle: usize| (handle != 0).then(|| ids.saved(world, handle as u64)).transpose();
        let mut checkpoint = Self { next_helper_id: world.contagions.next_id, ..Self::default() };
        let mut slots = BTreeMap::new();
        for record in active.iter() {
            let head = &record.owned;
            let links = &head.links;
            let index = rows
                .iter()
                .position(|row| {
                    row.is_some_and(|row| {
                        row.handle != 0 && row.handle == links.mClass as u64 && row.kind == record.kind
                    })
                })
                .ok_or(Error::MissingClass)?;
            slots.insert(record.handle as u64, checkpoint.orders.len() as u32);
            // Legacy saves include camera position and attenuation. Neither
            // should carry one viewer's projection into another simulation.
            let mut fields = head.fields;
            if record.kind == crate::tech::calamity_update::kind::EARTHQUAKE {
                fields.mEpicenterFactor = 1.0;
            }
            checkpoint.orders.push(SavedCalamity {
                class_index: index as u32,
                kind: record.kind,
                fields,
                target: link(links.mTargetUnit)?,
                caster: link(links.mCasterUnit)?,
                location: links.mTargetLocation,
                rectangle: links.mRectangle,
                tile: head.tail.mTilePlaceHolder1,
                generations: head.tail.mEffectGeneration.clone(),
            });
        }
        for helper in world.contagions.helpers() {
            if !helper.unit_ids.is_empty() {
                return Err(Error::PendingRepair);
            }
            let order = *slots.get(&helper.calamity).ok_or(Error::InvalidHelper(helper.fields.mHelperID))?;
            let units = helper.units.iter().map(|&unit| ids.saved(world, unit)).collect::<Result<_, _>>()?;
            checkpoint.helpers.push(SavedContagion { order, fields: helper.fields, units });
        }
        checkpoint.validate()?;
        Ok(checkpoint)
    }

    fn validate(&self) -> Result<(), Error> {
        use crate::tech::calamity_class::{target_kind, EE_CALAMITY_TARGET_GLOBAL, EE_CALAMITY_TARGET_UNIT};
        let mut expected = BTreeMap::new();
        for (slot, order) in self.orders.iter().enumerate() {
            if order.fields.mHasTargetUnit != order.target.is_some()
                || (target_kind(order.kind) == EE_CALAMITY_TARGET_UNIT && order.target.is_none())
                || (target_kind(order.kind) == EE_CALAMITY_TARGET_GLOBAL && order.caster.is_none())
                || (order.target.is_none() && order.fields.mTargetUnitID != u32::MAX)
                || (order.caster.is_none() && order.fields.mOriginatingUnitID != u32::MAX)
            {
                return Err(Error::InvalidOrder);
            }
            if INFECTIONS.contains(&order.kind) {
                if let Some(id) = ticking_helper(order.kind, &order.fields) {
                    if expected.insert(id, slot as u32).is_some() {
                        return Err(Error::InvalidHelper(id));
                    }
                }
            }
        }
        for helper in &self.helpers {
            let id = helper.fields.mHelperID;
            if id > self.next_helper_id || expected.remove(&id) != Some(helper.order) {
                return Err(Error::InvalidHelper(id));
            }
        }
        if let Some((&id, _)) = expected.first_key_value() {
            return Err(Error::InvalidHelper(id));
        }
        Ok(())
    }

    /// Resolve every link before acquiring any holders. An occupied world
    /// must release its existing casts through normal retirement first.
    pub fn restore(&self, world: &mut World) -> Result<(), Error> {
        let db = world.shared.environment.calamities.clone();
        let classes = db.classes.read().unwrap();
        let rows = classes.as_deref().map(Vec::as_slice).unwrap_or_default();
        let mut active = db.active.write().unwrap();
        if !active.is_empty()
            || world.contagions.helpers().next().is_some()
            || !world.contagions.calamity_indexes.is_empty()
        {
            return Err(Error::DestinationOccupied);
        }
        self.validate()?;
        let ids = UnitsById::read(world);
        let mut holders = Vec::new();
        let mut link = |id: SavedUnitId| {
            let key = ids.resolve(id)?;
            holders.push(key);
            Ok::<_, Error>(world.units().handle_of(key).expect("resolved unit"))
        };
        let mut pending = Vec::with_capacity(self.orders.len());
        for order in &self.orders {
            let class = rows
                .get(order.class_index as usize)
                .and_then(Option::as_ref)
                .filter(|row| row.handle != 0 && row.kind == order.kind && row.is_simulation_order())
                .ok_or(Error::MissingClass)?;
            if INFECTIONS.contains(&order.kind) && class.functor.is_none() {
                return Err(Error::MissingClass);
            }
            let mut head = Box::new(CalamityHead::empty());
            head.fields = order.fields;
            head.links.mClass = class.handle as usize;
            head.links.mTargetUnit = order.target.map(&mut link).transpose()?.unwrap_or(0) as usize;
            head.links.mCasterUnit = order.caster.map(&mut link).transpose()?.unwrap_or(0) as usize;
            head.links.mRectangle = order.rectangle;
            head.links.mTargetLocation = order.location;
            head.tail.mTilePlaceHolder1 = order.tile;
            head.tail.mEffectGeneration.clone_from(&order.generations);
            pending.push(ActiveRecord::new(head, class, false));
        }
        let mut manager = EeContagionManager::default();
        manager.next_id = self.next_helper_id;
        let mut marks = Vec::new();
        for helper in &self.helpers {
            let slot = helper.order as usize;
            let class = rows[self.orders[slot].class_index as usize].as_ref().expect("validated class");
            let units = helper.units.iter().copied().map(&mut link).collect::<Result<Vec<_>, _>>()?;
            marks.extend(units.iter().map(|&unit| (unit, class.class_flags)));
            manager.stage_helper(helper.fields, class, pending[slot].handle as u64, units);
        }
        let mut counts = BTreeMap::new();
        for &key in &holders {
            let count = counts.entry(key).or_insert_with(|| world.units().holders(key).expect("resolved unit"));
            *count = count.checked_add(1).ok_or(Error::HolderOverflow)?;
        }
        for key in holders {
            world.units_mut().add_holder(key).expect("validated holder");
        }
        for (unit, flags) in marks {
            contagion_store::mark(world.units_mut(), unit, flags, true);
        }
        world.contagions = manager;
        *active = pending;
        Ok(())
    }
}

#[path = "calamity_checkpoint_bytes.rs"]
mod bytes;

#[cfg(test)]
#[path = "calamity_checkpoint_tests.rs"]
mod tests;
