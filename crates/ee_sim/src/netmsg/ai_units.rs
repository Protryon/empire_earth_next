//! Unit orders issued by the computer player, using the issuing simulation's
//! selection. No message envelope, network transport or local UI is involved.

use super::bodies::{unit_orders, Record, Simulation, UnitOrders, View};
use crate::units::cu_body::game::Game;
use crate::units::tech_cases::ResearchHost;
use crate::units::{
    cu_cargo, cu_world, kinds, player, player_lists, rec, uc_create, uc_rest, unit_calls, uu_adapt, uu_body, uu_ffi,
};
use crate::world::game_hooks::GameWorld;

pub(crate) fn execute(owner: &dyn GameWorld, sender: u64, kind: u8, record: &mut Record<'_>) -> bool {
    unit_orders(&mut Orders { owner, sender, record }, kind)
}

struct Orders<'a, 'r> {
    owner: &'a dyn GameWorld,
    sender: u64,
    record: &'a Record<'r>,
}

impl UnitOrders for Orders<'_, '_> {
    fn record(&self) -> &Record<'_> {
        self.record
    }

    fn sender(&mut self) -> u64 {
        self.sender
    }

    fn group(&mut self, player: u64) -> u64 {
        player_lists::active_group(self.owner, player).raw() as u64
    }

    fn inspect<R>(&mut self, read: impl FnOnce(&mut dyn Simulation) -> R) -> R {
        self.owner.inspect(|world| read(&mut View(world)))
    }

    fn as_complex(&mut self, unit: u64) -> u64 {
        // A cast checks the selected object's kind, not its linked complex unit.
        self.owner.inspect(|world| {
            let Some(u) = rec::unit_in(world, unit) else { return 0 };
            if kinds::object_kinds_of(u.rts.mObjectKind.mValue) & kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0 {
                unit
            } else {
                0
            }
        })
    }

    fn can_delete(&mut self, unit: u64) -> bool {
        cu_world::can_delete(&mut Game::for_owner(self.owner), unit)
    }

    fn delete_refund(&mut self, unit: u64) {
        use ee_data::world_constants::EEWorldConstant::kWorldDeleteRefundFactor;
        let player = self.inspect(|v| v.owner(unit));
        let node = Game::for_owner(self.owner).class_tech_node(unit, player);
        if node != 0 {
            let factor = self.owner.inspect(|world| world.data.entry(kWorldDeleteRefundFactor as u32).mFloatValue);
            if let Some(refs) = player::refs_of(self.owner, player) {
                refs.economy(|e| e.refund(self.owner, node, 0x20, factor));
            }
        }
    }

    fn kill(&mut self, unit: u64) {
        unit_calls::game::kill_for(self.owner, unit, true, false, false);
    }

    fn can_place(&mut self, player: u64, unit_type: u32, at: [i64; 2], tile: [i64; 2]) -> bool {
        let Some(free_camera) = self.owner.inspect(|world| {
            world.map()?.tile(tile[0], tile[1])?;
            Some(world.shared.camera.free())
        }) else {
            return false;
        };
        uu_adapt::can_place_at(
            self.owner,
            free_camera,
            (player, unit_type as i32),
            [at[0] as f32, at[1] as f32, 0.0],
            [tile[0] as i32, tile[1] as i32],
            false,
            0,
        )
    }

    fn replace(&mut self, request: uu_body::Replacement, unpack_for: Option<u64>) {
        let unit = request.unit;
        let new = uu_body::game::replace_for_owner(self.owner, request);
        if let Some(player) = unpack_for {
            // The old unit holds the tile, the replacement holds the resulting class.
            let (class, tile) = self.owner.inspect(|world| {
                let old = rec::unit_in(world, unit).expect("source retained during replacement");
                (rec::unit_class_handle_in(world, new), [old.rts.mTileX, old.rts.mTileY])
            });
            uu_ffi::step_aside_in(self.owner, new, class, player, tile, true);
        }
        self.owner.update(|world| {
            world.units_mut().get_by_handle_mut(new).expect("replacement unit").complex.mIsPacked =
                unpack_for.is_none();
        });
    }

    fn lock_gate(&mut self, unit: u64, locked: bool) {
        let second = uc_rest::game::second_part(self.owner, unit);
        let fourth = uc_rest::game::fourth_part(self.owner, unit);
        self.owner.update(|world| {
            for part in [unit, second, fourth] {
                if part != 0 {
                    world.units_mut().get_by_handle_mut(part).expect("live gate part").complex.mIsLocked = locked;
                }
            }
        });
    }

    fn toggle_jit(&mut self, unit: u64) {
        cu_cargo::toggle_jit(&mut Game::for_owner(self.owner), unit);
    }

    fn remove_research(&mut self, unit: u64, technology: i64) {
        cu_cargo::remove_research(&mut Game::for_owner(self.owner), unit, technology, 0);
    }

    fn behavior(&mut self, unit: u64, index: i64) {
        self.owner.update(|world| {
            let behavior = crate::world::unit_fields::behavior_id_from_index(world, index as usize);
            world.units_mut().get_by_handle_mut(unit).expect("selected unit").complex.mBehavior = behavior;
        });
    }

    fn replant(&mut self, unit: u64, player: u64) {
        uc_create::game::replant(self.owner, unit, player);
    }

    fn no_room(&mut self, player: u64) {
        self.owner.update(|w| w.local_feedback(player, crate::world::outputs::Output::MayNotUnpack));
    }

    fn update_jit(&mut self, player: u64) {
        self.owner.update(|w| w.local_feedback(player, crate::world::outputs::Output::UpdateJit));
    }

    fn flush(&mut self) {
        self.owner.update(|world| world.request_flush());
    }
}
