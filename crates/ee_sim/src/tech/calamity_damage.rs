//! Disaster damage uses a reverse walk of a fixed nearby list. Each hit,
//! immunity graphic or lightning strike can change the next candidate.

use crate::units::{cls_dispatch, cu_inline, cu_world, player_units::Roster, UnitMembership};
use crate::World;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Victim {
    unit: u64,
    id: u32,
}

#[derive(Debug, PartialEq)]
enum Impact {
    Damage(Victim),
    Immune { victim: Victim, graphic: u64 },
}

fn impact(world: &World, unit: u64, blocked: bool) -> Option<Impact> {
    let row = world.units().get_by_handle(unit)?;
    let victim = Victim { unit, id: row.rts.mUnitID };
    if blocked {
        if let Some(graphic) = cu_world::immunity_graphic_in(world, row) {
            return Some(Impact::Immune { victim, graphic: graphic as u64 });
        }
    }
    Some(Impact::Damage(victim))
}

/// Only living land buildings query the continent manager. That ordering
/// controls which region lookups appear in the simulation capture.
fn quake_target(world: &World, unit: u64, continent: i32, blocked: bool) -> Option<Impact> {
    let row = world.units().get_by_handle(unit)?;
    let class = world.class(row.unit.mUnitClass?)?;
    if !cls_dispatch::is_land_building(class.fields.mCategory as usize)
        || row.unit.mHitPoints <= 0
        || crate::astar::cm_inline::unit_non_space_region(world, unit) != continent
    {
        return None;
    }
    impact(world, unit, blocked)
}

/// The original checks for either link, including a head's next link and
/// stale predecessors. A linked building still takes damage under immunity,
/// but only its first candidate in the reverse walk takes the hit.
#[derive(Default)]
struct Carriers(Vec<u64>);

impl Carriers {
    fn admit(&mut self, world: &World, unit: u64, protected: bool) -> Option<Victim> {
        let row = world.units().get_by_handle(unit)?;
        if row.complex.mPreviousPart.is_some() || row.complex.mNextPart.is_some() {
            let carrier = cu_inline::outermost_carrier(world.units(), row).as_handle();
            if self.0.contains(&carrier) {
                return None;
            }
            self.0.push(carrier);
        } else if protected {
            return None;
        }
        Some(Victim { unit, id: row.rts.mUnitID })
    }
}

#[derive(Debug, PartialEq)]
struct StormTarget {
    complex: u64,
    nature: bool,
}

impl StormTarget {
    /// Compare against the storm part's ID, but use its complex owner's
    /// diplomacy. Nature can be struck and is exempt from damage afterwards.
    fn select(world: &World, storm: u64, member: UnitMembership) -> Option<Self> {
        let part = world.units().get_by_handle(storm)?;
        let target = world.units().get_by_handle(member.unit)?;
        if part.rts.mUnitID == target.rts.mUnitID {
            return None;
        }
        let complex = world.units().get(part.unit.mComplexUnit?)?;
        let owner = world.player_handle(complex.rts.mPlayer?);
        let player = world.player_handle(target.rts.mPlayer?);
        if owner == player {
            return None;
        }
        let enemy = world.player_by_handle(player)?.raw_id();
        if world.player_by_handle(owner)?.saved.mEnemies[enemy as usize] == 0
            || !member.resolve(world)
            || target.unit.mHitPoints <= 0
        {
            return None;
        }
        Some(Self { complex: complex.as_handle(), nature: player == Roster::Slot(0).resolve(world) })
    }

    fn in_reach(distance_squared: f32, unit_radius: f32, storm_radius: f32) -> bool {
        let reach = unit_radius + storm_radius;
        reach * reach > distance_squared
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::tech::{
        calamity_record::{DisasterStep, OrderObservation},
        calamity_storm,
    };
    use crate::units::{eu_hit, uu_ffi};
    use crate::world::{
        effects::{EffectPlace, EffectRequest},
        outputs::MediaRequest,
    };

    fn nearby(step: &DisasterStep<'_>, radius: f32) -> impl Iterator<Item = u64> {
        let at = step.links.mTargetLocation;
        let units = step.owner.inspect(|w| uu_ffi::units_near_in(w, [at.x, at.y, at.z], radius));
        if step.capture {
            OrderObservation::UnitsNear(units.len() as u32).emit(step.owner);
        }
        units.into_iter().rev()
    }

    fn show_immunity(step: &DisasterStep<'_>, Victim { unit, id }: Victim, graphic: u64) {
        if step.capture {
            OrderObservation::Immune(id).emit(step.owner);
        }
        if graphic != 0 {
            let place = EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 };
            MediaRequest::effect(EffectRequest { graphic_effect: graphic, place }).submit(step.owner);
        }
    }

    fn hit(step: &DisasterStep<'_>, Victim { unit, id }: Victim, attacker: usize, damage: i32) {
        let mode = if step.class.cast.blocked_by_immunity { 2 } else { 3 };
        let player = step.fields.mPlayerNumber;
        if step.capture {
            OrderObservation::TakeHit { unit: id, damage, player, mode }.emit(step.owner);
        }
        eu_hit::game::run_take_hit(step.owner, (unit, attacker as u64), i64::from(damage), player, i64::from(mode));
    }

    pub(in crate::tech) fn earthquake(step: &DisasterStep<'_>, continent: i32, radius: f32, damage: i32) {
        let mut carriers = Carriers::default();
        let mut units = nearby(step, radius);
        while let Some(outcome) = step.owner.inspect(|world| {
            units.find_map(|unit| {
                let outcome = quake_target(world, unit, continent, step.class.cast.blocked_by_immunity)?;
                if matches!(outcome, Impact::Damage(_)) {
                    carriers.admit(world, unit, false)?;
                }
                Some(outcome)
            })
        }) {
            let victim = match outcome {
                Impact::Damage(victim) => victim,
                Impact::Immune { victim, graphic } => {
                    show_immunity(step, victim, graphic);
                    // Recheck links only after the immunity presentation has run.
                    let Some(hit) = step.owner.inspect(|world| carriers.admit(world, victim.unit, true)) else {
                        continue;
                    };
                    hit
                }
            };
            hit(step, victim, step.links.mCasterUnit, damage);
        }
    }

    pub(in crate::tech) fn hurricane(step: &DisasterStep<'_>, damage: i32) {
        let storm = step.links.mTargetUnit;
        let class = step.class;
        let mut units = nearby(step, class.radius);
        while let Some((unit, target)) = step.owner.inspect(|world| {
            units.find_map(|unit| {
                let target =
                    StormTarget::select(world, storm as u64, UnitMembership { unit, index: class.unit_set as usize })?;
                let distance = uu_ffi::distance_squared_in(world, unit, target.complex);
                let radius = uu_ffi::unit_radius_in(world, unit, target.complex);
                StormTarget::in_reach(distance, radius, class.radius).then_some((unit, target))
            })
        }) {
            calamity_storm::strike(step, unit);
            if target.nature {
                continue;
            }
            match step.owner.inspect(|world| impact(world, unit, class.cast.blocked_by_immunity)) {
                Some(Impact::Immune { victim, graphic }) => show_immunity(step, victim, graphic),
                Some(Impact::Damage(victim)) => hit(step, victim, storm, damage),
                None => {}
            }
        }
    }
}

#[cfg(not(test))]
pub(super) use live::{earthquake, hurricane};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::unit_sets::{DbUnitSet, ReplaceSets},
        ids::{AreaEffectHandle, ClassId, PlayerId, UnitId},
        tech::area_effect::{
            EeAreaEffectCount, EeAreaEffectData, EeAreaEffectFields, EE_AREA_EFFECT_CALAMITY_IMMUNITY,
        },
        world::{game_hooks::GameSession, heads::AreaEffectHead, view_tests::FakeWorld, Player, Unit, WorldView},
    };

    fn insert(world: &mut World, slot: u8, id: u32) -> (UnitId, u64) {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mPlayer = PlayerId::new(slot);
        unit.rts.mUnitID = id;
        unit.unit.mHitPoints = 1;
        world.units_mut().insert(unit, false)
    }

    #[test]
    fn storm_uses_part_id_but_complex_diplomacy_and_allows_lightning_on_nature() {
        let mut header = FakeWorld::default();
        let mut world = World::new();
        ReplaceSets(&[DbUnitSet { mID: 1, ..Default::default() }]).apply_in(&mut world);
        for slot in 0..=2 {
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = u32::from(slot);
            if slot == 1 {
                player.saved.mEnemies[0] = 1;
                player.saved.mEnemies[2] = 1;
            }
            world.set_player(PlayerId::new(slot).unwrap(), player);
        }
        header.rts.mNumPlayers = 3;
        header.rts.mPlayers[0] = std::ptr::from_ref(world.player(PlayerId::new(0).unwrap()).unwrap()).cast_mut().cast();
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let (key, complex) = insert(&mut world, 1, 1);
        let (part, storm) = insert(&mut world, 2, 2);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(key);
        let (_, nature) = insert(&mut world, 0, 3);
        let (enemy, unit) = insert(&mut world, 2, 4);
        let select = |w: &World, unit| StormTarget::select(w, storm, UnitMembership { unit, index: 0 });
        assert_eq!(select(&world, storm), None);
        assert_eq!(select(&world, complex), None);
        assert_eq!(select(&world, nature), Some(StormTarget { complex, nature: true }));
        assert_eq!(select(&world, unit), Some(StormTarget { complex, nature: false }));
        assert_eq!(StormTarget::select(&world, storm, UnitMembership { unit, index: 1 }), None);
        world.units_mut().get_mut(enemy).unwrap().unit.mHitPoints = 0;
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
        class.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding as u32;
        world.unit_classes_mut().insert(id, class);
        world.units_mut().get_mut(key).unwrap().unit.mUnitClass = Some(id);
        assert_eq!(quake_target(&world, unit, 0, false), Some(Impact::Damage(Victim { unit, id: 9 })));
        assert_eq!(quake_target(&world, unit, 1, false), None);
        world.units_mut().get_mut(key).unwrap().unit.mHitPoints = 0;
        assert_eq!(quake_target(&world, unit, 0, false), None);
    }

    #[test]
    fn immunity_without_graphic_still_blocks_except_once_per_linked_quake_carrier() {
        let mut world = World::new();
        let (head, carrier) = insert(&mut world, 0, 1);
        let (part, unit) = insert(&mut world, 0, 2);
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
            .get_mut(part)
            .unwrap()
            .complex
            .mAffectingAreaEffects
            .items
            .push(AreaEffectHandle::from_raw(effect).unwrap());
        let victim = Victim { unit, id: 2 };
        assert_eq!(impact(&world, unit, true), Some(Impact::Immune { victim, graphic: 0 }));
        assert_eq!(impact(&world, unit, false), Some(Impact::Damage(victim)));
        let mut carriers = Carriers::default();
        assert_eq!(carriers.admit(&world, unit, true), None);
        world.units_mut().get_mut(head).unwrap().complex.mNextPart = Some(part);
        world.units_mut().get_mut(part).unwrap().complex.mPreviousPart = Some(head);
        assert_eq!(carriers.admit(&world, unit, true), Some(victim));
        assert_eq!(carriers.admit(&world, carrier, false), None);
    }
}
