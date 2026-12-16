//! Unit orders issued by the computer player, using the issuing simulation's
//! selection. No message envelope, network transport or local UI is involved.

use super::bodies::{unit_orders, OrderFeedback, Record, SelectionEdit, Simulation, UnitOrders, View};
use crate::units::cu_body::game::Game;
use crate::units::player::PlayerQuery;
use crate::units::{cu_cargo, cu_world, kinds, player, rec, uc_create, unit_calls, uu_adapt, uu_body, uu_ffi};
use crate::world::game_hooks::GameWorld;

pub(crate) fn execute(
    owner: &dyn GameWorld,
    sender: Option<crate::world::PlayerView<'_>>,
    kind: u8,
    record: &Record<'_>,
) -> bool {
    let selection = sender.map_or((0, 0), |p| (p.handle(), p.player().objects.mActiveGroup.raw() as u64));
    unit_orders(&mut Orders { owner, selection, record }, kind)
}

struct Orders<'a, 'r> {
    owner: &'a dyn GameWorld,
    selection: (u64, u64),
    record: &'a Record<'r>,
}

impl UnitOrders for Orders<'_, '_> {
    fn record(&self) -> &Record<'_> {
        self.record
    }

    fn selection(&mut self) -> (u64, u64) {
        self.selection
    }

    fn inspect<R>(&mut self, read: impl FnOnce(&mut dyn Simulation) -> R) -> R {
        self.owner.inspect(|world| read(&mut View(world)))
    }

    fn first_complex(&mut self, group: u64) -> u64 {
        // A cast checks the selected object's kind, not its linked complex unit.
        self.owner.inspect(|world| {
            let unit = View(world).group_unit(group, 0);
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
        let Some((player, node, factor)) = self.owner.inspect(|world| {
            let player = View(world).owner(unit);
            let class = world.class(rec::unit_in(world, unit)?.unit.mUnitClass?)?;
            let node = crate::tech::nodes::PlayerTechnology(class.fields.mTechnology as i32).read(world, player)?;
            Some((player, node, world.data.entry(kWorldDeleteRefundFactor as u32).mFloatValue))
        }) else {
            return;
        };
        if let Some(refs) = player::refs_of(self.owner, player) {
            refs.economy(|e| e.refund(self.owner, node.to_raw(), 0x20, factor));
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

    fn edit_selection(&mut self, group: u64, edit: SelectionEdit) {
        self.owner.update(|world| edit.apply_in(world, group));
    }

    fn toggle_jit(&mut self, unit: u64) {
        cu_cargo::toggle_jit(&mut Game::for_owner(self.owner), unit);
    }

    fn remove_research(&mut self, unit: u64, technology: i64) {
        cu_cargo::remove_research(&mut Game::for_owner(self.owner), unit, technology, 0);
    }

    fn replant(&mut self, unit: u64, player: u64) {
        uc_create::game::replant(self.owner, unit, player);
    }

    fn feedback(&mut self, player: u64, feedback: OrderFeedback) {
        use crate::world::outputs::Output;
        let output = match feedback {
            OrderFeedback::MayNotUnpack => Output::MayNotUnpack,
            OrderFeedback::UpdateJit => Output::UpdateJit,
        };
        self.owner.update(|world| world.local_feedback(player, output));
    }

    fn flush(&mut self) {
        crate::app::active::flush_world(self.owner);
    }
}
