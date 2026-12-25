//! `EEComplexUnit`'s production queue and cargo bodies over its members (the units' lane, round 6; were
//! EEComplexUnit.cpp): `UpdateJITManufacturing`, `CancelQueuedProduction`, `ToggleJITManufacturing`, `RemoveResearch`,
//! `ReplaceResearch`, `QueueResearchUncaptured`, `LoadCargo`, `GarrisonUnit`, `AddGarrison`, `KillCargo`,
//! `ReleaseCargo`, `ReplaceCargo`, `UnloadCargoAt`, `UnloadCargoAtTile`, `UnloadCargoNow`, `OrderRepair`,
//! `AddBuildTarget`, `AddContact`. The placement search uses [`CuCargoHost::find_placement`].

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

mod landing;
mod loading;
mod production;
mod unloading;
mod worksites;

use super::step::UnitStep;
use super::tech_cases::{queued_node, CurrentResearch};
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{TechNodeId, UnitClassHandle, UnitHandle};
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::{AiKind, Domains, EEUnitCategory};
use crate::units::cu_body::{CuHost, ProductionNotice};
#[cfg(test)]
use crate::units::cu_records::production_entry;
use crate::units::cu_records::{Change, ClassField, DeathSwap, Field, FloatField, Link, LinkedUnit, Query};
use crate::world::unit_fields::EeUnitsProductionEntry;
use ee_data::known;
use ee_data::mod_events::SimEvent;

#[cfg(not(test))]
pub(crate) use landing::ImmediateUnload;
pub(crate) use landing::Passenger;
#[cfg(not(test))]
use landing::Transfer;
#[cfg(test)]
pub(super) use landing::UnloadFailure;
#[cfg(not(test))]
pub(super) use landing::{evacuate, no_power, unload_stored};
pub use landing::{unload_cargo_at_tile, RoomCheck};
#[cfg(test)]
use landing::{unload_cargo_now, Manifest, UnloadAction, UnloadSearch, UnloadSlot, UnloadStart, UnloadWalk};
#[cfg(not(test))]
pub(super) use loading::load_fighter;
#[cfg(test)]
use loading::Admission;
pub use loading::{add_garrison, garrison_unit, kill_cargo, load_cargo};
use loading::{announce_cargo, retain_passenger, AdmissionRequest, CargoIndex};
pub(super) use loading::{take_over_load, CargoLoss, Stow};
use production::long;
#[cfg(not(test))]
pub(super) use production::queue_order;
#[cfg(test)]
pub(super) use production::release_queued_hero;
pub use production::{
    cancel_queued_production, queue_research, remove_research, replace_research, toggle_jit, update_jit,
};
#[cfg(test)]
use production::{
    finish_paid_research, Cancellation, Eligibility, HeroClass, HeroSlot, Jit, QueueTail, RefundTarget,
    ResearchAdmission, Tail,
};
#[cfg(test)]
use unloading::prepare_unload;
#[cfg(not(test))]
pub(super) use unloading::release_passenger;
#[cfg(test)]
pub use unloading::replace_cargo;
use unloading::{identity, Removal, TransferCallback, TransferEnd, TransferStep};
pub use unloading::{release_cargo, unload_cargo_at};
#[cfg(not(test))]
pub(super) use unloading::{release_from_building, unload_by_id};
pub(super) use unloading::{transport_handle, CargoTransfer, PassengerReplacement};
#[cfg(test)]
pub use worksites::add_contact;
#[cfg(test)]
use worksites::BuildAction;
pub use worksites::{add_build_target, order_repair};
pub(super) use worksites::{add_contact_in, BuildOrder};

/// `ee_units_uu_find_placement`'s arguments (the point is the origin: the callers' `thePoint(0, 0, 0)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub unit: Option<UnitHandle>,
    pub x: u32,
    pub y: u32,
    pub size: i32,
    pub rings: i32,
    pub corners: bool,
    pub include_center: bool,
    pub face_point: bool,
    pub linked: bool,
}

#[cfg(not(test))]
impl Placement {
    pub(super) fn find(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        matrix: &mut [[f32; 4]; 4],
        sim_world: &crate::World,
    ) -> bool {
        let request = crate::units::uc_produce::FindPlacement {
            point: [0.; 3],
            unit: self.unit,
            class: None,
            x: self.x,
            y: self.y,
            size: self.size,
            rings: self.rings,
            flags: [self.corners, self.include_center, self.face_point, self.linked],
            target: None,
        };
        crate::units::uu_ffi::find_placement_of_in(owner, &request, matrix, sim_world)
    }
}

/// The production and cargo bodies' host: the statements, and the placement search.
pub trait CuCargoHost: CuHost {
    /// `ee_units_uu_find_placement(&origin, p.unit, 0, p.x, p.y, p.size, p.rings, ..., m, 0)`
    fn find_placement(&mut self, p: &Placement, m: &mut [[f32; 4]; 4], sim_world: &crate::World) -> bool;
}

#[cfg(test)]
#[path = "cu_cargo_tests.rs"]
mod tests;
