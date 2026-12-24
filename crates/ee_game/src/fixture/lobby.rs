//! The fixture passes commands and snapshot requests to the game's lobby pump.
//! Only that thread reads the lobby's state. The harness drives the visible widgets with
//! `iclick` and `itype`; no lobby command is taken any more (each is rejected).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use super::host::{self, EeFixtureSink};

struct Pending {
    snapshot: String, // the last snapshot the lobby thread wrote
    command: String,  // a pending "<op> <a> <b>" for the lobby thread (empty: none)
    seq: u64,
    services: String, // the Internet's and the LAN lobby's lines, as the last pump left them
}

static STATE: Mutex<Pending> =
    Mutex::new(Pending { snapshot: String::new(), command: String::new(), seq: 0, services: String::new() });
static REQUESTED: AtomicBool = AtomicBool::new(false);

/// The fixture's view of a GUI text: at most 60 characters, a space, a control character, a non-ASCII one or '|'
/// as '_', "-" when empty.
pub fn lobby_gui_text(chars: impl Iterator<Item = u16>) -> String {
    let text: String = chars
        .take(60)
        .map(|c| if !(0x21..0x7f).contains(&c) || c == b'|' as u16 { '_' } else { c as u8 as char })
        .collect();
    if text.is_empty() {
        "-".into()
    } else {
        text
    }
}

/// `sscanf("%31s %ld %ld")`: the operation and up to two numbers (0 where one is missing or not a number).
pub fn lobby_command(command: &str) -> (String, i64, i64) {
    let mut words = command.split_ascii_whitespace();
    let op: String = words.next().unwrap_or("").chars().take(31).collect();
    let number = |w: Option<&str>| -> Option<i64> {
        let w = w?;
        let digits = w.strip_prefix(['-', '+']).unwrap_or(w);
        let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
        let value: i64 = digits[..end].parse().ok()?;
        Some(if w.starts_with('-') { -value } else { value })
    };
    let a = number(words.next());
    let b = if a.is_some() { number(words.next()) } else { None };
    (op, a.unwrap_or(0), b.unwrap_or(0))
}

/// Run on the UI thread before the next lobby pass. Consume the request before
/// invoking any dialog action so nested pumps can service subsequent polls.
pub fn pump() {
    if !REQUESTED.swap(false, Ordering::AcqRel) {
        return;
    }
    let (command, seq) = {
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        (std::mem::take(&mut s.command), s.seq)
    };
    if !command.is_empty() {
        let (op, a, b) = lobby_command(&command);
        host::stderr(&format!("TEST UI lobby-rejected {op} control {a} value {b} on form 0 (seq {seq}, top form 0)\n"));
    }
    let text = model_snapshot();
    STATE.lock().unwrap_or_else(|e| e.into_inner()).snapshot = text;
}

/// Run on the UI thread at the end of each pump: the lobby services' lines for the fixture's thread, which has no way
/// to the services themselves. They are written while the lobby is hidden for its launched game too.
#[cfg(not(test))]
pub fn publish_services(sim_world: &ee_sim::World) {
    if !super::poll::is_on() {
        return;
    }
    let lines = crate::iced_ui::lobbynet_line() + &crate::iced_ui::lannet_line() + &seats(sim_world);
    STATE.lock().unwrap_or_else(|e| e.into_inner()).services = lines;
}

/// The seats of the game's own network session, as this end has them: the host while it waits for its players, a client
/// from its connection on. Empty without a session.
#[cfg(not(test))]
fn seats(sim_world: &ee_sim::World) -> String {
    use crate::gamecpp::{global_objects as gobj, records, wstr};
    let net = crate::gamecpp::net::global();
    if !net.is_server() && !net.is_client() {
        return String::new();
    }
    let options = records::lobby_options_ptr(&sim_world.shared);
    let seats = ee_sim::ids::LobbySeat::all().take(8).map(|seat| {
        let player = gobj::options_player(gobj::opt_slot(options, seat));
        (player.kind, player.is_ready, wstr::bytes(gobj::opt_slot_name(options, seat)))
    });
    seats_line(net.is_server(), net.sv_get(ee_net::net::ffi_server::EeNetSvGet::GameState), seats)
}

/// `seats server <0/1> state <n>`, then for each seat its kind, whether its player is connected, and the name.
fn seats_line(server: bool, state: u32, seats: impl Iterator<Item = (u32, bool, Vec<u8>)>) -> String {
    let mut line = format!("seats server {} state {state}", u8::from(server));
    for (kind, ready, name) in seats {
        let name = String::from_utf8_lossy(&name);
        line.push_str(&format!(" {kind}:{}:{}", u8::from(ready), lobby_gui_text(name.encode_utf16())));
    }
    line + "\n"
}

/// The lobby services' lines of the last pump.
#[cfg(not(test))]
pub(super) fn services() -> String {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).services.clone()
}

fn append_dialog_text(text: &mut String, title: &str, details: &str) {
    for message in [title, details].into_iter().filter(|s| !s.is_empty()) {
        text.push_str(&format!("lobbytext {}\n", lobby_gui_text(message.encode_utf16())));
    }
}

/// The lobby's page and dialog (a LAN game's state is the `lannet` line's).
fn model_snapshot() -> String {
    use crate::lobby::shell;
    let (subview, dialog) = crate::iced_ui::lobby_view_names();
    let mut text = format!(
        "lobby shown {} screen {} lan {} login {} modal {}\n",
        u8::from(shell::is_shown()),
        shell::screen_type(),
        u8::from(shell::on_lan_page()),
        u8::from(subview == "login"),
        u8::from(dialog != "none"),
    );
    text.push_str(&format!("lobbyview subview {subview} dialog {dialog}\n"));
    if let Some(shell::Dialog::Message { title, details }) = shell::dialog() {
        append_dialog_text(&mut text, &title, &details);
    }
    text
}

/// LobbyPost: the command `s` with sequence number i0 for the lobby thread -> 1, 0 the lobby is not open.
pub(super) fn post(command: &str, seq: u64) -> i64 {
    if !crate::lobby::shell::is_open() {
        return 0;
    }
    {
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        s.command = command.to_string();
        s.seq = seq;
    }
    REQUESTED.store(true, Ordering::Release);
    1
}

/// LobbySnapshot: the last snapshot the lobby's own thread took into the sink, and a new one asked for -> 1,
/// 0 the lobby is not open.
pub(super) fn snapshot(sink: &mut EeFixtureSink) -> i64 {
    if !crate::lobby::shell::is_open() {
        return 0;
    }
    let text = STATE.lock().unwrap_or_else(|e| e.into_inner()).snapshot.clone();
    sink.texts.push(text.into_bytes());
    REQUESTED.store(true, Ordering::Release);
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_prompts_emit_the_title_and_message_without_a_toolkit_window() {
        let mut text = String::new();
        append_dialog_text(&mut text, "Lobby Error", "Bad | resource\nname");
        assert_eq!(text, "lobbytext Lobby_Error\nlobbytext Bad___resource_name\n");
        text.clear();
        append_dialog_text(&mut text, "", "");
        assert!(text.is_empty());
    }

    #[test]
    fn gui_texts_are_ascii_without_spaces_or_bars_and_at_most_sixty() {
        let text = |s: &str| lobby_gui_text(s.encode_utf16());
        assert_eq!(text(""), "-");
        assert_eq!(text("Join Game"), "Join_Game");
        assert_eq!(text("a|b\u{e9}"), "a_b_");
        assert_eq!(text(&"x".repeat(70)).len(), 60);
    }

    #[test]
    fn the_seats_are_one_line() {
        let seats = [(1, true, b"Ann B".to_vec()), (0, false, Vec::new())];
        assert_eq!(seats_line(true, 0, seats.into_iter()), "seats server 1 state 0 1:1:Ann_B 0:0:-\n");
    }

    #[test]
    fn commands_parse_as_sscanf_does() {
        assert_eq!(lobby_command("lobbyop 1 0"), ("lobbyop".into(), 1, 0));
        assert_eq!(lobby_command("lobbyop -5 7x"), ("lobbyop".into(), -5, 7));
        assert_eq!(lobby_command("lobbyop"), ("lobbyop".into(), 0, 0));
        assert_eq!(lobby_command("lobbyop x 3"), ("lobbyop".into(), 0, 0));
        assert_eq!(lobby_command(&format!("{} 1 2", "o".repeat(40))).0.len(), 31);
    }

    #[test]
    fn empty_lobby_still_reports_the_model_without_window_controls() {
        assert_eq!(
            model_snapshot(),
            concat!("lobby shown 0 screen 0 lan 0 login 0 modal 0\n", "lobbyview subview none dialog none\n")
        );
    }
}
