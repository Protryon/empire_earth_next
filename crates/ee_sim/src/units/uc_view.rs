//! Shared effect and air traffic queries.

use crate::world::unit_class_fields::GraphicEffectHandle;

/// Keep the source catalog, not a row lock, across the velocity and detail checks.
pub(crate) struct ClassEffect {
    catalog: std::sync::Arc<crate::world::graphic_effects::GraphicEffects>,
    pub(super) handle: GraphicEffectHandle,
}

impl ClassEffect {
    pub(super) fn new(world: &crate::World, handle: GraphicEffectHandle) -> Self {
        Self { catalog: world.shared.graphic_effects.clone(), handle }
    }

    #[cfg(not(test))]
    pub(super) fn linked(&self) -> bool {
        !self.handle.is_null()
    }

    pub(super) fn fields(&self) -> ee_data::tables::EeDataGraphicEffectFields {
        self.catalog.active_fields(self.handle.raw() as u64).unwrap_or_default()
    }

    pub(super) fn detailed(&self) -> bool {
        self.fields().mDetailLevel as u32 <= self.catalog.detail()
    }
}

#[cfg(not(test))]
pub(crate) use super::atc::air_traffic;

/// `player->mAirTraffic[kind - 1]` of a live player (its objects record; None for no control).
#[cfg(not(test))]
pub(crate) fn player_atc(
    world: &crate::World,
    player: Option<crate::ids::PlayerHandle>,
    kind: i64,
) -> Option<crate::ids::AtcId> {
    let atc = world.player_by_handle(player)?.objects.mAirTraffic;
    usize::try_from(kind - 1).ok().and_then(|i| atc.get(i).copied()).flatten()
}
