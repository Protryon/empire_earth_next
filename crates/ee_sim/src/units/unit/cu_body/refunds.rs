//! What is paid back, and the notices about it.

use super::*;

/// Snapshot balances before the technology callback. The refund amount
/// is the change to resource caps, added to the totals live after the call.
#[derive(Default)]
pub(super) struct Balances {
    pub(super) totals: [i32; 5],
    resources: [i32; 5],
}

#[derive(Clone, Copy)]
pub(super) struct RefundBalances(pub(super) Option<PlayerHandle>);

impl RecordQuery for RefundBalances {
    type Value = Balances;
    fn resolve(self, w: &crate::World, _: Option<UnitHandle>) -> Balances {
        super::super::player::with_player_in(w, super::super::player::PlayerLookup::SlotOf(self.0), |p| Balances {
            totals: p.saved.insurance_refunds,
            resources: std::array::from_fn(|i| p.saved.resource_caps[i + 2]),
        })
        .unwrap_or_default()
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Balances {
        use super::super::cu_records::Trace;
        Balances {
            totals: std::array::from_fn(|i| read(Trace::RefundTotal, PlayerHandle::opt_u64(self.0), i as i64) as i32),
            resources: std::array::from_fn(|i| {
                read(Trace::Resource, PlayerHandle::opt_u64(self.0), i as i64 + 2) as i32
            }),
        }
    }
}

impl Balances {
    fn resource_gain(&self, i: usize, current: i32) -> i32 {
        current.wrapping_sub(self.resources[i])
    }
    pub(super) fn credit(&self, w: &mut crate::World, player: Option<PlayerHandle>) {
        super::super::player::with_player_mut_in(w, super::super::player::PlayerLookup::SlotOf(player), |p| {
            for (i, total) in p.saved.insurance_refunds.iter_mut().enumerate() {
                *total = total.wrapping_add(self.resource_gain(i, p.saved.resource_caps[i + 2]));
            }
        });
    }
}

/// Stop at the next notice. Its audio and chat can reenter and change the
/// totals for the remaining resources.
#[derive(Clone, Copy)]
pub(super) struct NextNotice {
    pub(super) player: Option<PlayerHandle>,
    pub(super) before: [i32; 5],
    pub(super) start: usize,
}

impl NextNotice {
    pub(super) fn find(self, mut current: impl FnMut(usize) -> i32) -> Option<(usize, i32)> {
        (self.start..5).find_map(|i| {
            let value = current(i);
            let previous = self.before[i];
            if value == previous {
                return None;
            }
            if value < 20 {
                return Some((i, value));
            }
            REFUND_THRESHOLDS.into_iter().rev().find(|&t| previous < t && t <= value).map(|t| (i, t))
        })
    }
}

/// The colour belongs to the player whose refund triggered this notice.
/// Re-read it for each notice, then release the world before posting chat.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct RefundNotice {
    pub(super) index: usize,
    pub(super) shown: i32,
    pub(super) colour: Option<[f32; 3]>,
    #[cfg(not(test))]
    sounds: std::sync::Arc<super::super::audio::Sounds>,
}

#[cfg(not(test))]
impl RefundNotice {
    pub(super) fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        if let Some(colour) = self.colour {
            crate::world::outputs::MediaRequest::insurance(colour, self.index as i64 + 2, self.shown)
                .submit(owner, sim_world);
        }
        let catalog = &self.sounds;
        if let Some(sound) = catalog.handle(crate::game_ids::EESoundID::kSoundInsuranceCollected as u32) {
            let volume = catalog.volume(sound);
            catalog.one_shot(owner, sound, [volume, 0., 1.], sim_world);
        }
    }
}

impl RecordQuery for NextNotice {
    type Value = Option<RefundNotice>;
    fn resolve(self, w: &crate::World, _: Option<UnitHandle>) -> Self::Value {
        let totals =
            super::super::player::with_player_in(w, super::super::player::PlayerLookup::SlotOf(self.player), |p| {
                p.saved.insurance_refunds
            })
            .unwrap_or_default();
        let (index, shown) = self.find(|i| totals[i])?;
        let colour = w.player_by_handle(self.player).map(|p| crate::world::PlayerView::from_player(p).color());
        Some(RefundNotice {
            index,
            shown,
            colour,
            #[cfg(not(test))]
            sounds: w.shared.sounds.clone(),
        })
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        let (index, shown) = self.find(|i| {
            read(super::super::cu_records::Trace::RefundTotal, PlayerHandle::opt_u64(self.player), i as i64) as i32
        })?;
        Some(RefundNotice { index, shown, colour: None })
    }
}

#[derive(Clone, Copy)]
struct InsuranceQuote;

impl RecordQuery for InsuranceQuote {
    type Value = Option<(Option<PlayerHandle>, TechNodeId, Balances)>;
    fn resolve(self, world: &crate::World, handle: Option<UnitHandle>) -> Self::Value {
        use super::super::player::PlayerQuery;
        let (unit, class) = super::super::rec::unit_and_class_in(world, handle)?;
        let player = super::super::rec::player_key_in(world, unit.rts.player);
        let node = crate::tech::nodes::PlayerTechnology(class?.fields.technology?).read(world, player)?;
        Some((player, node, RefundBalances(player).resolve(world, handle)))
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::super::cu_records::Trace;
        let player = PlayerHandle::from_u64(read(Trace::UnitPlayer, 0, 0) as u64);
        let node = TechNodeId::tagged(read(Trace::ClassTechNode, PlayerHandle::opt_u64(player), 0) as u64)?;
        Some((player, node, RefundBalances(player).recorded(peer, read)))
    }
}

#[cfg(not(test))]
pub(super) fn pay_insurance_in(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    fraction: f32,
) -> Option<(super::super::uu_cases::Attachment, NextNotice)> {
    let (player, node, before) = InsuranceQuote.resolve(world, unit)?;
    refund_order(world, unit, Some(node), fraction);
    before.credit(world, player);
    let owner = crate::units::rec::player_key_in(world, world.units().get_by_handle(unit).and_then(|u| u.rts.player));
    let current = crate::world::WorldView::from_world(world).and_then(|w| w.current_player()).map(|p| p.key());
    (owner == current).then(|| {
        (
            super::super::uu_cases::Attachment::capture(world, unit),
            NextNotice { player: owner, before: before.totals, start: 0 },
        )
    })
}

#[cfg(test)]
pub(super) fn pay_insurance<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    fraction: f32,
    sim_world: &mut crate::World,
) {
    let Some((player, node, before)) = h.read_record(unit, InsuranceQuote, sim_world) else { return };
    h.refund_technology(unit, Some(node), fraction, sim_world);
    for i in 0..5 {
        use super::super::cu_records::Trace;
        let total =
            h.record(Trace::RefundTotal, None, PlayerHandle::opt_u64(player), i as i64, 0, &mut [0.; 4], sim_world)
                as i32;
        let cap =
            h.record(Trace::Resource, None, PlayerHandle::opt_u64(player), i as i64 + 2, 0, &mut [0.; 4], sim_world)
                as i32;
        h.record(
            Trace::SetRefundTotal,
            None,
            PlayerHandle::opt_u64(player),
            i as i64,
            i64::from(total.wrapping_add(before.resource_gain(i, cap))),
            &mut [0.; 4],
            sim_world,
        );
    }
    let Some(player) = h.show_local_refund(unit, sim_world) else {
        return;
    };
    let mut next = NextNotice { player: PlayerHandle::from_u64(player), before: before.totals, start: 0 };
    while let Some(notice) = h.read_record(None, next, sim_world) {
        next.start = notice.index + 1;
        h.insurance_notice(
            unit,
            PlayerHandle::from_u64(player),
            notice.index as i64 + 2,
            i64::from(notice.shown),
            sim_world,
        );
    }
}
