//! Scenario aircraft with or without linked airports. Pose, animation and the
//! collision record use the shared movement codec. Controllers are resolved
//! by seat and traffic type, never by the source arena key.
use super::UnitArchive;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::{
    ids::AtcId,
    world::{unit_fields::EeUnitsComplexUnitFields as Fields, Unit, UnitClass},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};
use std::collections::BTreeMap;

pub(super) fn domain(category: EEUnitCategory) -> Option<Domains> {
    match category {
        EEUnitCategory::kUnitCategoryHelicopter
        | EEUnitCategory::kUnitCategoryHelicopterTransport
        | EEUnitCategory::kUnitCategoryAirplane
        | EEUnitCategory::kUnitCategoryAirAnimal => Some(Domains::AIR),
        EEUnitCategory::kUnitCategorySpaceship
        | EEUnitCategory::kUnitCategorySpaceTransport
        | EEUnitCategory::kUnitCategoryPlanetSpaceship => Some(Domains::SPACE),
        _ => None,
    }
}
pub(super) fn supports(class: &UnitClass) -> bool {
    class.fields.is_complex == 1
        && domain(class.fields.category) == Some(class.fields.domains)
        && (class.fields.category != EEUnitCategory::kUnitCategoryAirAnimal
            || class.links.physics_model == Some(crate::units::pm::Kind::AirAnimal))
}
pub(super) fn landable(category: EEUnitCategory) -> bool {
    category == EEUnitCategory::kUnitCategoryAirplane || category == EEUnitCategory::kUnitCategoryPlanetSpaceship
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
        let Some(class) = u.unit.unit_class.and_then(|id| world.class(id)).filter(|class| supports(class)) else {
            return Ok(None);
        };
        let c = &class.fields;
        let cx = &u.complex;
        let max_time = if let Some(key) = u.unit.stats {
            world.upgrade(key).ok_or("missing aircraft stats")?.fields.flight_time
        } else {
            0
        };
        let saved = Self {
            planet: cx.planet_id,
            remaining: cx.flight_time,
            ammunition: cx.ammunition,
            heading: cx.f220,
            growth: cx.growth,
            color: [cx.color.red, cx.color.green, cx.color.blue],
            locked: cx.is_locked,
            exiting: cx.exiting_unit_id,
            max_time,
            max_ammo: c.ammunition,
            traffic: c.air_traffic_type,
            weight: c.weight,
        };
        Ok(Some(saved))
    }
    pub(super) fn apply(&self, c: &mut Fields) {
        c.planet_id = self.planet;
        c.flight_time = self.remaining;
        c.ammunition = self.ammunition;
        c.f220 = self.heading;
        c.growth = self.growth;
        [c.color.red, c.color.green, c.color.blue] = self.color;
        c.is_locked = self.locked;
        c.exiting_unit_id = self.exiting;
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
    pub(super) fn valid(&self, category: EEUnitCategory) -> bool {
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
                for id in owner.objects.air_traffic.into_iter().flatten() {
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
                    .flight_time
            } else {
                0
            };
            if !supports(class)
                || c.category != binding.category
                || c.air_traffic_type != flight.traffic
                || c.weight != flight.weight
                || c.ammunition != flight.max_ammo
                || time != flight.max_time
            {
                return Err("incompatible aircraft definition");
            }
            if !landable(binding.category) {
                continue;
            }
            let id = owner.objects.air_traffic[flight.traffic as usize - 1].ok_or("missing air traffic controller")?;
            let total = totals.entry(id).or_default();
            *total = total.checked_add(flight.weight).ok_or("aircraft weight overflow")?;
        }
        self.airports.check_content(w, self, &mut totals)?;
        for (&id, &total) in &totals {
            let control = w.atcs().get(id).ok_or("stale air traffic controller")?;
            let slots = w.players().flat_map(|(_, p)| p.objects.air_traffic).filter(|key| *key == Some(id)).count();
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
