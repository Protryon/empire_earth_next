//! The single player screen (form 6, `UI Events/EEUIESinglePlayerEvents.cpp`) and the player name check it shares
//! with the multiplayer screens (`EEIsValidName`, `Actions/EEAJoinOrHostAGame.cpp`): the name's rule, the name a
//! random map starts with, and the random map's first slot table (you against one computer, the other slots
//! closed).
//!
//! The C++ keeps the edit box, the strings, `gGameOptions` and the server it starts; it hands over the name's
//! characters and fills the slots from the plan.

/// `PlatIsMbcSpace` of a name's character as `EEIsValidName` passes it: the first byte as a `char`, sign-extended
/// (a multi-byte character's lead byte is never a space).
fn is_space(first: u8) -> bool {
    let cp = first as i8 as i32 as u32;
    cp == 0x20 || (0x09..=0x0D).contains(&cp)
}

/// `EEIsValidName` over the name's characters (each one's first byte: `UWideString::operator[]`): not empty, no
/// control character, DEL, quote, double quote, backslash or `@`, no space first or last, no two spaces in a row.
pub fn valid_name(chars: &[u8]) -> bool {
    if chars.is_empty() {
        return false;
    }
    if chars.iter().any(|&c| c < 0x20 || c == 0x7f || c == b'\'' || c == b'"' || c == b'\\' || c == b'@') {
        return false;
    }
    if is_space(chars[chars.len() - 1]) || is_space(chars[0]) {
        return false;
    }
    !chars.windows(2).any(|w| is_space(w[0]) && is_space(w[1]))
}

/// Who a new random map's slot is for. An open slot has its own number as its colour and place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartSlot {
    /// The local player.
    Human,
    Computer,
    Closed,
}

/// The slots a random map starts with.
pub const RANDOM_MAP_SLOTS: [StartSlot; 16] = {
    let mut slots = [StartSlot::Closed; 16];
    slots[0] = StartSlot::Human;
    slots[1] = StartSlot::Computer;
    slots
};

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(valid_name(b"Max"));
        assert!(valid_name(b"Max Bruce"));
        assert!(!valid_name(b""));
        assert!(!valid_name(b" Max"));
        assert!(!valid_name(b"Max "));
        assert!(!valid_name(b"Max  Bruce"));
        for bad in [b'@', b'\'', b'"', b'\\', 0x7f, 0x1f, b'\t'] {
            assert!(!valid_name(&[b'a', bad, b'b']), "{bad:#x}");
        }
        // a multi-byte character's lead byte is no space, nor anything refused
        assert!(valid_name(&[0xC3, b'a']));
        assert!(valid_name(&[0xA0]));
    }

    #[test]
    fn the_random_map_table() {
        assert_eq!(RANDOM_MAP_SLOTS[..2], [StartSlot::Human, StartSlot::Computer]);
        assert!(RANDOM_MAP_SLOTS[2..].iter().all(|&slot| slot == StartSlot::Closed));
    }
}
