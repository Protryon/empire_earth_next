//! The LAN Help tab displays the bundled local page as plain text.

const HELP_PAGE: &str = "Data/WONLobby Resources/Help/HelpRoot.html";

pub fn home_page() -> String {
    ee_base::plat_sys::game_file::read(HELP_PAGE.as_bytes())
        .map(|bytes| super::plaintext::page_text(&bytes, false))
        .unwrap_or_else(|_| format!("(no page: {HELP_PAGE})"))
}
