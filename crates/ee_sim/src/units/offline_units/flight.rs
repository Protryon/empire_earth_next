//! Scenario aircraft with or without linked airports. Pose, animation and the
//! collision record use the shared movement codec. Controllers are resolved
//! by seat and traffic type, never by the source arena key.
use super::UnitArchive;
use crate::{
    ids::AtcId,
    unit_ids::{EEUnitCategory as Category, EEUnitMovementFlag as Domain},
    world::{unit_fields::EeUnitsComplexUnitFields as Fields, Unit, UnitClass},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};
use std::collections::BTreeMap;

pub(super) fn domain(category: u32) -> Option<u8> {
    use Category::*;
    if [kUnitCategoryHelicopter, kUnitCategoryHelicopterTransport, kUnitCategoryAirplane, kUnitCategoryAirAnimal]
        .into_iter()
        .any(|k| k as u32 == category)
    {
        Some(Domain::kMovementAir as u8)
    } else if [kUnitCategorySpaceship, kUnitCategorySpaceTransport, kUnitCategoryPlanetSpaceship]
        .into_iter()
        .any(|k| k as u32 == category)
    {
        Some(Domain::kMovementSpace as u8)
    } else {
        None
    }
}
pub(super) fn supports(class: &UnitClass) -> bool {
    class.fields.mIsComplex == 1
        && domain(class.fields.mCategory) == Some(class.fields.mDomains)
        && (class.fields.mCategory != Category::kUnitCategoryAirAnimal as u32
            || crate::units::pm::model_kind_of_raw(class.links.mPhysicsModel.raw())
                == Some(crate::units::pm::Kind::AirAnimal as i32))
}
pub(super) fn landable(category: u32) -> bool {
    category == Category::kUnitCategoryAirplane as u32 || category == Category::kUnitCategoryPlanetSpaceship as u32
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flight {
    planet: u16,
    remaining: i32,
    ammunition: u32,
    heading: f32,
    growth: f32,
    color: [f32; 3],
    locked: bool,
    exiting: i32,
    // The next refuel uses these definitions, not the remaining amounts.
    max_time: i32,
    max_ammo: i32,
    traffic: i32,
    weight: i32,
}

impl Flight {
    pub(super) fn capture(world: &World, u: &Unit) -> Result<Option<Self>, &'static str> {
        let Some(class) = u.unit.mUnitClass.and_then(|id| world.class(id)).filter(|class| supports(class)) else {
            return Ok(None);
        };
        let c = &class.fields;
        let cx = &u.complex;
        let max_time = if let Some(key) = u.unit.mStats {
            world.upgrade(key.raw_u64()).ok_or("missing aircraft stats")?.fields.mFlightTime
        } else {
            0
        };
        let saved = Self {
            planet: cx.mPlanetID,
            remaining: cx.mFlightTime,
            ammunition: cx.mAmmunition,
            heading: cx.mF220,
            growth: cx.mGrowth,
            color: [cx.mColor.red, cx.mColor.green, cx.mColor.blue],
            locked: cx.mIsLocked,
            exiting: cx.mExitingUnitID,
            max_time,
            max_ammo: c.mAmmunition,
            traffic: c.mAirTrafficType,
            weight: c.mWeight,
        };
        Ok(Some(saved))
    }
    pub(super) fn apply(&self, c: &mut Fields) {
        c.mPlanetID = self.planet;
        c.mFlightTime = self.remaining;
        c.mAmmunition = self.ammunition;
        c.mF220 = self.heading;
        c.mGrowth = self.growth;
        [c.mColor.red, c.mColor.green, c.mColor.blue] = self.color;
        c.mIsLocked = self.locked;
        c.mExitingUnitID = self.exiting;
    }
    pub(super) fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        f.write_u16(self.planet)?;
        f.write_i32(self.remaining)?;
        f.write_u32(self.ammunition)?;
        f.write_f32(self.heading)?;
        f.write_f32(self.growth)?;
        for v in self.color {
            f.write_f32(v)?;
        }
        f.write_u8(u8::from(self.locked))?;
        for v in [self.exiting, self.max_time, self.max_ammo, self.traffic, self.weight] {
            f.write_i32(v)?;
        }
        Ok(())
    }
    pub(super) fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<Self> {
        Ok(Self {
            planet: f.read_u16()?,
            remaining: f.read_i32()?,
            ammunition: f.read_u32()?,
            heading: f.read_f32()?,
            growth: f.read_f32()?,
            color: [f.read_f32()?, f.read_f32()?, f.read_f32()?],
            locked: match f.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(Error::Failed),
            },
            exiting: f.read_i32()?,
            max_time: f.read_i32()?,
            max_ammo: f.read_i32()?,
            traffic: f.read_i32()?,
            weight: f.read_i32()?,
        })
    }
    pub(super) fn uses_control(&self, index: u8) -> bool {
        self.traffic == i32::from(index) + 1
    }
    pub(super) fn valid(&self, category: u32) -> bool {
        domain(category).is_some()
            && matches!(self.exiting, -1 | 0)
            && self.heading.is_finite()
            && self.growth.is_finite()
            && self.color.into_iter().all(f32::is_finite)
            && (!landable(category)
                || ((1..=crate::units::player_objects::EE_UNITS_PLAYER_AIR_TRAFFIC as i32).contains(&self.traffic)
                    && self.weight >= 0))
    }
}
impl UnitArchive {
    // A complete seat owns every weight debit, including flights waiting
    // for clearance. Queue holders are independent of aircraft weight.
    pub(super) fn flight_controls(&self, w: &World, install: bool) -> Result<BTreeMap<AtcId, i32>, &'static str> {
        // The last aircraft can leave a controller with no slots and no
        // flights. Its used cargo must still reconcile to zero on both ends.
        let mut totals = BTreeMap::<AtcId, i32>::new();
        for (seat, owner) in w.players() {
            if self.player.is_none_or(|p| p == seat) {
                for id in owner.objects.mAirTraffic.into_iter().flatten() {
                    totals.insert(id, 0);
                }
            }
        }
        for row in self.rows.values() {
            let Some(flight) = row.idle.as_ref().and_then(|cx| cx.flight.as_ref()) else { continue };
            let binding = row.binding.class.as_ref().ok_or("aircraft without class")?;
            let class = w.class(binding.id).ok_or("missing aircraft class")?;
            let c = &class.fields;
            let owner = w.player(row.binding.owner).ok_or("missing aircraft owner")?;
            let time = if binding.max_hp.is_some() {
                owner
                    .objects
                    .upgrades
                    .get(binding.kind as usize)
                    .and_then(|&h| w.upgrade(h))
                    .ok_or("missing flight upgrade")?
                    .fields
                    .mFlightTime
            } else {
                0
            };
            if !supports(class)
                || c.mCategory != binding.category
                || c.mAirTrafficType != flight.traffic
                || c.mWeight != flight.weight
                || c.mAmmunition != flight.max_ammo
                || time != flight.max_time
            {
                return Err("incompatible aircraft definition");
            }
            if !landable(binding.category) {
                continue;
            }
            let id = owner.objects.mAirTraffic[flight.traffic as usize - 1].ok_or("missing air traffic controller")?;
            let total = totals.entry(id).or_default();
            *total = total.checked_add(flight.weight).ok_or("aircraft weight overflow")?;
        }
        self.airports.check_content(w, self, &mut totals)?;
        for (&id, &total) in &totals {
            let control = w.atcs().get(id).ok_or("stale air traffic controller")?;
            let slots = w.players().flat_map(|(_, p)| p.objects.mAirTraffic).filter(|key| *key == Some(id)).count();
            if slots != 1
                || (install && (!control.slots.is_empty() || control.max_cargo != 0))
                || control.used_cargo != if install { 0 } else { total }
            {
                return Err("unsupported air traffic state");
            }
        }
        Ok(totals)
    }
}
