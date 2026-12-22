//! Resolve an accepted improvement against the session that executes it.
use super::{accepted, t, Record};

/// Wire fields only. A unit can change hands between receipt and execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcceptedImprovement {
    target: u32,
    kind: i32,
}

impl AcceptedImprovement {
    pub fn decode(record: &Record<'_>) -> Option<Self> {
        (record.message_type == t::IMPROVE_UNIT).then(|| Self { target: record.u32(1), kind: record.i32(2) })
    }

    pub(crate) fn resolve(self, world: &crate::World) -> Option<Improvement> {
        let handle = accepted::linked_unit(world, self.target)?;
        let unit = world.units().get_by_handle(handle)?;
        if unit.unit.mHitPoints <= 0 {
            return None;
        }
        let buyer = world.player_handle(unit.rts.mPlayer?);
        let ty = world.class(unit.unit.mUnitClass?)?.fields.mUnitType;
        Some(Improvement {
            buyer,
            ty,
            kind: self.kind,
            local: crate::units::player_units::Roster::Current.resolve(world) == buyer,
        })
    }

    /// The original quote and queue recheck run in order, with the latter
    /// charging the *pre-enqueue* level. Only a local rejection emits text.
    #[cfg(not(test))]
    pub fn apply_in(self, world: &mut crate::World) -> Option<()> {
        use crate::units::{
            player::ImprovementOrder,
            player_econ::game::{can_buy_in, queue_in},
        };
        let order = self.resolve(world)?;
        let request = ImprovementOrder { unit_type: order.ty, index: order.kind };
        let mut reason = ee_base::ustring::UWideString::new();
        if order.buyer != 0 && can_buy_in(world, order.buyer, request, &mut reason) {
            queue_in(world, order.buyer, request);
        } else if order.local {
            world.improvement_rejected(reason.bytes().to_vec());
        } else {
            return None;
        }
        Some(())
    }
}

/// The current owner pays, even when no player sent the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Improvement {
    pub(crate) buyer: u64,
    pub(crate) ty: u32,
    pub(crate) kind: i32,
    pub(crate) local: bool,
}
