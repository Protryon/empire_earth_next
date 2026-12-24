//! Native unit AI operations shared with typed action and update handlers.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::unit_ids::EEUnitActionID;
use ee_base::math::types::GeTransformation;

/// `unit->StartAction(action)`
pub(crate) fn start_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<crate::ids::UnitHandle>,
    action: EEUnitActionID,
    sim_world: &mut crate::World,
) {
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit,
        action,
        sim_world,
    );
}

/// The frame and pose from the same unit read as the optional naval classification.
pub(super) struct SinkingModel {
    models: std::sync::Arc<crate::geom::catalog::ModelCatalog>,
    position: [f32; 3],
    model: Option<crate::geom::catalog::ModelId>,
    frame: u32,
    location: GeTransformation,
    scale: f32,
}

impl SinkingModel {
    pub(super) fn read(target: super::unit_queries::Target<'_>) -> Self {
        let (position, model, frame, location, scale) = target
            .unit()
            .map(|u| {
                let pm = &u.physical_model;
                (super::uu_cases::unit_position_in(target.world, u), pm.model, pm.frame, pm.location, pm.scale)
            })
            .unwrap_or(([0.; 3], None, 0, GeTransformation { m: [[0.; 4]; 4] }, 1.));
        Self { models: target.world.graphics().models().clone(), position, model, frame, location, scale }
    }

    pub(super) fn top_z(self) -> f32 {
        let snapshot = self.models.frame(self.model, self.frame);
        let transform =
            crate::units::cls_condition::sunk_transform(self.position, self.location, snapshot.internal, self.scale);
        snapshot.bounds.transform(&transform).top_right_back.z
    }
}
