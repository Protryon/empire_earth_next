//! Area spells snapshot the units in range, then revisit them in reverse
//! order. Infecting a unit can change the next unit's owner or immunity.

use super::{area_records::Search, calamity_class::ClassSnapshot, calamity_record::UnitSpell};
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::UnitHandle;
use crate::tech_consts::EEAreaEffectKind;
use crate::units::{cu_world, player_units::Roster, rec::MapSource, UnitMembership};
use crate::world::graphic_effects::GraphicEffectId;
use crate::World;
use ee_base::math::{types::Ge2DPoint, um::floor};

/// Keep the tile walk separate from the unit search. It produces UUTL and
/// continent queries even when only the units will receive the spell.
pub(super) fn tiles(world: &World, step: &UnitSpell<'_>) -> Vec<[i32; 2]> {
    let at = step.links.target_location;
    let radius = step.class.radius_tiles;
    let mut tiles = Vec::new();
    #[cfg(not(test))]
    crate::units::uu_ffi::tiles_in_radius(world, [floor(at.x), floor(at.y)], radius, true, &mut tiles);
    #[cfg(test)]
    crate::units::uu_tiles::tiles_in_radius([floor(at.x), floor(at.y)], radius, true, &mut tiles);
    let Some(map) = MapSource::Order.select(world) else { return Vec::new() };
    tiles.retain(|&[x, y]| map.tile(i64::from(x as u32), i64::from(y as u32)).is_some());
    if step.class.kind != Some(Calamity::kCalamityLeprosy) && step.class.cast.blocked_by_immunity {
        let search = world.area_effects.search_in(
            world,
            Search::Effect(EEAreaEffectKind::kAreaEffectCalamityImmunity),
            step.fields.player_number,
            None,
        );
        tiles.retain(|&[x, y]| search.find_in(world, Ge2DPoint { x: x as f32, y: y as f32 }).is_none());
    }
    tiles
}

#[derive(Debug, PartialEq)]
enum Action {
    Infect(UnitHandle),
    ShowImmunity { unit: UnitHandle, graphic: GraphicEffectId },
}

fn next(
    world: &World,
    class: &ClassSnapshot,
    caster: Option<UnitHandle>,
    candidates: &mut Vec<UnitHandle>,
) -> Option<Action> {
    while let Some(unit) = candidates.pop() {
        let membership = UnitMembership { unit: Some(unit), index: class.unit_set as usize };
        if !membership.resolve(world) {
            continue;
        }
        let Some(row) = world.units().get_by_handle(unit) else { continue };
        if class.kind == Some(Calamity::kCalamityLeprosy) {
            if class.cast.blocked_by_immunity {
                match cu_world::immunity_graphic_in(world, row) {
                    Some(None) => continue,
                    Some(Some(graphic)) => return Some(Action::ShowImmunity { unit, graphic }),
                    None => {}
                }
            }
            return Some(Action::Infect(unit));
        }
        // Mind control includes friendly units only when a caster exists.
        if caster.is_some() && class.kind == Some(Calamity::kCalamityAEMindControl) {
            return Some(Action::Infect(unit));
        }
        let from =
            caster.map_or(Roster::Slot(crate::ids::PlayerId::GAIA), |_| Roster::OwnerOf(caster)).resolve_key(world);
        let Some(to) = row.rts.player.map(|id| world.player_key(id)) else { continue };
        if from == to {
            continue;
        }
        let Some((source, target)) = world.player_by_handle(from).zip(world.player_by_handle(to)) else { continue };
        if source.saved.enemies[target.player_id().index()] != 0 {
            return Some(Action::Infect(unit));
        }
    }
    None
}

pub(super) enum Spread {
    Immunity,
    Infect { unit: UnitHandle, active: super::contagion_store::ActiveHelper },
}

fn admit(world: &mut World, step: &UnitSpell<'_>, units: &mut Vec<UnitHandle>) -> Option<Spread> {
    use crate::world::effects::{EffectPlace, EffectRequest};
    while let Some(action) = next(world, &step.class, step.links.caster_unit, units) {
        match action {
            Action::ShowImmunity { unit, graphic } => {
                let place = EffectPlace::Unit { unit: Some(unit), keeps_unit: false, tag_point: 0, goal_index: 0 };
                world.emit_effect(EffectRequest { graphic_effect: Some(graphic), place });
                return Some(Spread::Immunity);
            }
            Action::Infect(unit) => {
                if let Some(active) = super::contagion_store::admit_target(world, step.fields.int_place_holder1, unit) {
                    return Some(Spread::Infect { unit, active });
                }
            }
        }
    }
    None
}

/// The first admission scans tiles before collecting units. Later admissions
/// retain that snapshot and check current ownership and immunity afresh.
pub(super) fn apply_in(
    world: &mut World,
    step: &UnitSpell<'_>,
    candidates: &mut Option<Vec<UnitHandle>>,
) -> Option<Spread> {
    #[cfg(not(test))]
    let units = candidates.get_or_insert_with(|| {
        drop(tiles(world, step));
        let at = step.links.target_location;
        let radius = step.class.radius_tiles as f32;
        crate::units::uu_ffi::units_in_radius_in(world, [at.x, at.y], radius)
    });
    #[cfg(test)]
    let units = candidates.as_mut().expect("unit fixtures supply the radius snapshot");
    admit(world, step, units)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::unit_sets::{DbUnitSet, ReplaceSets},
        ids::PlayerId,
        tech::area_effect::{EeAreaEffectCount, EeAreaEffectData, EeAreaEffectFields},
        world::{game_hooks::GameSession, heads::AreaEffectHead, view_tests::FakeWorld, Player, Unit, WorldView},
    };

    fn fixture() -> (World, [UnitHandle; 4]) {
        let mut world = World::new();
        ReplaceSets(&[DbUnitSet { id: 1, ..Default::default() }]).apply_in(&mut world);
        for slot in 0..=2 {
            let mut player = Box::new(Player::new());
            player.rts.player_id = crate::ids::PlayerId::new(slot).unwrap();
            player.saved.enemies[if slot == 0 { 1 } else { 2 }] = 1;
            world.set_player(PlayerId::new(slot).unwrap(), player);
        }
        let handles = [1, 2, 2, 1].map(|slot| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.player = PlayerId::new(slot);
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
        map.rts.size = 2;
        map.reserve_tiles(3);
        map.reset_grid(4);
        map.set_grid_slot(1, 0, Some(0));
        map.set_grid_slot(0, 1, Some(1));
        map.set_grid_slot(1, 1, Some(2));
        header.rts.map = Some(world.install_map(map));
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let owner = TestOwner(std::sync::Mutex::new(world));
        let class = ClassSnapshot { kind: Some(Calamity::kCalamityLeprosy), radius_tiles: 1, ..Default::default() };
        let mut links = CalamityHead::empty().links;
        links.target_location = ee_base::math::types::Ge3DPoint::new(0.75, 0.5, 0.);
        let step = UnitSpell::fixture(&owner, &class, links);
        assert_eq!(step.owner.inspect(|world| tiles(world, &step)), [[0, 1], [1, 0], [1, 1]]);
    }

    #[test]
    fn admission_rechecks_conversions_and_skips_dead_or_repeated_targets() {
        use crate::world::{game_hooks::TestOwner, heads::CalamityHead};
        let (mut world, [caster, first, second, dead]) = fixture();
        for unit in [first, second] {
            world.units_mut().get_by_handle_mut(unit).unwrap().unit.hit_points = 20;
        }
        let row = world.units_mut().get_by_handle_mut(dead).unwrap();
        row.unit.hit_points = 0;
        row.rts.player = PlayerId::new(2);
        let owner = TestOwner::default();
        let class = ClassSnapshot {
            kind: Some(Calamity::kCalamityAreaEffect),
            functor: Some(Default::default()),
            ..Default::default()
        };
        let mut links = CalamityHead::empty().links;
        links.caster_unit = Some(caster);
        let mut step = UnitSpell::fixture(&owner, &class, links);
        let id = crate::tech::calamity_infection::install_empty(&mut world, &step);
        step.fields.int_place_holder1 = id;
        let mut units = Some(vec![first, second, second, dead]);
        let Some(Spread::Infect { unit, active }) = apply_in(&mut world, &step, &mut units) else {
            panic!("live enemy")
        };
        assert_eq!(unit, second);
        assert!(world.contagions.helper(id).unwrap().units.is_empty());
        world.units_mut().get_by_handle_mut(first).unwrap().rts.player = PlayerId::new(1);
        active.finish(&mut world.contagions);
        assert!(apply_in(&mut world, &step, &mut units).is_none());
        assert!(units.unwrap().is_empty());
        assert_eq!(world.contagions.helper(id).unwrap().units, [second]);
    }

    #[test]
    fn reverse_walk_reads_the_next_targets_live_owner_after_conversion() {
        let (mut world, [caster, first, second, ally]) = fixture();
        for kind in [Calamity::kCalamityAreaEffect, Calamity::kCalamityAEExtraDamage] {
            let class = ClassSnapshot { kind: Some(kind), ..Default::default() };
            let mut targets = vec![first, second, ally];
            let first_unit = world.units_mut().get_by_handle_mut(first).unwrap();
            first_unit.rts.player = PlayerId::new(2);
            assert_eq!(next(&world, &class, Some(caster), &mut targets), Some(Action::Infect(second)));
            world.units_mut().get_by_handle_mut(first).unwrap().rts.player = PlayerId::new(1);
            assert_eq!(next(&world, &class, Some(caster), &mut targets), None);
        }
    }

    #[test]
    fn mind_control_includes_allies_but_without_a_caster_uses_the_published_nature_slot() {
        let mut header = FakeWorld::default();
        let (mut world, [caster, enemy, _, ally]) = fixture();
        let mut class = ClassSnapshot { kind: Some(Calamity::kCalamityAEMindControl), ..Default::default() };
        assert_eq!(next(&world, &class, Some(caster), &mut vec![ally]), Some(Action::Infect(ally)));
        header.rts.num_players = 3;
        header.rts.players[0] = Some(world.player(PlayerId::new(0).unwrap()).unwrap().handle());
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        assert_eq!(next(&world, &class, None, &mut vec![ally, enemy]), Some(Action::Infect(ally)));
        class.unit_set = 1;
        assert_eq!(next(&world, &class, Some(caster), &mut vec![ally]), None);
    }

    #[test]
    fn leprosy_respects_immunity_even_without_a_graphic() {
        let (mut world, [caster, unit, _, _]) = fixture();
        let records = &world.shared.areas;
        let template = records.make_template(
            &EeAreaEffectData {
                id: 1,
                kind: EEAreaEffectKind::kAreaEffectCalamityImmunity as i32,
                ..Default::default()
            },
            None,
        );
        let template = template.unwrap();
        let effect = world.area_effects.effects.insert(AreaEffectHead {
            template: Some(template.clone().into()),
            count: EeAreaEffectCount { reference_count: 1 },
            fields: EeAreaEffectFields::default(),
        });
        world.units_mut().get_by_handle_mut(unit).unwrap().complex.affecting_area_effects.items.push(effect);
        let mut class = ClassSnapshot { kind: Some(Calamity::kCalamityLeprosy), ..Default::default() };
        class.cast.blocked_by_immunity = true;
        assert_eq!(next(&world, &class, Some(caster), &mut vec![unit]), None);
        let graphic = GraphicEffectId::from_handle(91).unwrap();
        world.area_effects.replace_graphic(effect, Some(graphic));
        assert_eq!(next(&world, &class, Some(caster), &mut vec![unit]), Some(Action::ShowImmunity { unit, graphic }));
        class.cast.blocked_by_immunity = false;
        assert_eq!(next(&world, &class, Some(caster), &mut vec![unit, caster]), Some(Action::Infect(caster)));
        assert_eq!(next(&world, &class, Some(caster), &mut vec![unit]), Some(Action::Infect(unit)));
    }
}
