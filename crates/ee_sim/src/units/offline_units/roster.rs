//! A roster snapshot covers every owned list and all spatial membership.
//! A caller can explicitly supply detached objects through its own codec.
use super::{SavedUnitId, TurnLinks, UnitArchive, UnitsById, World};
use crate::world::unit::UnitEntry;
use std::collections::BTreeMap;

impl UnitArchive {
    pub fn capture_roster(world: &World) -> Result<Self, &'static str> {
        Self::capture_scope(world, None, &UnitsById::read(world), true, &BTreeMap::new(), TurnLinks::Standalone)
    }

    pub(in super::super) fn capture_for_terrain(world: &World, images: Vec<SavedUnitId>) -> Result<Self, &'static str> {
        let ids = UnitsById::read(world);
        let holds = Self::external_holders(&ids, images)?;
        Self::capture_scope(world, None, &ids, false, &holds, TurnLinks::Standalone)
    }

    pub(in super::super) fn recapture_with_holders(
        &self,
        world: &World,
        external: impl IntoIterator<Item = SavedUnitId>,
    ) -> Result<Self, &'static str> {
        let ids = UnitsById::read(world);
        let holds = Self::external_holders(&ids, external)?;
        Self::capture_scope(world, self.player, &ids, self.roster_only, &holds, TurnLinks::BeforeRestore(self))
    }

    pub(super) fn detached(world: &World, entry: &UnitEntry) -> bool {
        let u = &entry.unit;
        let r = &u.rts;
        entry.saved_id.is_none()
            && !r.mInUnitStore
            && !r.mIsValid
            && !r.mIsQueuedForDelete
            && r.mPrevious.is_none()
            && u.complex.mOwner.is_none()
            && u.complex.mLauncherClass.is_none()
            && u.complex.mCitizenBuildQueue.is_empty()
            && u.complex.mPreviousPart.is_none()
            && u.complex.mNextPart.is_none()
            && r.mNext.is_none()
            && r.mTile.is_none()
            && r.mTileNode.is_none()
            && u.tile_node.is_none()
            && !world.unit_store.contains(r.mUnitID)
            && crate::units::ffi::UnitLookup::Held.resolve_in(world, r.mUnitID) == 0
            && r.mPlayer.and_then(|id| world.player(id)).is_none_or(|seat| {
                seat.objects.mFirstUnit.raw() as u64 != u.as_handle()
                    && seat.objects.mLastUnit.raw() as u64 != u.as_handle()
                    && seat.buckets[SavedUnitId::new(r.mUnitID).sequence() as usize & 127].first as u64 != u.as_handle()
            })
    }

    pub(super) fn check_counts(&self, world: &World) -> Result<(), &'static str> {
        let mut counts = [0usize; crate::ids::PlayerId::MAX_SLOTS];
        for row in self.rows.values() {
            if row.is_ghost() {
                continue;
            }
            if !row.binding.indexed {
                return Err("missing unit bucket");
            }
            counts[row.binding.owner.index()] += 1;
        }
        if world.players().any(|(id, seat)| counts[id.index()] != seat.rts.mUnitCount as usize) {
            return Err("incomplete unit roster");
        }
        Ok(())
    }
}
