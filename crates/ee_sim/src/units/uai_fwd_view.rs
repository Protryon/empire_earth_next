//! Native unit AI operations shared with typed action and update handlers.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use ee_base::math::types::GeTransformation;
use std::ffi::c_void;

pub(crate) fn p(h: u64) -> *mut c_void {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

/// `unit->StartAction(action)`
pub(crate) fn start_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    action: i64,
    sim_world: &mut crate::World,
) {
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit,
        action as i32 as i64,
        sim_world,
    );
}

/// The model lookup can reenter graphics services. Keep only the frame and pose
/// from the same unit read as the optional naval classification.
pub(super) struct SinkingModel {
    models: crate::geom::model_library::ModelReader,
    position: [f32; 3],
    model: Option<crate::geom::model_handle::ModelHandle>,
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
        Self { models: target.world.shared.models.clone(), position, model, frame, location, scale }
    }

    pub(super) fn top_z(self) -> f32 {
        let snapshot = self.models.frame(self.model, self.frame);
        let transform =
            crate::units::cls_condition::sunk_transform(self.position, self.location, snapshot.internal, self.scale);
        snapshot.bounds.transform(&transform).top_right_back.z
    }
}
