use super::*;
use std::cell::RefCell;

// A stand-in host: friends are numbered records with reference counts, the resources fixed texts, the clock a
// counter. (The files are the driver's: tests/won/won_persistobj_test.cpp.)
#[derive(Default)]
struct World {
    friends: Vec<(Vec<u32>, i64, i32)>,
    res: Vec<(isize, Vec<u32>)>,
    muted: Vec<bool>,
    append: bool,
    now: isize,
}
thread_local! {
    static WORLD: RefCell<World> = RefCell::new(World::default());
}
fn host(_: *mut c_void, op: EeWonPersistOp, a: isize, b: isize, c: isize) -> isize {
    WORLD.with(|w| {
        let mut w = w.borrow_mut();
        match op {
            EeWonPersistOp::FriendNew => {
                let name = unsafe { std::slice::from_raw_parts(a as *const u32, b as usize) }.to_vec();
                w.friends.push((name, c as i64, 1));
                w.friends.len() as isize
            }
            EeWonPersistOp::FriendRef => {
                w.friends[a as usize - 1].2 += if b == 1 { 1 } else { -1 };
                0
            }
            EeWonPersistOp::FriendName => {
                let f = &w.friends[a as usize - 1].0;
                unsafe { *(b as *mut usize) = f.len() };
                f.as_ptr() as isize
            }
            EeWonPersistOp::ResText => {
                let t = &w.res.iter().find(|(r, _)| *r == a).unwrap().1;
                unsafe { *(b as *mut usize) = t.len() };
                t.as_ptr() as isize
            }
            EeWonPersistOp::MuteClick => {
                w.muted.push(a != 0);
                0
            }
            EeWonPersistOp::AppendLanNumber => isize::from(w.append),
            EeWonPersistOp::Now => {
                w.now += 1;
                w.now
            }
        }
    })
}
fn u(s: &str) -> Vec<u32> {
    s.chars().map(u32::from).collect()
}
fn make(append: bool) -> Box<EeWonPersist> {
    WORLD.with(|w| {
        let mut w = w.borrow_mut();
        *w = World::default();
        w.append = append;
        w.res = vec![
            (EeWonLobbyRes::LobbyOptions_DefaultName_String as isize, u("Player")),
            (EeWonLobbyRes::LobbyGlobal_QuickPlay_String as isize, u("Quick Play")),
            (EeWonLobbyRes::LobbyGlobal_Lan_String as isize, u("LAN")),
        ];
    });
    EeWonPersist::new(EeWonPersistHost { ctx: 0, op: Some(host) }, 4, b"\x5f\x65\xfa\x22\x01\x02\x03\x04")
}
fn call(p: &mut EeWonPersist, c: EeWonPersistCall, t1: &str, t2: &str, a: i64, b: i64) -> isize {
    let mut n = 0;
    p.call(c, u(t1), u(t2), a, b, &mut n)
}
fn text(p: &mut EeWonPersist, c: EeWonPersistCall, t1: &str, a: i64) -> String {
    let mut n = 0;
    let r = p.call(c, u(t1), Vec::new(), a, 0, &mut n);
    let s = unsafe { std::slice::from_raw_parts(r as *const u32, n) };
    s.iter().map(|&c| char::from_u32(c).unwrap()).collect()
}
use EeWonPersistCall as C;

#[test]
fn defaults_and_no_data() {
    let mut p = make(false);
    assert_eq!(call(&mut p, C::LanBroadcastPort, "", "", 0, 0), 8585);
    assert_eq!(text(&mut p, C::Text, "", EeWonPrefsText::LanName as i64), "Player");
    assert_eq!(call(&mut p, C::Flag, "", "", F::UserDirty as i64, 0), 0);
    assert_eq!(call(&mut p, C::Flag, "", "", F::SavedLobbyMusic as i64, 0), 1);
    let mut n = 7;
    assert_eq!(no_data(C::ConnectionSpeed, &mut n), 50);
    assert_eq!(n, 0);
    assert_eq!(no_data(C::LanBroadcastPort, &mut n), 8585);
    // the default name with the address's number
    let q = make(true);
    let name: String = q.default_lan_name().iter().map(|&c| char::from_u32(c).unwrap()).collect();
    assert!(name.starts_with("Player") && name.len() > 6, "{name}");
}

#[test]
fn ignored_names_ignore_case_and_set_the_dirty_flag_to_the_change() {
    let mut p = make(false);
    call(&mut p, C::SetIgnored, "Bob", "", 1, 0);
    assert_eq!(call(&mut p, C::Flag, "", "", F::UserDirty as i64, 0), 1);
    call(&mut p, C::SetIgnored, "BOB", "", 1, 0);
    // already there: the dirty flag is set to false
    assert_eq!(call(&mut p, C::Flag, "", "", F::UserDirty as i64, 0), 0);
    assert_eq!(call(&mut p, C::IgnoredCount, "", "", 0, 0), 1);
    assert_eq!(text(&mut p, C::IgnoredAt, "", 0), "Bob");
    assert_eq!(call(&mut p, C::IsIgnored, "bOb", "", 0, 0), 1);
    call(&mut p, C::SetIgnored, "bob", "", 0, 0);
    assert_eq!(call(&mut p, C::IgnoredCount, "", "", 0, 0), 0);
    assert_eq!(call(&mut p, C::Flag, "", "", F::UserDirty as i64, 0), 1);
}

#[test]
fn lan_names_keep_the_most_recent() {
    let mut p = make(false);
    call(&mut p, C::SetLanName, "Ann", "", 0, 0);
    call(&mut p, C::SetLanName, "Bea", "", 0, 0);
    // the current name again: nothing
    call(&mut p, C::SetLanName, "Bea", "", 0, 0);
    assert_eq!(call(&mut p, C::LanNameCount, "", "", 0, 0), 2);
    assert_eq!(text(&mut p, C::Text, "", EeWonPrefsText::LanName as i64), "Bea");
    call(&mut p, C::RemoveLanName, "", "", 0, 0);
    assert_eq!(text(&mut p, C::Text, "", EeWonPrefsText::LanName as i64), "Ann");
    call(&mut p, C::RemoveLanName, "", "", 0, 0);
    assert_eq!(text(&mut p, C::Text, "", EeWonPrefsText::LanName as i64), "Player");
    for i in 0..60 {
        call(&mut p, C::SetLanName, &format!("n{i}"), "", 0, 0);
    }
    assert_eq!(call(&mut p, C::LanNameCount, "", "", 0, 0), 50);
}

#[test]
fn filters_and_game_options() {
    let mut p = make(false);
    call(&mut p, C::AddGameOption, "Epoch", " Stone, \"Iron Age\" ,Atomic", 0, 0);
    // a column with values is skipped unless appending
    call(&mut p, C::AddGameOption, "EPOCH", "Space", 0, 0);
    call(&mut p, C::ResetFilters, "", "", 0, 0);
    assert_eq!(call(&mut p, C::FilterCount, "epoch", "", 0, 0), 3);
    assert_eq!(text(&mut p, C::FilterValueAt, "Epoch", 1), "Iron Age");
    call(&mut p, C::AddFilterValue, "Epoch", "Stone", 0, 0);
    assert_eq!(call(&mut p, C::FilterCount, "Epoch", "", 0, 0), 3);
    call(&mut p, C::RemoveFilterValue, "Epoch", "stone", 0, 0);
    // unique by Compare: case matters
    assert_eq!(call(&mut p, C::FilterCount, "Epoch", "", 0, 0), 3);
    call(&mut p, C::RemoveFilterValue, "Epoch", "Stone", 0, 0);
    assert_eq!(call(&mut p, C::FilterCount, "Epoch", "", 0, 0), 2);
    // the defaults are untouched
    call(&mut p, C::ResetFilters, "", "", 0, 0);
    assert_eq!(call(&mut p, C::FilterCount, "Epoch", "", 0, 0), 3);
    call(&mut p, C::AddGameOption, "Epoch", "Space", 1, 0);
    call(&mut p, C::ResetFilters, "", "", 0, 0);
    assert_eq!(text(&mut p, C::FilterValueAt, "Epoch", 3), "Space");
}

#[test]
fn passwords_round_trip_through_the_key() {
    let p = make(false);
    let pw = u("s\u{e9}cr\u{1f600}t");
    let e = p.encrypt(&pw);
    assert!(!e.is_empty());
    assert_eq!(p.decrypt(&e), pw);
    assert_eq!(p.decrypt(b"junk"), Vec::<u32>::new());
}

#[test]
fn direct_connects_by_address() {
    let mut p = make(false);
    let a = six_addr(&[0x1f, 0x90, 10, 0, 0, 2]);
    let b = six_addr(&[0x1f, 0x90, 10, 0, 0, 1]);
    let mut n = 0;
    p.add_direct(&a, u("two"));
    p.add_direct(&b, u("one"));
    assert_eq!(call(&mut p, C::DirectCount, "", "", 0, 0), 2);
    assert_eq!(text(&mut p, C::DirectNameAt, "", 0), "one");
    let first = p.call(C::DirectAddrAt, Vec::new(), Vec::new(), 0, 0, &mut n) as *const EeWonIpAddr;
    assert_eq!(unsafe { &*first }.addr().six_bytes(), [0x1f, 0x90, 10, 0, 0, 1]);
    p.call(C::RemoveDirect, Vec::new(), Vec::new(), &b as *const _ as i64, 0, &mut n);
    assert_eq!(call(&mut p, C::DirectCount, "", "", 0, 0), 1);
}

#[test]
fn model_preferences_feed_the_lobby_host() {
    use EeWonPersistCall as C;
    let q = PersistRef::new(*make(false));
    assert_eq!(num_call(Some(&q), C::ConnectionSpeed, 0, 0), 25);
    num_call(Some(&q), C::ChangeConnectionSpeed, 70_056, 0);
    assert_eq!(num_call(Some(&q), C::ConnectionSpeed, 0, 0), 70_056 & 0xffff);
    num_call(Some(&q), C::ChangeFlag, F::AutoPingGames as i64, 1);
    assert_eq!(num_call(Some(&q), C::Flag, F::AutoPingGames as i64, 0), 1);
    assert_eq!(lobby_op(Some(&q), crate::lobbyhost::EeWonLobbyOp::ShowConfirmations), Some(1));
    assert_eq!(num_call(None, C::ConnectionSpeed, 0, 0), 50);
}

#[test]
fn browser_presets_keep_localized_defaults_and_an_explicitly_empty_column() {
    use crate::server_filter::Field;
    let mut p = make(false);
    let mut strings = crate::lobbystrings::LobbyStrings::default();
    strings.parse("Resource ServerListCtrl\n{\n String: NumPlayersCombo \"Libre, >0 Incomplet, >=2 <6\"\n String: SkillCombo \"4\"\n}\n");
    p.register_server_filters(&strings);
    assert_eq!(p.filter_presets()[&Field::Players], ["Libre", ">0 Incomplet", ">=2 <6"]);
    call(&mut p, C::AddFilterValue, "NumPlayers", "<4", 0, 0);
    call(&mut p, C::AddFilterValue, "GameName", "Équipe", 0, 0);
    assert_eq!(p.filter_presets()[&Field::Players], ["Libre", ">0 Incomplet", ">=2 <6", "<4"]);
    assert_eq!(p.filter_presets()[&Field::Name], ["Équipe"]);
    call(&mut p, C::RemoveFilterValue, "Skill", "4", 0, 0);
    assert!(p.filter_presets()[&Field::Skill].is_empty());
    assert_eq!(call(&mut p, C::Flag, "", "", F::UserDirty as i64, 0), 1);
    let mut reopened = make(false);
    reopened.register_server_filters(&strings);
    let prefs = p.user_prefs();
    reopened.apply_user(&persist::write_user(&prefs), prefs.lan.is_some());
    assert_eq!(reopened.filter_presets(), p.filter_presets());
    assert_eq!(call(&mut reopened, C::Flag, "", "", F::UserDirty as i64, 0), 0);
    call(&mut p, C::ResetFilters, "", "", 0, 0);
    assert_eq!(p.filter_presets()[&Field::Skill], ["4"]);
    assert!(!p.filter_presets().contains_key(&Field::Name));
}
