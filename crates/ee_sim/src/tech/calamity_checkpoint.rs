//! Simulation-only checkpoints between ticks. The destination supplies
//! matching class data and the already restored units, including gameplay
//! changes such as sight bonuses. No Start, payment or media is replayed.

use super::{ActiveRecord, CalamityHead, EeCalamityFields, EeCalamityTile, INFECTIONS};
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::CalamityId;
#[cfg(test)]
use crate::ids::UnitId;
use crate::ids::{SavedUnitId, UnitHandle};
use crate::tech::{
    calamity_disease::ticking_helper,
    contagion_save::EeContagionHelperFields,
    contagion_store::{self, EeContagionManager},
};
use crate::world::unit::{SavedUnitError, UnitsById};
use crate::World;
use ee_base::math::types::{Ge3DPoint, GeRectangle};
use std::collections::BTreeMap;

/// Cached checksum IDs stay in fields. A storm can bind before registration
/// so its current saved unit ID is independent of the cached target ID.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedCalamity {
    pub calamity: CalamityId,
    pub kind: Option<Calamity>,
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

impl From<SavedUnitError> for Error {
    fn from(value: SavedUnitError) -> Self {
        match value {
            SavedUnitError::Unregistered => Self::UnregisteredUnit,
            SavedUnitError::Missing(id) => Self::MissingUnit(id),
            SavedUnitError::Ambiguous(id) => Self::AmbiguousUnit(id),
        }
    }
}

impl CalamityCheckpoint {
    /// Audio nodes and reserved visual IDs belong to the old presentation
    /// session. Reusing them could stop unrelated sounds or effects.
    pub fn capture(world: &World) -> Result<Self, Error> {
        if !world.contagions.calamity_indexes.is_empty() {
            return Err(Error::PendingRepair);
        }
        let rows = world.calamity_classes.rows();
        let active = &world.active_casts.active;
        let ids = UnitsById::read(world);
        let link = |unit: Option<UnitHandle>| unit.map(|unit| ids.saved(world, unit)).transpose();
        let mut checkpoint = Self { next_helper_id: world.contagions.next_id, ..Self::default() };
        let mut slots = BTreeMap::new();
        for record in active.iter() {
            let head = &record.head;
            let links = &head.links;
            let index = rows
                .iter()
                .position(|row| {
                    row.is_some_and(|row| {
                        row.handle.is_some() && row.handle == links.class && row.kind == Some(record.kind)
                    })
                })
                .ok_or(Error::MissingClass)?;
            slots.insert(record.handle, checkpoint.orders.len() as u32);
            // Legacy saves include camera position and attenuation. Neither
            // should carry one viewer's projection into another simulation.
            let mut fields = head.fields;
            if record.kind == Calamity::kCalamityEarthquake {
                fields.epicenter_factor = 1.0;
            }
            checkpoint.orders.push(SavedCalamity {
                calamity: CalamityId::new(index as u16),
                kind: Some(record.kind),
                fields,
                target: link(links.target_unit)?,
                caster: link(links.caster_unit)?,
                location: links.target_location,
                rectangle: links.rectangle,
                tile: head.tail.tile_place_holder1,
                generations: head.tail.effect_generation.clone(),
            });
        }
        for helper in world.contagions.helpers() {
            if !helper.unit_ids.is_empty() {
                return Err(Error::PendingRepair);
            }
            let cast = helper.calamity.and_then(|cast| slots.get(&cast));
            let order = *cast.ok_or(Error::InvalidHelper(helper.fields.helper_id))?;
            let units = helper.units.iter().map(|&unit| ids.saved(world, unit)).collect::<Result<_, _>>()?;
            checkpoint.helpers.push(SavedContagion { order, fields: helper.fields, units });
        }
        checkpoint.validate()?;
        Ok(checkpoint)
    }

    fn validate(&self) -> Result<(), Error> {
        use crate::tech::calamity_class::{target_kind, TargetKind};
        let mut expected = BTreeMap::new();
        for (slot, order) in self.orders.iter().enumerate() {
            if order.fields.has_target_unit != order.target.is_some()
                || (order.kind.map(target_kind) == Some(TargetKind::Unit) && order.target.is_none())
                || (order.kind.map(target_kind) == Some(TargetKind::Global) && order.caster.is_none())
                || (order.target.is_none() && order.fields.target_unit_id != u32::MAX)
                || (order.caster.is_none() && order.fields.originating_unit_id != u32::MAX)
            {
                return Err(Error::InvalidOrder);
            }
            if let Some(kind) = order.kind.filter(|kind| INFECTIONS.contains(kind)) {
                if let Some(id) = ticking_helper(kind, &order.fields) {
                    if expected.insert(id, slot as u32).is_some() {
                        return Err(Error::InvalidHelper(id));
                    }
                }
            }
        }
        for helper in &self.helpers {
            let id = helper.fields.helper_id;
            if id > self.next_helper_id || expected.remove(&id) != Some(helper.order) {
                return Err(Error::InvalidHelper(id));
            }
        }
        if let Some((&id, _)) = expected.first_key_value() {
            return Err(Error::InvalidHelper(id));
        }
        Ok(())
    }

    /// The units that the casts themselves hold, dead ones included.
    pub(crate) fn held_units(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.orders.iter().flat_map(|order| order.caster.into_iter().chain(order.target))
    }

    /// Resolve every link before acquiring any holders. An occupied world
    /// must release its existing casts through normal retirement first.
    pub fn restore(&self, world: &mut World) -> Result<(), Error> {
        let classes = world.calamity_classes.clone();
        let rows = classes.rows();
        if !world.active_casts.active.is_empty()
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
            Ok::<_, Error>(world.units().key_of(key).expect("resolved unit"))
        };
        let mut heads = Vec::with_capacity(self.orders.len());
        for order in &self.orders {
            let class = rows
                .get(usize::from(order.calamity.raw()))
                .and_then(Option::as_ref)
                .filter(|row| row.handle.is_some() && row.kind == order.kind && row.is_simulation_order())
                .ok_or(Error::MissingClass)?;
            if order.kind.is_some_and(|kind| INFECTIONS.contains(&kind)) && class.functor.is_none() {
                return Err(Error::MissingClass);
            }
            let mut head = Box::new(CalamityHead::empty());
            head.fields = order.fields;
            head.links.class = class.handle;
            head.links.target_unit = order.target.map(&mut link).transpose()?;
            head.links.caster_unit = order.caster.map(&mut link).transpose()?;
            head.links.rectangle = order.rectangle;
            head.links.target_location = order.location;
            head.tail.tile_place_holder1 = order.tile;
            head.tail.effect_generation.clone_from(&order.generations);
            heads.push((head, class));
        }
        let mut helper_units = Vec::with_capacity(self.helpers.len());
        for helper in &self.helpers {
            helper_units.push(helper.units.iter().copied().map(&mut link).collect::<Result<Vec<_>, _>>()?);
        }
        let pending: Vec<_> = heads
            .into_iter()
            .map(|(head, class)| ActiveRecord::new(world.active_casts.issue(head), class, false))
            .collect();
        let mut manager = EeContagionManager::default();
        manager.next_id = self.next_helper_id;
        let mut marks = Vec::new();
        for (helper, units) in self.helpers.iter().zip(helper_units) {
            let slot = helper.order as usize;
            let class = rows[usize::from(self.orders[slot].calamity.raw())].as_ref().expect("validated class");
            marks.extend(units.iter().map(|&unit| (unit, class.class_flags)));
            manager.stage_helper(helper.fields, class, pending[slot].handle, units);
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
        world.active_casts.active = pending;
        Ok(())
    }
}

#[path = "calamity_checkpoint_bytes.rs"]
mod bytes;

#[cfg(test)]
#[path = "calamity_checkpoint_tests.rs"]
mod tests;
