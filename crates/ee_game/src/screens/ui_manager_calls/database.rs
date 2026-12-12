//! Game-owned loading order and original verification sites for the two
//! remaining input tables. The HUD receives the keyboard bindings.

use std::ffi::CStr;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Table {
    Hud,
    Hotkeys,
}

pub(crate) fn load(
    mut find: impl FnMut(&CStr, &mut usize) -> i64,
    mut install: impl FnMut(Table, usize) -> i32,
    mut release: impl FnMut(usize),
    mut verify: impl FnMut(u32, &[u8]),
) {
    for (table, name, line) in [(Table::Hud, c"DB\\dbuiforms.dat", 1089), (Table::Hotkeys, c"DB\\dbuihotkey.dat", 1127)]
    {
        let mut file = 0;
        if find(name, &mut file) != 0 {
            verify(line, b"theResult == keseOK");
        }
        if file == 0 {
            verify(line + 1, b"theDbFile != NULL");
            continue;
        }
        if install(table, file) != 0 && table == Table::Hud {
            verify(1092, b"theResult == keseOK");
        }
        release(file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_only_the_hud_and_hotkeys_in_that_order() {
        let mut names = Vec::new();
        let mut installed = Vec::new();
        let mut released = Vec::new();
        load(
            |name, file| {
                names.push(name.to_owned());
                *file = names.len();
                0
            },
            |table, file| {
                installed.push((table, file));
                0
            },
            |file| released.push(file),
            |_, _| panic!("unexpected verification"),
        );
        assert_eq!(
            names.iter().map(|s| s.as_c_str()).collect::<Vec<_>>(),
            [c"DB\\dbuiforms.dat", c"DB\\dbuihotkey.dat"]
        );
        assert_eq!(installed, [(Table::Hud, 1), (Table::Hotkeys, 2)]);
        assert_eq!(released, [1, 2]);
    }

    #[test]
    fn missing_files_are_verified_without_touching_an_invalid_handle() {
        let mut lines = Vec::new();
        load(|_, _| 5, |_, _| panic!("no file"), |_| panic!("no file"), |line, _| lines.push(line));
        assert_eq!(lines, [1089, 1090, 1127, 1128]);
    }

    #[test]
    fn failed_hud_load_verifies_and_releases_the_file() {
        let mut lines = Vec::new();
        let mut released = Vec::new();
        load(
            |_, file| {
                *file = 96;
                0
            },
            |table, _| i32::from(table == Table::Hud),
            |file| released.push(file),
            |line, _| lines.push(line),
        );
        assert_eq!(lines, [1092]);
        assert_eq!(released, [96, 96]);
    }
}
