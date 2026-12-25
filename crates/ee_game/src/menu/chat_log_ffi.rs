//! Chat lines shared by the posting thread, the HUD and the saved-game log.
#![cfg_attr(test, allow(dead_code))]

use crate::sim_world::WorldCell;
use crate::ui_runtime::ui_posts::ChatMessage;

#[cfg(test)]
use crate::menu::chat_log::ChatLog;
use crate::menu::chat_log::{ChatKind, ChatLogEntry};
use ee_base::fs::{FileIo, ResultCode as _};
use ee_base::math::types::GeColor;

/// `EEUIECLEFormManager::Clear`.
pub(crate) fn clear(owner: &WorldCell) {
    owner.ui.chat_log.lock().unwrap().entries.clear();
}

/// `EEUIECLEFormManager::GetEntryCount`.
pub(crate) fn count(owner: &WorldCell) -> u32 {
    owner.ui.chat_log.lock().unwrap().entries.len() as u32
}

/// The kept lines, oldest first.
pub(crate) fn lines(owner: &WorldCell) -> Vec<crate::menu::chat::ChatEntry> {
    let log = owner.ui.chat_log.lock().unwrap();
    let line = |e: &ChatLogEntry| crate::menu::chat::ChatEntry { sender: e.name.clone(), text: e.text.clone() };
    log.entries.iter().map(line).collect()
}

/// The chat log's part of a saved game.
struct HostFile<'f, F: FileIo>(&'f mut F);

impl<F: FileIo> crate::menu::chat_log::ChatLogFile for HostFile<'_, F> {
    /// 0 after a failed read.
    fn read_u32(&mut self) -> (i32, u32) {
        let mut value = 0;
        let result = self.0.read_u32().store_in(&mut value);
        (result, value)
    }
    /// Empty after a failed read.
    fn read_string(&mut self) -> (i32, Vec<u8>) {
        let mut text = Vec::new();
        let result = ee_base::ustring::load_wide_text(self.0, &mut text).code();
        (result, text)
    }
    /// White after a failed read (which ends the log's load).
    fn read_colour(&mut self) -> (i32, [f32; 3]) {
        match ee_data::value_codecs::color_load(self.0) {
            Ok(c) => (0, [c.red, c.green, c.blue]),
            Err(error) => (error.code(), [1.0; 3]),
        }
    }
    fn write_u32(&mut self, value: u32) -> i32 {
        self.0.write_u32(value).code()
    }
    fn write_string(&mut self, text: &[u8]) -> i32 {
        ee_base::ustring::save_wide_text(self.0, text).code()
    }
    fn write_colour(&mut self, [red, green, blue]: [f32; 3]) -> i32 {
        ee_data::value_codecs::color_save(&GeColor { red, green, blue }, self.0).code()
    }
}

pub(crate) fn chat_log_io(owner: &WorldCell, file: &mut ee_base::fs::GameFile, save: bool) -> i32 {
    let mut file = HostFile(file);
    if save {
        crate::menu::chat_log::save(&owner.ui.chat_log, &mut file)
    } else {
        crate::menu::chat_log::load(&owner.ui.chat_log, &mut file)
    }
}

pub(crate) enum ChatDuration {
    Fixed(u32),
    DisplayTimes(u32),
}

pub(crate) fn post(colour: [f32; 3], name: &[u8], text: &[u8], duration: ChatDuration, kind: ChatKind) {
    if let Some(owner) = crate::ui_runtime::ui_objects::ui() {
        // Resolve the display interval against the same session that receives the line.
        let time = match duration {
            ChatDuration::Fixed(time) => time,
            ChatDuration::DisplayTimes(factor) => owner.owner.ui.chat_time().wrapping_mul(factor),
        };
        owner.owner.ui.post_chat(ChatMessage { colour, name, text, time, kind });
    }
}

pub(crate) fn add(owner: &WorldCell, line: ChatLogEntry) {
    owner.ui.chat_log.lock().unwrap().add(line);
}

fn dialog_line(text: Vec<u8>) -> ChatLogEntry {
    ChatLogEntry { colour: [1.0; 3], text, kind: ChatKind::Scenario, ..Default::default() }
}

/// Dialogs are already on the UI thread. They never enter the network chat queue.
pub(crate) fn log_dialog(owner: &WorldCell, dialog: &ee_sim::scenario::elements::EESMDialogMessage) {
    add(owner, dialog_line(dialog.text.bytes_vec()));
}

#[cfg(test)]
mod entry_tests {
    use super::*;
    use crate::ui_runtime::ui_objects::UiSignal;
    use crate::ui_runtime::ui_thread::handle_signal;
    use crate::ui_runtime::ui_thread::tests::{Op, RecordHost};

    #[derive(Default)]
    struct Dispatch {
        hud: bool,
        shown: Vec<ChatLogEntry>,
        log: ChatLog,
    }

    impl RecordHost for Dispatch {
        fn record(&mut self, op: Op, _: [i64; 3]) -> i64 {
            match op {
                Op::HasManager | Op::MainForm => self.hud as i64,
                _ => panic!("unexpected op {op:?}"),
            }
        }
        fn shown(&mut self, line: &ChatLogEntry) {
            self.shown.push(line.clone());
        }
        fn logged(&mut self, line: ChatLogEntry) {
            assert_eq!(self.shown.last(), Some(&line));
            self.log.add(line)
        }
    }

    #[test]
    fn a_failed_chat_line_read_gives_no_text() {
        use crate::menu::chat_log::ChatLogFile;
        let bytes = vec![3, 0, 0, 0, b'h', b'i', 0, 2, 0, 0, 0, b'x'].into_boxed_slice();
        let mut file = ee_base::fs::MemoryBuffer::over(bytes, 64, false);
        let mut file = HostFile(&mut file);
        assert_eq!(file.read_string(), (0, b"hi".to_vec()));
        let (result, text) = file.read_string();
        assert_ne!(result, 0);
        assert!(text.is_empty());
    }

    #[test]
    fn one_delivery_shows_then_logs_once_unless_transient() {
        let sim_world = &mut ee_sim::World::new();
        for kind in [ChatKind::Said, ChatKind::Scenario, ChatKind::Passing, ChatKind::Other(3)] {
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
            let mut host = Dispatch { hud: true, ..Default::default() };
            handle_signal(&mut host, UiSignal::Chat(entry.clone()), sim_world);
            assert_eq!(host.shown, std::slice::from_ref(&entry));
            assert_eq!(host.log.entries.len(), usize::from(kind != ChatKind::Passing));
            assert_eq!(host.log.entries.front(), (kind != ChatKind::Passing).then_some(&entry));
        }
    }

    #[test]
    fn a_chat_line_arriving_after_the_hud_closed_is_neither_shown_nor_logged() {
        let sim_world = &mut ee_sim::World::new();
        let mut host = Dispatch::default();
        handle_signal(&mut host, UiSignal::Chat(ChatLogEntry::default()), sim_world);
        assert!(host.shown.is_empty() && host.log.entries.is_empty());
    }

    #[test]
    fn dialogue_is_a_white_game_line_even_when_its_text_is_missing() {
        for text in [Vec::new(), b"hello".to_vec()] {
            assert_eq!(
                dialog_line(text.clone()),
                ChatLogEntry { colour: [1.; 3], kind: ChatKind::Scenario, text, ..Default::default() }
            );
        }
    }
}
