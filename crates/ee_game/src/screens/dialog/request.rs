//! The request lives with one dialog. Only the chosen answer crosses the UI thread's close queue.

use core::ffi::c_void;
use core::sync::atomic::AtomicPtr;

use super::{DLG_CALLBACK_EDIT_TEXT, DLG_CALLBACK_FIRST, DLG_CALLBACK_SECOND};
use crate::gamecpp::server_direct::Callback;
use crate::iced_ui::nav::DeleteFile;

/// A pending save owns its initial reference. Messages and editor actions have
/// different reference counters and carry their respective release functions.
pub(crate) enum PendingSave {
    Message(ee_net::net::server::OwnedMessage),
    Action(crate::gamecpp::OwnedPtr),
}

pub(crate) struct SaveSlot(std::sync::Mutex<Option<PendingSave>>);

impl SaveSlot {
    pub(crate) const fn new() -> Self {
        Self(std::sync::Mutex::new(None))
    }

    pub(crate) fn set(&self, save: PendingSave) {
        let previous = self.0.lock().unwrap().replace(save);
        drop(previous);
    }

    pub(crate) fn take(&self) -> Option<PendingSave> {
        self.0.lock().unwrap().take()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScreenAnswer {
    NoCustomCampaigns,
    CloseCampaign,
    RestoreDefaults,
}

pub(crate) enum Answer {
    Screen(ScreenAnswer),
    Save(PendingSave),
    Localization(crate::screens::editor_selt::Localization),
    // The request may cross from the game thread to the UI thread. Keep the opaque argument
    // intact until the receiving UI thread consumes it. Only that callback may dereference it.
    Call(Callback, AtomicPtr<c_void>),
    Edit(Callback, Vec<u8>),
    Delete(DeleteFile),
}

pub(crate) struct Request {
    pub(crate) message: Vec<u8>,
    answers: [Option<Answer>; 2],
    // The routes from dialog::show, in control order (label, OK/Yes, No, Cancel).
    buttons: [u32; 4],
}

impl Request {
    pub(crate) fn new(message: Vec<u8>, answers: [Option<Answer>; 2]) -> Self {
        Self { message, answers, buttons: [0; 4] }
    }

    pub(crate) fn screen(message: &[u8], action: Option<ScreenAnswer>) -> Self {
        Self::new(message.to_vec(), [action.map(Answer::Screen), None])
    }

    pub(crate) fn button(&mut self, control: u32, packed: u32) {
        self.buttons[control as usize] = packed & 3;
    }

    /// Consume the request even on a programmatic close. An edit answer owns its NUL-terminated line
    /// until the posted callback has run, independently of the lifetime of the edit control.
    pub(crate) fn finish(mut self, pressed: Option<usize>, edit: impl FnOnce() -> Vec<u8>) -> Option<Answer> {
        match *self.buttons.get(pressed?)? {
            DLG_CALLBACK_FIRST => self.answers[0].take(),
            DLG_CALLBACK_SECOND => self.answers[1].take(),
            DLG_CALLBACK_EDIT_TEXT => match self.answers[0].take()? {
                Answer::Call(callback, _) => {
                    Some(Answer::Edit(callback, ee_base::plat_ui::font::c_terminated(&edit())))
                }
                _ => None,
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::dialog::*;

    extern "C" fn callback(_: *mut c_void) {}

    impl DialogHost for Request {
        fn call(&mut self, op: u32, a: u32, b: u32) -> u32 {
            if op == EE_SCREENS_DLG_BUTTON {
                self.button(a, b);
            }
            0
        }
    }

    fn request(data: &mut [u8; 2]) -> Request {
        Request::new(
            b"test".to_vec(),
            data.each_mut().map(|v| Some(Answer::Call(callback, AtomicPtr::new(core::ptr::from_mut(v).cast())))),
        )
    }

    #[test]
    fn only_acknowledgment_or_yes_delivers_the_screen_action() {
        use ScreenAnswer::*;
        for (kind, action) in [
            (EE_SCREENS_DIALOG_MESSAGE, NoCustomCampaigns),
            (EE_SCREENS_DIALOG_MESSAGE, CloseCampaign),
            (EE_SCREENS_DIALOG_QUESTION, RestoreDefaults),
        ] {
            for pressed in [None, Some(1), Some(2)] {
                let mut r = Request::screen(b"prompt", Some(action));
                show(&mut r, kind, 1, kind == EE_SCREENS_DIALOG_MESSAGE);
                let result = r.finish(pressed, || unreachable!());
                if pressed == Some(1) {
                    assert!(matches!(result, Some(Answer::Screen(a)) if a == action));
                } else {
                    assert!(result.is_none());
                }
            }
        }
    }

    #[test]
    fn dialog_answers_belong_to_their_own_request() {
        let mut a = [1, 2];
        let mut b = [3, 4];
        let mut one = request(&mut a);
        let mut two = request(&mut b);
        show(&mut one, EE_SCREENS_DIALOG_QUESTION, 1, false);
        show(&mut two, EE_SCREENS_DIALOG_YES_NO_CANCEL, 1, false);
        let Some(Answer::Call(_, data)) = two.finish(Some(2), || unreachable!()) else { panic!() };
        assert_eq!(data.into_inner(), core::ptr::from_mut(&mut b[1]).cast());
        let Some(Answer::Call(_, data)) = one.finish(Some(1), || unreachable!()) else { panic!() };
        assert_eq!(data.into_inner(), core::ptr::from_mut(&mut a[0]).cast());
        for (kind, pressed, fires) in [
            (EE_SCREENS_DIALOG_YES_NO_CANCEL, Some(3), false),
            (EE_SCREENS_DIALOG_QUESTION, None, false),
            (EE_SCREENS_DIALOG_CANCEL, Some(3), true),
            (EE_SCREENS_DIALOG_MESSAGE, Some(1), true),
        ] {
            let mut r = request(&mut a);
            show(&mut r, kind, 1, true);
            assert_eq!(r.finish(pressed, || unreachable!()).is_some(), fires);
        }
    }

    #[test]
    fn dialog_password_answer_owns_the_line_at_close() {
        let mut data = [0; 2];
        let mut request = request(&mut data);
        show(&mut request, EE_SCREENS_DIALOG_PASSWORD, 1, true);
        assert_eq!(request.message, b"test");
        let Some(Answer::Edit(handler, line)) = request.finish(Some(1), || b"typed".to_vec()) else { panic!() };
        assert!(std::ptr::fn_addr_eq(handler, callback as Callback));
        assert_eq!(line, b"typed\0");
    }

    #[test]
    fn overwrite_owns_each_save_until_rejected_or_delivered() {
        use crate::gamecpp::OwnedPtr;
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

        static MESSAGES: AtomicUsize = AtomicUsize::new(0);
        static ACTIONS: AtomicUsize = AtomicUsize::new(0);
        let message = || {
            PendingSave::Message(ee_net::net::server::OwnedMessage::new(7, |p| {
                assert_eq!(p, 7);
                MESSAGES.fetch_add(1, SeqCst);
            }))
        };
        let action = || {
            PendingSave::Action(OwnedPtr::new(9, |p| {
                assert_eq!(p, 9);
                ACTIONS.fetch_add(1, SeqCst);
            }))
        };
        let slot = SaveSlot::new();
        let ask = || {
            let mut r = Request::new(Vec::new(), [slot.take().map(Answer::Save), None]);
            assert!(slot.take().is_none());
            show(&mut r, EE_SCREENS_DIALOG_QUESTION, 1, false);
            r
        };
        slot.set(message());
        slot.set(action());
        assert_eq!(MESSAGES.load(SeqCst), 1);
        assert!(ask().finish(Some(2), || unreachable!()).is_none());
        assert_eq!(ACTIONS.load(SeqCst), 1);
        slot.set(message());
        assert!(ask().finish(None, || unreachable!()).is_none());
        assert_eq!(MESSAGES.load(SeqCst), 2);
        slot.set(action());
        drop(ask());
        assert_eq!(ACTIONS.load(SeqCst), 2);
        slot.set(message());
        let first = ask();
        slot.set(action());
        let second = ask();
        let Some(Answer::Save(PendingSave::Message(m))) = first.finish(Some(1), || unreachable!()) else { panic!() };
        let Some(Answer::Save(PendingSave::Action(a))) = second.finish(Some(1), || unreachable!()) else { panic!() };
        assert_eq!(a.0, 9);
        assert_eq!((MESSAGES.load(SeqCst), ACTIONS.load(SeqCst)), (2, 2));
        drop((m, a));
        assert_eq!((MESSAGES.load(SeqCst), ACTIONS.load(SeqCst)), (3, 3));
    }

    #[test]
    fn dialog_file_deletion_only_on_yes() {
        use crate::iced_ui::{nav::FileSource, nav::Nav, ScreenId, FORM_SAVE_GAME};
        let mut nav = Nav::default();
        nav.push(ScreenId::SaveGame, &[]);
        let model = nav.model_mut().unwrap();
        model.fill_files(
            4,
            vec![b"game".to_vec()],
            FileSource { directory: b"save/".to_vec(), extension: b".ees".to_vec() },
        );
        model.list_select(4, 0, false);
        for button in [None, Some(2), Some(1)] {
            let file = nav.delete_question(FORM_SAVE_GAME, 4).unwrap();
            let mut r = Request::new(Vec::new(), [Some(Answer::Delete(file)), None]);
            show(&mut r, EE_SCREENS_DIALOG_QUESTION, 1, false);
            match r.finish(button, || unreachable!()) {
                Some(Answer::Delete(target)) => {
                    assert_eq!(button, Some(1));
                    assert_eq!(target.path(), b"save/game.ees");
                    nav.file_deleted(target);
                }
                None => assert_ne!(button, Some(1)),
                _ => panic!(),
            }
        }
        assert_eq!(nav.model_mut().unwrap().list_count(4), 0);
    }

    #[test]
    fn only_confirmation_returns_the_pending_localization() {
        use crate::screens::editor_selt::Localization;
        let job = Localization::Import { file: b"camp.lcl".to_vec(), validate: false };
        for pressed in [None, Some(2), Some(1)] {
            let mut request = Request::new(Vec::new(), [Some(Answer::Localization(job.clone())), None]);
            show(&mut request, EE_SCREENS_DIALOG_QUESTION, 1, false);
            let answer = request.finish(pressed, || unreachable!());
            if pressed == Some(1) {
                assert!(matches!(answer,Some(Answer::Localization(result)) if result == job));
            } else {
                assert!(answer.is_none());
            }
        }
    }
}
