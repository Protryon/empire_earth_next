//! An admitted stance record names its sender by network slot and its
//! target by player ID. Resolve both when the order reaches the front.

use super::{accepted, t, Record};
use crate::ids::PlayerId;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
use crate::units::player_diplomacy::WorldStance;
use crate::world::{game_hooks::GameWorld, WorldView};
use crate::World;

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub struct AcceptedStance {
    slot: u8,
    target: u32,
    stance: u32,
}

impl AcceptedStance {
    pub fn decode(slot: u8, fields: &mut [u8; EE_NETMSG_RECORD_BYTES]) -> Self {
        Self::from_record(slot, &Record::new(t::SET_DIPLOMATIC_STANCE, fields))
    }

    pub(super) fn from_record(slot: u8, record: &Record<'_>) -> Self {
        Self { slot, target: record.u32(1), stance: record.u32(2) }
    }

    fn participants(&self, world: &World) -> Option<WorldStance> {
        let sender = accepted::sender(world, self.slot)?;
        let ids = [sender.rts.mPlayerID, self.target];
        let roster = WorldView::from_world(world);
        let player = |id: u32| {
            let index = id as usize;
            if let Some(view) = roster {
                return Some(view.player(index)?.handle());
            }
            Some(world.player(PlayerId::from_index(index)?)?.as_handle())
        };
        // Never pass a missing target as zero, which denotes the player
        // itself inside the sight and diplomacy routines.
        Some(WorldStance {
            ids,
            players: [player(ids[0])?, player(ids[1])?],
            stance: self.stance,
            map: roster.map_or_else(|| world.map().is_some(), |view| !view.rts().get().mMap.is_null()),
        })
    }

    /// A live game redraws synchronously between sight and team updates.
    pub fn resolve(self, owner: &dyn GameWorld) -> Option<WorldStance> {
        owner.inspect(|world| self.participants(world))
    }

    /// Playback uses the same sight and team changes and queues the redraw.
    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn GameWorld) {
        if let Some(order) = self.resolve(owner) {
            order.apply(owner);
        }
    }
}
