//! Unit class layout prefixes and owned world objects.

use crate::tech::calamity_record::{EeCalamityFields, EeCalamityLinks, EeCalamityTail};

use crate::tech::area_effect::{
    EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks,
};
use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
use crate::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};

/// The leading words of a reference-counted object: its kind word and its reference count.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct UReferenceCounterHead {
    pub kind: usize,
    pub reference_count: u32,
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

/// Live calamity state. Persistence handles the fields, links and tail separately.
#[derive(Debug, Clone)]
pub struct CalamityHead {
    pub fields: EeCalamityFields,
    pub links: EeCalamityLinks,
    pub tail: EeCalamityTail,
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
