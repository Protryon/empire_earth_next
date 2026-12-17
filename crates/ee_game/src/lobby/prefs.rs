//! The lobby's saved settings, in the `lobby_options` block of `config.yaml`: the Options tab's switches, the
//! default tab and connection speed, the LAN names (the chosen one first used), the LAN broadcast port, the network
//! adapter and the game list's filter presets ([`super::filters`]). A missing value is its default; Restore
//! Defaults removes the block's values but the names and filters.

use ee_base::plat_core::config;

use super::strings;
use super::types::{LobbyOptionFlag, LobbyOptionsState};

pub(super) const BLOCK: &str = "lobby_options";
const DEFAULT_TAB: &str = "default_tab";
const SPEED: &str = "connection_speed";
const LAN_NAME: &str = "lan_name";
const LAN_NAMES: &str = "lan_names";
const LAN_PORT: &str = "lan_broadcast_port";
const ADAPTER: &str = "network_adapter";

/// The LAN names kept (the most recently chosen first).
const MAX_LAN_NAMES: usize = 50;
/// The LAN broadcast port by default.
pub const DEFAULT_LAN_PORT: u16 = 8585;
/// The connection speed by default (the combo box's third entry).
const DEFAULT_SPEED: i32 = 25;

/// A value's text (up to a NUL).
pub(super) fn text(key: &str) -> Option<String> {
    config::get_string(BLOCK.as_bytes(), key.as_bytes(), usize::MAX).map(|value| {
        let end = value.iter().position(|&b| b == 0).unwrap_or(value.len());
        String::from_utf8_lossy(&value[..end]).into_owned()
    })
}

pub(super) fn set_text(key: &str, value: &str) {
    config::set_string(BLOCK.as_bytes(), key.as_bytes(), value.as_bytes());
}

pub(super) fn remove(key: &str) {
    config::delete(BLOCK.as_bytes(), Some(key.as_bytes()));
}

/// A list saved as JSON text (`None`: never saved).
pub(super) fn list(key: &str) -> Option<Vec<String>> {
    text(key).and_then(|text| serde_json::from_str(&text).ok())
}

pub(super) fn set_list(key: &str, values: &[String]) {
    set_text(key, &serde_json::to_string(values).unwrap_or_default());
}

/// An Options tab switch (all on by default).
pub fn flag(flag: LobbyOptionFlag) -> bool {
    !matches!(text(flag.key()).as_deref().map(str::trim), Some("false" | "0"))
}

pub fn set_flag(flag: LobbyOptionFlag, value: bool) {
    config::set_bool(BLOCK.as_bytes(), flag.key().as_bytes(), value);
}

/// The LAN page's tab when it opens, as the tab's name (`LobbyGlobal`'s `Lan`, `DirectConnect`, `Options`,
/// `Help` texts): the LAN tab by default.
pub fn default_tab() -> String {
    text(DEFAULT_TAB).unwrap_or_else(|| strings::text("LobbyGlobal", "Lan"))
}

pub fn set_default_tab(name: &str) {
    set_text(DEFAULT_TAB, name);
}

/// LobbyOptionsCtrl's `GetConnectionSpeed`: the speed value (5, 15, .., 55) of a combo box entry.
pub fn connection_speed(selection: i32) -> i32 {
    match selection {
        i32::MIN..=0 => 5,
        1 => 15,
        2 => 25,
        3 => 35,
        4 => 45,
        _ => 55,
    }
}

/// LobbyOptionsCtrl's `GetConnectionSpeedIndex`: the combo box entry of a saved speed.
pub fn connection_speed_index(speed: i32) -> i32 {
    (1..6).find(|&i| connection_speed(i) > speed).unwrap_or(6) - 1
}

pub fn set_connection_speed_index(index: usize) {
    config::set_int(BLOCK.as_bytes(), SPEED.as_bytes(), connection_speed(index.min(5) as i32));
}

fn speed() -> i32 {
    config::get_int(BLOCK.as_bytes(), SPEED.as_bytes()).unwrap_or(DEFAULT_SPEED)
}

// ---- the LAN names

/// WON's CRC-16 (polynomial 0x8005, most significant bit first, no reflection, initial 0, no final XOR).
fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0u16, |mut crc, &byte| {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x8005 } else { crc << 1 };
        }
        crc
    })
}

/// The default LAN name: `LobbyOptions.DefaultName` and a number from the local address (its CRC-16, the address's
/// bytes little-endian, modulo 10000).
fn default_lan_name(host: u32) -> String {
    let name = strings::strings().get("LobbyOptions", "DefaultName").unwrap_or("Player").to_owned();
    format!("{name}{}", crc16(&host.to_le_bytes()) % 10000)
}

/// The chosen LAN name.
pub fn lan_name() -> String {
    text(LAN_NAME).filter(|name| !name.is_empty()).unwrap_or_else(|| default_lan_name(local_host()))
}

/// The LAN names used, the chosen one first.
pub fn lan_names() -> Vec<String> {
    let selected = lan_name();
    let mut names = list(LAN_NAMES).unwrap_or_default();
    names.retain(|name| name != &selected);
    names.insert(0, selected);
    names
}

/// Chooses `name` (kept in the list, the most recent first).
pub fn set_lan_name(name: &str) {
    let name = name.trim();
    if name.is_empty() || name == lan_name() {
        return;
    }
    let mut names = list(LAN_NAMES).unwrap_or_default();
    names.retain(|n| n != name);
    names.insert(0, name.to_owned());
    names.truncate(MAX_LAN_NAMES);
    set_list(LAN_NAMES, &names);
    set_text(LAN_NAME, name);
}

/// Removes the chosen LAN name: the next one is chosen (the default name when none is left).
pub fn remove_lan_name() {
    let selected = lan_name();
    let mut names = list(LAN_NAMES).unwrap_or_default();
    names.retain(|n| n != &selected);
    set_list(LAN_NAMES, &names);
    match names.first() {
        Some(next) => set_text(LAN_NAME, next),
        None => remove(LAN_NAME),
    }
}

// ---- the network

/// The harness slot's port offset (TEST ONLY: 0 outside 1..4095).
fn port_offset() -> u16 {
    let offset = ee_base::plat_core::sim::SIM_PORT_OFFSET.get();
    if offset > 0 && offset < 4096 {
        offset as u16
    } else {
        0
    }
}

/// The LAN broadcast port (with the harness slot's offset).
pub fn lan_port() -> u16 {
    let stored = config::get_int(BLOCK.as_bytes(), LAN_PORT.as_bytes()).and_then(|p| u16::try_from(p).ok());
    stored.unwrap_or(DEFAULT_LAN_PORT).wrapping_add(port_offset())
}

pub fn set_lan_port(port: u16) {
    config::set_int(BLOCK.as_bytes(), LAN_PORT.as_bytes(), i32::from(port.wrapping_sub(port_offset())));
}

/// The game's own LAN port, which the broadcast port must differ from (the pocket lobby's).
pub fn game_port() -> u16 {
    use ee_net::lobby::discovery::{lan_port, POCKET_LOBBY_PORT};
    lan_port(POCKET_LOBBY_PORT)
}

/// This machine's adapters: each its name and address (host order). TEST ONLY: the test profile adds the LAN
/// harness's `EE_TEST_FAKE_ADAPTER=<name>,<a.b.c.d>` after them.
pub fn adapters() -> Vec<(String, u32)> {
    #[allow(unused_mut)]
    let mut list: Vec<(String, u32)> = ee_base::net_info::adapters_ipv4()
        .unwrap_or_default()
        .into_iter()
        .map(|(name, address, _)| (name, u32::from(address)))
        .collect();
    #[cfg(feature = "test_profile")]
    if let Some(fake) = std::env::var("EE_TEST_FAKE_ADAPTER").ok().as_deref().and_then(fake_adapter) {
        list.push(fake);
    }
    list
}

/// `<name>,<a.b.c.d>` -> the adapter's name and host-order address.
#[cfg(any(test, feature = "test_profile"))]
fn fake_adapter(spec: &str) -> Option<(String, u32)> {
    let (name, address) = spec.rsplit_once(',')?;
    let ip: std::net::Ipv4Addr = address.trim().parse().ok()?;
    Some((name.trim().to_owned(), u32::from(ip)))
}

/// The chosen adapter's address (host order; 0: the default).
pub fn adapter() -> u32 {
    config::get_int(BLOCK.as_bytes(), ADAPTER.as_bytes()).map_or(0, |host| host as u32)
}

pub fn set_adapter(host: u32) {
    config::set_int(BLOCK.as_bytes(), ADAPTER.as_bytes(), host as i32);
}

/// This machine's address on the LAN: the chosen adapter's, else the first adapter's (0: none).
pub fn local_host() -> u32 {
    let chosen = adapter();
    if chosen != 0 {
        return chosen;
    }
    adapters().into_iter().map(|(_, host)| host).find(|&host| host != 0 && host >> 24 != 127).unwrap_or(0)
}

/// Restore Defaults: the switches, the default tab, the speed, the port and the adapter.
pub fn restore_defaults() {
    for key in LobbyOptionFlag::ALL.map(LobbyOptionFlag::key).into_iter().chain([DEFAULT_TAB, SPEED, LAN_PORT, ADAPTER])
    {
        remove(key);
    }
}

/// The Options tab's state.
pub fn options_state() -> LobbyOptionsState {
    use LobbyOptionFlag as F;
    let address = std::net::Ipv4Addr::from(local_host()).to_string();
    LobbyOptionsState {
        show_banners: flag(F::ShowBanners),
        lobby_sound_effects: flag(F::LobbySoundEffects),
        chat_sound_effects: flag(F::ChatSoundEffects),
        staging_sound_effects: flag(F::StagingSoundEffects),
        lobby_music: flag(F::LobbyMusic),
        show_games_in_progress: flag(F::ShowGamesInProgress),
        show_confirmations: flag(F::ShowConfirmations),
        default_tab: default_tab(),
        connection_speed_index: connection_speed_index(speed()).clamp(0, 5) as usize,
        usernames: lan_names(),
        selected_username: lan_name(),
        public_address: address.clone(),
        local_address: address,
        lan_broadcast_port: lan_port(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_connection_speeds_and_their_entries() {
        let speeds: Vec<i32> = (-2..8).map(connection_speed).collect();
        assert_eq!(speeds, [5, 5, 5, 15, 25, 35, 45, 55, 55, 55]);
        assert_eq!(connection_speed_index(4), 0);
        assert_eq!(connection_speed_index(5), 0);
        assert_eq!(connection_speed_index(15), 1);
        assert_eq!(connection_speed_index(54), 4);
        assert_eq!(connection_speed_index(55), 5);
        assert_eq!(connection_speed_index(1000), 5);
    }

    #[test]
    fn the_crc_is_wons() {
        // the table's corners (CRC-16/UMTS): one byte through the register
        assert_eq!(crc16(&[1]), 0x8005);
        assert_eq!(crc16(&[0xff]), 0x0202);
        assert_eq!(crc16(b"123456789"), 0xfee8);
    }

    #[test]
    fn a_fake_adapter_is_a_name_and_an_address() {
        assert_eq!(fake_adapter("Fake LAN, 10.1.2.3"), Some(("Fake LAN".to_owned(), 0x0a01_0203)));
        assert_eq!(fake_adapter("nothing"), None);
    }
}
