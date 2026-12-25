//! Unit record changes shared by construction, movement, and combat.
use crate::ids::{PlayerHandle, UnitHandle};
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use crate::units::rec;
// Only arena operations run under the exclusive borrow. Combat, capture and AI
// callbacks may re-enter the world and must run after releasing it.
#[derive(Clone, Copy)]
pub(crate) enum UnitEdit {
    Player(Option<PlayerHandle>),
    Tile(Option<(u32, u32)>),
    HitPoints(i32),
    Height(f32),
    ResourceAmount(i32),
    TakeResource(i32),
    Class(Option<crate::ids::UnitClassHandle>),
    ComplexSelf,
    LastAttacker(Option<UnitHandle>),
    SurvivedHit(i32),
    FinishCollisionPass,
    QueueShiftBuild,
    Command(Option<crate::ids::ActionHandle>),
    NextTriggerTime(u32),
    ExitingUnit(i32),
    ClearCollisionCount,
    ClearCollisionState,
}

impl UnitEdit {
    pub(in crate::units) fn apply_in(self, w: &mut crate::World, unit: impl Into<rec::UnitRef>) {
        // Stage the new owner before assigning the slot, even during a reload.
        let owner = if let Self::Player(Some(handle)) = self {
            w.player_id_of_addr(handle).or_else(|| {
                let id = w.player_by_handle(handle)?.player_id()?;
                w.stage_player(id, handle);
                Some(id)
            })
        } else {
            None
        };
        let Some(id) = unit.into().id_in(w.units()) else { return };
        let attacker = if let Self::LastAttacker(a) = self { rec::unit_id_in(w, a) } else { None };
        let class = if let Self::Class(a) = self { w.unit_classes().id_of_handle(a) } else { None };
        let pos = if let Self::Tile(Some((x, y))) = self {
            w.map()
                .and_then(|m| m.tile(i64::from(x), i64::from(y)))
                .map(|_| crate::ids::TilePos::new(x as u16, y as u16))
        } else {
            None
        };
        let Some(u) = w.units_mut().get_mut(id) else { return };
        match self {
            Self::Player(_) => u.rts.player = owner,
            Self::Tile(..) => u.rts.tile = pos,
            Self::HitPoints(n) => u.unit.hit_points = n,
            Self::SurvivedHit(points) => {
                u.unit.hit_points = points;
                let Some(id) = u.unit.complex_unit else { return };
                let Some(class) = w.units().get(id).and_then(|cx| cx.unit.unit_class) else { return };
                let airborne = w.class(class).is_some_and(|c| c.fields.has_role(ee_data::unit_roles::Role::Airplane));
                let cx = &mut w.units_mut().get_mut(id).expect("resolved complex unit").complex;
                cx.target_search_timer = 0;
                if airborne && cx.ammunition > 0 && points == 1 {
                    cx.flight_time = 0;
                }
            }
            Self::ResourceAmount(n) => u.unit.resource_amount = n,
            Self::TakeResource(n) => u.unit.resource_amount = u.unit.resource_amount.wrapping_sub(n),
            Self::Class(_) => u.unit.unit_class = class,
            Self::ComplexSelf => u.unit.complex_unit = Some(id),
            Self::LastAttacker(_) => u.complex.last_attacker = attacker,
            Self::Command(handle) => u.complex.command = handle,
            Self::ExitingUnit(id) => u.complex.exiting_unit_id = id,
            Self::Height(height) => {
                if u.complex.height != height {
                    u.complex.height = height;
                }
            }
            Self::ClearCollisionState => u.complex.collision_state = 0,
            Self::ClearCollisionCount => u.complex.collision_resolution_count = 0.0,
            Self::NextTriggerTime(time) => u.complex.next_trigger_time = time,
            Self::QueueShiftBuild | Self::FinishCollisionPass => {
                let Some(id) = u.unit.complex_unit else { return };
                let Some(cx) = w.units_mut().get_mut(id) else { return };
                match self {
                    Self::QueueShiftBuild => cx.complex.has_shift_queued_build = true,
                    Self::FinishCollisionPass => {
                        cx.complex.f24c = cx.complex.collision_resolution_count;
                        cx.complex.collision_resolution_count = 0.0;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
}

#[cfg(test)]
mod eu_world_tests {
    use super::*;
    use crate::ids::TechnologyId;
    use UnitEdit::*;

    #[test]
    fn set_player_stages_the_saved_owner_and_clears_missing_links() {
        let mut w = crate::World::new();
        let (_, unit) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.player_id = crate::ids::PlayerId::new(3).unwrap();
        let handle = w.register_unplaced_player(owner);
        let slot = crate::ids::PlayerId::new(3).unwrap();
        Player(Some(handle)).apply_in(&mut w, unit);
        assert_eq!(rec::unit_in(&w, unit).unwrap().rts.player, Some(slot));
        assert_eq!(w.player_key(slot), Some(handle));
        w.install_player_from_handle(slot, handle);
        Player(None).apply_in(&mut w, unit);
        assert_eq!(rec::unit_in(&w, unit).unwrap().rts.player, None);
        Player(Some(handle)).apply_in(&mut w, unit);
        assert_eq!(rec::unit_in(&w, unit).unwrap().rts.player, Some(slot));
        Player(Some(PlayerHandle::fixture(usize::MAX))).apply_in(&mut w, unit);
        assert_eq!(rec::unit_in(&w, unit).unwrap().rts.player, None);
    }

    #[test]
    fn complex_updates_follow_the_link_and_stop_after_clear() {
        let mut w = crate::World::new();
        let (id, unit) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        ComplexSelf.apply_in(&mut w, unit);
        assert_eq!(w.units().get(id).unwrap().unit.complex_unit, Some(id));
        let cx = &mut w.units_mut().get_mut(id).unwrap().complex;
        cx.target_search_timer = 23;
        cx.collision_resolution_count = 3.0;
        FinishCollisionPass.apply_in(&mut w, unit);
        let cx = &w.units().get(id).unwrap().complex;
        assert_eq!((cx.f24c, cx.collision_resolution_count), (3.0, 0.0));
        assert_eq!(cx.target_search_timer, 23);
        crate::units::eu_more::clear(rec::unit_mut_in(&mut w, unit).unwrap());
        SurvivedHit(1).apply_in(&mut w, unit);
        assert_eq!(w.units().get(id).unwrap().unit.complex_unit, None);
        assert_eq!(w.units().get(id).unwrap().complex.target_search_timer, 23);
    }

    #[test]
    fn only_shift_build_follows_the_complex_link_for_command_edits() {
        let mut w = crate::World::new();
        let (linked, _) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let mut source = Box::new(crate::world::Unit::new(false));
        source.complex.collision_resolution_count = 2.5;
        source.complex.collision_state = 1;
        let (id, unit) = w.units_mut().insert(source, false);
        w.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(linked);

        QueueShiftBuild.apply_in(&mut w, unit);
        Command(Some(crate::ids::ActionHandle::fixture(42))).apply_in(&mut w, unit);
        NextTriggerTime(123).apply_in(&mut w, unit);
        ExitingUnit(-1).apply_in(&mut w, unit);
        ClearCollisionCount.apply_in(&mut w, unit);
        ClearCollisionState.apply_in(&mut w, unit);
        Height(-3.25).apply_in(&mut w, unit);
        let source = &w.units().get(id).unwrap().complex;
        assert!(!source.has_shift_queued_build);
        assert_eq!(source.command, Some(crate::ids::ActionHandle::fixture(42)));
        assert_eq!(source.next_trigger_time, 123);
        assert_eq!(source.collision_resolution_count, 0.0);
        assert_eq!(source.collision_state, 0);
        assert_eq!(source.height, -3.25);
        assert_eq!(source.exiting_unit_id, -1);
        assert!(w.units().get(linked).unwrap().complex.has_shift_queued_build);
        Command(None).apply_in(&mut w, unit);
        assert!(w.units().get(id).unwrap().complex.command.is_none());
    }

    #[test]
    fn resource_copy_supports_self_missing_and_foreign_handles() {
        let mut w = crate::World::new();
        let (_, src) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let (_, dst) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        ResourceAmount(i32::MIN).apply_in(&mut w, src);
        TakeResource(1).apply_in(&mut w, src);
        for handle in [src, dst] {
            rec::unit_mut_in(&mut w, handle).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
        }
        crate::units::eu_more::copy_from(&mut w, dst, Some(src));
        crate::units::eu_more::copy_from(&mut w, dst, Some(dst));
        assert_eq!(rec::unit_in(&w, dst).unwrap().unit.resource_amount, i32::MAX);
        let mut other = crate::World::new();
        ResourceAmount(7).apply_in(&mut other, dst);
        assert_eq!(rec::unit_in(&w, dst).unwrap().unit.resource_amount, i32::MAX);
        crate::units::eu_more::copy_from(&mut w, dst, None);
        assert_eq!(rec::unit_in(&w, dst).unwrap().unit.resource_amount, 0);
    }

    #[test]
    fn unit_edit_and_class_ref_stay_isolated_across_two_worlds_with_identical_ids() {
        use crate::ids::{ClassId, PlayerId, SavedUnitId};
        use crate::units::rec::ClassRef;
        use crate::units::uc_create::ClassProfile;
        use crate::units::uu_body::ClassSummary;
        use crate::world::UnitClass;

        let mut world_a = crate::World::new();
        let mut world_b = crate::World::new();
        // Otherwise both worlds issue the same handles, and a foreign one names a record of its own.
        world_b.skip_handles(9);

        let slot = ClassId::new(1);
        let proj_slot = ClassId::new(2);
        let mut cls_a = UnitClass::new();
        cls_a.fields.category = EEUnitCategory::kUnitCategoryAirplane; // airborne in SurvivedHit
        cls_a.fields.unit_type = ClassId::new(101);
        cls_a.fields.technology = Some(TechnologyId::new(11));
        cls_a.links.projectile_class = Some(proj_slot);
        let cls_handle_a = world_a.unit_classes_mut().insert(slot, cls_a);
        let proj_a = world_a.unit_classes_mut().insert(proj_slot, UnitClass::new());

        let mut cls_b = UnitClass::new();
        cls_b.fields.category = EEUnitCategory::kUnitCategoryLandCitizen; // land citizen (non-airborne)
        cls_b.fields.unit_type = ClassId::new(202);
        cls_b.fields.technology = Some(TechnologyId::new(22));
        cls_b.links.projectile_class = Some(proj_slot);
        let cls_handle_b = world_b.unit_classes_mut().insert(slot, cls_b);
        let proj_b = world_b.unit_classes_mut().insert(proj_slot, UnitClass::new());

        let pid = PlayerId::new(1).unwrap();
        let mut player_a = Box::new(crate::world::Player::new());
        player_a.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        let player_handle_a = world_a.name_player(&mut player_a);
        world_a.set_player(pid, player_a);

        let mut player_b = Box::new(crate::world::Player::new());
        player_b.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        let player_handle_b = world_b.name_player(&mut player_b);
        world_b.set_player(pid, player_b);

        let (id_a, unit_a) = world_a.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (id_b, unit_b) = world_b.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        assert_eq!(id_a, id_b);
        world_a.units_mut().register_saved_id(SavedUnitId::new(7), id_a);
        world_b.units_mut().register_saved_id(SavedUnitId::new(7), id_b);

        // ClassRef::resolve, ClassProfile::in_world, and ClassSummary::in_world isolate slots and handles per world.
        assert_eq!(ClassRef::Slot(slot).resolve(&world_a).unwrap().fields.unit_type, ClassId::new(101));
        assert_eq!(ClassRef::Slot(slot).resolve(&world_b).unwrap().fields.unit_type, ClassId::new(202));
        assert!(ClassRef::Handle(Some(cls_handle_a)).resolve(&world_b).is_none());
        assert!(ClassRef::Handle(Some(cls_handle_b)).resolve(&world_a).is_none());
        assert_eq!(ClassProfile::in_world(&world_a, slot).unwrap().projectile, Some(proj_a));
        assert_eq!(ClassProfile::in_world(&world_b, slot).unwrap().projectile, Some(proj_b));
        assert_eq!(ClassSummary::in_world(&world_a, cls_handle_a).technology, Some(TechnologyId::new(11)));
        assert_eq!(ClassSummary::in_world(&world_b, cls_handle_b).technology, Some(TechnologyId::new(22)));

        // Apply edits in each world and verify cross-world handles and shared IDs never bleed across worlds.
        ComplexSelf.apply_in(&mut world_a, unit_a);
        ComplexSelf.apply_in(&mut world_b, unit_b);
        Class(Some(cls_handle_a)).apply_in(&mut world_a, unit_a);
        Class(Some(cls_handle_b)).apply_in(&mut world_b, unit_b);
        Player(Some(player_handle_a)).apply_in(&mut world_a, unit_a);
        Player(Some(player_handle_b)).apply_in(&mut world_b, unit_b);
        HitPoints(80).apply_in(&mut world_a, unit_a);
        HitPoints(120).apply_in(&mut world_b, unit_b);
        ResourceAmount(50).apply_in(&mut world_a, unit_a);
        ResourceAmount(90).apply_in(&mut world_b, unit_b);

        // Foreign unit handle and foreign class handle must be no-ops / None in the other world.
        HitPoints(999).apply_in(&mut world_b, unit_a);
        TakeResource(20).apply_in(&mut world_a, unit_a);
        assert_eq!(world_a.units().get(id_a).unwrap().unit.resource_amount, 30);
        assert_eq!(world_b.units().get(id_b).unwrap().unit.resource_amount, 90);
        assert_eq!(world_b.units().get(id_b).unwrap().unit.hit_points, 120);

        // SurvivedHit resolves the shared ClassId(1) inside each world's own UnitClassTable.
        for w in [&mut world_a, &mut world_b] {
            let cx = &mut w.units_mut().get_mut(id_a).unwrap().complex;
            cx.ammunition = 4;
            cx.flight_time = 500;
            cx.target_search_timer = 17;
        }
        SurvivedHit(1).apply_in(&mut world_a, unit_a);
        SurvivedHit(1).apply_in(&mut world_b, unit_b);
        assert_eq!(world_a.units().get(id_a).unwrap().complex.flight_time, 0);
        assert_eq!(world_b.units().get(id_b).unwrap().complex.flight_time, 500);
        assert_eq!(rec::player_key_in(&world_a, world_a.units().get(id_a).unwrap().rts.player), Some(player_handle_a));
        assert_eq!(rec::player_key_in(&world_b, world_b.units().get(id_b).unwrap().rts.player), Some(player_handle_b));
    }
}
