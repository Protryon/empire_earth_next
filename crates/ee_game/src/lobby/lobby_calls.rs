//! Lobby requests, option records, player slots and saved-game checks.
// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the shims' `u64` stay
#![allow(clippy::unnecessary_cast)]

use crate::lobby::lobby_form::{
    EeScreensLobbyOptionsRecord, EeScreensLobbyPlayerRecord, LobbyCall, LobbyPlayer, EE_SCREENS_LE_LOAD_MISMATCH,
    EE_SCREENS_LE_LOAD_NOT_FOUND, EE_SCREENS_LE_LOAD_OK, EE_SCREENS_LE_LOAD_READ_ERROR, EE_SCREENS_LE_SOURCE_COPY,
    EE_SCREENS_LE_SOURCE_HEADER,
};
use crate::lobby::options::{
    EE_SCREENS_OPTION_CHEAT_CODES, EE_SCREENS_OPTION_CUSTOM_CIVS, EE_SCREENS_OPTION_DIFFICULTY,
    EE_SCREENS_OPTION_EPOCH_END, EE_SCREENS_OPTION_EPOCH_START, EE_SCREENS_OPTION_LOCK_SPEED,
    EE_SCREENS_OPTION_LOCK_TEAMS, EE_SCREENS_OPTION_MAP_SIZE, EE_SCREENS_OPTION_RECORD_GAMES,
    EE_SCREENS_OPTION_RESOURCES, EE_SCREENS_OPTION_REVEAL_MAP, EE_SCREENS_OPTION_SPEED, EE_SCREENS_OPTION_UNIT_LIMIT,
    EE_SCREENS_OPTION_VARIANT, EE_SCREENS_OPTION_WONDERS,
};
use crate::menu::single_player::{EeScreensSinglePlayerSlot, EE_SCREENS_SP_CLOSED, EE_SCREENS_SP_HUMAN};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText as Text};

pub(crate) fn post_open<C: Cpp + ?Sized>(c: &mut C) {
    crate::ui_host::game_calls::post_event(c, super::lobby_form::EE_SCREENS_LE_OPEN_FORM);
}

/// Execute game operations directly. A zero result still consumes the request.
/// Form controls, visibility and boot answers belong to the form adapter.
pub(crate) fn game_call<C: Cpp + ?Sized>(c: &mut C, request: LobbyCall, world: &mut ee_sim::World) -> Option<u32> {
    use crate::ui_host::{game_calls as game, game_cpp::PlayerInformation};
    use LobbyCall::*;

    match request {
        Lock(lock) => game::le_lock(c, lock, world),
        Rule { table, index } => return Some(game::le_rule(c, table, index)),
        PlayerInfo { field, slot, value } => {
            game::le_player_info(c, PlayerInformation { field, slot, value: value as i32 })
        }
        FindGenerator(source) => return Some(game::le_find_generator(c, source, world)),
        Xfer { slot, transfer } => return Some(game::le_xfer(c, slot as u8, transfer)),
        SetOption { option, value } => game::le_set_option(c, option, value as i32, world),
        ApplySaved => game::le_apply_saved(c, world),
        FullPlayer(slot) => game::le_full_player(c, slot, world),
        DifficultyLevels(level) => game::le_difficulty_levels(c, level as i32),
        SendOption { option, value } => game::le_send_option(c, option as i32, value as i32),
        StartServer { humans, players } => game::le_start_server(c, humans as u8, players as u8),
        SrandTime => game::srand_time(c),
        Rand => return Some(game::random(c)),
        StartLoading { humans, seed } => game::le_start_loading(c, humans as u8, seed as i32),
        SaveLastOptions => game::le_save_last_options(c, world),
        LobbyRejoin => return Some(game::le_lobby_rejoin(c)),
        Disconnect => game::le_disconnect(c),
        RemoveHost => game::le_remove_host(c, world),
        RandomMapOptions => game::le_random_map_options(c, world),
        _ => return None,
    }
    Some(0)
}

/// `EEScreensLobbySetOption`'s number of the victory option (its last case).
const LC_OPTION_VICTORY: u32 = 17;

/// The options of a source (`EE_SCREENS_LE_SOURCE_*`): the loaded header's, the game type's copy (when there is
/// one), else the lobby options (`gGameOptions`); an `EEGameOptions*`.
pub(crate) fn options_of<C: Cpp + ?Sized>(c: &mut C, source: u32, sim_world: &ee_sim::World) -> usize {
    if source == EE_SCREENS_LE_SOURCE_HEADER {
        let header = c.lobby_header();
        if header != 0 {
            return c.lobby_header_options(header);
        }
    }
    if source == EE_SCREENS_LE_SOURCE_COPY {
        let copy = c.lobby_copy();
        if copy != 0 {
            return copy;
        }
    }
    c.game_options_ptr(sim_world)
}

/// The slot `index` of a source; an
/// `EEGameOptionsPlayer*`, 0 for none.
pub(crate) fn slot_of<C: Cpp + ?Sized>(c: &mut C, source: u32, index: u32, sim_world: &ee_sim::World) -> usize {
    if index >= 16 {
        return 0;
    }
    let options = options_of(c, source, sim_world);
    c.options_player(options, index)
}

/// A slot of `source` and its name (a zero record and no name for none).
pub(crate) fn player<C: Cpp + ?Sized>(c: &mut C, source: u32, index: u32, sim_world: &ee_sim::World) -> LobbyPlayer {
    let p = slot_of(c, source, index, sim_world);
    if p == 0 {
        return LobbyPlayer::default();
    }
    let r = EeScreensLobbyPlayerRecord {
        kind: c.lp_kind(p) as u32,
        loaded_type: c.lp_loaded_type(p) as i32,
        ping: c.lp_ping(p),
        slot: c.lp_slot(p) as u32,
        color: c.lp_color(p) as u32,
        team: c.lp_team(p) as u32,
        citizens: c.lp_citizens(p) as u32,
        transfer: c.lp_transfer(p) as u32,
        is_local: c.lp_is_local(p),
        is_ready: c.lp_is_ready(p),
        b36: c.lp_b36(p),
        engine: c.lp_engine(p) as u32,
    };
    let mut name = Vec::new();
    c.lp_name(p, EeScreensShimOut::of(&mut name));
    LobbyPlayer { r, name }
}

/// A slot of `source` from a record and a name.
pub(crate) fn put_player<C: Cpp + ?Sized>(
    c: &mut C,
    source: u32,
    index: u32,
    player: &LobbyPlayer,
    sim_world: &ee_sim::World,
) {
    let p = slot_of(c, source, index, sim_world);
    if p == 0 {
        return;
    }
    write_slot(c, p, player);
}

pub(crate) fn write_slot<C: Cpp + ?Sized>(c: &mut C, p: usize, player: &LobbyPlayer) {
    let r = &player.r;
    c.lp_set_kind(p, r.kind as u64);
    c.lp_set_loaded_type(p, r.loaded_type as i64);
    c.lp_set_name(p, Text::of(&player.name));
    c.lp_set_ping(p, r.ping);
    c.lp_set_slot(p, r.slot as u64);
    c.lp_set_color(p, r.color as u64);
    c.lp_set_team(p, r.team as u64);
    c.lp_set_citizens(p, r.citizens as u64);
    c.lp_set_transfer(p, r.transfer as u64);
    c.lp_set_is_local(p, r.is_local);
    c.lp_set_is_ready(p, r.is_ready);
    c.lp_set_b36(p, r.b36);
    c.lp_set_engine(p, r.engine as u64);
}

/// The options of `source`.
pub(crate) fn options<C: Cpp + ?Sized>(
    c: &mut C,
    source: u32,
    sim_world: &ee_sim::World,
) -> EeScreensLobbyOptionsRecord {
    let o = options_of(c, source, sim_world);
    EeScreensLobbyOptionsRecord {
        load_type: c.lo_load_type(o) as u32,
        map_size: c.lo_map_size(o) as u32,
        resources: c.lo_resources(o) as u32,
        epoch_start: c.lo_epoch_start(o) as i32,
        epoch_end: c.lo_epoch_end(o) as i32,
        unit_limit: c.lo_unit_limit(o) as u32,
        wonders: c.lo_wonders(o) as u32,
        variant: c.lo_variant(o) as u32,
        difficulty: c.lo_difficulty(o) as u32,
        speed: c.lo_speed(o) as u32,
        multiplayer: c.lo_multiplayer(o),
        record_games: c.lo_record_games(o),
        custom_civs: c.lo_custom_civs(o),
        reveal_map: c.lo_reveal_map(o),
        lock_teams: c.lo_lock_teams(o),
        lock_speed: c.lo_lock_speed(o),
        cheat_codes: c.lo_cheat_codes(o),
        victory: c.lo_victory(o),
    }
}

/// `EE_SCREENS_GAME_LE_APPLY_SAVED` (`LobbyApplySavedGameOptions`): the loaded header's options into the lobby
/// options (all but the load type, the map type and the multiplayer flag), sent whole; nothing without a header.
pub(crate) fn apply_saved<C: Cpp + ?Sized>(c: &mut C, sim_world: &ee_sim::World) {
    let header = c.lobby_header();
    if header == 0 {
        return;
    }
    let o = c.lobby_header_options(header);
    let values: [(i32, i64); 15] = [
        (EE_SCREENS_OPTION_MAP_SIZE, c.lo_map_size(o)),
        (EE_SCREENS_OPTION_RESOURCES, c.lo_resources(o)),
        (EE_SCREENS_OPTION_EPOCH_START, c.lo_epoch_start(o)),
        (EE_SCREENS_OPTION_EPOCH_END, c.lo_epoch_end(o)),
        (EE_SCREENS_OPTION_UNIT_LIMIT, c.lo_unit_limit(o)),
        (EE_SCREENS_OPTION_WONDERS, c.lo_wonders(o)),
        (EE_SCREENS_OPTION_VARIANT, c.lo_variant(o)),
        (EE_SCREENS_OPTION_DIFFICULTY, c.lo_difficulty(o)),
        (EE_SCREENS_OPTION_SPEED, c.lo_speed(o)),
        (EE_SCREENS_OPTION_RECORD_GAMES, c.lo_record_games(o) as i64),
        (EE_SCREENS_OPTION_CUSTOM_CIVS, c.lo_custom_civs(o) as i64),
        (EE_SCREENS_OPTION_REVEAL_MAP, c.lo_reveal_map(o) as i64),
        (EE_SCREENS_OPTION_LOCK_TEAMS, c.lo_lock_teams(o) as i64),
        (EE_SCREENS_OPTION_LOCK_SPEED, c.lo_lock_speed(o) as i64),
        (EE_SCREENS_OPTION_CHEAT_CODES, c.lo_cheat_codes(o) as i64),
    ];
    let victory = c.lo_victory(o) as i64;
    for (option, value) in values {
        c.lobby_set_option(option as u32, value, sim_world);
    }
    c.lobby_set_option(LC_OPTION_VICTORY, victory, sim_world);
    c.send_full_options(sim_world);
}

/// The random map's and the single player's slots into the world's lobby options (a single player game; a closed
/// slot a new slot with its number), the options' write lock released (`ee_screenscpp_lobby_fill`).
pub(crate) fn fill<C: Cpp + ?Sized>(
    c: &mut C,
    slots: &[EeScreensSinglePlayerSlot; 16],
    human: &[u8],
    computer: &[u8],
    sim_world: &ee_sim::World,
) {
    c.world_lobby_single(sim_world);
    for (i, s) in slots.iter().enumerate() {
        let i = i as u32;
        c.lobby_player_reset(i, sim_world);
        if s.source != EE_SCREENS_SP_CLOSED {
            c.lobby_player_set_type(i, s.kind as u32, sim_world);
            c.lobby_player_set_color(i, s.color as u32, sim_world);
            c.lobby_player_set_local(i, s.local, sim_world);
            c.lobby_player_set_ready(i, s.ready, sim_world);
            c.lobby_player_set_name(
                i,
                Text::of(if s.source == EE_SCREENS_SP_HUMAN { human } else { computer }),
                sim_world,
            );
        }
        c.lobby_player_set_slot(i, s.slot as u32, sim_world);
    }
    c.lobby_options_write_unlock(sim_world);
}

/// Where a saved game's check reads (`EEScreensLobbyLoad`'s header and file): the lobby's (`sLobbyHeader`,
/// `sLobbyFile`) or a check's own (a new header, freed after).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LobbyLoad {
    /// The load screen's: against the lobby options with this load type.
    Lobby(u32),
    /// The start's check: against the lobby options.
    Start,
}

/// `EEScreensLobbyLoad`: a save file's header and the options check, `EE_SCREENS_LE_LOAD_*`; the missing lines kept
/// for `EE_SCREENS_TEXT_LE_MISSING`.
pub(crate) fn lobby_load<C: Cpp + ?Sized>(
    c: &mut C,
    file: &[u8],
    directory: &[u8],
    how: LobbyLoad,
    sim_world: &ee_sim::World,
) -> u32 {
    match how {
        LobbyLoad::Lobby(load_type) => {
            if c.ll_open_lobby(Text::of(file), Text::of(directory)).is_err() {
                return EE_SCREENS_LE_LOAD_NOT_FOUND;
            }
            let header = c.lobby_header();
            let spec = c.lobby_file();
            ll_check(c, header, spec, Some(load_type), sim_world)
        }
        LobbyLoad::Start => {
            let header = c.header_new(sim_world);
            c.ll_check_clear();
            let r = if c.ll_open_check(Text::of(file), Text::of(directory)).is_err() {
                EE_SCREENS_LE_LOAD_NOT_FOUND
            } else {
                let spec = c.ll_check_file();
                ll_check(c, header, spec, None, sim_world)
            };
            c.header_delete(header);
            r
        }
    }
}

/// The check after the file opened: the header's versions and load, then its options against the lobby's.
fn ll_check<C: Cpp + ?Sized>(
    c: &mut C,
    header: usize,
    spec: ee_base::fs::FileHandle,
    load_type: Option<u32>,
    sim_world: &ee_sim::World,
) -> u32 {
    c.header_set_major(header);
    c.header_set_minor(header);
    if c.header_load(header, spec, sim_world) != 0 {
        return EE_SCREENS_LE_LOAD_READ_ERROR;
    }
    c.ll_options_from_header(header, sim_world);
    c.ll_missing_clear();
    let matched = match load_type {
        None => c.ll_check_start(header, sim_world),
        Some(t) => {
            c.ll_current_from_game(sim_world);
            c.ll_current_load_type(t, sim_world);
            c.ll_check_load(header, sim_world)
        }
    };
    if matched {
        return EE_SCREENS_LE_LOAD_OK;
    }
    c.lobby_missing_clear();
    for i in 0..c.ll_missing_count() {
        c.lobby_missing_add(i);
    }
    EE_SCREENS_LE_LOAD_MISMATCH
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn typed_lobby_calls_match_recorded_game_operations() {
        use crate::lobby::lobby_form::{EE_SCREENS_LE_READ_LOCK, EE_SCREENS_LE_WRITE_UNLOCK};
        use LobbyCall::*;

        fn recording() -> Fake {
            let mut f = Fake::default();
            f.answer("lobby_header", &[23])
                .answer("lobby_header_options", &[24])
                .answer("lobby_net", &[1])
                .answer("lobby_info_flags", &[7])
                .answer("lobby_has_file", &[1])
                .answer("find_generator", &[1])
                .out("find_generator", 6)
                .out("server_xfer_lobby_file", 77)
                .answer("rc_rand", &[123])
                .answer("rc_le_rule", &[42]);
            f
        }

        let world = &mut ee_sim::World::new();
        for request in [
            Lock(EE_SCREENS_LE_READ_LOCK),
            Lock(EE_SCREENS_LE_WRITE_UNLOCK),
            Rule { table: 3, index: 7 },
            PlayerInfo { field: 4, slot: 12, value: u32::MAX },
            FindGenerator(EE_SCREENS_LE_SOURCE_HEADER),
            Xfer { slot: 0x103, transfer: 93 },
            SetOption { option: 1, value: u32::MAX },
            ApplySaved,
            FullPlayer(15),
            FullPlayer(16),
            DifficultyLevels(u32::MAX),
            SendOption { option: 17, value: u32::MAX },
            StartServer { humans: 0x102, players: 0x106 },
            SrandTime,
            Rand,
            StartLoading { humans: 0x101, seed: 0x8000_0001 },
            SaveLastOptions,
            LobbyRejoin,
            Disconnect,
            RemoveHost,
            RandomMapOptions,
        ] {
            let (mut direct, mut recorded) = (recording(), recording());
            assert!(request.form_fields().is_none(), "{request:?}");
            let (op, [a, b, c, d]) = request.host_fields();
            let expected = crate::ui_host::game_calls::replay::call(
                &mut recorded,
                0,
                op,
                a,
                b,
                c,
                d,
                world,
                crate::sim_world::cell(),
            )
            .expect("recorded lobby operation");
            assert_eq!(game_call(&mut direct, request, world), Some(expected), "{request:?}");
            assert_eq!(direct.log, recorded.log, "{request:?}");
        }
    }

    #[test]
    fn controls_reads_and_boot_answers_remain_with_the_form() {
        use LobbyCall::*;
        let mut f = Fake::default();
        let world = &mut ee_sim::World::new();
        for request in [BootFree, BootRefuse(4), IsServer, IsClient, HeaderPlayers, FormVisible(26), ComboClear(3), Pop]
        {
            assert_eq!(game_call(&mut f, request, world), None);
        }
        assert!(f.log.is_empty());
    }

    #[test]
    fn lobby_open_posts_once_and_releases_the_event() {
        let mut f = Fake::default();
        f.answer("screen_event_new", &[42]);
        post_open(&mut f);
        assert_eq!(f.calls(), "screen_event_new(6696)\npost_event(EventKey(42))\nevent_dereference(EventKey(42))");
    }

    #[test]
    fn a_source_falls_back_to_the_lobby_options() {
        let sim_world = &ee_sim::World::new();
        let mut f = Fake::default();
        f.answer("game_options_ptr", &[0x10, 0x10]).answer("lobby_copy", &[0x30]);
        assert_eq!(options_of(&mut f, EE_SCREENS_LE_SOURCE_HEADER, sim_world), 0x10);
        assert_eq!(options_of(&mut f, EE_SCREENS_LE_SOURCE_COPY, sim_world), 0x30);
        assert_eq!(options_of(&mut f, 0, sim_world), 0x10);
        assert_eq!(f.calls(), "lobby_header()\ngame_options_ptr()\nlobby_copy()\ngame_options_ptr()");
    }

    #[test]
    fn a_slot_past_sixteen_is_none_and_a_boot_copy_serializes_the_slot() {
        let sim_world = &ee_sim::World::new();
        let mut f = Fake::default();
        assert_eq!(player(&mut f, 0, 16, sim_world), LobbyPlayer::default());
        let p = LobbyPlayer { r: EeScreensLobbyPlayerRecord { kind: 2, ..Default::default() }, name: b"Bob".to_vec() };
        f.answer("game_options_ptr", &[11]).answer("options_player", &[80]);
        put_player(&mut f, 0, 3, &p, sim_world);
        let live = f.calls();
        let mut f = Fake::default();
        write_slot(&mut f, 80, &p);
        assert!(live.ends_with(&f.calls()));
        let calls = f.calls();
        assert!(calls.starts_with("lp_set_kind(80, 2)"), "{calls}");
        assert!(calls.contains("lp_set_name(80, \"Bob\")"));
        assert!(calls.ends_with("lp_set_engine(80, 0)"));
    }

    #[test]
    fn a_slot_reads_every_field_and_its_name() {
        let sim_world = &ee_sim::World::new();
        let mut f = Fake::default();
        f.answer("game_options_ptr", &[0x10]).answer("options_player", &[0x60]);
        f.answer("lp_kind", &[3]).answer("lp_is_ready", &[1]).text("lp_name", b"Ann");
        let p = player(&mut f, 0, 2, sim_world);
        assert_eq!((p.r.kind, p.r.is_ready, p.name.as_slice()), (3, true, &b"Ann"[..]));
        assert!(f.calls().contains("options_player(16, 2)"));
        let mut f = Fake::default();
        f.answer("game_options_ptr", &[0x10]).answer("lo_unit_limit", &[200]).answer("lo_victory", &[1]);
        let o = options(&mut f, 0, sim_world);
        assert_eq!((o.unit_limit, o.victory, o.reveal_map), (200, true, false));
    }

    #[test]
    fn the_saved_options_apply_only_with_a_header() {
        let sim_world = &ee_sim::World::new();
        let mut f = Fake::default();
        apply_saved(&mut f, sim_world);
        assert_eq!(f.calls(), "lobby_header()");
        let mut f = Fake::default();
        f.answer("lobby_header", &[0x70]).answer("lobby_header_options", &[0x71]).answer("lo_map_size", &[4]);
        apply_saved(&mut f, sim_world);
        let calls = f.calls();
        assert!(calls.contains("lobby_set_option(1, 4)"));
        assert!(calls.contains("lobby_set_option(17, 0)\nsend_full_options()"));
        assert_eq!(calls.matches("lobby_set_option").count(), 16);
    }

    #[test]
    fn a_fill_resets_every_slot_and_names_the_open_ones() {
        let sim_world = &ee_sim::World::new();
        let mut slots = [EeScreensSinglePlayerSlot { source: EE_SCREENS_SP_CLOSED, slot: 4, ..Default::default() }; 16];
        slots[0] =
            EeScreensSinglePlayerSlot { source: EE_SCREENS_SP_HUMAN, kind: 1, local: true, ..Default::default() };
        let mut f = Fake::default();
        fill(&mut f, &slots, b"Me", b"CPU", sim_world);
        let calls = f.calls();
        assert!(calls.starts_with("world_lobby_single()\nlobby_player_reset(0)\nlobby_player_set_type(0, 1)"));
        assert!(calls.contains("lobby_player_set_name(0, \"Me\")\nlobby_player_set_slot(0, 0)\nlobby_player_reset(1)"));
        assert!(calls.contains("lobby_player_reset(15)\nlobby_player_set_slot(15, 4)\nlobby_options_write_unlock()"));
    }

    #[test]
    fn a_load_checks_the_header_and_keeps_the_missing_lines() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        f.answer("ll_open_lobby", &[1]);
        assert_eq!(lobby_load(&mut f, b"a", b"b", LobbyLoad::Lobby(2), sim_world), EE_SCREENS_LE_LOAD_NOT_FOUND);
        let mut f = Fake::default();
        f.answer("lobby_header", &[0x70]).answer("lobby_file", &[0x80]).answer("ll_missing_count", &[2]);
        assert_eq!(lobby_load(&mut f, b"a", b"b", LobbyLoad::Lobby(2), sim_world), EE_SCREENS_LE_LOAD_MISMATCH);
        let calls = f.calls();
        assert!(calls.contains("header_load(112, FileHandle(128))\nll_options_from_header(112)\nll_missing_clear()"));
        assert!(calls.contains("ll_current_load_type(2)\nll_check_load(112)\nlobby_missing_clear()"));
        assert!(calls.ends_with("lobby_missing_add(0)\nlobby_missing_add(1)"));
        let mut f = Fake::default();
        f.answer("header_new", &[0x90]).answer("ll_check_file", &[0x91]).answer("ll_check_start", &[1]);
        assert_eq!(lobby_load(&mut f, b"a", b"b", LobbyLoad::Start, sim_world), EE_SCREENS_LE_LOAD_OK);
        assert!(f.calls().ends_with("ll_check_start(144)\nheader_delete(144)"));
        let mut f = Fake::default();
        f.answer("header_new", &[0x90]).answer("header_load", &[1]);
        assert_eq!(lobby_load(&mut f, b"a", b"b", LobbyLoad::Start, sim_world), EE_SCREENS_LE_LOAD_READ_ERROR);
        assert!(f.calls().ends_with("header_delete(144)"));
    }
}
