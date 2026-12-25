//! Disaster damage uses a reverse walk of a fixed nearby list. Each hit,
//! immunity graphic or lightning strike can change the next candidate.

use crate::ids::UnitHandle;
use crate::units::{cls_dispatch, cu_inline, cu_world, player_units::Roster, UnitMembership};
use crate::world::graphic_effects::GraphicEffectId;
use crate::World;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Victim {
    unit: UnitHandle,
    id: u32,
}

#[derive(Debug, PartialEq)]
enum Impact {
    Damage(Victim),
    Immune { victim: Victim, graphic: Option<GraphicEffectId> },
}

fn impact(world: &World, unit: UnitHandle, blocked: bool) -> Option<Impact> {
    let row = world.units().get_by_handle(unit)?;
    let victim = Victim { unit, id: row.rts.unit_id };
    if blocked {
        if let Some(graphic) = cu_world::immunity_graphic_in(world, row) {
            return Some(Impact::Immune { victim, graphic });
        }
    }
    Some(Impact::Damage(victim))
}

/// Only living land buildings query the continent manager. That ordering
/// controls which region lookups appear in the simulation capture.
fn quake_target(world: &World, unit: UnitHandle, continent: i32, blocked: bool) -> Option<Impact> {
    let row = world.units().get_by_handle(unit)?;
    let class = world.class(row.unit.unit_class?)?;
    if !cls_dispatch::is_land_building(class.fields.category)
        || row.unit.hit_points <= 0
        || crate::astar::cm_inline::unit_non_space_region(world, Some(unit)) != continent
    {
        return None;
    }
    impact(world, unit, blocked)
}

/// The original checks for either link, including a head's next link and
/// stale predecessors. A linked building still takes damage under immunity,
/// but only its first candidate in the reverse walk takes the hit.
#[derive(Default)]
struct Carriers(Vec<Option<UnitHandle>>);

impl Carriers {
    fn admit(&mut self, world: &World, unit: UnitHandle, protected: bool) -> Option<Victim> {
        let row = world.units().get_by_handle(unit)?;
        if row.complex.previous_part.is_some() || row.complex.next_part.is_some() {
            let carrier = cu_inline::outermost_carrier(world.units(), row).key();
            if self.0.contains(&carrier) {
                return None;
            }
            self.0.push(carrier);
        } else if protected {
            return None;
        }
        Some(Victim { unit, id: row.rts.unit_id })
    }
}

#[derive(Debug, PartialEq)]
struct StormTarget {
    id: u32,
    complex: UnitHandle,
    nature: bool,
}

impl StormTarget {
    /// Compare against the storm part's ID, but use its complex owner's
    /// diplomacy. Nature can be struck and is exempt from damage afterwards.
    fn select(world: &World, storm: Option<UnitHandle>, member: UnitMembership) -> Option<Self> {
        let part = world.units().get_by_handle(storm)?;
        let target = world.units().get_by_handle(member.unit)?;
        if part.rts.unit_id == target.rts.unit_id {
            return None;
        }
        let complex = world.units().get(part.unit.complex_unit?)?;
        let owner = world.player_key(complex.rts.player?);
        let player = world.player_key(target.rts.player?);
        if owner == player {
            return None;
        }
        let enemy = world.player_by_handle(player)?.raw_id();
        if world.player_by_handle(owner)?.saved.enemies[enemy as usize] == 0
            || !member.resolve(world)
            || target.unit.hit_points <= 0
        {
            return None;
        }
        Some(Self {
            id: target.rts.unit_id,
            complex: complex.key()?,
            nature: player == Roster::Slot(crate::ids::PlayerId::GAIA).resolve_key(world),
        })
    }

    fn in_reach(distance_squared: f32, unit_radius: f32, storm_radius: f32) -> bool {
        let reach = unit_radius + storm_radius;
        reach * reach > distance_squared
    }
}

/// Each pass consumes the original nearby list from the end. Only decisions
/// requiring delivery leave the borrow. An immune linked building must be
/// checked for a carrier after its immunity graphic has run.
#[derive(Default)]
struct QuakeHits {
    units: Vec<UnitHandle>,
    carriers: Carriers,
    after_immunity: Option<UnitHandle>,
}

impl QuakeHits {
    fn next(&mut self, world: &World, continent: i32, blocked: bool, capture: bool) -> Option<Impact> {
        if let Some(unit) = self.after_immunity.take() {
            if let Some(hit) = self.carriers.admit(world, unit, true) {
                return Some(Impact::Damage(hit));
            }
        }
        while let Some(unit) = self.units.pop() {
            let Some(outcome) = quake_target(world, unit, continent, blocked) else { continue };
            let protected = match outcome {
                Impact::Immune { graphic, .. } if graphic.is_some() || capture => {
                    self.after_immunity = Some(unit);
                    return Some(outcome);
                }
                Impact::Immune { .. } => true,
                Impact::Damage(_) => false,
            };
            if let Some(hit) = self.carriers.admit(world, unit, protected) {
                return Some(Impact::Damage(hit));
            }
        }
        None
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::tech::{
        calamity_class::ClassSnapshot,
        calamity_quake::{Pulse, PulseResult},
        calamity_quake_fx,
        calamity_record::{DisasterStep, OrderObservation},
        calamity_storm,
    };
    use crate::units::{eu_hit, uu_ffi};
    use crate::world::effects::{EffectPlace, EffectRequest};

    fn hit(
        step: &DisasterStep<'_>,
        Victim { unit, id }: Victim,
        attacker: Option<UnitHandle>,
        damage: i32,
        sim_world: &mut crate::World,
    ) {
        let mode = if step.class.cast.blocked_by_immunity { 2 } else { 3 };
        let player = step.fields.player_number;
        if step.capture {
            OrderObservation::TakeHit { unit: id, damage, player, mode }.emit(step.owner, sim_world);
        }
        eu_hit::game::run_take_hit(step.owner, (unit, attacker), i64::from(damage), player, i64::from(mode), sim_world);
    }

    #[derive(Debug, PartialEq)]
    enum Strike {
        Lightning { id: u32, request: EffectRequest<'static> },
        Impact(Impact),
    }

    struct StormHits {
        units: Vec<UnitHandle>,
        after_lightning: Option<UnitHandle>,
    }

    impl StormHits {
        fn next(&mut self, world: &World, storm: Option<UnitHandle>, class: &ClassSnapshot) -> Option<Strike> {
            // The strike can remove the victim or change its immunity. If it
            // disappeared we can scan directly for the next strike.
            if let Some(unit) = self.after_lightning.take() {
                if let Some(outcome) = impact(world, unit, class.cast.blocked_by_immunity) {
                    return Some(Strike::Impact(outcome));
                }
            }
            while let Some(unit) = self.units.pop() {
                let member = UnitMembership { unit: Some(unit), index: class.unit_set as usize };
                let Some(target) = StormTarget::select(world, storm, member) else { continue };
                let distance = uu_ffi::distance_squared_in(world, Some(unit), Some(target.complex));
                let radius = uu_ffi::unit_radius_in(world, Some(unit), Some(target.complex));
                if StormTarget::in_reach(distance, radius, class.radius) {
                    self.after_lightning = (!target.nature).then_some(unit);
                    let request = calamity_storm::lightning(world, [target.complex, unit], class.effects[2]);
                    return Some(Strike::Lightning { id: target.id, request });
                }
            }
            None
        }
    }

    enum Sweep {
        Quake { continent: i32, hits: QuakeHits },
        Storm(StormHits),
    }

    enum Source {
        Earthquake(Pulse),
        Hurricane(f32),
    }

    enum Callback {
        Cracks,
        Observe(OrderObservation),
        Graphic,
        Hit { victim: Victim, attacker: Option<UnitHandle>, amount: i32 },
    }

    impl Sweep {
        fn next(&mut self, world: &World, step: &DisasterStep<'_>) -> Option<Strike> {
            match self {
                Self::Quake { continent, hits } => {
                    hits.next(world, *continent, step.class.cast.blocked_by_immunity, step.capture).map(Strike::Impact)
                }
                Self::Storm(hits) => hits.next(world, step.links.target_unit, step.class),
            }
        }
    }

    /// Keep the original candidates, but sample live state after each hit or
    /// graphic. A capture must run before its graphic, even when unreserved.
    fn damage(step: &mut DisasterStep<'_>, mut source: Source, radius: f32, sim_world: &mut crate::World) {
        let mut active = None;
        let mut graphic = None;
        let mut storm_remainder = None;
        let owner = step.owner;
        while let Some(callback) = owner.update_in(sim_world, |world| {
            if active.is_none() {
                let (mut sweep, attacker, amount) = match &mut source {
                    Source::Earthquake(pulse) => match pulse.advance(world, step) {
                        PulseResult::OpenCracks => return Some(Callback::Cracks),
                        PulseResult::Quiet => return None,
                        PulseResult::Damage { continent, amount } => {
                            (Sweep::Quake { continent, hits: QuakeHits::default() }, step.links.caster_unit, amount)
                        }
                    },
                    Source::Hurricane(elapsed) => {
                        let strike = crate::tech::calamity_hurricane::sample(world, step, *elapsed)?;
                        storm_remainder = Some(strike.remainder);
                        (
                            Sweep::Storm(StormHits { units: Vec::new(), after_lightning: None }),
                            step.links.target_unit,
                            strike.damage,
                        )
                    }
                };
                let at = step.links.target_location;
                let units = uu_ffi::units_near_in(world, [at.x, at.y, at.z], radius);
                let count = units.len() as u32;
                match &mut sweep {
                    Sweep::Quake { hits, .. } => hits.units = units,
                    Sweep::Storm(hits) => hits.units = units,
                }
                active = Some((sweep, attacker, amount));
                if step.capture {
                    return Some(Callback::Observe(OrderObservation::UnitsNear(count)));
                }
            }
            let (sweep, attacker, amount) = active.as_mut()?;
            loop {
                if let Some(request) = graphic.take() {
                    world.emit_effect(request);
                    return Some(Callback::Graphic);
                }
                let observation = match sweep.next(world, step)? {
                    Strike::Impact(Impact::Damage(victim)) => {
                        return Some(Callback::Hit { victim, attacker: *attacker, amount: *amount })
                    }
                    Strike::Lightning { id, request } => {
                        graphic = Some(request);
                        OrderObservation::Strike(id)
                    }
                    Strike::Impact(Impact::Immune { victim, graphic: effect }) => {
                        if effect.is_some() {
                            let place = EffectPlace::Unit {
                                unit: Some(victim.unit),
                                keeps_unit: false,
                                tag_point: 0,
                                goal_index: 0,
                            };
                            graphic = Some(EffectRequest { graphic_effect: effect, place });
                        }
                        OrderObservation::Immune(victim.id)
                    }
                };
                if step.capture {
                    return Some(Callback::Observe(observation));
                }
            }
        }) {
            match callback {
                Callback::Cracks => calamity_quake_fx::cracks(step, sim_world),
                Callback::Observe(event) => event.emit(step.owner, sim_world),
                Callback::Graphic => {}
                Callback::Hit { victim, attacker, amount } => hit(step, victim, attacker, amount, sim_world),
            }
        }
        if let Some(remainder) = storm_remainder {
            step.fields.int_place_holder1 = remainder;
        }
    }

    pub(in crate::tech) fn earthquake(
        step: &mut DisasterStep<'_>,
        pulse: Pulse,
        radius: f32,
        sim_world: &mut crate::World,
    ) {
        damage(step, Source::Earthquake(pulse), radius, sim_world);
    }

    pub(in crate::tech) fn hurricane(step: &mut DisasterStep<'_>, elapsed: f32, sim_world: &mut crate::World) {
        let radius = step.class.radius;
        damage(step, Source::Hurricane(elapsed), radius, sim_world);
    }
}

#[cfg(not(test))]
pub(super) use live::{earthquake, hurricane};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech_consts::EEAreaEffectKind;
    use crate::{
        app::unit_sets::{DbUnitSet, ReplaceSets},
        ids::{ClassId, PlayerId, UnitId},
        tech::area_effect::{EeAreaEffectCount, EeAreaEffectData, EeAreaEffectFields},
        world::{game_hooks::GameSession, heads::AreaEffectHead, view_tests::FakeWorld, Player, Unit, WorldView},
    };

    fn insert(world: &mut World, slot: u8, id: u32) -> (UnitId, UnitHandle) {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = PlayerId::new(slot);
        unit.rts.unit_id = id;
        unit.unit.hit_points = 1;
        world.units_mut().insert(unit, false)
    }

    #[test]
    fn storm_uses_part_id_but_complex_diplomacy_and_allows_lightning_on_nature() {
        let mut header = FakeWorld::default();
        let mut world = World::new();
        ReplaceSets(&[DbUnitSet { id: 1, ..Default::default() }]).apply_in(&mut world);
        for slot in 0..=2 {
            let mut player = Box::new(Player::new());
            player.rts.player_id = crate::ids::PlayerId::new(slot).unwrap();
            if slot == 1 {
                player.saved.enemies[0] = 1;
                player.saved.enemies[2] = 1;
            }
            world.set_player(PlayerId::new(slot).unwrap(), player);
        }
        header.rts.num_players = 3;
        header.rts.players[0] = Some(world.player(PlayerId::new(0).unwrap()).unwrap().handle());
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let (key, complex) = insert(&mut world, 1, 1);
        let (part, storm) = insert(&mut world, 2, 2);
        world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(key);
        let (_, nature) = insert(&mut world, 0, 3);
        let (enemy, unit) = insert(&mut world, 2, 4);
        let member = |unit: UnitHandle, index| UnitMembership { unit: Some(unit), index };
        let select = |w: &World, unit| StormTarget::select(w, Some(storm), member(unit, 0));
        assert_eq!(select(&world, storm), None);
        assert_eq!(select(&world, complex), None);
        assert_eq!(select(&world, nature), Some(StormTarget { id: 3, complex, nature: true }));
        assert_eq!(select(&world, unit), Some(StormTarget { id: 4, complex, nature: false }));
        assert_eq!(StormTarget::select(&world, Some(storm), member(unit, 1)), None);
        world.units_mut().get_mut(enemy).unwrap().unit.hit_points = 0;
        assert_eq!(select(&world, unit), None);
        assert!(StormTarget::in_reach(8., 1., 2.));
        assert!(!StormTarget::in_reach(9., 1., 2.));
        assert!(!StormTarget::in_reach(f32::NAN, 1., 2.));
    }

    #[test]
    fn quake_requires_living_land_building_on_casters_continent() {
        let mut world = World::new();
        let (key, unit) = insert(&mut world, 0, 9);
        assert_eq!(quake_target(&world, unit, 0, false), None);
        let id = ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
        world.unit_classes_mut().insert(id, class);
        world.units_mut().get_mut(key).unwrap().unit.unit_class = Some(id);
        assert_eq!(quake_target(&world, unit, 0, false), Some(Impact::Damage(Victim { unit, id: 9 })));
        assert_eq!(quake_target(&world, unit, 1, false), None);
        world.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
        assert_eq!(quake_target(&world, unit, 0, false), None);
    }

    #[test]
    fn immunity_without_graphic_still_blocks_except_once_per_linked_quake_carrier() {
        let mut world = World::new();
        let (head, carrier) = insert(&mut world, 0, 1);
        let (part, unit) = insert(&mut world, 0, 2);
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
        world.units_mut().get_mut(part).unwrap().complex.affecting_area_effects.items.push(effect);
        let victim = Victim { unit, id: 2 };
        assert_eq!(impact(&world, unit, true), Some(Impact::Immune { victim, graphic: None }));
        assert_eq!(impact(&world, unit, false), Some(Impact::Damage(victim)));
        let class_id = ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
        world.unit_classes_mut().insert(class_id, class);
        for key in [head, part] {
            world.units_mut().get_mut(key).unwrap().unit.unit_class = Some(class_id);
        }
        let wave = || QuakeHits { units: vec![carrier, unit], ..Default::default() };
        // With no graphic and no observer the protected part can be skipped
        // in the same read that finds the carrier.
        assert_eq!(wave().next(&world, 0, true, false), Some(Impact::Damage(Victim { unit: carrier, id: 1 })));
        let mut reported = wave();
        assert_eq!(reported.next(&world, 0, true, true), Some(Impact::Immune { victim, graphic: None }));
        // A callback links the part before its admission check.
        world.units_mut().get_mut(head).unwrap().complex.next_part = Some(part);
        world.units_mut().get_mut(part).unwrap().complex.previous_part = Some(head);
        assert_eq!(reported.next(&world, 0, true, true), Some(Impact::Damage(victim)));
        assert_eq!(reported.next(&world, 0, true, true), None);
        let mut silent = wave();
        assert_eq!(silent.next(&world, 0, true, false), Some(Impact::Damage(victim)));
        assert_eq!(silent.next(&world, 0, true, false), None);
    }
}
