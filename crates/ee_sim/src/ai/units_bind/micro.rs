//! What a script is told of a fight as it happens.

use super::*;

// --------------------------------------------------------------------------------------------------------------- The
// state's hooks and accessors

/// Scan only up to the next call into Lua. Inactive and not-yet-due
/// players need no separate World access. Keep no player or state reference
/// across calls, since a script can affect subsequent seats.
#[derive(Default)]
pub(in crate::ai) struct MicroScan {
    slots: Option<std::ops::Range<u8>>,
    size: (i32, i32),
}

impl MicroScan {
    pub(in crate::ai) fn next(&mut self, world: &mut crate::World, now: i32, installed: bool) -> Option<MicroDeadline> {
        let slots = self.slots.get_or_insert_with(|| {
            // Sample both dimensions and the roster on the first seat.
            self.size = if installed { installed_danger_size(world) } else { host_ops::map_size(world, true) };
            let count = if installed {
                crate::ids::PlayerId::MAX_SLOTS as u64
            } else {
                WorldView::from_world(world).map_or(0, |view| view.num_players())
            };
            1..count.min(64) as u8
        });
        loop {
            let (me, key) = next_seat(world, slots)?;
            let state = world.ai_units_states_mut().get_mut(key)?;
            let micro = state.micro_next;
            if now >= state.memory_next {
                state.memory_next = now + 1000;
                key.scan(world, |world, state| {
                    let Some(player) = PlayerView::from_world_handle(world, me.0) else { return };
                    let (players, time, map) = if installed {
                        (crate::ids::PlayerId::MAX_SLOTS as u64, now, crate::world::MapView::from_world(world))
                    } else {
                        let Some(view) = WorldView::from_world(world) else { return };
                        (view.num_players().min(64), view.game_time() as i32, view.map())
                    };
                    remember(world, &player, state, time, players);
                    forget(world, map, &player, state, time);
                    let size = if map.is_some() { self.size } else { (0, 0) };
                    danger_build(world, players, &player, state, size, time);
                });
            }
            if let Some((deadline, due)) = micro_step(micro, now) {
                return Some(MicroDeadline { player: me, time: deadline, due });
            }
        }
    }
}

/// Transfer held IDs before the player updates its resource centres.
pub(crate) fn swaps_notice(me: CpHandle, swaps: &[(UnitHandle, UnitHandle)]) -> impl PlayerMutation<Output = ()> + '_ {
    Notification::To(me, Event::Swaps(swaps))
}

/// The damaged unit may have disappeared during the player's damage callback.
/// Always record the hit, but only react to the original unit's generation.
pub(crate) struct DamageNotice {
    pub me: CpHandle,
    pub attacker_player: i32,
    pub amount: i32,
    pub unit: UnitHandle,
    pub uid: Option<crate::ids::UnitId>,
}

impl PlayerMutation for DamageNotice {
    type Output = (bool, Option<UnitHandle>);

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let hit = Notice::Damage { attacker_player: self.attacker_player, amount: self.amount, lost: 0 };
        Notification::To(self.me, Event::Unit(self.unit, hit)).apply_in(world);
        let Some(u) = self.uid.and_then(|id| UnitView::from_world_id(world, id)) else { return (false, None) };
        let building = u.class_in(world).is_some_and(|c| c.land_building());
        let complex = u.complex_key_in(world);
        if building {
            let player = world.player_by_handle_mut(self.me.0).expect("registered player");
            player.computer_mut().expect("computer player").fields.building_damaged = true;
        }
        (building, complex)
    }
}

/// `EECPUnitsOnDealt`: credit the attacking player for damage to an enemy unit.
pub(crate) fn on_dealt_in(world: &mut crate::World, attacker: crate::ids::PlayerId, amount: i32, victim: UnitHandle) {
    Notification::Dealt { attacker, amount, victim }.apply_in(world);
}

/// Placed, completed (buildings only) and idle (held only).
pub(crate) fn unit_notice(
    me: CpHandle,
    kind: crate::ai::units_events::UnitStatus,
    unit: UnitHandle,
) -> impl PlayerMutation<Output = ()> {
    Notification::To(me, Event::Unit(unit, Notice::Status(kind)))
}

/// `EECPUnitsOnTaken`: the complex unit `unit` left the player (not a swap): died or converted.
pub(crate) fn on_taken_in(world: &mut crate::World, player: CpHandle, unit: UnitHandle) {
    Notification::To(player, Event::Unit(unit, Notice::Taken)).apply_in(world);
}
