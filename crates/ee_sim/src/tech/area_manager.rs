//! Periodic area effects run in six full passes over the session player lists.
//! The active list from the preceding tick survives until all generators move.

use crate::ids::UnitId;
use crate::world::{PlayerView, WorldView};
use crate::World;

/// During a live load the header can expose staged slots. Never substitute
/// installed players for a hole in a published roster.
pub(super) fn player_at(world: &World, slot: usize) -> Option<PlayerView<'_>> {
    if let Some(view) = WorldView::from_world(world) {
        return view.player(slot);
    }
    PlayerView::from_world(world, crate::ids::PlayerId::from_index(slot)?)
}

/// A pass skips slot zero, and reads the next link only after the previous
/// operation has returned. Removing the current unit ends that player's walk
/// even when another unit immediately reuses its slot.
struct Pass {
    slot: usize,
    end: usize,
    current: Option<UnitId>,
}

impl Pass {
    fn start(world: &World) -> Self {
        let end = crate::app::active::player_limit(world);
        Self { slot: 1, end, current: None }
    }

    fn next(&mut self, world: &World) -> Option<u64> {
        let units = world.units();
        let mut link = self.current.take().and_then(|id| units.get(id)?.rts.mNext);
        loop {
            while let Some(unit) = link.and_then(|id| units.get(id)) {
                if let Some(handle) = unit.unit.mComplexUnit.and_then(|id| units.handle_of(id)) {
                    self.current = link;
                    return Some(handle);
                }
                link = unit.rts.mNext;
            }
            if self.slot >= self.end {
                return None;
            }
            let player = player_at(world, self.slot);
            self.slot += 1;
            link = player.and_then(|p| units.id_of_handle(p.player().objects.mFirstUnit.raw() as u64));
        }
    }
}

/// Resolve healing against the current list and health. Only selection can
/// require a UI callback, at which point resume at the next live effect.
struct Healing {
    pass: Pass,
    target: Option<u64>,
    cinematic: bool,
    index: usize,
}

impl Healing {
    fn start(world: &World, cinematic: bool) -> Self {
        Self { pass: Pass::start(world), target: None, index: 0, cinematic }
    }

    fn points(&mut self, world: &World, handle: u64, elapsed: f32) -> Option<i32> {
        use super::area_effect;
        let target = crate::units::rec::unit_in(world, handle)?;
        let records = &world.shared.areas;
        for &effect in target.complex.mAffectingAreaEffects.items.get(self.index..)? {
            self.index += 1;
            let e = records.fields(effect.raw());
            if e.mKind != area_effect::EE_AREA_EFFECT_HEALING {
                continue;
            }
            let template = e.mTemplate.expect("live healing template");
            let level = records.templates.read(template.raw(), |t| t.fields.mLevel);
            let max = target
                .unit
                .mStats
                .and_then(|id| world.upgrade(id.raw_u64()))
                .map_or(0, |stats| stats.fields.mMaxHitPoints);
            let cinematic = WorldView::from_world(world).map_or(self.cinematic, |view| view.in_cinematic());
            return area_effect::healed_points((target.unit.mHitPoints, max), cinematic, level, elapsed);
        }
        None
    }

    fn advance(
        &mut self,
        world: &mut World,
        elapsed: f32,
    ) -> Option<std::sync::Arc<crate::world::game_hooks::SharedWorld>> {
        loop {
            let unit = self.target.or_else(|| self.pass.next(world))?;
            self.target = Some(unit);
            while let Some(points) = self.points(world, unit, elapsed) {
                if let Some(ui) = crate::units::eu_body::set_points_in(world, unit, i64::from(points)) {
                    return Some(ui);
                }
            }
            self.target = None;
            self.index = 0;
        }
    }
}

#[cfg(not(test))]
pub use live::tick;

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::app::minimap::live::{Movement, UnitDot};
    use crate::tech::area_effect::{EeAreaEffectList, UnitEffectList};
    use crate::tech::area_records::{AreaLinks, AreaRecords};
    use crate::units::{cu_world, host_fwd, rec};
    use crate::world::game_hooks::GameWorld;
    use ee_base::math::types::Ge2DPoint;
    use std::sync::Arc;

    fn update_generated(world: &World) {
        let records = &world.shared.areas;
        let mut pass = Pass::start(world);
        while let Some(handle) = pass.next(world) {
            let Some(unit) = rec::unit_in(world, handle) else { continue };
            let m = &unit.physical_model.location.m;
            let position = Ge2DPoint { x: m[0][3], y: m[1][3] };
            for &effect in &unit.complex.mAreaEffects.items {
                records.effects.update(effect.raw(), |e| e.fields.mLocation = position);
                records.recount_in(world, effect);
            }
        }
    }

    fn rebuild(world: &World) {
        let records = &world.shared.areas;
        let mut pass = Pass::start(world);
        let mut manager = records.manager.lock().unwrap();
        manager.mEffects.clear();
        while let Some(handle) = pass.next(world) {
            let Some(unit) = rec::unit_in(world, handle) else { continue };
            if unit.complex.mIsBuilt {
                for &effect in &unit.complex.mAreaEffects.items {
                    records.effects.retain(effect.raw());
                    manager.mEffects.items.push(effect);
                }
            }
        }
    }

    enum Tick {
        Clear(Pass, Option<(u64, usize)>),
        Apply(Pass, Option<cu_world::GeneratedEffects>),
        Select(Pass),
        Rebuild,
        Heal(Healing),
    }

    enum Callback {
        Show(UnitDot),
        PublishGraphic,
        Replace { unit: u64, links: AreaLinks, kept: EeAreaEffectList },
        Release(Arc<AreaRecords>, Vec<crate::ids::AreaEffectHandle>),
        Notify(Arc<crate::world::game_hooks::SharedWorld>),
    }

    impl Tick {
        /// Walk across generators until a graphic must be delivered. The next
        /// target and the next roster link are both resolved after delivery.
        fn advance(&mut self, world: &mut World, elapsed: f32, cinematic: bool) -> Option<Callback> {
            loop {
                *self = match self {
                    Self::Clear(pass, resume) => {
                        while let Some((unit, index)) = resume.take().or_else(|| pass.next(world).map(|u| (u, 0))) {
                            if let Some((next, dot)) = host_fwd::restore_cloaks(world, unit, index) {
                                *resume = Some((unit, next));
                                return Some(Callback::Show(dot));
                            }
                            let links =
                                AreaLinks::capture(world, unit, UnitEffectList::Affecting).expect("live effect owner");
                            if !links.items.is_empty() {
                                return Some(Callback::Replace { unit, links, kept: EeAreaEffectList::default() });
                            }
                        }
                        Self::Apply(Pass::start(world), None)
                    }
                    Self::Apply(pass, cursor) => {
                        loop {
                            if let Some((target, graphic)) = cursor.as_mut().and_then(|c| c.advance(world)) {
                                world.emit_effect(host_fwd::unit_request(target, graphic.raw() as u64, false));
                                return Some(Callback::PublishGraphic);
                            }
                            let Some(unit) = pass.next(world) else { break };
                            *cursor = world
                                .units()
                                .id_of_handle(unit)
                                .and_then(|key| cu_world::GeneratedEffects::start(world, key));
                        }
                        Self::Select(Pass::start(world))
                    }
                    Self::Select(pass) => {
                        while let Some(unit) = pass.next(world) {
                            let links =
                                AreaLinks::capture(world, unit, UnitEffectList::Affecting).expect("live effect owner");
                            if !links.items.is_empty() {
                                let kept = links.strongest(world);
                                return Some(Callback::Replace { unit, links, kept });
                            }
                        }
                        update_generated(world);
                        // Keep the previous manager list visible during every destructor.
                        let records = &world.shared.areas;
                        let previous = records.manager.lock().unwrap().mEffects.items.clone();
                        if !previous.is_empty() {
                            *self = Self::Rebuild;
                            return Some(Callback::Release(records.clone(), previous));
                        }
                        Self::Rebuild
                    }
                    Self::Rebuild => {
                        rebuild(world);
                        Self::Heal(Healing::start(world, cinematic))
                    }
                    Self::Heal(healing) => return healing.advance(world, elapsed).map(Callback::Notify),
                };
            }
        }
    }

    pub fn tick(owner: &dyn GameWorld, elapsed: f32, cinematic: bool) {
        let mut tick = None;
        let mut replacement = None;
        while let Some(callback) = owner.update(|world| {
            // Re-resolve after the final destructor, before advancing the roster.
            if let Some((unit, kept)) = replacement.take() {
                if let Some(target) = world.units_mut().get_by_handle_mut(unit) {
                    target.complex.mAffectingAreaEffects = kept;
                }
            }
            tick.get_or_insert_with(|| Tick::Clear(Pass::start(world), None)).advance(world, elapsed, cinematic)
        }) {
            match callback {
                Callback::Show(dot) => dot.apply(Movement::Show),
                Callback::PublishGraphic => {}
                Callback::Replace { unit, links, kept } => {
                    links.replace_affecting(owner, &kept);
                    replacement = Some((unit, kept));
                }
                Callback::Release(records, effects) => {
                    for effect in effects {
                        records.release(owner, effect);
                    }
                }
                Callback::Notify(ui) => host_fwd::post_424(&ui),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::player_objects::UnitPtrHandle;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit};

    #[test]
    fn healing_yields_for_selection_then_rechecks_the_effects_and_health() {
        use crate::ids::{AreaEffectHandle, AreaTemplateHandle, PlayerId, StatsHandle, TileNodeHandle};
        use crate::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields, EE_AREA_EFFECT_HEALING};
        use crate::units::player_objects::SelectedGroupHandle;
        use crate::world::heads::{AreaEffectHead, AreaEffectTemplateHead};

        let mut world = World::new();
        let mut header = FakeWorld::default();
        header.rts.mNumPlayers = 2;
        header.fields.mCurrentPlayer = 1;
        let slot = PlayerId::new(1).unwrap();
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxHitPoints = 100;
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mStats = StatsHandle::from_u64(world.register_upgrade(stats));
        unit.unit.mHitPoints = 10;
        unit.rts.mTileNode = TileNodeHandle::from_u64(1);
        unit.rts.mPlayer = Some(slot);
        let (id, handle) = world.units_mut().insert(unit, false);
        let group = world.groups_mut().alloc(Default::default());
        world.groups_mut().get_mut(group).unwrap().units.push(handle);
        let mut player = Box::new(Player::new());
        player.objects.mSelectedGroup = SelectedGroupHandle::from_raw(group.to_raw() as usize);
        player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
        header.rts.mPlayers[1] = std::ptr::from_ref(player.as_ref()).cast_mut().cast();
        world.set_player(slot, player);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());

        let records = &world.shared.areas;
        let make = |level| {
            let template = records.templates.insert(AreaEffectTemplateHead {
                count: Default::default(),
                fields: EeAreaEffectTemplateFields {
                    mLevel: level,
                    mKind: EE_AREA_EFFECT_HEALING,
                    ..Default::default()
                },
                links: Default::default(),
            });
            AreaEffectHandle::from_raw(records.effects.insert(AreaEffectHead {
                count: Default::default(),
                fields: EeAreaEffectFields {
                    mTemplate: AreaTemplateHandle::from_raw(template),
                    mKind: EE_AREA_EFFECT_HEALING,
                    ..Default::default()
                },
            }))
            .unwrap()
        };
        let (first, second, changed) = (make(4), make(10), make(20));
        let unit = world.units_mut().get_mut(id).unwrap();
        unit.unit.mComplexUnit = Some(id);
        unit.complex.mAffectingAreaEffects.items = vec![first, second];

        let mut healing = Healing::start(&world, false);
        assert!(healing.advance(&mut world, 1000.).is_some());
        let unit = world.units_mut().get_mut(id).unwrap();
        assert_eq!(unit.unit.mHitPoints, 14);
        unit.unit.mHitPoints = 75;
        unit.complex.mAffectingAreaEffects.items[1] = changed;
        world.groups_mut().get_mut(group).unwrap().units.clear();
        assert!(healing.advance(&mut world, 1000.).is_none());
        assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 95);
    }

    #[test]
    fn pass_skips_zero_and_rechecks_links_after_each_unit() {
        let mut world = World::new();
        let mut header = FakeWorld::default();
        header.rts.mNumPlayers = 4;
        let mut units = Vec::new();
        for slot in 0..4 {
            let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = slot as u32;
            player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
            // Slot 2 has been installed but is not in the published game yet.
            if slot != 2 {
                header.rts.mPlayers[slot] = std::ptr::from_ref(player.as_ref()).cast_mut().cast();
            }
            world.set_player(crate::ids::PlayerId::new(slot as u8).unwrap(), player);
            units.push((id, handle));
        }
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let mut pass = Pass::start(&world);
        let (first, h) = units[1];
        assert_eq!(pass.next(&world), Some(h));
        let (extra, next) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(extra).unwrap().unit.mComplexUnit = Some(extra);
        world.units_mut().get_mut(first).unwrap().rts.mNext = Some(extra);
        assert_eq!(pass.next(&world), Some(next));
        world.units_mut().remove(extra).unwrap();
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(replacement).unwrap().rts.mNext = Some(first);
        assert_eq!(pass.next(&world), Some(units[3].1));
        assert_eq!(pass.next(&world), None);
    }
}
