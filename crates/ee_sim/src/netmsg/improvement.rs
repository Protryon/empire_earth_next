//! Resolve an accepted improvement against the session that executes it.
use super::{accepted, Record};
use crate::game_ids::EEImprovementKind;
use crate::ids::{ClassId, PlayerHandle};
use crate::message_ids::GameMessageKind as Kind;

/// Wire fields only. A unit can change hands between receipt and execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcceptedImprovement {
    target: u32,
    /// `None` for a number that names no improvement: nobody can buy it.
    kind: Option<EEImprovementKind>,
}

impl AcceptedImprovement {
    pub fn decode(record: &Record<'_>) -> Option<Self> {
        (record.message_type == Kind::ImproveUnit)
            .then(|| Self { target: record.u32(1), kind: EEImprovementKind::from_id(record.u32(2)) })
    }

    pub(crate) fn resolve(self, world: &crate::World) -> Option<Improvement> {
        let handle = accepted::linked_unit(world, self.target)?;
        let unit = world.units().get_by_handle(handle)?;
        if unit.unit.hit_points <= 0 {
            return None;
        }
        let buyer = world.player_key(unit.rts.player?);
        let ty = ClassId::from_record(world.class(unit.unit.unit_class?)?.fields.unit_type as i32)?;
        Some(Improvement {
            buyer,
            ty,
            kind: self.kind,
            local: crate::units::player_units::Roster::Current.resolve_key(world) == buyer,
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
        let request = order.kind.map(|kind| ImprovementOrder { unit_type: order.ty, kind });
        let mut reason = ee_base::ustring::ByteText::new();
        let purchase =
            order.buyer.zip(request).filter(|&(buyer, request)| can_buy_in(world, Some(buyer), request, &mut reason));
        if let Some((buyer, request)) = purchase {
            queue_in(world, buyer, request);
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
    pub(crate) buyer: Option<PlayerHandle>,
    pub(crate) ty: ClassId,
    pub(crate) kind: Option<EEImprovementKind>,
    pub(crate) local: bool,
}
