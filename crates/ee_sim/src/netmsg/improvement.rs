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

    /// Payment can reenter the computer player. Finish the lookup first
    /// and publish local rejection feedback only after the decision.
    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn GameWorld) {
        let Some(order) = owner.inspect(|world| self.resolve(world)) else { return };
        if let Some(reason) = order.purchase(owner) {
            owner.update(|world| world.improvement_rejected(reason));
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
    pub(crate) fn purchase(self, owner: &dyn GameWorld) -> Option<Vec<u8>> {
        use crate::units::player::refs_of;
        use ee_base::ustring::UWideString;

        let Improvement { buyer, ty, kind, local } = self;
        // Supplying text also preserves the economy trace's reason-length field.
        // The economy borrows this output only for the duration of can_buy.
        let mut reason = UWideString::new();
        let allowed =
            refs_of(owner, buyer).is_some_and(|refs| refs.economy(|e| e.can_buy(ty, kind, Some(&mut reason))));
        if allowed {
            if let Some(refs) = refs_of(owner, buyer) {
                refs.economy(|e| e.queue(owner, ty, kind as u32, false));
            }
            return None;
        }
        local.then(|| reason.bytes().to_vec())
    }
}
