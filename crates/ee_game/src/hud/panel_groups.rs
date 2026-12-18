//! The main game form's panel groups other than the main group: statistics, chat, diplomacy, options and the
//! civilization builder (the original `EEUIFMGGStatistics`, `EEUIFMGGChat`, `EEUIFMGGDiplomacy`, `EEUIFMGGOptions`,
//! `EEUIFMGGCivBuilder`; `User Interface Thread/EEUIFMGGStatistics.cpp` and its four empty siblings). They are one
//! C++ class now, `EEUIFMGGRust` (`ee/EEUIFMGMainGroup.h`), made with its kind; its `Refresh` and `Select` come
//! here. Only the statistics group has texts: the conversions against their limit, the wonders to win and the epoch
//! wonders become available in. The others' slots were empty (`WantsRefresh` false for all five).

use core::ffi::CStr;

/// The statistics group (`mGroups[1]`).
pub const EE_SCREENS_GROUP_STATISTICS: u32 = 1;
/// The chat group (`mGroups[2]`).
pub const EE_SCREENS_GROUP_CHAT: u32 = 2;
/// The diplomacy group (`mGroups[3]`).
pub const EE_SCREENS_GROUP_DIPLOMACY: u32 = 3;
/// The options group (`mGroups[4]`).
pub const EE_SCREENS_GROUP_OPTIONS: u32 = 4;
/// The civilization builder group (`mGroups[5]`).
pub const EE_SCREENS_GROUP_CIV_BUILDER: u32 = 5;

/// `Refresh` (slot +0x04).
pub const EE_SCREENS_GROUP_REFRESH: u32 = 1;
/// `Select` (slot +0x0c).
pub const EE_SCREENS_GROUP_SELECT: u32 = 2;

/// The local player's conversions (`mSavedGroups.GetLastValue(5)`).
pub const EE_SCREENS_GROUP_VALUE_CONVERSIONS: u32 = 1;
/// The world table's conversions limit (`kWorldConversionsStatisticMax`).
pub const EE_SCREENS_GROUP_VALUE_CONVERSIONS_MAX: u32 = 2;
/// `gWorld.mNumberOfWondersToWin`.
pub const EE_SCREENS_GROUP_VALUE_WONDERS_TO_WIN: u32 = 3;
/// The title string of the epoch the local player's tech tree shows (`EEEpochTitleID(GetShownEpoch())`).
pub const EE_SCREENS_GROUP_VALUE_EPOCH_TITLE: u32 = 4;
/// Whether the world has a current player.
pub const EE_SCREENS_GROUP_VALUE_HAS_PLAYER: u32 = 5;

// the main game form's labels (`EEUIManager.h`)
const MAIN_GAME_CONVERSIONS: u32 = 95;
const MAIN_GAME_WONDERS_TO_WIN: u32 = 96;
const MAIN_GAME_WONDERS_AVAILABLE: u32 = 97;
// the strings (`EEStringIDs.h`)
const IDS_WONDERS_AVAILABLE_IN: i32 = 30408;
const IDS_WONDERS_TO_WIN: i32 = 30409;
const IDS_GAME_CONVERSIONS: i32 = 30410;

/// One text to print into a label: `format` printed with the strings `strings[0]` then `strings[1]` when it is
/// not -1, else with `strings[0]` and the two values (the host's `sprintf` into a `UWideString`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupText {
    pub control: u32,
    pub if_changed: bool,
    pub format: &'static CStr,
    pub strings: [i32; 2],
    pub values: [i32; 2],
}

pub trait GroupHost {
    fn value(&mut self, which: u32, sim_world: &ee_sim::World) -> i32;
    fn print(&mut self, text: &GroupText);
}

/// A group's `Refresh` or `Select`.
pub fn group_call(kind: u32, call: u32, h: &mut impl GroupHost, sim_world: &ee_sim::World) {
    if kind != EE_SCREENS_GROUP_STATISTICS {
        return;
    }
    match call {
        EE_SCREENS_GROUP_REFRESH => statistics_refresh(h, sim_world),
        EE_SCREENS_GROUP_SELECT => {
            // 0x667db1: the wonders to win, the epoch wonders become available in, then the conversions
            let wonders = h.value(EE_SCREENS_GROUP_VALUE_WONDERS_TO_WIN, sim_world);
            h.print(&GroupText {
                control: MAIN_GAME_WONDERS_TO_WIN,
                if_changed: false,
                format: c"%-18.18s  %4.4ld",
                strings: [IDS_WONDERS_TO_WIN, -1],
                values: [wonders, 0],
            });
            let epoch = h.value(EE_SCREENS_GROUP_VALUE_EPOCH_TITLE, sim_world);
            h.print(&GroupText {
                control: MAIN_GAME_WONDERS_AVAILABLE,
                if_changed: false,
                format: c"%-18.18s %-18.18s",
                strings: [IDS_WONDERS_AVAILABLE_IN, epoch],
                values: [0, 0],
            });
            statistics_refresh(h, sim_world);
        }
        _ => {}
    }
}

/// 0x667ce7: the conversions against their limit, set only when the text changed; nothing without a player.
fn statistics_refresh(h: &mut impl GroupHost, sim_world: &ee_sim::World) {
    if h.value(EE_SCREENS_GROUP_VALUE_HAS_PLAYER, sim_world) == 0 {
        return;
    }
    let conversions = h.value(EE_SCREENS_GROUP_VALUE_CONVERSIONS, sim_world);
    let limit = h.value(EE_SCREENS_GROUP_VALUE_CONVERSIONS_MAX, sim_world);
    h.print(&GroupText {
        control: MAIN_GAME_CONVERSIONS,
        if_changed: true,
        format: c"%-18.18s  %4.4ld/%-4.4ld",
        strings: [IDS_GAME_CONVERSIONS, -1],
        values: [conversions, limit],
    });
}

/// The epoch the local player's tech tree shows (the original's inline `EETechTree::GetShownEpoch`, 0x267eaa):
/// two past the start, at most the end, at least the Bronze Age (3).
pub fn shown_epoch(start: i32, end: i32) -> i32 {
    let epoch = if start + 2 > end { end } else { start + 2 };
    if epoch > 3 {
        epoch
    } else {
        3
    }
}

/// One argument of [`c_printf`]: a string's bytes or a number.
#[derive(Clone, Copy, Debug)]
pub enum PrintArg<'a> {
    Text(&'a [u8]),
    Number(i64),
}

/// The CRT's `sprintf` over the conversions the groups' formats use: `%s` and `%d` / `%i` / `%ld` / `%u` with the
/// `-` and `0` flags, a width and a precision (a string's at most that many bytes, a number's at least that many
/// digits), and `%%`; another conversion is copied as written, a missing argument prints nothing.
pub fn c_printf(format: &[u8], args: &[PrintArg]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut next = args.iter();
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            out.push(format[i]);
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        let (mut left, mut zero) = (false, false);
        while i < format.len() && matches!(format[i], b'-' | b'0') {
            left |= format[i] == b'-';
            zero |= format[i] == b'0';
            i += 1;
        }
        let number = |i: &mut usize| {
            let mut n: Option<usize> = None;
            while *i < format.len() && format[*i].is_ascii_digit() {
                n = Some(n.unwrap_or(0) * 10 + (format[*i] - b'0') as usize);
                *i += 1;
            }
            n
        };
        let width = number(&mut i).unwrap_or(0);
        let precision = if i < format.len() && format[i] == b'.' {
            i += 1;
            Some(number(&mut i).unwrap_or(0))
        } else {
            None
        };
        while i < format.len() && matches!(format[i], b'l' | b'h') {
            i += 1;
        }
        let Some(&conversion) = format.get(i) else {
            out.extend_from_slice(&format[start..]);
            break;
        };
        i += 1;
        let body: Vec<u8> = match (conversion, conversion == b'%') {
            (_, true) => {
                out.push(b'%');
                continue;
            }
            (b's', _) => match next.next() {
                Some(PrintArg::Text(t)) => t[..precision.map_or(t.len(), |p| p.min(t.len()))].to_vec(),
                _ => Vec::new(),
            },
            (b'd' | b'i' | b'u', _) => match next.next() {
                Some(&PrintArg::Number(n)) => {
                    let n = if conversion == b'u' { n as u32 as i64 } else { n as i32 as i64 };
                    let mut digits = n.unsigned_abs().to_string().into_bytes();
                    if precision == Some(0) && n == 0 {
                        digits.clear();
                    }
                    while digits.len() < precision.unwrap_or(0) {
                        digits.insert(0, b'0');
                    }
                    let sign: &[u8] = if n < 0 { b"-" } else { b"" };
                    if zero && !left && precision.is_none() {
                        while digits.len() + sign.len() < width {
                            digits.insert(0, b'0');
                        }
                    }
                    [sign, &digits].concat()
                }
                _ => Vec::new(),
            },
            _ => {
                out.extend_from_slice(&format[start..i]);
                continue;
            }
        };
        let pad = width.saturating_sub(body.len());
        if !left {
            out.resize(out.len() + pad, b' ');
        }
        out.extend_from_slice(&body);
        if left {
            out.resize(out.len() + pad, b' ');
        }
    }
    out
}

/// A group text's line: its format printed with the first string and the second (when `strings[1]` is not -1),
/// else the first string and the two values (the original host's `sprintf` into a `UWideString`).
pub fn group_line(t: &GroupText, first: &[u8], second: &[u8]) -> Vec<u8> {
    let format = t.format.to_bytes();
    if t.strings[1] != -1 {
        c_printf(format, &[PrintArg::Text(first), PrintArg::Text(second)])
    } else {
        c_printf(
            format,
            &[PrintArg::Text(first), PrintArg::Number(t.values[0] as i64), PrintArg::Number(t.values[1] as i64)],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log {
        player: bool,
        calls: Vec<String>,
    }

    impl GroupHost for Log {
        fn value(&mut self, which: u32, _sim_world: &ee_sim::World) -> i32 {
            self.calls.push(format!("value {which}"));
            match which {
                EE_SCREENS_GROUP_VALUE_HAS_PLAYER => self.player as i32,
                EE_SCREENS_GROUP_VALUE_CONVERSIONS => 3,
                EE_SCREENS_GROUP_VALUE_CONVERSIONS_MAX => 25,
                EE_SCREENS_GROUP_VALUE_WONDERS_TO_WIN => 2,
                EE_SCREENS_GROUP_VALUE_EPOCH_TITLE => 1234,
                _ => panic!(),
            }
        }
        fn print(&mut self, t: &GroupText) {
            self.calls
                .push(format!("print {} {} {:?} {:?} {:?}", t.control, t.if_changed, t.format, t.strings, t.values));
        }
    }

    #[test]
    fn statistics_select_then_refresh() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Log { player: true, ..Log::default() };
        group_call(EE_SCREENS_GROUP_STATISTICS, EE_SCREENS_GROUP_SELECT, &mut h, sim_world);
        assert_eq!(
            h.calls,
            [
                "value 3",
                "print 96 false \"%-18.18s  %4.4ld\" [30409, -1] [2, 0]",
                "value 4",
                "print 97 false \"%-18.18s %-18.18s\" [30408, 1234] [0, 0]",
                "value 5",
                "value 1",
                "value 2",
                "print 95 true \"%-18.18s  %4.4ld/%-4.4ld\" [30410, -1] [3, 25]",
            ]
        );
    }

    #[test]
    fn statistics_refresh_needs_a_player() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Log::default();
        group_call(EE_SCREENS_GROUP_STATISTICS, EE_SCREENS_GROUP_REFRESH, &mut h, sim_world);
        assert_eq!(h.calls, ["value 5"]);
        h.player = true;
        h.calls.clear();
        group_call(EE_SCREENS_GROUP_STATISTICS, EE_SCREENS_GROUP_REFRESH, &mut h, sim_world);
        assert_eq!(h.calls.len(), 4);
    }

    #[test]
    fn the_other_groups_do_nothing() {
        let sim_world = &mut ee_sim::World::new();
        for kind in
            [EE_SCREENS_GROUP_CHAT, EE_SCREENS_GROUP_DIPLOMACY, EE_SCREENS_GROUP_OPTIONS, EE_SCREENS_GROUP_CIV_BUILDER]
        {
            for call in [EE_SCREENS_GROUP_REFRESH, EE_SCREENS_GROUP_SELECT] {
                let mut h = Log { player: true, ..Log::default() };
                group_call(kind, call, &mut h, sim_world);
                assert!(h.calls.is_empty());
            }
        }
    }

    #[test]
    fn the_shown_epoch_is_two_past_the_start_within_the_end_from_bronze() {
        assert_eq!(shown_epoch(1, 14), 3);
        assert_eq!(shown_epoch(5, 14), 7);
        assert_eq!(shown_epoch(5, 6), 6);
        assert_eq!(shown_epoch(0, 2), 3);
    }

    #[test]
    fn the_groups_formats_print_as_the_crt() {
        assert_eq!(
            c_printf(b"%-18.18s  %4.4ld", &[PrintArg::Text(b"Wonders"), PrintArg::Number(2)]),
            b"Wonders             0002"
        );
        assert_eq!(
            c_printf(b"%-18.18s %-18.18s", &[PrintArg::Text(b"Available in the epoch"), PrintArg::Text(b"Bronze")]),
            b"Available in the e Bronze            "
        );
        assert_eq!(
            c_printf(b"%-18.18s  %4.4ld/%-4.4ld", &[PrintArg::Text(b"C"), PrintArg::Number(3), PrintArg::Number(25)]),
            b"C                   0003/0025"
        );
        assert_eq!(
            c_printf(
                b"%5d|%-5d|%05d|%d%%|%x",
                &[PrintArg::Number(-12), PrintArg::Number(7), PrintArg::Number(-3), PrintArg::Number(1)]
            ),
            b"  -12|7    |-0003|1%|%x"
        );
    }
}
