//! Owner lists and the 128 RTS unit buckets. The owner list is independent of
//! the map's tile links. Unit IDs in the list identify arena generations.

use crate::ids::SavedUnitId;
use crate::units::player_objects::{EeRtsUnitBucket, UnitPtrHandle};
use crate::world::unit::Units;
use crate::World;

fn detach(units: &mut Units, unit: u64) {
    let links = &mut units.get_by_handle_mut(unit).expect("live unit").rts;
    let next = links.mNext.take();
    let prev = links.mPrevious.take();
    if let Some(u) = next.and_then(|id| units.get_mut(id)) {
        u.rts.mPrevious = prev;
    }
    if let Some(u) = prev.and_then(|id| units.get_mut(id)) {
        u.rts.mNext = next;
    }
}

fn insert(w: &mut World, player: u64, unit: u64, id: SavedUnitId) {
    let pl = w.player_by_handle_mut(player).expect("unit owner");
    pl.rts.mUnitCount = pl.rts.mUnitCount.wrapping_add(1);
    let bucket = &mut pl.buckets[id.sequence() as usize & 0x7f];
    let after = if pl.objects.mFirstUnit.is_null() {
        pl.objects.mFirstUnit = UnitPtrHandle::from_raw(unit as usize);
        0
    } else if bucket.count == 0 {
        pl.objects.mLastUnit.raw()
    } else {
        bucket.first
    };
    if after == 0 || bucket.count == 0 {
        *bucket = EeRtsUnitBucket { first: unit as usize, count: 1 };
    } else {
        bucket.count += 1;
    }
    let units = w.units_mut();
    detach(units, unit);
    let here = units.id_of_handle(unit);
    let prev = units.id_of_handle(after as u64);
    let next = prev.and_then(|id| units.get_mut(id)).and_then(|u| std::mem::replace(&mut u.rts.mNext, here));
    if let Some(u) = next.and_then(|id| units.get_mut(id)) {
        u.rts.mPrevious = here;
    }
    let links = &mut units.get_by_handle_mut(unit).expect("unit being inserted").rts;
    links.mNext = next;
    links.mPrevious = prev;
    if next.is_none() {
        w.player_by_handle_mut(player).unwrap().objects.mLastUnit = UnitPtrHandle::from_raw(unit as usize);
    }
}

fn remove(w: &mut World, player: u64, unit: u64, id: SavedUnitId) {
    let links = &w.units().get_by_handle(unit).expect("killed unit").rts;
    let next = w.units().handle_of_opt(links.mNext) as usize;
    let prev = w.units().handle_of_opt(links.mPrevious) as usize;
    let pl = w.player_by_handle_mut(player).expect("unit owner");
    if pl.objects.mFirstUnit.raw() == unit as usize {
        pl.objects.mFirstUnit = UnitPtrHandle::from_raw(next);
    }
    if pl.objects.mLastUnit.raw() == unit as usize {
        pl.objects.mLastUnit = UnitPtrHandle::from_raw(prev);
    }
    let bucket = &mut pl.buckets[id.sequence() as usize & 0x7f];
    bucket.count = bucket.count.wrapping_sub(1);
    if bucket.count == 0 {
        bucket.first = 0;
    } else if bucket.first == unit as usize {
        bucket.first = next;
    }
    detach(w.units_mut(), unit);
}

use super::player_lists::PlayerList::Killed;

/// Advance one batch of arena edits at a time. Each returned action runs
/// outside the borrow, and the next batch sees any changes it made.
#[derive(Debug, PartialEq)]
enum Action {
    Add { unit: u64, keep_id: bool },
    SightOn(u64),
    Next(usize),
    Removing { unit: u64, id: SavedUnitId, index: usize, sight: bool },
    Removed { unit: u64, index: usize },
    Release { unit: u64, index: usize },
    RemovalsDone,
    Invalidate(u64),
    InvalidUnit(u64),
    Done,
}

#[cfg(not(test))]
struct RosterStep {
    action: Action,
    player: u64,
}

#[cfg(not(test))]
impl super::player_native::PlayerMutation for RosterStep {
    type Output = Action;
    fn apply_in(self, w: &mut World) -> Action {
        self.action.advance(w, self.player)
    }
}

impl Action {
    // Sight callbacks can change the saved ID. Read it here, after the
    // callback, and retain the arena generation before publishing its links.
    fn attach(w: &mut World, player: u64, unit: u64) -> Self {
        let owner = w.player_by_handle(player).expect("unit owner").rts.mPlayerID;
        let id = w.units().id_of_handle(unit).expect("new unit");
        w.units_mut().add_holder(id);
        let u = &mut w.units_mut().get_mut(id).expect("retained unit").rts;
        let registered = u.mUnitID;
        u.mPlayer = crate::ids::PlayerId::new(owner as u8);
        if registered != u32::MAX {
            w.unit_ids.register(registered, unit as usize);
        }
        super::us_fill::insert(w, unit, Some((owner, player)));
        insert(w, player, unit, SavedUnitId::new(registered));
        Self::Done
    }

    fn advance(self, w: &mut World, player: u64) -> Self {
        match self {
            Self::Add { unit, keep_id: false } => {
                let pl = &mut w.player_by_handle_mut(player).expect("unit owner").rts;
                let id = pl.mPlayerID.wrapping_mul(0x100_0000).wrapping_add(pl.mNextUniqueID);
                pl.mNextUniqueID = (pl.mNextUniqueID + 1) & 0xff_ffff;
                let u = &mut w.units_mut().get_by_handle_mut(unit).expect("new unit").rts;
                u.mUnitID = id;
                if u.mTileNode.is_some() {
                    Self::SightOn(unit)
                } else {
                    Self::attach(w, player, unit)
                }
            }
            Self::SightOn(unit) | Self::Add { unit, keep_id: true } => Self::attach(w, player, unit),
            Self::Next(index) | Self::Release { index, .. } => {
                // Re-read the queue after dereference: callbacks can append kills.
                let pl = w.player_by_handle(player).expect("unit owner");
                let Some(&unit) = pl.lists.as_ref().unwrap()[Killed].get(index) else {
                    return Self::RemovalsDone;
                };
                let u = &w.units().get_by_handle(unit).expect("queued unit").rts;
                Self::Removing {
                    unit,
                    id: SavedUnitId::new(u.mUnitID),
                    index,
                    sight: u.mTileNode.is_some() && pl.rts.mSaveVisMap,
                }
            }
            Self::Removing { unit, id, index, .. } => {
                remove(w, player, unit, id);
                w.with_unit_store_ctx(|s, _| s.remove_stored_unit(unit));
                Self::Removed { unit, index }
            }
            Self::Removed { unit, index } => {
                let count = &mut w.player_by_handle_mut(player).unwrap().rts.mUnitCount;
                *count = count.wrapping_sub(1);
                Self::Release { unit, index: index + 1 }
            }
            Self::RemovalsDone => {
                w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[Killed].clear();
                Self::Done
            }
            Self::Invalidate(unit) if !w.units().get_by_handle(unit).expect("unit").rts.mIsValid => {
                Self::InvalidUnit(unit)
            }
            Self::Invalidate(unit) | Self::InvalidUnit(unit) => {
                detach(w.units_mut(), unit);
                if w.units().get_by_handle(unit).unwrap().rts.mTileNode.is_some() {
                    super::placement::Change::Unlink.apply_in(w, unit);
                }
                w.units_mut().get_by_handle_mut(unit).unwrap().rts.mIsValid = false;
                Self::Done
            }
            Self::Done => unreachable!(),
        }
    }

    #[cfg(not(test))]
    fn run(mut self, player: u64) {
        use super::{cu_fwd_view, player_rest, unit_calls::shims};
        loop {
            use super::player_native::PlayerMutation;
            self = RosterStep { action: self, player }.apply();
            match self {
                Self::SightOn(unit) => shims::sight_on_here(unit as usize),
                Self::Removing { unit, sight, .. } => {
                    if sight {
                        shims::sight_off_here(unit as usize);
                    }
                    player_rest::removing_unit(&mut player_rest::game::Game, unit);
                }
                Self::Removed { unit, .. } => {
                    player_rest::unit_removed(&mut player_rest::game::Game, unit);
                }
                Self::Release { unit, .. } => {
                    shims::invalidate(unit as usize);
                    cu_fwd_view::release_unit_ref(unit);
                }
                Self::RemovalsDone => super::group_obj::removals_done(&mut super::group_host::GameGroups, player),
                Self::InvalidUnit(_) => {
                    ee_base::error::verify(r"C:\EEX\RTS Engine\Units\RTSUnit.cpp", 80, "this->mIsValid == true")
                }
                Self::Done => break,
                Self::Add { .. } | Self::Next(_) | Self::Invalidate(_) => unreachable!(),
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn add_unit(player: u64, unit: u64, keep_id: bool) {
    Action::Add { unit, keep_id }.run(player);
}

#[cfg(not(test))]
pub fn remove_killed_units(player: u64) {
    Action::Next(0).run(player);
}

#[cfg(not(test))]
pub(super) fn invalidate(unit: u64) {
    Action::Invalidate(unit).run(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn ids_buckets_and_the_owner_list() {
        let mut w = World::new();
        let mut pl = Box::new(crate::world::Player::new());
        pl.rts.mPlayerID = 2;
        pl.rts.mNextUniqueID = 0x7f;
        pl.lists = Some(Box::default());
        let p = w.register_unplaced_player(pl);
        let [a, b, c] =
            [0, 1, 2].map(|_| w.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false).1);
        w.units_mut().get_by_handle_mut(c).unwrap().rts.mUnitID = 0x0200_00ff;
        for (unit, id) in [(a, 0x0200_007f), (b, 0x0200_0080), (c, 0x0200_00ff)] {
            let key = w.units().id_of_handle(unit).unwrap();
            let holders = w.units().holders(key).unwrap();
            assert_eq!(Add { unit, keep_id: unit == c }.advance(&mut w, p), Done);
            assert_eq!(w.units().holders(key), Some(holders + 1));
            assert_eq!(w.unit_store.object_of(id), Some(unit));
            assert!(w.units().get_by_handle(unit).unwrap().rts.mInUnitStore);
            assert_eq!(w.unit_ids.resolve(id, false), unit as usize);
        }
        let pl = w.player_by_handle_mut(p).unwrap();
        assert_eq!(pl.rts.mNextUniqueID, 0x81);
        assert_eq!(pl.rts.mUnitCount, 3);
        assert_eq!(pl.objects.mLastUnit.raw() as u64, b);
        assert_eq!((pl.buckets[0x7f].first as u64, pl.buckets[0x7f].count), (a, 2));
        pl.lists.as_mut().unwrap()[Killed].push(c);
        let next = |w: &World, handle| w.units().handle_of_opt(w.units().get_by_handle(handle).unwrap().rts.mNext);
        assert_eq!(next(&w, a), c);
        assert_eq!(next(&w, c), b);
        let mut action = Next(0);
        for (index, unit, id) in [(0, c, 0x0200_00ff), (1, a, 0x0200_007f)] {
            action = action.advance(&mut w, p);
            assert_eq!(action, Removing { unit, id: SavedUnitId::new(id), index, sight: false });
            action = action.advance(&mut w, p);
            assert_eq!(action, Removed { unit, index });
            assert_eq!(w.unit_store.object_of(id), None);
            assert!(!w.units().get_by_handle(unit).unwrap().rts.mInUnitStore);
            assert_eq!(w.player_by_handle(p).unwrap().rts.mUnitCount, 3 - index as u32);
            action = action.advance(&mut w, p);
            assert_eq!(action, Release { unit, index: index + 1 });
            if index == 0 {
                assert_eq!(next(&w, a), b);
                // An additional kill from a callback must join this pass.
                w.player_by_handle_mut(p).unwrap().lists.as_mut().unwrap()[Killed].push(a);
            }
        }
        assert_eq!(action.advance(&mut w, p), RemovalsDone);
        assert_eq!(RemovalsDone.advance(&mut w, p), Done);
        let pl = w.player_by_handle(p).unwrap();
        assert!(pl.lists.as_ref().unwrap()[Killed].is_empty());
        assert_eq!(pl.rts.mUnitCount, 1);
        assert_eq!(pl.objects.mFirstUnit.raw() as u64, b);
        assert_eq!(pl.buckets[0x7f].first, 0);
        assert_eq!(w.units().get_by_handle(b).unwrap().rts.mPrevious, None);
    }
    #[test]
    fn invalidate_detaches_the_tile_chain_in_place() {
        let mut w = World::new();
        let (id, unit) = w.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false);
        let rts = &mut w.units_mut().get_mut(id).unwrap().rts;
        rts.mIsValid = true;
        rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
        use crate::units::placement::{first_in, Change, HEAD};
        w.units_mut().get_mut(id).unwrap().tile_node = Some(Default::default());
        Change::Link(HEAD).apply_in(&mut w, unit);
        assert_eq!(first_in(w.units()), unit as usize);
        assert_eq!(Invalidate(unit).advance(&mut w, 0), Done);
        assert_eq!(first_in(w.units()), 0);
        assert!(!w.units().get(id).unwrap().rts.mIsValid);
    }
}
