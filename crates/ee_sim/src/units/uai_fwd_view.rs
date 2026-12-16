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
pub(crate) fn start_action(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, action: i64) {
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit,
        action as i32 as i64,
    );
}

/// `player->NoticeForeignUnit(unit)`: a player meets another when it first sees a unit of a non-gaia player.
pub(crate) fn notice_foreign(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
    let other = crate::units::cu_fwd_view::owner_in(owner, unit);
    owner.update(|w| {
        let non_gaia = w.player_by_handle(other).is_some_and(|p| p.raw_id() != 0);
        if non_gaia {
            crate::units::player::with_player_mut_in(w, crate::units::player::PlayerLookup::SlotOf(player), |p| {
                if p.saved.mCombatState == 0 {
                    p.saved.mCombatState = 1;
                }
            });
        }
    });
}

/// The model lookup can reenter graphics services. Keep only the frame and pose
/// from the same unit read as the optional naval classification.
pub(super) struct SinkingModel {
    assets: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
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
        Self { assets: target.world.shared.clone(), position, model, frame, location, scale }
    }

    pub(super) fn top_z(self) -> f32 {
        let snapshot = self.assets.models.frame(self.model, self.frame);
        let transform =
            crate::units::cls_condition::sunk_transform(self.position, self.location, snapshot.internal, self.scale);
        snapshot.bounds.transform(&transform).top_right_back.z
    }
}
