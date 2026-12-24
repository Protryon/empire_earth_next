//! The cursor's live host: one selection snapshot, the plain reads of the world, and the screen host calls ([`Cpp`]).
//! Test builds compile it too, over the recording fake.

use ee_base::math::types::Ge3DPoint;
use ee_sim::ids::ClassId;
use ee_sim::unit_ids::{EEUnitCategory, UnitKinds};
use ee_sim::world::{ClassView, PlayerView, UnitView};
use ee_sim::World;

use crate::hud::hud_direct::EeScreensCursorRead;
use crate::input::cursor::{Conversion, CursorHost, FirstUnit, TargetOwner};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimF32Out as F32Out};

/// The cursor's host over a selection snapshot: plain reads of the world here, the questions with more behind them
/// through the screen host calls.
pub(super) struct LiveCursor<'c, 'r, C: ?Sized> {
    pub(super) calls: &'c mut C,
    pub(super) read: &'c mut EeScreensCursorRead<'r>,
}

impl<C: ?Sized> LiveCursor<'_, '_, C> {
    fn first_view<'w>(&self, world: &'w World) -> Option<UnitView<'w>> {
        UnitView::from_world_handle(world, self.read.first_unit(world))
    }

    fn target<'w>(&self, world: &'w World) -> Option<UnitView<'w>> {
        UnitView::from_world_handle(world, self.read.target_unit(world))
    }

    fn unit<'w>(&self, unit: u32, world: &'w World) -> Option<UnitView<'w>> {
        UnitView::from_world_handle(world, *self.read.members(world).get(unit as usize)?)
    }

    fn cargo<'w>(&self, unit: u32, cargo: u32, world: &'w World) -> Option<UnitView<'w>> {
        self.unit(unit, world)?.complex_unit()?.cargo(cargo as usize)
    }
}

fn class_flag(unit: Option<UnitView<'_>>, flag: fn(&ClassView<'_>) -> bool) -> bool {
    unit.and_then(|u| u.class()).is_some_and(|c| flag(&c))
}

fn attacks(unit: Option<UnitView<'_>>) -> bool {
    unit.and_then(|u| u.stats()).is_some_and(|s| s.upgrade().fields.attack > 0.0)
}

fn kinds(unit: Option<UnitView<'_>>) -> UnitKinds {
    unit.and_then(|u| u.class()).map(|c| c.unit_class().fields.kind_flags).unwrap_or_default()
}

fn unit_type(unit: Option<UnitView<'_>>) -> ClassId {
    unit.and_then(|u| u.class()).map(|c| c.unit_type()).unwrap_or_default()
}

fn position(unit: Option<UnitView<'_>>) -> Ge3DPoint {
    point(unit.map_or([0.0; 3], |u| u.location()))
}

fn min_range(unit: Option<UnitView<'_>>) -> f32 {
    unit.and_then(|u| u.class()).map_or(0.0, |c| c.unit_class().fields.min_range)
}

fn point([x, y, z]: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x, y, z }
}

impl<C: Cpp + ?Sized> CursorHost for LiveCursor<'_, '_, C> {
    fn mouse_ok(&mut self) -> bool {
        self.read.owner.is_some_and(|owner| self.calls.cursor_on_map(owner))
    }
    fn first(&mut self, world: &World) -> FirstUnit {
        match self.first_view(world) {
            None => FirstUnit::None,
            Some(u) if u.hit_points() > 0 => FirstUnit::Alive,
            Some(_) => FirstUnit::Dead,
        }
    }
    fn flags(&mut self, world: &World) -> UnitKinds {
        self.calls.cur_flags(self.read, world)
    }
    fn in_view(&mut self) -> bool {
        self.read.owner.is_some_and(|owner| self.calls.cur_in_view(owner))
    }
    fn pick(&mut self, citizens: bool, world: &mut World) -> bool {
        self.calls.cur_pick(self.read, citizens.into(), world);
        self.calls.cur_has_target(self.read)
    }
    fn release(&mut self, world: &mut World) {
        self.calls.cur_release(self.read, world);
    }
    fn seen(&mut self, world: &World) -> bool {
        self.calls.cur_seen(self.read, world)
    }
    fn can_gather(&mut self, kind: UnitKinds, world: &World) -> bool {
        self.calls.cur_can_gather(self.read, kind, world)
    }
    fn may_gather(&mut self, world: &World) -> bool {
        crate::mods::presentation::gathers(world, self.read.target_unit(world))
    }
    fn can_heal(&mut self, world: &World) -> bool {
        self.calls.cur_can_heal(self.read, world)
    }
    fn first_is_medic(&mut self, world: &World) -> bool {
        class_flag(self.first_view(world), |c| c.unit_class().fields.is_medic)
    }

    fn target_kind(&mut self, world: &World) -> UnitKinds {
        kinds(self.target(world))
    }
    fn target_disabled(&mut self, world: &World) -> bool {
        self.calls.cur_t_on_tile(self.read, world)
            && self.calls.cur_t_disabled(self.read, world)
            && !self.calls.cur_t_protected(self.read, world)
    }
    fn target_targetable(&mut self, world: &World) -> bool {
        self.calls.cur_t_targetable(self.read, world)
    }
    fn target_owner(&mut self, world: &World) -> TargetOwner {
        let player = self.read.player_key(world);
        let owner = self.target(world).and_then(|u| u.player());
        if owner.as_ref().map(PlayerView::key) == player {
            return TargetOwner::LocalPlayer;
        }
        let id = owner.map_or(0, |p| p.id()) as usize;
        if PlayerView::from_world_handle(world, player).is_some_and(|p| p.enemy(id) != 0) {
            TargetOwner::Enemy
        } else {
            TargetOwner::Other
        }
    }
    fn target_hit_points(&mut self, world: &World) -> i32 {
        self.target(world).map_or(0, |u| u.hit_points() as i32)
    }
    fn target_max_hit_points(&mut self, world: &World) -> i32 {
        self.target(world).and_then(|u| u.stats()).map_or(0, |s| s.max_hit_points() as i32)
    }
    fn target_attacks(&mut self, world: &World) -> bool {
        attacks(self.target(world))
    }
    fn target_type(&mut self, world: &World) -> ClassId {
        unit_type(self.target(world))
    }
    fn target_is_tower(&mut self, world: &World) -> bool {
        class_flag(self.target(world), |c| c.unit_class().fields.is_tower)
    }
    fn target_category(&mut self, world: &World) -> Option<EEUnitCategory> {
        self.target(world).and_then(|u| u.class()).map(|c| c.category())
    }
    fn target_enterable(&mut self, world: &World) -> bool {
        self.target(world).is_some_and(|u| u.has_tile_node() && u.complex_unit().is_some_and(|c| c.is_built()))
    }
    fn target_is_complex(&mut self, world: &World) -> bool {
        self.target(world).is_some_and(|u| u.complex_key().is_some())
    }
    /// The model's default point scaled and placed, else the tile's centre.
    fn target_aim(&mut self, world: &World) -> Ge3DPoint {
        let (c, read) = (&mut *self.calls, &*self.read);
        if c.cur_t_has_complex(read, world) && c.cur_t_has_model(read, world) {
            let scale = c.cur_t_scale(read, world);
            let mut default = [0.0f32; 3];
            c.cur_t_default_point(read, F32Out(&mut default), world);
            let mut aim = [0.0f32; 3];
            c.cur_t_place(read, default[0] * scale, default[1] * scale, default[2] * scale, F32Out(&mut aim), world);
            point(aim)
        } else {
            let x = c.cur_t_tile_x(read, world) as f32 + 0.5;
            let y = c.cur_t_tile_y(read, world) as f32 + 0.5;
            Ge3DPoint { x, y, z: c.cur_t_tile_height(read, world) }
        }
    }

    fn unit_count(&mut self, world: &World) -> u32 {
        self.read.members(world).len() as u32
    }
    fn unit_kind(&mut self, unit: u32, world: &World) -> UnitKinds {
        kinds(self.unit(unit, world))
    }
    fn unit_attacks(&mut self, unit: u32, world: &World) -> bool {
        attacks(self.unit(unit, world))
    }
    fn unit_built(&mut self, unit: u32, world: &World) -> bool {
        self.unit(unit, world).and_then(|u| u.complex_unit()).is_some_and(|c| c.is_built())
    }
    fn unit_on_map(&mut self, unit: u32, world: &World) -> bool {
        self.unit(unit, world).is_some_and(|u| u.has_tile_node())
    }
    fn unit_cargo_count(&mut self, unit: u32, world: &World) -> u32 {
        self.unit(unit, world).and_then(|u| u.complex_unit()).map_or(0, |c| c.cargo_len() as u32)
    }
    fn unit_type(&mut self, unit: u32, world: &World) -> ClassId {
        unit_type(self.unit(unit, world))
    }
    fn unit_stores_missiles(&mut self, unit: u32, world: &World) -> bool {
        let class = self.unit(unit, world).and_then(|u| u.class());
        class.is_some_and(|c| c.unit_class().fields.has_role(ee_data::unit_roles::Role::StoresMissiles))
    }
    fn unit_is_air_base(&mut self, unit: u32, world: &World) -> bool {
        self.calls.cur_sel_air_base(self.read, unit, world)
    }
    fn unit_is_crusader(&mut self, unit: u32, world: &World) -> bool {
        self.calls.cur_sel_crusader(self.read, unit, world)
    }
    fn unit_is_priest(&mut self, unit: u32, world: &World) -> bool {
        self.calls.cur_sel_priest(self.read, unit, world)
    }
    fn unit_is_complex(&mut self, unit: u32, world: &World) -> bool {
        self.unit(unit, world).is_some_and(|u| u.complex_key().is_some())
    }
    fn unit_position(&mut self, unit: u32, world: &World) -> Ge3DPoint {
        position(self.unit(unit, world).and_then(|u| u.complex_unit()))
    }
    fn unit_min_range(&mut self, unit: u32, world: &World) -> f32 {
        min_range(self.unit(unit, world))
    }
    fn unit_can_attack(&mut self, unit: u32, world: &World) -> bool {
        self.calls.cur_sel_can_attack(self.read, unit, world)
    }
    fn unit_convert(&mut self, unit: u32, shielded: bool, world: &mut World) -> Conversion {
        let (converts, answer) = self.calls.cur_convert(self.read, unit, world);
        Conversion { converts, shielded: answer.unwrap_or(shielded) }
    }

    fn cargo_can_attack(&mut self, unit: u32, cargo: u32, world: &World) -> bool {
        self.calls.cur_cargo_can_attack(self.read, unit, cargo, world)
    }
    fn cargo_attacks(&mut self, unit: u32, cargo: u32, world: &World) -> bool {
        attacks(self.cargo(unit, cargo, world))
    }
    fn cargo_position(&mut self, unit: u32, cargo: u32, world: &World) -> Ge3DPoint {
        position(self.cargo(unit, cargo, world))
    }
    fn cargo_min_range(&mut self, unit: u32, cargo: u32, world: &World) -> f32 {
        min_range(self.cargo(unit, cargo, world))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    /// Runs `test` over a recording fake and a snapshot of nothing.
    fn with_fake(fake: &mut Fake, test: impl FnOnce(&mut LiveCursor<'_, '_, Fake>, &mut World)) {
        let token = ee_sim::world::WorldRead::unpublished_for(crate::sim_world::cell());
        let mut read = EeScreensCursorRead::empty(&token);
        read.owner = Some(crate::sim_world::cell());
        test(&mut LiveCursor { calls: fake, read: &mut read }, &mut World::new());
    }

    #[test]
    fn mouse_pick_and_disabled() {
        let mut fake = Fake::default();
        fake.answer("cursor_on_map", &[1, 1, 0]).answer("cur_has_target", &[1]);
        fake.answer("cur_t_on_tile", &[1]).answer("cur_t_disabled", &[1]);
        with_fake(&mut fake, |h, world| {
            assert!(h.mouse_ok());
            assert!(h.mouse_ok());
            assert!(!h.mouse_ok());
            assert!(h.pick(true, world));
            assert!(h.target_disabled(world));
        });
        assert_eq!(
            fake.calls(),
            "cursor_on_map()\ncursor_on_map()\ncursor_on_map()\n\
             cur_pick(cursor, 1)\ncur_has_target(cursor)\ncur_t_on_tile(cursor)\ncur_t_disabled(cursor)\ncur_t_protected(cursor)"
        );
    }

    #[test]
    fn aim_is_the_tile_centre_without_a_model() {
        let mut fake = Fake::default();
        fake.answer("cur_t_tile_x", &[4]).answer("cur_t_tile_y", &[6]).answer("cur_t_tile_height", &[2]);
        with_fake(&mut fake, |h, world| assert_eq!(h.target_aim(world), point([4.5, 6.5, 2.0])));
        let mut fake = Fake::default();
        fake.answer("cur_t_has_complex", &[1]).answer("cur_t_has_model", &[1]).answer("cur_t_scale", &[2]);
        with_fake(&mut fake, |h, world| {
            h.target_aim(world);
        });
        assert_eq!(
            fake.calls(),
            "cur_t_has_complex(cursor)\ncur_t_has_model(cursor)\ncur_t_scale(cursor)\ncur_t_default_point(cursor, out)\n\
             cur_t_place(cursor, 0.0, 0.0, 0.0, out)"
        );
    }

    #[test]
    fn gather_and_convert() {
        let mut fake = Fake::default();
        fake.answer("cur_convert", &[1, 0, 0, 1]);
        with_fake(&mut fake, |h, world| {
            h.can_gather(UnitKinds::RESOURCE, world);
            assert_eq!(h.unit_convert(2, true, world), Conversion { converts: true, shielded: true });
            assert_eq!(h.unit_convert(2, true, world), Conversion { converts: false, shielded: false });
        });
        assert_eq!(
            fake.calls(),
            "cur_can_gather(cursor, UnitKinds(8))\ncur_convert(cursor, 2)\ncur_convert(cursor, 2)"
        );
    }

    #[test]
    fn the_one_call_questions_pass_their_indices_on() {
        let mut fake = Fake::default();
        fake.answer("cur_flags", &[6]).answer("cur_sel_priest", &[1]);
        with_fake(&mut fake, |h, world| {
            assert_eq!(h.flags(world), UnitKinds::MILITARY | UnitKinds::PRIEST);
            h.release(world);
            assert!(h.unit_is_priest(4, world));
            assert!(!h.cargo_can_attack(4, 2, world));
        });
        assert_eq!(
            fake.calls(),
            "cur_flags(cursor)\ncur_release(cursor)\ncur_sel_priest(cursor, 4)\ncur_cargo_can_attack(cursor, 4, 2)"
        );
    }

    #[test]
    fn the_reads_answer_nothing_without_units() {
        let mut fake = Fake::default();
        with_fake(&mut fake, |h, world| {
            assert_eq!(h.first(world), FirstUnit::None);
            assert_eq!(h.target_kind(world), UnitKinds::NONE);
            assert_eq!(h.target_hit_points(world), 0);
            assert!(!h.target_attacks(world));
            assert_eq!(h.unit_count(world), 0);
            assert_eq!(h.unit_cargo_count(0, world), 0);
            // the owner of no target is no player: "not ours", and no war with nobody
            assert_eq!(h.target_owner(world), TargetOwner::LocalPlayer);
            assert_eq!(h.unit_position(0, world), point([0.0; 3]));
        });
        // the plain reads ask the host nothing
        assert_eq!(fake.calls(), "");
    }
}
