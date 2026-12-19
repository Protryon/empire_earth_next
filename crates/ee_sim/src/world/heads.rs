//! The simulation's record-based object layouts. Each head is a `#[repr(C)]` struct of its leading prefix and its
//! records in order, so a view can read a record at the constant `offset_of!` of its field.

use crate::app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::records::{EeClientFields, EeEnvironmentFields, EeGameStateFields, EeServerFields};
use crate::tech::calamity_record::{EeCalamityFields, EeCalamityLinks, EeCalamityTail};
use ee_data::tables::EeDataTerrainFields;

use crate::tech::area_effect::{
    EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks,
};
use crate::tech::nodes::{EeTechNodeFields, EeTechTreeFields};
use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
use crate::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};

/// The leading words of a reference-counted object: its kind word and its reference count.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct UReferenceCounterHead {
    pub kind: usize,
    pub reference_count: u32,
}

/// The communications prefix of the server and the client: the comms, server and client pointers.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct NESynchronousCommunicationsHead {
    pub comms: *mut core::ffi::c_void,
    pub server: *mut core::ffi::c_void,
    pub client: *mut core::ffi::c_void,
}

/// `EEUnitClass : UReferenceCounter, EeUnitsUnitClassFields, EeUnitsUnitClassLinks`.
#[repr(C)]
pub struct UnitClassHead {
    pub counter: UReferenceCounterHead,
    pub fields: EeUnitsUnitClassFields,
    pub links: EeUnitsUnitClassLinks,
}

/// `EEUnitClassUpgrade : EeUnitsUnitClassUpgradeLinks, EeUnitsUnitClassUpgradeFields` (no vtable since
/// player/tech round 9).
#[repr(C)]
pub struct UnitClassUpgradeHead {
    pub links: EeUnitsUnitClassUpgradeLinks,
    pub fields: EeUnitsUnitClassUpgradeFields,
}

/// Compatibility alias for [`crate::world::player::Player`] while WP-A/WP-E callers migrate off `PlayerHead`.
pub use crate::world::player::Player as PlayerHead;

/// `EETechTreeNode : EeTechNodeFields` (no vtable).
#[repr(C)]
pub struct TechNodeHead {
    pub fields: EeTechNodeFields,
}

/// `EETechTree : EeTechTreeFields` (no vtable).
#[repr(C)]
pub struct TechTreeHead {
    pub fields: EeTechTreeFields,
}

/// `EECalamity : EeCalamityFields, EeCalamityLinks, EeCalamityTail` (no vtable since units round 19; the whole
/// object since game core round 25: the Rust allocates it as this head).
#[repr(C)]
#[derive(Debug, Clone)]
pub struct CalamityHead {
    pub fields: EeCalamityFields,
    pub links: EeCalamityLinks,
    pub tail: EeCalamityTail,
}

/// `EEEnvironmentManager : EeEnvironmentFields` (no vtable since game core round 24).
#[repr(C)]
pub struct EnvironmentManagerHead {
    pub fields: EeEnvironmentFields,
}

/// `EEGameState : EeGameStateFields` (no TSLockable base and no vtable since LLE/UI round 13).
#[repr(C)]
pub struct GameStateHead {
    pub fields: EeGameStateFields,
}

/// `EEGameOptions : EeAppOptionsFields` (no vtable).
#[repr(C)]
pub struct GameOptionsHead {
    pub fields: EeAppOptionsFields,
}

/// `EEGameOptionsPlayer : EeAppOptionsPlayerFields` (no vtable).
#[repr(C)]
pub struct GameOptionsPlayerHead {
    pub fields: EeAppOptionsPlayerFields,
}

/// `EETerrainTable : EeDataTerrainFields, EeDataMediaUse` (no vtable since game core round 25).
#[repr(C)]
pub struct TerrainTableHead {
    pub fields: EeDataTerrainFields,
}

/// `EEServer : NESynchronousServer, EeServerFields` (the server adds no member to its communications base).
#[repr(C)]
pub struct ServerHead {
    pub comms: NESynchronousCommunicationsHead,
    pub fields: EeServerFields,
}

/// `EEClient : NESynchronousClient, EeClientFields` (as the server).
#[repr(C)]
pub struct ClientHead {
    pub comms: NESynchronousCommunicationsHead,
    pub fields: EeClientFields,
}

/// Effect fields can be copied without extending a template's lifetime.
pub struct AreaEffectHead {
    pub count: EeAreaEffectCount,
    pub fields: EeAreaEffectFields,
    pub template: Option<TemplateLink>,
}

pub type AreaTemplate = std::sync::Arc<AreaEffectTemplateHead>;

/// Each catalog slot and each effect retain the same immutable definition.
#[derive(Debug)]
pub struct AreaEffectTemplateHead {
    pub fields: EeAreaEffectTemplateFields,
    pub links: EeAreaEffectTemplateLinks,
    pub(crate) graphics: std::sync::Arc<super::graphic_effects::GraphicEffects>,
}

impl Drop for AreaEffectTemplateHead {
    fn drop(&mut self) {
        for graphic in [self.links.mGraphicEffect, self.links.mGraphicEffect18].into_iter().flatten() {
            self.graphics.release(graphic.raw());
        }
    }
}

/// The effect remains registered during owner and media callbacks. Its
/// template can still be read if another effect or catalog holds it.
pub enum TemplateLink {
    Held(AreaTemplate),
    Released(std::sync::Weak<AreaEffectTemplateHead>),
}

impl From<AreaTemplate> for TemplateLink {
    fn from(template: AreaTemplate) -> Self {
        Self::Held(template)
    }
}

impl TemplateLink {
    pub fn read<R>(&self, f: impl FnOnce(&AreaTemplate) -> R) -> R {
        match self {
            Self::Held(template) => f(template),
            Self::Released(weak) => f(&weak.upgrade().expect("released area template")),
        }
    }
    pub(crate) fn take(&mut self) -> AreaTemplate {
        let Self::Held(template) = self else { unreachable!("already released") };
        let weak = std::sync::Arc::downgrade(template);
        let Self::Held(held) = std::mem::replace(self, Self::Released(weak)) else { unreachable!() };
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_without_a_vtable_has_its_first_record_at_zero() {
        assert_eq!(core::mem::offset_of!(TechNodeHead, fields), 0);
        assert_eq!(core::mem::offset_of!(TechTreeHead, fields), 0);
    }
}
