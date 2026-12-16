//! Formation and improvement orders shared by the AI and network command paths.

use crate::netmsg::bodies::{Improvement, Record};
use crate::units::group_host::GameGroups;
use crate::units::group_obj::set_player_formation_in;
use crate::units::player::refs_of;
use crate::world::game_hooks::GameWorld;
use ee_base::ustring::UWideString;

/// Change the sender's active formation and any saved group linked to it.
pub fn change_formation(owner: &dyn GameWorld, player: u64, record: &Record<'_>) {
    if player == 0 {
        return;
    }
    set_player_formation_in(&GameGroups::for_owner(owner), player, record.formation());
}

/// Queue the improvement or return local rejection feedback. The game plays
/// the error click for every Some and displays the text when nonempty.
pub fn improve_unit(owner: &dyn GameWorld, order: Improvement) -> Option<Vec<u8>> {
    let Improvement { buyer, ty, kind, local } = order;
    // Supplying text also preserves the economy trace's reason-length field.
    // The economy borrows this output only for the duration of can_buy.
    let mut reason = UWideString::new();
    let allowed = refs_of(owner, buyer).is_some_and(|refs| refs.economy(|e| e.can_buy(ty, kind, Some(&mut reason))));
    if allowed {
        if let Some(refs) = refs_of(owner, buyer) {
            refs.economy(|e| e.queue(owner, ty, kind as u32, false));
        }
        return None;
    }
    local.then(|| reason.bytes().to_vec())
}
