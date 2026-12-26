//! The language strings and the formats of the lines that the game adds to the chat log.

use ee_base::string_ids;
use ee_base::ustring::until_nul;
use ee_sim::ids::PlayerHandle;

use crate::editor::editor_selt::{c_format, EeScreensSeltArg as Arg};
use crate::menu::chat_log::ChatKind;
use crate::menu::chat_log_ffi::ChatDuration;

/// `gResource->GetString(id, ..)`'s text, or none and a native error.
pub(crate) fn resource_text(id: i64) -> Option<Vec<u8>> {
    let text = ee_base::util::strings::resource_string_for_get(id as u16);
    text.map(|text| until_nul(&text).to_vec())
}

/// The language string `id`; empty, and a native error, when there is none.
pub(crate) fn text(id: impl Into<i64>) -> Vec<u8> {
    resource_text(id.into()).unwrap_or_default()
}

/// `sprintf`'s text of `format` and `args`, up to its first NUL.
pub(crate) fn formatted(format: &[u8], args: &[Arg]) -> Vec<u8> {
    let mut text = c_format(format, args);
    text.truncate(until_nul(&text).len());
    text
}

/// `gUserInterface->AddChatLogEntry(colour, name, text, time, kind)` (a 0x418 post of a new chat entry; nothing
/// without the UI object).
pub(crate) fn add_chat_line(colour: [f32; 3], name: &[u8], text: &[u8], time: ChatDuration, kind: ChatKind) {
    #[cfg(test)]
    let _ = (colour, name, text, time, kind);
    #[cfg(not(test))]
    crate::menu::chat_log_ffi::post(colour, name, text, time, kind);
}

/// A white " > " line shown three times the usual time, not logged.
pub(crate) fn add_chat_text(text: &[u8]) {
    add_chat_line([1.0, 1.0, 1.0], b" > ", text, ChatDuration::DisplayTimes(3), ChatKind::Passing);
}

/// `AddChatLogEntry(GEColor(1, 1, 1), "Game", text, the display time * 2, 0)`: a game line in white.
pub(crate) fn add_chat_game_line(text: &[u8]) {
    let name = self::text(string_ids::IDS_MSG_GAME);
    add_chat_line([1.0, 1.0, 1.0], &name, text, ChatDuration::DisplayTimes(2), ChatKind::Said);
}

/// `AddChatLogEntry(pl->mColor, pl->mName, text, the display time, 0)`: a player's line.
pub(crate) fn add_chat_player_line(pl: Option<PlayerHandle>, text: &[u8], sim_world: &ee_sim::World) {
    add_chat_line(
        super::pcolor(pl, sim_world),
        &super::shown_player_name(pl, sim_world),
        text,
        ChatDuration::DisplayTimes(1),
        ChatKind::Said,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formatted_text_ends_at_its_first_nul() {
        assert_eq!(formatted(b"%s: %d", &[Arg::Text(b"Name"), Arg::Number(3)]), b"Name: 3");
        assert_eq!(formatted(b"%s has resigned", &[Arg::Text(b"Name\0x")]), b"Name");
    }
}
