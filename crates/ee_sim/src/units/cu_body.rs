//! `EEComplexUnit`'s bodies over its members (the units' lane, round 6; were EEComplexUnit.cpp): `Kill`, `Invalidate`,
//! `StartProduction`, `SetBuilt`, `SetAnimation`, `PayInsurance`, `FindContacts`, `StartAction`. Every service call
//! runs in the original order. Record reads and changes release the world before any callback.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
mod animation;
mod command;
mod death;
mod host;
mod links;
mod production;
mod refunds;

#[cfg(not(test))]
use super::cu_world::{ReleasePause, UnitRelease};
use super::tech_cases::{Front, ProductionFront, ProductionTime};
use crate::ids::TechnologyId;
use crate::ids::{GoalId, GraphicObjectHandle, PlayerHandle, TechNodeId, UnitClassHandle, UnitHandle, UnitSetHandle};
use crate::unit_ids::EEUnitActionID;
#[cfg(test)]
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::cu_records::{
    Change, ClassField, DeathSwap, Field, FloatField, Link, LinkedUnit, Query, RecordQuery, SlotPlayer,
};
use ee_data::known;
use ee_data::mod_events::{ScriptValue, SimEvent};

pub use animation::set_animation;
pub(super) use animation::ActionAnimation;
#[cfg(test)]
use animation::AnimationChange;
pub use command::start_action;
#[cfg(test)]
use command::{accepts_action, ActionRecipient};
#[cfg(not(test))]
pub(super) use command::{announce_action, CommandChange};
#[cfg(not(test))]
pub(crate) use command::{prepare_to_move_in, special_order_action, start_saved_action};
pub(super) use command::{CurrentCommand, MovementCommand};
pub use death::kill;
pub(super) use death::DeathObject;
#[cfg(test)]
use death::{bits, Insurance};
use death::{clear_goal_queues, death_activity, floor, DeathPass};
pub use host::{CuHost, DeathCount, ProductionNotice, UnitActions, UnitProperties, UnitServices};
pub use links::invalidate;
#[cfg(not(test))]
use links::BeforeDrain;
pub(super) use links::{release_links, LinkDrain, LinkSlot};
#[cfg(not(test))]
pub(super) use production::refund_order;
pub use production::start_production;
use production::{Completion, PartPhase};
#[cfg(test)]
use production::{PartAction, Product, ProductionPause, ProductionPhase};
#[cfg(not(test))]
use refunds::pay_insurance_in;
use refunds::NextNotice;
#[cfg(not(test))]
use refunds::RefundNotice;
#[cfg(test)]
use refunds::{pay_insurance, RefundBalances};

/// the building categories of the dead-unit statistics (building, building 19, gate, mining building, fortress)
const BUILDING_CATEGORIES: [EEUnitCategory; 5] = [
    EEUnitCategory::kUnitCategoryBuilding,
    EEUnitCategory::kUnitCategoryBuilding19,
    EEUnitCategory::kUnitCategoryGate,
    EEUnitCategory::kUnitCategoryMiningBuilding,
    EEUnitCategory::kUnitCategoryFortress,
];
/// `kResourceRefundThresholds` (PayInsurance's notices)
const REFUND_THRESHOLDS: [i32; 11] = [100, 200, 300, 400, 500, 1000, 2000, 3000, 4000, 5000, 10000];
/// `kMinimumFootprint` (FindContacts)
const MINIMUM_FOOTPRINT: f32 = 1.0;

/// A graphic belongs to the library of the world that resolved its unit.
/// Keep the owner alive across callbacks without keeping the unit borrowed.
pub struct AnimationModel {
    pub(super) handle: Option<GraphicObjectHandle>,
    #[cfg(not(test))]
    pub(super) graphics: std::sync::Arc<crate::geom::graphic_store::GraphicTable>,
}

impl AnimationModel {
    pub(super) fn read(world: &crate::World, handle: Option<UnitHandle>) -> Self {
        let graphic = world.units().get_by_handle(handle).and_then(|unit| {
            let class = unit.unit.unit_class.and_then(|id| world.class(id));
            super::uu_body::linked_graphic(world, unit, class)
        });
        Self {
            handle: graphic,
            #[cfg(not(test))]
            graphics: world.graphics().clone(),
        }
    }
}

#[cfg(not(test))]
impl AnimationModel {
    pub(super) fn fields(&self) -> Option<ee_data::tables::EeDataGraphicObjectFields> {
        self.graphics.fields(self.handle).copied()
    }
}

/// A positive area template index is scoped to the owner's effect table.
/// No arena borrow survives the media callbacks made during construction.
pub struct AreaTemplate {
    pub(super) variant: crate::tech::area_records::AreaVariant,
    #[cfg(test)]
    pub(super) index: u32,
    pub(super) records: std::sync::Arc<crate::tech::area_records::AreaRecords>,
}

impl AreaTemplate {
    pub(super) fn read(world: &crate::World, upgrade: Option<crate::ids::StatsHandle>, slot: usize) -> Option<Self> {
        let id = *world.upgrade(upgrade)?.fields.area_effect_templates.get(slot)?;
        (id.raw() > 0).then(|| Self {
            variant: crate::tech::area_records::AreaVariant::capture(world, id),
            #[cfg(test)]
            index: id.raw() as u32,
            records: world.shared.areas.clone(),
        })
    }
    #[cfg(test)]
    pub(super) fn recorded(index: i64) -> Option<Self> {
        (index > 0).then(|| Self { variant: Default::default(), index: index as u32, records: Default::default() })
    }
}

/// The purchased upgrade and its linked set must belong to the same world.
#[derive(Clone, Copy)]
pub(super) struct CamouflageSet;

impl RecordQuery for CamouflageSet {
    type Value = Option<UnitSetHandle>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let power = known::civ_power::CAMOUFLAGE;
        if !super::player_civ::has_power_in(world, super::player_units::Roster::OwnerOf(unit), power) {
            return None;
        }
        let index = world.tech().civ.power(power).map_or(0, |r| r.unit_set as u32 as usize);
        crate::app::unit_sets::set_handle_in(world, index)
    }

    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        use super::cu_records::Trace;
        if read(Trace::HasCamouflage, 0, 0) == 0 {
            return None;
        }
        UnitSetHandle::from_u64(read(Trace::CamouflageSet, 0, 0) as u64)
    }
}

/// Resolve the source once and keep tile and unit order. Adding contacts
/// only retains arena entries and prepends links. Neither can run a callback.
pub(super) fn find_contacts_in(world: &mut crate::World, unit: Option<UnitHandle>) {
    use super::rec;
    let Some(actor) = rec::unit_in(world, unit) else { return };
    let x = actor.physical_model.location.m[0][3];
    let y = actor.physical_model.location.m[1][3];
    let size = FloatField::InnerSphere.resolve(world, unit);
    let mut radius = if size >= MINIMUM_FOOTPRINT { size + size } else { size };
    radius = (f64::from(radius) * 0.5) as f32;
    if f64::from(radius) < 0.5 {
        radius = 0.5;
    }
    let source = Layer::read(world, unit, None);
    for tx in floor(x - radius)..=floor(x + radius) {
        for ty in floor(y - radius)..=floor(y + radius) {
            let Some(tile) = world.map().and_then(|m| m.tile(i64::from(tx as u32), i64::from(ty as u32))) else {
                continue;
            };
            for handle in tile.unit_snapshot() {
                let other = rec::complex_of(world, Some(handle));
                if other.is_none() || other == unit {
                    continue;
                }
                let Some(peer) = rec::unit_in(world, other) else { continue };
                if peer.complex.is_collidable == 0
                    || peer.unit.hit_points <= 0
                    || (peer.rts.object_kind.is_complex() && peer.complex.is_foundation)
                {
                    continue;
                }
                let class = rec::unit_class_handle_in(world, other);
                if source.overlaps(Layer::read(world, unit, class)) {
                    super::cu_cargo::add_contact_in(world, unit, other);
                    super::cu_cargo::add_contact_in(world, other, unit);
                }
            }
        }
    }
}

struct Layer {
    flies: bool,
    air: bool,
    domains: Domains,
    interplanetary: bool,
}
impl Layer {
    fn read(world: &crate::World, unit: Option<UnitHandle>, selected: Option<UnitClassHandle>) -> Self {
        // A missing peer class falls back to the source, as in SelectedClass.
        let read = |field| Query::SelectedClass(selected, field).get(world, unit);
        let category = EEUnitCategory::from_id(read(ClassField::Category) as u32);
        let domains = Domains::from_bits(read(ClassField::Domains) as u8);
        Self {
            flies: category.is_some_and(|c| super::cls_dispatch::flies_over(c, domains)),
            air: read(ClassField::AirCategory) != 0,
            domains,
            interplanetary: read(ClassField::TravelsBetweenPlanets) != 0,
        }
    }
    fn overlaps(&self, peer: Self) -> bool {
        self.flies == peer.flies
            && self.air == peer.air
            && [Domains::SEA, Domains::SPACE].iter().all(|&d| self.domains.has(d) == peer.domains.has(d))
            && !(self.domains.has(Domains::SPACE) && (self.interplanetary || peer.interplanetary))
    }
}

#[cfg(test)]
pub fn find_contacts<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.record(crate::units::cu_records::Trace::FindContacts, unit, 0, 0, 0, &mut [0.; 4], sim_world);
}

#[cfg(not(test))]
pub mod game;

#[cfg(test)]
#[path = "cu_recorder.rs"]
mod recorder;

#[cfg(test)]
#[path = "cu_body_tests.rs"]
mod tests;
