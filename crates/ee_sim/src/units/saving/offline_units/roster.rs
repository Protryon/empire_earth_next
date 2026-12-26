//! A roster snapshot covers every owned list and all spatial membership.
//! A caller can explicitly supply detached objects through its own codec.
use super::{SavedUnitId, TurnLinks, UnitArchive, UnitsById, World};
use crate::world::unit::UnitEntry;
use std::collections::BTreeMap;

impl UnitArchive {
    pub fn capture_roster(world: &World) -> Result<Self, &'static str> {
        Self::capture_scope(world, None, &UnitsById::read(world), true, &BTreeMap::new(), &[], TurnLinks::Standalone)
    }

    pub(in super::super) fn capture_for_terrain(world: &World, images: &[SavedUnitId]) -> Result<Self, &'static str> {
        let ids = UnitsById::read(world);
        let holds = Self::external_holders(&ids, images.iter().copied())?;
        Self::capture_scope(world, None, &ids, false, &holds, images, TurnLinks::Standalone)
    }

    /// Terrain images already own their references. Turn effects will
    /// bind after this check and may be the sole owner of a removed unit.
    pub(in super::super) fn recapture_before_turn(
        &self,
        world: &World,
        mut images: Vec<SavedUnitId>,
        effects: impl IntoIterator<Item = SavedUnitId>,
    ) -> Result<Self, &'static str> {
        let ids = UnitsById::read(world);
        let holds = Self::external_holders(&ids, images.iter().copied())?;
        images.extend(effects);
        Self::capture_scope(world, self.player, &ids, self.roster_only, &holds, &images, TurnLinks::BeforeRestore(self))
    }

    pub(super) fn detached(world: &World, entry: &UnitEntry) -> bool {
        let u = &entry.unit;
        let r = &u.rts;
        entry.saved_id.is_none()
            && !r.in_unit_store
            && !r.is_valid
            && !r.is_queued_for_delete
            && r.previous.is_none()
            && u.complex.owner.is_none()
            && u.complex.launcher_class.is_none()
            && u.complex.citizen_build_queue.is_empty()
            && u.complex.previous_part.is_none()
            && u.complex.next_part.is_none()
            && r.next.is_none()
            && r.tile.is_none()
            && r.tile_node.is_none()
            && u.tile_node.is_none()
            && !world.unit_store.contains(r.unit_id)
            && crate::units::ffi::UnitLookup::Held.resolve_in(world, r.unit_id).is_none()
            && r.player.and_then(|id| world.player(id)).is_none_or(|seat| {
                seat.objects.first_unit != u.key()
                    && seat.objects.last_unit != u.key()
                    && seat.buckets[SavedUnitId::new(r.unit_id).sequence() as usize & 127].first != u.key()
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
        if world.players().any(|(id, seat)| counts[id.index()] != seat.rts.unit_count as usize) {
            return Err("incomplete unit roster");
        }
        Ok(())
    }
}
