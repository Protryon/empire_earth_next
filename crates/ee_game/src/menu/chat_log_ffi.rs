//! Chat lines shared by the posting thread, the HUD and the saved-game log.
#![cfg_attr(test, allow(dead_code))]

use crate::ui_runtime::ui_posts::ChatMessage;
use std::sync::Mutex;

use crate::menu::chat_log::{ChatLog, ChatLogEntry};
#[cfg(not(test))]
use crate::ui_host::game_cpp::{
    Cpp, EeScreensShimOut as Out, EeScreensShimText as Text, EeScreensShimULongOut as ULongOut, Ffi,
};

static CHAT_LOG: Mutex<ChatLog> = Mutex::new(ChatLog::new());

/// `EEUIECLEFormManager::Clear`.
pub fn ee_screens_chat_log_clear() {
    CHAT_LOG.lock().unwrap().entries.clear();
}

/// `EEUIECLEFormManager::GetEntryCount`.
pub fn ee_screens_chat_log_count() -> u32 {
    CHAT_LOG.lock().unwrap().entries.len() as u32
}

/// Entry `index`'s sender (`which` 0) or text (1); empty past the last.
pub(crate) fn text(index: u32, which: u32) -> Vec<u8> {
    let log = CHAT_LOG.lock().unwrap();
    let Some(e) = log.entries.get(index as usize) else { return Vec::new() };
    if which == 0 {
        e.name.clone()
    } else {
        e.text.clone()
    }
}

#[cfg(not(test))]
struct HostFile(ee_base::fs::FileHandle);

// the saved game's file through the screens' shims (EEScreens.cpp: the string and colour are its statics)
#[cfg(not(test))]
impl crate::menu::chat_log::ChatLogFile for HostFile {
    fn read_u32(&mut self) -> (i32, u32) {
        let mut value: u32 = 0;
        let result = Ffi.cl_read_ulong(self.0, ULongOut::of(&mut value));
        (result, value)
    }
    fn read_string(&mut self) -> (i32, Vec<u8>) {
        let result = Ffi.cl_read_string(self.0);
        let mut text = Vec::new();
        Ffi.cl_string(Out::of(&mut text));
        (result, text)
    }
    fn read_colour(&mut self) -> (i32, [f32; 3]) {
        let result = Ffi.cl_read_colour(self.0);
        (result, [Ffi.cl_red(), Ffi.cl_green(), Ffi.cl_blue()])
    }
    fn write_u32(&mut self, value: u32) -> i32 {
        Ffi.cl_write_ulong(self.0, value)
    }
    fn write_string(&mut self, text: &[u8]) -> i32 {
        Ffi.cl_write_string(self.0, Text::of(text))
    }
    fn write_colour(&mut self, colour: [f32; 3]) -> i32 {
        Ffi.cl_set_red(colour[0]);
        Ffi.cl_set_green(colour[1]);
        Ffi.cl_set_blue(colour[2]);
        Ffi.cl_write_colour(self.0)
    }
}

#[cfg(not(test))]
pub(crate) fn chat_log_io(file: crate::gamecpp::persistent::Pf, save: bool) -> i32 {
    let mut file = HostFile(file.0);
    if save {
        crate::menu::chat_log::save(&CHAT_LOG, &mut file)
    } else {
        crate::menu::chat_log::load(&CHAT_LOG, &mut file)
    }
}

pub(crate) enum ChatDuration {
    Fixed(u32),
    DisplayTimes(u32),
}

pub(crate) fn post(colour: [f32; 3], name: &[u8], text: &[u8], duration: ChatDuration, kind: u32) {
    if let Some(owner) = crate::ui_runtime::ui_objects::ui() {
        // Resolve the display interval against the same session that receives the line.
        let time = match duration {
            ChatDuration::Fixed(time) => time,
            ChatDuration::DisplayTimes(factor) => owner.owner.ui.chat_time().wrapping_mul(factor),
        };
        owner.owner.ui.post_chat(ChatMessage { colour, name, text, time, kind });
    }
}

pub(crate) fn add(line: ChatLogEntry) {
    CHAT_LOG.lock().unwrap().add(line);
}

fn dialog_line(text: Vec<u8>) -> ChatLogEntry {
    ChatLogEntry { colour: [1.0; 3], text, kind: 1, ..Default::default() }
}

/// Dialogs are already on the UI thread. They never enter the network chat queue.
pub(crate) fn log_dialog(dialog: usize) {
    let text = crate::ui_runtime::ui_objects::ui()
        .and_then(|ui| ui.dialog(dialog))
        .map_or_else(Vec::new, |m| m.mText.bytes_vec());
    add(dialog_line(text));
}

#[cfg(test)]
mod entry_tests {
    use super::*;
    use crate::ui_runtime::ui_thread::{
        handle_message, UiHost, EE_SCREENS_UI_OP_HAS_MANAGER, EE_SCREENS_UI_OP_LOCK, EE_SCREENS_UI_OP_MAIN_FORM,
        EE_SCREENS_UI_OP_UNLOCK,
    };

    #[derive(Default)]
    struct Dispatch {
        hud: bool,
        locked: bool,
        entry: Option<ChatLogEntry>,
        shown: Vec<ChatLogEntry>,
        log: ChatLog,
    }

    impl UiHost for Dispatch {
        fn op(&mut self, op: u32, _: i64, _: i64, _: i64, _sim_world: &mut ee_sim::World) -> i64 {
            match op {
                EE_SCREENS_UI_OP_HAS_MANAGER | EE_SCREENS_UI_OP_MAIN_FORM => return self.hud as i64,
                EE_SCREENS_UI_OP_LOCK => {
                    assert!(!self.locked);
                    self.locked = true;
                }
                EE_SCREENS_UI_OP_UNLOCK => {
                    assert!(self.locked);
                    self.locked = false;
                }
                _ => panic!("unexpected op {op}"),
            }
            0
        }
        fn take_chat(&mut self, key: usize) -> Option<ChatLogEntry> {
            assert_eq!(key, 3);
            assert!(!self.locked);
            self.entry.take()
        }
        fn show_chat(&mut self, line: &ChatLogEntry, _sim_world: &mut ee_sim::World) {
            assert!(self.locked);
            self.shown.push(line.clone());
        }
        fn log_chat(&mut self, line: ChatLogEntry) {
            assert!(!self.locked);
            self.log.add(line)
        }
    }

    #[test]
    fn one_delivery_shows_under_the_ui_lock_then_logs_once_unless_transient() {
        let sim_world = &mut ee_sim::World::new();
        for kind in [0, 1, 2, 3] {
            let entry = std::thread::spawn(move || {
                ChatLogEntry::from(ChatMessage {
                    colour: [0.5, 0.25, 1.],
                    name: b"Ann\0ignored",
                    text: b"hello",
                    time: 7,
                    kind,
                })
            })
            .join()
            .unwrap();
            assert_eq!(entry.name, b"Ann");
            let mut host = Dispatch { hud: true, entry: Some(entry.clone()), ..Default::default() };
            handle_message(&mut host, 0x418, 3, 0, sim_world);
            handle_message(&mut host, 0x418, 3, 0, sim_world);
            assert_eq!(host.shown, std::slice::from_ref(&entry));
            assert_eq!(host.log.entries.len(), usize::from(kind != 2));
            assert_eq!(host.log.entries.front(), (kind != 2).then_some(&entry));
            assert!(!host.locked);
        }
    }

    #[test]
    fn a_chat_message_arriving_after_the_hud_closed_releases_its_entry() {
        let sim_world = &mut ee_sim::World::new();
        let mut host = Dispatch { entry: Some(ChatLogEntry::default()), ..Default::default() };
        handle_message(&mut host, 0x418, 3, 0, sim_world);
        assert!(host.entry.is_none());
        assert!(host.shown.is_empty() && host.log.entries.is_empty());
    }

    #[test]
    fn dialogue_is_a_white_game_line_even_when_its_text_is_missing() {
        for text in [Vec::new(), b"hello".to_vec()] {
            assert_eq!(
                dialog_line(text.clone()),
                ChatLogEntry { colour: [1.; 3], kind: 1, text, ..Default::default() }
            );
        }
    }
}
