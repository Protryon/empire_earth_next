//! Single player name validation and join failure recovery.
use crate::screens::single_player;
use ee_base::ustring::EeUWideStringObj;

/// The original name rule inspects the first byte of each character.
pub fn ee_screens_valid_name(name: &EeUWideStringObj) -> bool {
    let Some(name) = name.as_record() else {
        return false;
    };
    let chars: Vec<u8> = (0..name.length as i32).map(|i| name.at(i) as u8).collect();
    single_player::valid_name(&chars)
}

/// Replace the communications object with a fresh client.
#[cfg(not(test))]
pub fn ee_screens_join_restart_client(_: &[u8]) {
    use crate::gamecpp::{h, O};
    h(O::CommDeleteDetached, 0, &[]);
    h(O::EntryNewClient, 0, &[]);
    h(O::EntryClientStartThreads, 0, &[]);
}

#[test]
fn valid_name_reads_characters_through_the_owning_handle() {
    assert!(!ee_screens_valid_name(&EeUWideStringObj::null()));
    assert!(ee_screens_valid_name(&EeUWideStringObj::from_str_bytes("Émile")));
    assert!(!ee_screens_valid_name(&EeUWideStringObj::from_str_bytes("Émile@")));
}
