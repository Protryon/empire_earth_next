//! Periodic area effects run in six full passes over the session player lists.
//! The active list from the preceding tick survives until all generators move.

use crate::ids::{UnitHandle, UnitId};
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

    fn next(&mut self, world: &World) -> Option<UnitHandle> {
        let units = world.units();
        let mut link = self.current.take().and_then(|id| units.get(id)?.rts.mNext);
        loop {
            while let Some(unit) = link.and_then(|id| units.get(id)) {
                if let Some(handle) = unit.unit.mComplexUnit.and_then(|id| units.key_of(id)) {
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
    target: Option<UnitHandle>,
    cinematic: bool,
    index: usize,
}

impl Healing {
    fn start(world: &World, cinematic: bool) -> Self {
        Self { pass: Pass::start(world), target: None, index: 0, cinematic }
    }

    fn points(&mut self, world: &World, handle: UnitHandle, elapsed: f32) -> Option<i32> {
        use super::area_effect;
        let target = crate::units::rec::unit_in(world, handle)?;
        let records = &world.area_effects;
        for &effect in target.complex.mAffectingAreaEffects.items.get(self.index..)? {
            self.index += 1;
            let Some(level) = records.healing_level(effect) else { continue };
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

    fn advance(&mut self, world: &mut World, elapsed: f32) -> Option<crate::world::ui_posts::IconRefresh> {
        loop {
            let unit = self.target.or_else(|| self.pass.next(world))?;
            self.target = Some(unit);
            while let Some(points) = self.points(world, unit, elapsed) {
                if let Some(ui) = crate::units::eu_body::set_points_in(world, unit.raw_u64(), i64::from(points)) {
                    return Some(ui);
                }
            }
            self.target = None;
            self.index = 0;
        }
    }
}

#[cfg(not(test))]
pub(crate) use live::{AreaSweep, Callback};

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::app::minimap::live::{Movement, UnitDot};
    use crate::tech::area_effect::{EeAreaEffectList, UnitEffectList};
    use crate::tech::area_records::AreaLinks;
    use crate::units::{cu_world, host_fwd, rec};
    use crate::world::game_hooks::GameWorld;
    use ee_base::math::types::Ge2DPoint;

    fn update_generated(world: &mut World) {
        let mut pass = Pass::start(world);
        while let Some(handle) = pass.next(world) {
            let Some(unit) = rec::unit_in(world, handle) else { continue };
            let m = &unit.physical_model.location.m;
            let position = Ge2DPoint { x: m[0][3], y: m[1][3] };
            for index in 0..unit.complex.mAreaEffects.items.len() {
                let effect = rec::unit_in(world, handle).unwrap().complex.mAreaEffects.items[index];
                world.area_effects.effects.update(effect, |e| e.fields.mLocation = position);
                crate::tech::area_records::AreaEffects::recount_in(world, effect);
            }
        }
    }

    fn rebuild(world: &mut World) {
        let mut pass = Pass::start(world);
        let mut active = EeAreaEffectList::default();
        while let Some(handle) = pass.next(world) {
            let (areas, units) = world.effects_and_units();
            let Some(unit) = units.get_by_handle(handle) else { continue };
            if unit.complex.mIsBuilt {
                for &effect in &unit.complex.mAreaEffects.items {
                    areas.effects.retain(effect);
                    active.items.push(effect);
                }
            }
        }
        world.active_area_effects = active;
    }

    enum Tick {
        Clear(Pass, Option<(UnitHandle, usize)>),
        Apply(Pass, Option<cu_world::GeneratedEffects>),
        Select(Pass),
        Rebuild,
        Heal(Healing),
    }

    pub(crate) enum Callback {
        Show(UnitDot),
        Publish,
        Select { unit: UnitHandle, links: AreaLinks, kept: EeAreaEffectList },
        Replace { unit: UnitHandle, links: AreaLinks, kept: EeAreaEffectList },
        Release(AreaLinks),
        Notify(crate::world::ui_posts::IconRefresh),
    }

    impl Tick {
        /// Walk across generators until a graphic must be delivered. The next
        /// target and the next roster link are both resolved after delivery.
        fn advance(&mut self, world: &mut World, elapsed: f32, cinematic: bool) -> Option<Callback> {
            loop {
                *self = match self {
                    Self::Clear(pass, resume) => {
                        while let Some((unit, index)) = resume.take().or_else(|| pass.next(world).map(|u| (u, 0))) {
                            if let Some((next, dot)) = host_fwd::restore_cloaks(world, unit.raw_u64(), index) {
                                *resume = Some((unit, next));
                                return Some(Callback::Show(dot));
                            }
                            if let Some(links) = AreaLinks::clear_unit(world, unit, UnitEffectList::Affecting) {
                                return Some(Callback::Replace { unit, links, kept: EeAreaEffectList::default() });
                            }
                        }
                        Self::Apply(Pass::start(world), None)
                    }
                    Self::Apply(pass, cursor) => {
                        loop {
                            if let Some((target, graphic)) = cursor.as_mut().and_then(|c| c.advance(world)) {
                                world.emit_effect(host_fwd::unit_request(
                                    crate::ids::UnitHandle::opt_u64(target),
                                    graphic.raw() as u64,
                                    false,
                                ));
                                return Some(Callback::Publish);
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
                            if world.has_outputs() {
                                // The old pass delivered earlier notifications before
                                // taking winner references. Keep that order on reentry.
                                let (kept, items) = world.area_effects.strongest_in(world, unit);
                                if !items.is_empty() {
                                    let links = AreaLinks { records: world.shared.areas.clone(), items };
                                    return Some(Callback::Select { unit, links, kept });
                                }
                            } else if let Some((links, kept)) = AreaLinks::select(world, unit) {
                                return Some(Callback::Replace { unit, links, kept });
                            }
                        }
                        update_generated(world);
                        // Keep the previous manager list visible during every destructor.
                        if let Some(previous) = AreaLinks::release_active(world) {
                            *self = Self::Rebuild;
                            return Some(Callback::Release(previous));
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

    #[derive(Default)]
    pub(crate) struct AreaSweep {
        tick: Option<Tick>,
        replacement: Option<(UnitHandle, EeAreaEffectList)>,
    }

    impl AreaSweep {
        pub(crate) fn advance(&mut self, world: &mut World, elapsed: f32, cinematic: bool) -> Option<Callback> {
            // Re-resolve after the final destructor, before advancing the roster.
            if let Some((unit, kept)) = self.replacement.take() {
                if let Some(target) = world.units_mut().get_by_handle_mut(unit) {
                    target.complex.mAffectingAreaEffects = kept;
                }
            }
            self.tick.get_or_insert_with(|| Tick::Clear(Pass::start(world), None)).advance(world, elapsed, cinematic)
        }

        pub(crate) fn deliver(&mut self, owner: &dyn GameWorld, callback: Callback, sim_world: &mut crate::World) {
            match callback {
                Callback::Show(dot) => dot.apply(Movement::Show, sim_world),
                Callback::Publish => {}
                Callback::Select { unit, links, kept } => {
                    links.replace(owner, kept.items(), sim_world);
                    self.replacement = Some((unit, kept));
                }
                Callback::Replace { unit, links, kept } => {
                    links.release(owner, sim_world);
                    self.replacement = Some((unit, kept));
                }
                Callback::Release(links) => links.release(owner, sim_world),
                Callback::Notify(ui) => ui.deliver(sim_world),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;
    use crate::units::player_objects::UnitPtrHandle;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit};

    #[test]
    fn healing_yields_for_selection_then_rechecks_the_effects_and_health() {
        use crate::ids::{PlayerId, StatsHandle, TileNodeHandle};
        use crate::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields, EE_AREA_EFFECT_HEALING};
        use crate::world::heads::AreaEffectHead;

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
        let (id, handle) = world.units_mut().insert_unit(unit, false);
        let group = world.groups_mut().alloc(Default::default());
        world.groups_mut().get_mut(group).unwrap().units.push(handle);
        let mut player = Box::new(Player::new());
        player.objects.mSelectedGroup = Some(group);
        player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle.raw());
        header.rts.mPlayers[1] = world.name_player(&mut player).raw();
        world.set_player(slot, player);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());

        let mut make = |level| {
            let template = world.shared.areas.template_from_parts(
                EeAreaEffectTemplateFields { mLevel: level, mKind: EE_AREA_EFFECT_HEALING, ..Default::default() },
                Default::default(),
            );
            world.area_effects.effects.insert(AreaEffectHead {
                template: Some(template.clone().into()),
                count: Default::default(),
                fields: EeAreaEffectFields { mKind: EE_AREA_EFFECT_HEALING, ..Default::default() },
            })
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
            let (id, handle) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = slot as u32;
            player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle.raw());
            // Slot 2 has been installed but is not in the published game yet.
            if slot != 2 {
                header.rts.mPlayers[slot] = world.name_player(&mut player).raw();
            }
            world.set_player(crate::ids::PlayerId::new(slot as u8).unwrap(), player);
            units.push((id, handle));
        }
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let mut pass = Pass::start(&world);
        let (first, h) = units[1];
        assert_eq!(pass.next(&world), Some(h));
        let (extra, next) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(extra).unwrap().unit.mComplexUnit = Some(extra);
        world.units_mut().get_mut(first).unwrap().rts.mNext = Some(extra);
        assert_eq!(pass.next(&world), Some(next));
        world.units_mut().remove(extra).unwrap();
        let (replacement, _) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(replacement).unwrap().rts.mNext = Some(first);
        assert_eq!(pass.next(&world), Some(units[3].1));
        assert_eq!(pass.next(&world), None);
    }
}
