//! Collect generated effects immediately, in generated-list and target order.
//! No borrowed unit or effect record may survive a graphics callback.

use crate::ids::{AreaEffectHandle, AreaGraphicHandle, UnitHandle};
use crate::tech::area_effect::affects_cloak;
use crate::tech::area_records::AreaEffects;
use crate::tech_consts::EEAreaEffectKind;
use crate::world::unit::Units;
use ee_base::math::types::Ge2DPoint;

#[derive(Debug, PartialEq)]
pub(super) struct Collection {
    pub source: Option<UnitHandle>,
    pub radius: f32,
    pub point: Ge2DPoint,
    pub player: i32,
}

impl Collection {
    fn rect(&self) -> crate::units::uu_reads::TileRect {
        use ee_base::math::um::floor;
        let Ge2DPoint { x, y } = self.point;
        let r = self.radius;
        (floor(x - r), floor(y - r), floor(x + r), floor(y + r))
    }

    /// Only the origin, largest radius, owner and original loop bound persist.
    /// Graphics callbacks can replace the generated list or disable its owner.
    fn read(world: &crate::World, unit: &crate::world::Unit, records: &AreaEffects) -> Option<(Self, usize)> {
        let source = unit.as_handle();
        let effects = unit.complex.mAreaEffects.items();
        if effects.is_empty() || !unit.complex.mIsBuilt {
            return None;
        }
        let mut radius = 0.;
        for &effect in effects {
            let r = records.radius_in(world, effect);
            if r > radius {
                radius = r;
            }
        }
        let player = unit.rts.mPlayer.and_then(|id| world.player(id)).map_or(0, |p| p.rts.mPlayerID as i32);
        let m = &unit.physical_model.location.m;
        let point = Ge2DPoint { x: m[0][3], y: m[1][3] };
        Some((Self { source: UnitHandle::from_u64(source), radius, point, player }, effects.len()))
    }

    fn generated(
        world: &crate::World,
        source: Option<UnitHandle>,
        records: &AreaEffects,
        index: usize,
    ) -> Option<(AreaEffectHandle, Scope)> {
        let effect = *crate::units::rec::unit_in(world, source)?.complex.mAreaEffects.items.get(index)?;
        let fields = records.fields(effect);
        if let Some(owner) = fields.mUnit.and_then(|owner| crate::units::rec::unit_in(world, owner.raw() as u64)) {
            if owner.complex.mIsDisabled && matches!(owner.complex.mDisabledReason, 0x1a | 0x1c) {
                return None;
            }
        }
        Some((effect, Scope::of(world, records, effect)))
    }

    fn apply_roster(
        &self,
        world: &mut crate::World,
        effect: AreaEffectHandle,
        scope: Scope,
        player: crate::ids::PlayerHandle,
    ) {
        use crate::units::player_units::next_unit_in;
        let mut previous = None;
        while let Some(unit) = next_unit_in(world, player, previous) {
            previous = Some(unit);
            let target = world.units().get_by_handle(unit).and_then(|u| world.units().get(u.unit.mComplexUnit?));
            if let Some(target) = target.and_then(crate::world::Unit::key) {
                let check = world.area_effects.coverage_in(world, effect, target, Some((self.player, self.point)));
                if check.is_some_and(|check| check.covers_global(world)) {
                    let (records, units) = world.effects_and_units();
                    scope.apply(records, units, effect, self.source, Some(target));
                }
            }
        }
    }
}

/// Preserve the original candidate order across output delivery. Only handles
/// and the current scope survive the callback. Coverage and links stay live.
pub(crate) struct Cursor {
    area: Collection,
    alive: Vec<Option<UnitHandle>>,
    effects: std::ops::Range<usize>,
    nearby: Option<(AreaEffectHandle, Scope, std::ops::Range<usize>)>,
}

impl Cursor {
    #[cfg(not(test))]
    pub(crate) fn start(world: &crate::World, source: crate::ids::UnitId) -> Option<Self> {
        use crate::units::uu_ffi;
        let (area, count) = Collection::read(world, world.units().get(source)?, &world.area_effects)?;
        let mut alive = Vec::new();
        uu_ffi::collect_matching(world, area.rect(), uu_ffi::RegionFilter::Alive, &mut alive);
        let alive = alive.into_iter().map(Some).collect();
        Some(Self { area, alive, effects: 0..count, nearby: None })
    }

    pub(crate) fn advance(&mut self, world: &mut crate::World) -> Option<(Option<UnitHandle>, AreaGraphicHandle)> {
        loop {
            if let Some((effect, scope, targets)) = &mut self.nearby {
                for index in targets.by_ref() {
                    let Some(target) = world
                        .units()
                        .get_by_handle(self.alive[index])
                        .and_then(|u| world.units().get(u.unit.mComplexUnit?))
                        .and_then(crate::world::Unit::key)
                    else {
                        continue;
                    };
                    let check = world.area_effects.coverage_in(
                        world,
                        *effect,
                        target,
                        Some((self.area.player, self.area.point)),
                    );
                    if check.is_some_and(|check| check.covers_in(world)) {
                        let (records, units) = world.effects_and_units();
                        if let Some(graphic) = scope.apply(records, units, *effect, self.area.source, Some(target)) {
                            return Some((Some(target), graphic));
                        }
                    }
                }
                self.nearby = None;
            }
            let index = self.effects.next()?;
            let Some((effect, scope)) = Collection::generated(world, self.area.source, &world.area_effects, index)
            else {
                continue;
            };
            match scope {
                Scope::AllPlayers { players } => {
                    for i in 1..players {
                        if let Some(player) = crate::app::active::player_at(world, i) {
                            self.area.apply_roster(world, effect, scope, player);
                        }
                    }
                }
                Scope::Nearby { .. } => self.nearby = Some((effect, scope, 0..self.alive.len())),
            }
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Scope {
    AllPlayers { players: usize },
    Nearby { healing: bool },
}

impl Scope {
    fn of(world: &crate::World, records: &AreaEffects, effect: AreaEffectHandle) -> Self {
        let t = records.template_fields(effect);
        if t.mRadius <= 0. {
            Self::AllPlayers { players: crate::app::active::player_limit(world) }
        } else {
            Self::Nearby { healing: t.mKind == Some(EEAreaEffectKind::kAreaEffectHealing) }
        }
    }

    /// Called only for a covered target. Retain the effect before adding it.
    /// A local healing graphic is created after releasing the arena borrow.
    fn apply(
        self,
        records: &mut AreaEffects,
        units: &mut Units,
        effect: AreaEffectHandle,
        source: Option<UnitHandle>,
        target: Option<UnitHandle>,
    ) -> Option<AreaGraphicHandle> {
        let healing = self == Self::Nearby { healing: true };
        if healing && source == target {
            return None;
        }
        records.effects.retain(effect);
        units.get_by_handle_mut(target).expect("covered target").complex.mAffectingAreaEffects.items.push(effect);
        let fields = records.fields(effect);
        if affects_cloak(&fields) {
            crate::units::player_rest::CloakChange::Cloakable(true).apply_in(units, target);
        }
        if !healing {
            return None;
        }
        records.affecting_template(effect).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields};
    use crate::world::heads::AreaEffectHead;

    fn make(records: &mut AreaEffects, fields: EeAreaEffectTemplateFields) -> AreaEffectHandle {
        let kind = fields.mKind;
        let t = crate::tech::area_records::AreaRecords::default().template_from_parts(fields, Default::default());
        records.effects.insert(AreaEffectHead {
            template: Some(t.clone().into()),
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: EeAreaEffectFields { mKind: kind, ..Default::default() },
        })
    }

    #[test]
    fn radius_uses_each_effect_owner_and_rechecks_protection_before_visiting() {
        let mut records = AreaEffects::default();
        let mut w = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        let fields = EeAreaEffectTemplateFields { mRadius: 3., ..Default::default() };
        let scaled = make(&mut records, fields);
        let plain = make(&mut records, fields);
        unit.complex.mIsBuilt = false;
        unit.complex.mAreaEffects.items = vec![scaled, plain];
        unit.physical_model.location.m[0][3] = 7.;
        let (key, source) = w.units_mut().insert(unit, true);
        let (owner, handle) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        records.effects.update(scaled, |r| r.fields.mUnit = crate::ids::AreaOwnerHandle::from_raw(handle as usize));
        assert!(Collection::read(&w, w.units().get_by_handle(source).unwrap(), &records).is_none());
        w.units_mut().get_mut(key).unwrap().complex.mIsBuilt = true;
        assert_eq!(records.radius_in(&w, scaled), 0.);
        assert_eq!(Collection::read(&w, w.units().get_by_handle(source).unwrap(), &records).unwrap().0.radius, 3.);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mAreaEffectScale = 2.;
        let id = w.register_upgrade(stats);
        w.units_mut().get_mut(owner).unwrap().unit.mStats = Some(id);
        let (collection, count) = Collection::read(&w, w.units().get_by_handle(source).unwrap(), &records).unwrap();
        assert_eq!((collection.radius, collection.point.x, count), (6., 7., 2));
        assert_eq!(Collection::generated(&w, UnitHandle::from_u64(source), &records, 0).unwrap().0, scaled);
        let cx = &mut w.units_mut().get_mut(owner).unwrap().complex;
        cx.mIsDisabled = true;
        cx.mDisabledReason = 0x1c;
        assert!(Collection::generated(&w, UnitHandle::from_u64(source), &records, 0).is_none());
        assert_eq!(Collection::generated(&w, UnitHandle::from_u64(source), &records, 1).unwrap().0, plain);
    }

    #[test]
    fn zero_radius_uses_all_players_even_for_a_source_inside_a_larger_region() {
        let collection = Collection {
            source: UnitHandle::from_raw(9),
            radius: 2.,
            point: Ge2DPoint { x: 10.5, y: 20.5 },
            player: 3,
        };
        assert_eq!(collection.rect(), (8, 18, 12, 22));
        let mut records = AreaEffects::default();
        let mut units = Units::default();
        let (_, source) = units.insert(Box::new(crate::world::Unit::new(true)), false);
        let effect = make(
            &mut records,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectHealing),
                mRadius: 0.,
                ..Default::default()
            },
        );
        let scope = Scope::of(&crate::World::new(), &records, effect);
        assert!(matches!(scope, Scope::AllPlayers { .. }));
        assert_eq!(
            scope.apply(&mut records, &mut units, effect, UnitHandle::from_u64(source), UnitHandle::from_u64(source)),
            None
        );
        assert_eq!(units.get_by_handle(source).unwrap().complex.mAffectingAreaEffects.items, [effect]);
    }

    #[test]
    fn global_pass_follows_the_roster_across_simple_units_and_checks_built_state() {
        use crate::app::unit_sets;
        use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;

        let mut world = crate::World::new();
        let mut row = vec![0u8; unit_sets::ee_unit_sets_record_size()];
        unit_sets::load_record_in(&mut world, &row);
        row[0x68] = 1;
        unit_sets::load_record_in(&mut world, &row);
        unit_sets::link_in(&mut world);
        let effect = make(
            &mut world.area_effects,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectConversionImmunity),
                mMode: 4,
                mUnitSet: 1,
                ..Default::default()
            },
        );
        let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (a, head) = insert();
        let (b, _) = insert();
        let (c, _) = insert();
        let (d, _) = insert();
        for (id, next) in [(a, Some(b)), (b, Some(c)), (c, Some(d)), (d, None)] {
            let u = world.units_mut().get_mut(id).unwrap();
            u.rts.mNext = next;
            u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            u.unit.mComplexUnit = (id != b).then_some(id);
            u.complex.mIsBuilt = id != c;
        }
        let pid = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(crate::world::Player::new());
        p.objects.mFirstUnit = crate::ids::UnitHandle::from_u64(head);
        world.set_player(pid, p);
        let player = world.player_handle(pid);
        let collection =
            Collection { source: UnitHandle::from_u64(head), radius: 0., point: Ge2DPoint::default(), player: 1 };
        collection.apply_roster(
            &mut world,
            effect,
            Scope::AllPlayers { players: 2 },
            crate::ids::PlayerHandle::from_u64(player).unwrap(),
        );
        for id in [a, b, c, d] {
            let effects = &world.units().get(id).unwrap().complex.mAffectingAreaEffects.items;
            if id == a || id == d {
                assert_eq!(effects, &[effect]);
            } else {
                assert!(effects.is_empty());
            }
        }
        assert_eq!(world.area_effects.effects.read(effect, |e| e.count.mReferenceCount), 3);
    }

    #[test]
    fn healing_resumes_with_live_links_and_the_original_target_order() {
        use crate::app::unit_sets;
        let mut world = crate::World::new();
        let mut row = vec![0u8; unit_sets::ee_unit_sets_record_size()];
        for _ in 0..4 {
            unit_sets::load_record_in(&mut world, &row);
        }
        row[0x68] = 1;
        unit_sets::load_record_in(&mut world, &row);
        unit_sets::link_in(&mut world);
        let heal = make(
            &mut world.area_effects,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectHealing),
                mMode: 4,
                mShape: 1,
                mUnitSet: 4,
                mRadius: 4.,
                ..Default::default()
            },
        );
        let graphic = AreaGraphicHandle::from_raw(40).unwrap();
        world.area_effects.replace_graphic(heal, Some(graphic));
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxHitPoints = 10;
        let stats = world.register_upgrade(stats);
        let mut insert = || {
            let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
            let u = world.units_mut().get_mut(id).unwrap();
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.unit.mComplexUnit = Some(id);
            u.complex.mIsBuilt = true;
            u.unit.mStats = Some(stats);
            u.unit.mHitPoints = 1;
            handle
        };
        let [source, a, b, c] = [insert(), insert(), insert(), insert()];
        world.units_mut().get_by_handle_mut(source).unwrap().complex.mAreaEffects.items = vec![heal, heal];
        let (area, count) =
            Collection::read(&world, world.units().get_by_handle(source).unwrap(), &world.area_effects).unwrap();
        let mut cursor = Cursor {
            area,
            effects: 0..count,
            alive: vec![
                UnitHandle::from_u64(source),
                UnitHandle::from_u64(a),
                UnitHandle::from_u64(b),
                UnitHandle::from_u64(c),
            ],
            nearby: None,
        };
        assert_eq!(cursor.advance(&mut world), Some((UnitHandle::from_u64(a), graphic)));
        world.units_mut().get_by_handle_mut(b).unwrap().unit.mComplexUnit = None;
        world.units_mut().get_by_handle_mut(source).unwrap().complex.mAreaEffects.items.pop();
        assert_eq!(cursor.advance(&mut world), Some((UnitHandle::from_u64(c), graphic)));
        assert_eq!(cursor.advance(&mut world), None);
        assert_eq!(world.area_effects.effects.read(heal, |e| e.count.mReferenceCount), 3);
    }

    #[test]
    fn local_healing_skips_self_and_returns_only_a_present_graphic_then_cloaks_in_order() {
        let mut records = AreaEffects::default();
        let mut units = Units::default();
        let (_, source) = units.insert(Box::new(crate::world::Unit::new(true)), false);
        let (_, target) = units.insert(Box::new(crate::world::Unit::new(true)), false);
        let heal = make(
            &mut records,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectHealing),
                mRadius: 4.,
                ..Default::default()
            },
        );
        let scope = Scope::of(&crate::World::new(), &records, heal);
        assert_eq!(
            scope.apply(&mut records, &mut units, heal, UnitHandle::from_u64(source), UnitHandle::from_u64(source)),
            None
        );
        assert!(units.get_by_handle(source).unwrap().complex.mAffectingAreaEffects.items.is_empty());
        assert_eq!(
            scope.apply(&mut records, &mut units, heal, UnitHandle::from_u64(source), UnitHandle::from_u64(target)),
            None
        );
        let graphic = AreaGraphicHandle::from_raw(40);
        records.replace_graphic(heal, graphic);
        assert_eq!(
            scope.apply(&mut records, &mut units, heal, UnitHandle::from_u64(source), UnitHandle::from_u64(target)),
            graphic
        );
        assert_eq!(records.effects.read(heal, |e| e.count.mReferenceCount), 3);
        assert!(!units.get_by_handle(target).unwrap().complex.mIsCloakable);
        let cloak = make(
            &mut records,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectCloaking),
                mRadius: 4.,
                ..Default::default()
            },
        );
        assert_eq!(
            Scope::of(&crate::World::new(), &records, cloak).apply(
                &mut records,
                &mut units,
                cloak,
                UnitHandle::from_u64(source),
                UnitHandle::from_u64(target)
            ),
            None
        );
        let u = &units.get_by_handle(target).unwrap().complex;
        assert!(u.mIsCloakable);
        assert_eq!(u.mAffectingAreaEffects.items, [heal, heal, cloak]);
    }
}
