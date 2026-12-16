//! Formation and improvement orders shared by the AI and network command paths.

use crate::netmsg::bodies::Record;
use crate::units::group_host::GameGroups;
use crate::units::group_obj::{set_player_formation_in, FormationOrder};
use crate::units::player::refs_of;
use crate::units::player_units::{player_unit_in, Roster};
use crate::world::{game_hooks::GameWorld, WorldView};
use ee_base::ustring::{EeUWideString, EeUWideStringObj};

/// Change the sender's active formation and any saved group linked to it.
pub fn change_formation(owner: &dyn GameWorld, player: u64, record: &Record<'_>) {
    if player == 0 {
        return;
    }
    set_player_formation_in(
        &GameGroups::for_owner(owner),
        player,
        FormationOrder::Network { kind: record.i32(1), b5c: record.bool(2) },
    );
}

/// The high byte addresses a published player bucket, which can differ from
/// the installed roster while loading. Charge the unit's owner, even when the
/// order was issued on behalf of a different player.
fn improvement_target(world: &crate::World, id: u32) -> Option<(u64, u32)> {
    let roster = WorldView::from_world(world)?;
    let slot = id >> 24;
    if u64::from(slot) >= roster.num_players() {
        return None;
    }
    let player = roster.player(slot as usize)?;
    let unit = player_unit_in(world, player.handle(), id)?;
    if unit.unit.mHitPoints <= 0 {
        return None;
    }
    let owner = world.player_handle(unit.rts.mPlayer?);
    let ty = world.class(unit.unit.mUnitClass?)?.fields.mUnitType;
    Some((owner, ty))
}

/// Queue the improvement or return local rejection feedback. The game plays
/// the error click for every Some and displays the text when nonempty.
pub fn improve_unit(owner: &dyn GameWorld, _player: u64, record: &Record<'_>) -> Option<Vec<u8>> {
    let id = record.u32(1);
    let (buyer, ty) = owner.inspect(|world| improvement_target(world, id))?;
    let kind = record.i32(2);

    // Supplying text also preserves the economy trace's reason-length field.
    // The economy borrows this output only for the duration of can_buy.
    let mut reason = EeUWideString::new();
    let allowed = refs_of(owner, buyer).is_some_and(|refs| {
        let mut output = EeUWideStringObj { rec: &mut reason };
        refs.economy(|e| e.can_buy(ty, kind, Some(&mut output)))
    });
    if allowed {
        if let Some(refs) = refs_of(owner, buyer) {
            refs.economy(|e| e.queue(owner, ty, kind as u32, false));
        }
        return None;
    }
    owner.inspect(|world| Roster::Current.resolve(world) == buyer).then(|| reason.as_bytes().to_vec())
}
