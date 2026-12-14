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

const KILLED: usize = super::player_lists::EE_UNITS_LISTS_KILLED as usize;

/// Advance one batch of arena edits at a time. Each returned action runs
/// outside the borrow, and the next batch sees any changes it made.
#[derive(Debug, PartialEq)]
enum Action {
    Add { unit: u64, keep_id: bool },
    SightOn(u64),
    Reference { unit: u64, id: SavedUnitId },
    Store { unit: u64, id: SavedUnitId, owner: u32 },
    Next(usize),
    Removing { unit: u64, id: SavedUnitId, index: usize, sight: bool },
    Removed { unit: u64, index: usize },
    Release { unit: u64, index: usize },
    RemovalsDone,
    Invalidate(u64),
    InvalidUnit(u64),
    Unlink(u64),
    Done,
}

impl Action {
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
                    Self::Reference { unit, id: SavedUnitId::new(id) }
                }
            }
            Self::SightOn(unit) | Self::Add { unit, keep_id: true } => {
                let id = w.units().get_by_handle(unit).expect("new unit").rts.mUnitID;
                Self::Reference { unit, id: SavedUnitId::new(id) }
            }
            Self::Reference { unit, id } => {
                let owner = w.player_by_handle(player).expect("unit owner").rts.mPlayerID;
                let u = &mut w.units_mut().get_by_handle_mut(unit).expect("new unit").rts;
                let registered = u.mUnitID;
                u.mPlayer = crate::ids::PlayerId::new(owner as u8);
                if registered != u32::MAX {
                    w.unit_ids.register(registered, unit as usize);
                }
                Self::Store { unit, id, owner }
            }
            Self::Store { unit, id, .. } => {
                insert(w, player, unit, id);
                Self::Done
            }
            Self::Next(index) | Self::Release { index, .. } => {
                // Re-read the queue after dereference: callbacks can append kills.
                let pl = w.player_by_handle(player).expect("unit owner");
                let Some(&unit) = pl.lists.as_ref().unwrap().lists[KILLED].get(index) else {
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
                Self::Removed { unit, index }
            }
            Self::Removed { unit, index } => {
                let count = &mut w.player_by_handle_mut(player).unwrap().rts.mUnitCount;
                *count = count.wrapping_sub(1);
                Self::Release { unit, index: index + 1 }
            }
            Self::RemovalsDone => {
                w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().lists[KILLED].clear();
                Self::Done
            }
            Self::Invalidate(unit) if !w.units().get_by_handle(unit).expect("unit").rts.mIsValid => {
                Self::InvalidUnit(unit)
            }
            Self::Invalidate(unit) | Self::InvalidUnit(unit) => {
                detach(w.units_mut(), unit);
                let rts = &mut w.units_mut().get_by_handle_mut(unit).unwrap().rts;
                if rts.mTileNode.is_some() {
                    return Self::Unlink(unit);
                }
                rts.mIsValid = false;
                Self::Done
            }
            Self::Unlink(unit) => {
                w.units_mut().get_by_handle_mut(unit).unwrap().rts.mIsValid = false;
                Self::Done
            }
            Self::Done => unreachable!(),
        }
    }

    #[cfg(not(test))]
    fn run(mut self, player: u64) {
        use super::{cu_fwd_view, player_rest, unit_calls::shims, us_fill::game as store};
        loop {
            self = crate::world::game_hooks::with_world_mut(|world| self.advance(world, player));
            match self {
                Self::SightOn(unit) => shims::sight_on_here(unit as usize),
                Self::Reference { unit, .. } => cu_fwd_view::add_unit_ref(unit),
                Self::Store { unit, owner, .. } => store::ee_units_store_insert_object(unit, owner, player),
                Self::Removing { unit, sight, .. } => {
                    if sight {
                        shims::sight_off_here(unit as usize);
                    }
                    player_rest::removing_unit(&mut player_rest::game::Game, player, unit);
                }
                Self::Removed { unit, .. } => {
                    store::ee_units_store_remove_object(unit);
                    player_rest::unit_removed(&mut player_rest::game::Game, player, unit);
                }
                Self::Release { unit, .. } => {
                    shims::invalidate(unit as usize);
                    cu_fwd_view::release_unit_ref(unit);
                }
                Self::RemovalsDone => super::group_obj::removals_done(&mut super::group_host::GameGroups, player),
                Self::InvalidUnit(_) => {
                    ee_base::error::verify(r"C:\EEX\RTS Engine\Units\RTSUnit.cpp", 80, "this->mIsValid == true")
                }
                Self::Unlink(unit) => super::placement::unlink(unit),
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
            let mut action = Add { unit, keep_id: unit == c }.advance(&mut w, p);
            assert_eq!(action, Reference { unit, id: SavedUnitId::new(id) });
            action = action.advance(&mut w, p);
            assert_eq!(action, Store { unit, id: SavedUnitId::new(id), owner: 2 });
            assert_eq!(action.advance(&mut w, p), Done);
            assert_eq!(w.unit_ids.resolve(id, false), unit as usize);
        }
        let pl = w.player_by_handle_mut(p).unwrap();
        assert_eq!(pl.rts.mNextUniqueID, 0x81);
        assert_eq!(pl.rts.mUnitCount, 3);
        assert_eq!(pl.objects.mLastUnit.raw() as u64, b);
        assert_eq!((pl.buckets[0x7f].first as u64, pl.buckets[0x7f].count), (a, 2));
        pl.lists.as_mut().unwrap().lists[KILLED].push(c);
        let next = |w: &World, handle| w.units().handle_of_opt(w.units().get_by_handle(handle).unwrap().rts.mNext);
        assert_eq!(next(&w, a), c);
        assert_eq!(next(&w, c), b);
        let mut action = Next(0);
        for (index, unit, id) in [(0, c, 0x0200_00ff), (1, a, 0x0200_007f)] {
            action = action.advance(&mut w, p);
            assert_eq!(action, Removing { unit, id: SavedUnitId::new(id), index, sight: false });
            action = action.advance(&mut w, p);
            assert_eq!(action, Removed { unit, index });
            assert_eq!(w.player_by_handle(p).unwrap().rts.mUnitCount, 3 - index as u32);
            action = action.advance(&mut w, p);
            assert_eq!(action, Release { unit, index: index + 1 });
            if index == 0 {
                assert_eq!(next(&w, a), b);
                // An additional kill from a callback must join this pass.
                w.player_by_handle_mut(p).unwrap().lists.as_mut().unwrap().lists[KILLED].push(a);
            }
        }
        assert_eq!(action.advance(&mut w, p), RemovalsDone);
        assert_eq!(RemovalsDone.advance(&mut w, p), Done);
        let pl = w.player_by_handle(p).unwrap();
        assert!(pl.lists.as_ref().unwrap().lists[KILLED].is_empty());
        assert_eq!(pl.rts.mUnitCount, 1);
        assert_eq!(pl.objects.mFirstUnit.raw() as u64, b);
        assert_eq!(pl.buckets[0x7f].first, 0);
        assert_eq!(w.units().get_by_handle(b).unwrap().rts.mPrevious, None);
    }
    #[test]
    fn invalidate_leaves_unit_valid_until_tile_unlinked() {
        let mut w = World::new();
        let (id, unit) = w.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false);
        let rts = &mut w.units_mut().get_mut(id).unwrap().rts;
        rts.mIsValid = true;
        rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
        assert_eq!(Invalidate(unit).advance(&mut w, 0), Unlink(unit));
        assert!(w.units().get(id).unwrap().rts.mIsValid);
        assert_eq!(Unlink(unit).advance(&mut w, 0), Done);
        assert!(!w.units().get(id).unwrap().rts.mIsValid);
    }
}
