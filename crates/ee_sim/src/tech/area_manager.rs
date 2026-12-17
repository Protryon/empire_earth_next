//! Periodic area effects run in six full passes over the published player lists.
//! The active list from the preceding tick survives until all generators move.

use crate::ids::UnitId;
use crate::world::WorldView;
use crate::World;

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
        let end = WorldView::from_world(world).map_or(0, |v| v.num_players() as usize);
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
            let player = WorldView::from_world(world)?.player(self.slot);
            self.slot += 1;
            link = player.and_then(|p| units.id_of_handle(p.player().objects.mFirstUnit.raw() as u64));
        }
    }
}

#[cfg(not(test))]
pub use live::tick;

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::tech::area_effect;
    use crate::units::{
        cu_body::{game::Game, UnitProperties},
        cu_world, eu_body, rec,
    };
    use crate::world::game_hooks::GameWorld;
    use ee_base::math::types::Ge2DPoint;

    fn visit(owner: &dyn GameWorld, mut apply: impl FnMut(u64)) {
        let mut pass = owner.inspect(Pass::start);
        while let Some(unit) = owner.inspect(|w| pass.next(w)) {
            apply(unit);
        }
    }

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

    fn update_affected(owner: &dyn GameWorld, handle: u64, elapsed: f32) {
        let mut index = 0;
        // Healing may emit a callback. Resolve the next effect only after it returns.
        while let Some(points) = owner.inspect(|world| {
            let target = rec::unit_in(world, handle)?;
            let records = &world.shared.areas;
            for &effect in target.complex.mAffectingAreaEffects.items.get(index..)? {
                index += 1;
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
                let cinematic = WorldView::from_world(world).is_some_and(|view| view.in_cinematic());
                return area_effect::healed_points((target.unit.mHitPoints, max), cinematic, level, elapsed);
            }
            None
        }) {
            eu_body::game::set_hit_points_in(owner, handle, i64::from(points));
        }
    }

    /// Clear, apply and select before recounting. Keep the old list visible
    /// during each last-reference release, then rebuild from built units only.
    pub fn tick(owner: &dyn GameWorld, elapsed: f32) {
        let mut game = Game::for_owner(owner);
        visit(owner, |unit| cu_world::remove_affecting_area_effects(&mut game, unit));
        visit(owner, |unit| cu_world::apply_area_effects(owner, unit));
        visit(owner, |unit| game.keep_strongest(unit));
        let records = owner.inspect(|world| {
            update_generated(world);
            world.shared.areas.clone()
        });
        let previous = records.manager.lock().unwrap().mEffects.items.clone();
        for effect in previous {
            records.release(owner, effect);
        }
        owner.inspect(rebuild);
        visit(owner, |unit| update_affected(owner, unit, elapsed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::player_objects::UnitPtrHandle;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit};

    #[test]
    fn pass_skips_zero_and_rechecks_links_after_each_unit() {
        let mut world = World::new();
        let mut header = FakeWorld::default();
        header.rts.mNumPlayers = 4;
        let mut units = Vec::new();
        for slot in [0, 1, 3] {
            let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = slot as u32;
            player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
            header.rts.mPlayers[slot] = std::ptr::from_ref(player.as_ref()).cast_mut().cast();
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
        assert_eq!(pass.next(&world), Some(units[2].1));
        assert_eq!(pass.next(&world), None);
    }
}
