//! Resolve an accepted improvement against the session that executes it.
use super::{accepted, t, Record};
#[cfg(not(test))]
use crate::world::game_hooks::GameWorld;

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

    /// Quote before payment, with the buyer and the class from the same
    /// generation. Supply text even remotely for the recorded reason length.
    #[cfg(not(test))]
    pub(crate) fn quote(self, world: &crate::World) -> Option<Result<Improvement, Vec<u8>>> {
        use crate::units::{player::ImprovementOrder, player_econ::game::can_buy_in};
        let order = self.resolve(world)?;
        let request = ImprovementOrder { unit_type: order.ty, index: order.kind };
        let mut reason = ee_base::ustring::UWideString::new();
        if order.buyer != 0 && can_buy_in(world, order.buyer, request, &mut reason) {
            Some(Ok(order))
        } else {
            order.local.then(|| Err(reason.bytes().to_vec()))
        }
    }

    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn GameWorld) {
        let approved = owner.update(|world| match self.quote(world)? {
            Ok(order) => Some(order),
            Err(reason) => {
                world.improvement_rejected(reason);
                None
            }
        });
        if let Some(order) = approved {
            order.purchase(owner);
        }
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

#[cfg(not(test))]
impl Improvement {
    /// Payment can reenter the computer player. The economy revalidates
    /// the class and queue during the purchase.
    pub(crate) fn purchase(self, owner: &dyn GameWorld) {
        if let Some(refs) = crate::units::player::refs_of(owner, self.buyer) {
            refs.economy(|e| e.queue(owner, self.ty, self.kind as u32, false));
        }
    }
}
