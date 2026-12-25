//! An admitted stance record names its sender by network slot and its
//! target by player ID. Resolve both when the order reaches the front.

use super::{accepted, Record};
use crate::ids::PlayerId;
use crate::message_ids::GameMessageKind as Kind;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
use crate::units::player_diplomacy::WorldStance;
use crate::world::WorldView;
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
        Self::from_record(slot, &Record::new(Kind::SetDiplomaticStance, fields))
    }

    pub(super) fn from_record(slot: u8, record: &Record<'_>) -> Self {
        Self { slot, target: record.u32(1), stance: record.u32(2) }
    }

    fn participants(&self, world: &World) -> Option<WorldStance> {
        let sender = accepted::sender(world, self.slot)?;
        let ids = [sender.rts.player_id, self.target];
        let roster = WorldView::from_world(world);
        let player = |id: u32| {
            let index = id as usize;
            if let Some(view) = roster {
                return Some(view.player(index)?.key());
            }
            Some(world.player(PlayerId::from_index(index)?)?.handle())
        };
        // Never pass a missing target as zero, which denotes the player
        // itself inside the sight and diplomacy routines.
        Some(WorldStance {
            ids,
            players: [player(ids[0])?, player(ids[1])?],
            stance: self.stance,
            map: roster.map_or_else(|| world.map().is_some(), |view| view.map_handle().is_some()),
        })
    }

    pub fn begin(self, world: &mut World) -> Option<crate::units::player_diplomacy::PendingStance> {
        Some(self.participants(world)?.begin(world))
    }
}
