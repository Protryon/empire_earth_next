//! Area spells snapshot the units in range, then revisit them in reverse
//! order. Infecting a unit can change the next unit's owner or immunity.

use super::{
    area_effect::EE_AREA_EFFECT_CALAMITY_IMMUNITY, area_records::Search, calamity_class::ClassSnapshot,
    calamity_record::InfectionStep, calamity_update::kind,
};
#[cfg(not(test))]
use super::{calamity_infection, calamity_record::OrderObservation};
use crate::units::{cu_world, player_units::Roster, rec::MapSource, UnitMembership};
use crate::World;
use ee_base::math::{types::Ge2DPoint, um::floor};

/// Keep the tile walk separate from the unit search. It produces UUTL and
/// continent queries even when only the units will receive the spell.
pub(super) fn tiles(world: &World, step: &InfectionStep<'_>) -> Vec<[i32; 2]> {
    let at = step.links.mTargetLocation;
    let radius = step.class.radius_tiles;
    let mut tiles = Vec::new();
    #[cfg(not(test))]
    crate::units::uu_ffi::tiles_in_radius(
        &world.shared.environment.calamities.recording,
        floor(at.x),
        floor(at.y),
        radius,
        true,
        &mut tiles,
    );
    #[cfg(test)]
    crate::units::uu_tiles::tiles_in_radius(floor(at.x), floor(at.y), radius, true, &mut tiles);
    let Some(map) = MapSource::Published.select(world) else { return Vec::new() };
    tiles.retain(|&[x, y]| map.tile(i64::from(x as u32), i64::from(y as u32)).is_some());
    if step.class.kind != kind::LEPROSY && step.class.cast.blocked_by_immunity {
        let search = world.shared.areas.search_in(
            world,
            Search::Effect(EE_AREA_EFFECT_CALAMITY_IMMUNITY),
            step.fields.mPlayerNumber,
            None,
        );
        tiles.retain(|&[x, y]| search.find_in(world, Ge2DPoint { x: x as f32, y: y as f32 }).is_none());
    }
    tiles
}

#[derive(Debug, PartialEq)]
enum Action {
    Infect(u64),
    ShowImmunity { unit: u64, graphic: u64 },
}

fn next(world: &World, class: &ClassSnapshot, caster: u64, candidates: &mut Vec<u64>) -> Option<Action> {
    while let Some(unit) = candidates.pop() {
        let membership = UnitMembership { unit, index: class.unit_set as usize };
        if !membership.resolve(world) {
            continue;
        }
        let Some(row) = world.units().get_by_handle(unit) else { continue };
        if class.kind == kind::LEPROSY {
            if class.cast.blocked_by_immunity {
                match cu_world::immunity_graphic_in(world, row) {
                    Some(0) => continue,
                    Some(graphic) => return Some(Action::ShowImmunity { unit, graphic: graphic as u64 }),
                    None => {}
                }
            }
            return Some(Action::Infect(unit));
        }
        // Mind control includes friendly units only when a caster exists.
        if caster != 0 && class.kind == kind::AE_MIND_CONTROL {
            return Some(Action::Infect(unit));
        }
        let from = if caster == 0 { Roster::Slot(0) } else { Roster::OwnerOf(caster) }.resolve(world);
        let Some(to) = row.rts.mPlayer.map(|id| world.player_handle(id)) else { continue };
        if from == to {
            continue;
        }
        let Some((source, target)) = world.player_by_handle(from).zip(world.player_by_handle(to)) else { continue };
        if source.saved.mEnemies[target.raw_id() as usize] != 0 {
            return Some(Action::Infect(unit));
        }
    }
    None
}

enum Spread {
    Immunity,
    Infect { unit: u64, active: super::contagion_store::ActiveHelper },
}

fn admit(world: &mut World, step: &InfectionStep<'_>, units: &mut Vec<u64>) -> Option<Spread> {
    use crate::world::effects::{EffectPlace, EffectRequest};
    while let Some(action) = next(world, step.class, step.links.mCasterUnit as u64, units) {
        match action {
            Action::ShowImmunity { unit, graphic } => {
                let place = EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 };
                world.emit_effect(EffectRequest { graphic_effect: graphic, place });
                return Some(Spread::Immunity);
            }
            Action::Infect(unit) => {
                if let Some(active) = super::contagion_store::admit_target(world, step.fields.mIntPlaceHolder1, unit) {
                    return Some(Spread::Infect { unit, active });
                }
            }
        }
    }
    None
}

#[cfg(not(test))]
pub(super) fn apply(step: &mut InfectionStep<'_>) {
    let owner = step.owner;
    let basic = step.class.kind == kind::AREA_EFFECT;
    if step.capture {
        if basic {
            // The create observation sees the old ID. Publish it before
            // the apply observation, which can itself alter candidates.
            let id = calamity_infection::create(step, 0);
            OrderObservation::CreateHelper(id).emit(owner);
            step.fields.mIntPlaceHolder1 = id;
            step.commit();
        }
        OrderObservation::ApplyEffect.emit(owner);
    }
    let mut candidates = None;
    let mut returning: Option<super::contagion_store::ActiveHelper> = None;
    while let Some(action) = owner.update(|world| {
        if let Some(active) = returning.take() {
            active.finish(&mut world.contagions);
        }
        let units = candidates.get_or_insert_with(|| {
            if basic && !step.capture {
                step.fields.mIntPlaceHolder1 = calamity_infection::install_empty(world, step);
                step.commit();
            }
            drop(tiles(world, step));
            let at = step.links.mTargetLocation;
            crate::units::uu_ffi::units_in_radius_in(world, [at.x, at.y], step.class.radius_tiles as f32)
        });
        admit(world, step, units)
    }) {
        if let Spread::Infect { unit, active } = action {
            calamity_infection::infect(step, &active, unit);
            returning = Some(active);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::unit_sets::{DbUnitSet, ReplaceSets},
        ids::{AreaEffectHandle, AreaGraphicHandle, PlayerId},
        tech::area_effect::{EeAreaEffectCount, EeAreaEffectData, EeAreaEffectFields},
        world::{game_hooks::GameSession, heads::AreaEffectHead, view_tests::FakeWorld, Player, Unit, WorldView},
    };

    fn fixture() -> (World, [u64; 4]) {
        let mut world = World::new();
        ReplaceSets(&[DbUnitSet { mID: 1, ..Default::default() }]).apply_in(&mut world);
        for slot in 0..=2 {
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = u32::from(slot);
            player.saved.mEnemies[if slot == 0 { 1 } else { 2 }] = 1;
            world.set_player(PlayerId::new(slot).unwrap(), player);
        }
        let handles = [1, 2, 2, 1].map(|slot| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mPlayer = PlayerId::new(slot);
            world.units_mut().insert(unit, false).1
        });
        (world, handles)
    }

    #[test]
    fn leprosy_keeps_published_tiles_in_column_order_and_skips_holes() {
        use crate::world::{game_hooks::TestOwner, heads::CalamityHead, Map};
        let mut header = FakeWorld::default();
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 2;
        map.reserve_tiles(3);
        map.reset_grid(4);
        map.set_grid_slot(1, 0, Some(0));
        map.set_grid_slot(0, 1, Some(1));
        map.set_grid_slot(1, 1, Some(2));
        header.rts.mMap = std::ptr::with_exposed_provenance_mut(world.install_map(map) as usize);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let owner = TestOwner(std::sync::Mutex::new(world));
        let class = ClassSnapshot { kind: kind::LEPROSY, radius_tiles: 1, ..Default::default() };
        let mut links = CalamityHead::empty().links;
        links.mTargetLocation = ee_base::math::types::Ge3DPoint::new(0.75, 0.5, 0.);
        let step = InfectionStep::fixture(&owner, &class, links);
        assert_eq!(step.owner.inspect(|world| tiles(world, &step)), [[0, 1], [1, 0], [1, 1]]);
    }

    #[test]
    fn admission_rechecks_conversions_and_skips_dead_or_repeated_targets() {
        use crate::world::{game_hooks::TestOwner, heads::CalamityHead};
        let (mut world, [caster, first, second, dead]) = fixture();
        for unit in [first, second] {
            world.units_mut().get_by_handle_mut(unit).unwrap().unit.mHitPoints = 20;
        }
        let row = world.units_mut().get_by_handle_mut(dead).unwrap();
        row.unit.mHitPoints = 0;
        row.rts.mPlayer = PlayerId::new(2);
        let owner = TestOwner::default();
        let class = ClassSnapshot { kind: kind::AREA_EFFECT, functor: Some(Default::default()), ..Default::default() };
        let mut links = CalamityHead::empty().links;
        links.mCasterUnit = caster as usize;
        let mut step = InfectionStep::fixture(&owner, &class, links);
        let id = crate::tech::calamity_infection::install_empty(&mut world, &step);
        step.fields.mIntPlaceHolder1 = id;
        let mut units = vec![first, second, second, dead];
        let Some(Spread::Infect { unit, active }) = admit(&mut world, &step, &mut units) else { panic!("live enemy") };
        assert_eq!(unit, second);
        assert!(world.contagions.helper(id).unwrap().units.is_empty());
        world.units_mut().get_by_handle_mut(first).unwrap().rts.mPlayer = PlayerId::new(1);
        active.finish(&mut world.contagions);
        assert!(admit(&mut world, &step, &mut units).is_none());
        assert!(units.is_empty());
        assert_eq!(world.contagions.helper(id).unwrap().units, [second]);
    }

    #[test]
    fn reverse_walk_reads_the_next_targets_live_owner_after_conversion() {
        let (mut world, [caster, first, second, ally]) = fixture();
        for kind in [kind::AREA_EFFECT, kind::AE_EXTRA_DAMAGE] {
            let class = ClassSnapshot { kind, ..Default::default() };
            let mut targets = vec![first, second, ally];
            let first_unit = world.units_mut().get_by_handle_mut(first).unwrap();
            first_unit.rts.mPlayer = PlayerId::new(2);
            assert_eq!(next(&world, &class, caster, &mut targets), Some(Action::Infect(second)));
            world.units_mut().get_by_handle_mut(first).unwrap().rts.mPlayer = PlayerId::new(1);
            assert_eq!(next(&world, &class, caster, &mut targets), None);
        }
    }

    #[test]
    fn mind_control_includes_allies_but_without_a_caster_uses_the_published_nature_slot() {
        let mut header = FakeWorld::default();
        let (mut world, [caster, enemy, _, ally]) = fixture();
        let mut class = ClassSnapshot { kind: kind::AE_MIND_CONTROL, ..Default::default() };
        assert_eq!(next(&world, &class, caster, &mut vec![ally]), Some(Action::Infect(ally)));
        header.rts.mNumPlayers = 3;
        header.rts.mPlayers[0] = std::ptr::from_ref(world.player(PlayerId::new(0).unwrap()).unwrap()).cast_mut().cast();
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        assert_eq!(next(&world, &class, 0, &mut vec![ally, enemy]), Some(Action::Infect(ally)));
        class.unit_set = 1;
        assert_eq!(next(&world, &class, caster, &mut vec![ally]), None);
    }

    #[test]
    fn leprosy_respects_immunity_even_without_a_graphic() {
        let (mut world, [caster, unit, _, _]) = fixture();
        let records = &world.shared.areas;
        records.append_template(
            &EeAreaEffectData { mID: 1, mKind: EE_AREA_EFFECT_CALAMITY_IMMUNITY, ..Default::default() },
            None,
        );
        let template = records.manager.lock().unwrap().mTemplates[0].unwrap();
        let effect = records.effects.insert(AreaEffectHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: EeAreaEffectFields { mTemplate: Some(template), ..Default::default() },
        });
        world
            .units_mut()
            .get_by_handle_mut(unit)
            .unwrap()
            .complex
            .mAffectingAreaEffects
            .items
            .push(AreaEffectHandle::from_raw(effect).unwrap());
        let mut class = ClassSnapshot { kind: kind::LEPROSY, ..Default::default() };
        class.cast.blocked_by_immunity = true;
        assert_eq!(next(&world, &class, caster, &mut vec![unit]), None);
        world
            .shared
            .areas
            .templates
            .update(template.raw(), |t| t.links.mGraphicEffect = AreaGraphicHandle::from_raw(91));
        assert_eq!(next(&world, &class, caster, &mut vec![unit]), Some(Action::ShowImmunity { unit, graphic: 91 }));
        class.cast.blocked_by_immunity = false;
        assert_eq!(next(&world, &class, caster, &mut vec![unit, caster]), Some(Action::Infect(caster)));
        assert_eq!(next(&world, &class, caster, &mut vec![unit]), Some(Action::Infect(unit)));
    }
}
