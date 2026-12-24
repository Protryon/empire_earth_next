//! The request lives with one dialog. Only the chosen answer crosses the UI thread's close queue.

use super::Reply;
use crate::civilization::civ_whole::CivQuestion;
use crate::editor::scenario_editor::ScenarioEvent;
use crate::iced_ui::nav::DeleteFile;
use crate::lobby::lobby_form::LobbyPlayer;
use crate::menu::campaign_editor::CampaignEditorEvent;
use crate::menu::main_game_options::OptionsEvent;

/// A pending save owns its initial reference. Messages and editor actions have
/// distinct owners, each responsible for releasing its own payload.
pub(crate) enum PendingSave {
    Message(ee_net::net::server::OwnedMessage),
    Action(crate::gamecpp::game_actions_cpp_host::GameAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScreenAnswer {
    NoCustomCampaigns,
    CloseCampaign,
    RestoreDefaults,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Question {
    Options(OptionsEvent),
    Campaign(CampaignEditorEvent),
    Scenario(ScenarioEvent),
    Civilization(CivQuestion),
}

pub(crate) enum Answer {
    RestartClient(&'static crate::sim_world::WorldCell),
    Screen(ScreenAnswer),
    Save(PendingSave),
    Localization(crate::editor::editor_selt::Localization),
    Question(Question),
    Boot { player: LobbyPlayer, accepted: bool },
    // Plain message handlers receive an empty slice. Edit answers own their line through delivery.
    Handler(fn(&[u8]), Vec<u8>),
    Delete(DeleteFile),
}

enum Choices {
    Buttons([Option<Answer>; 2]),
    Boot(LobbyPlayer),
}

pub(crate) struct Request {
    pub(crate) message: Vec<u8>,
    choices: Choices,
}

impl Request {
    pub(crate) fn new(message: Vec<u8>, answers: [Option<Answer>; 2]) -> Self {
        Self { message, choices: Choices::Buttons(answers) }
    }

    pub(crate) fn boot(message: &[u8], player: LobbyPlayer) -> Self {
        Self { message: message.to_vec(), choices: Choices::Boot(player) }
    }

    pub(crate) fn screen(message: &[u8], action: Option<ScreenAnswer>) -> Self {
        Self::new(message.to_vec(), [action.map(Answer::Screen), None])
    }

    /// The answer `reply` asks for; [`Reply::None`] (also a programmatic close) drops the request. An edit answer
    /// owns its NUL-terminated line until the posted callback has run, independently of the lifetime of the edit
    /// control.
    pub(crate) fn finish(self, reply: Reply, edit: impl FnOnce() -> Vec<u8>) -> Option<Answer> {
        match (self.choices, reply) {
            (_, Reply::None) => None,
            (Choices::Boot(player), Reply::First) => Some(Answer::Boot { player, accepted: true }),
            (Choices::Boot(player), Reply::Second) => Some(Answer::Boot { player, accepted: false }),
            (Choices::Buttons([yes, _]), Reply::First) => yes,
            (Choices::Buttons([_, no]), Reply::Second) => no,
            (Choices::Buttons([Some(Answer::Handler(handler, _)), _]), Reply::EditText) => {
                Some(Answer::Handler(handler, ee_base::plat_ui::font::c_terminated(&edit())))
            }
            (_, Reply::EditText) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iced_ui::modal_dialog::{CTL_CANCEL, CTL_NO, CTL_OK};
    use crate::menu::dialog::Display;

    fn callback(_: &[u8]) {}

    fn request(data: [CampaignEditorEvent; 2]) -> Request {
        Request::new(b"test".to_vec(), data.map(|event| Some(Answer::Question(Question::Campaign(event)))))
    }

    #[test]
    fn stacked_boot_questions_keep_their_own_player_even_when_closed_out_of_order() {
        let prompt = |slot, name: &[u8]| {
            let mut p = LobbyPlayer::default();
            p.r.slot = slot;
            p.name = name.to_vec();
            Request::boot(b"Boot?", p)
        };
        let first = prompt(3, b"Alice");
        let second = prompt(7, b"Bob");
        assert!(prompt(1, b"cancel").finish(Display::Question.reply(None), || unreachable!()).is_none());
        let Some(Answer::Boot { player, accepted: false }) =
            second.finish(Display::Question.reply(Some(CTL_NO)), || unreachable!())
        else {
            panic!()
        };
        assert_eq!((player.r.slot, player.name), (7, b"Bob".to_vec()));
        let Some(Answer::Boot { player, accepted: true }) =
            first.finish(Display::Question.reply(Some(CTL_OK)), || unreachable!())
        else {
            panic!()
        };
        assert_eq!((player.r.slot, player.name), (3, b"Alice".to_vec()));
    }

    #[test]
    fn civilization_question_retains_the_specific_dialog_only_on_yes() {
        use crate::civilization::civ_builder_model::FileDialog;
        let question = Question::Civilization(CivQuestion::Delete(FileDialog::Load));
        for pressed in [Some(CTL_OK), Some(CTL_NO), None] {
            let r = Request::new(b"Delete?".to_vec(), [Some(Answer::Question(question.clone())), None]);
            let answer = r.finish(Display::Question.reply(pressed), || unreachable!());
            if pressed == Some(CTL_OK) {
                assert!(matches!(answer,Some(Answer::Question(q)) if q==question));
            } else {
                assert!(answer.is_none());
            }
        }
    }

    #[test]
    fn only_acknowledgment_or_yes_delivers_the_screen_action() {
        use ScreenAnswer::*;
        for (display, action) in [
            (Display::Message { show_ok: true }, NoCustomCampaigns),
            (Display::Message { show_ok: true }, CloseCampaign),
            (Display::Question, RestoreDefaults),
        ] {
            for pressed in [None, Some(CTL_OK), Some(CTL_NO)] {
                let r = Request::screen(b"prompt", Some(action));
                let result = r.finish(display.reply(pressed), || unreachable!());
                if pressed == Some(CTL_OK) {
                    assert!(matches!(result, Some(Answer::Screen(a)) if a == action));
                } else {
                    assert!(result.is_none());
                }
            }
        }
    }

    #[test]
    fn dialog_answers_belong_to_their_own_request() {
        let one = request([CampaignEditorEvent::SaveBeforeNew, CampaignEditorEvent::DiscardBeforeNew]);
        let two = request([CampaignEditorEvent::SaveBeforeMain, CampaignEditorEvent::DiscardBeforeMain]);
        assert!(matches!(
            two.finish(Display::YesNoCancel.reply(Some(CTL_NO)), || unreachable!()),
            Some(Answer::Question(Question::Campaign(CampaignEditorEvent::DiscardBeforeMain)))
        ));
        assert!(matches!(
            one.finish(Display::Question.reply(Some(CTL_OK)), || unreachable!()),
            Some(Answer::Question(Question::Campaign(CampaignEditorEvent::SaveBeforeNew)))
        ));
        for (display, pressed, fires) in [
            (Display::YesNoCancel, Some(CTL_CANCEL), false),
            (Display::Question, None, false),
            (Display::Cancel, Some(CTL_CANCEL), true),
            (Display::Message { show_ok: true }, Some(CTL_OK), true),
        ] {
            assert_eq!(
                request([CampaignEditorEvent::SaveBeforeNew, CampaignEditorEvent::DiscardBeforeNew])
                    .finish(display.reply(pressed), || unreachable!())
                    .is_some(),
                fires
            );
        }
    }

    #[test]
    fn dialog_password_answer_owns_the_line_at_close() {
        let request = Request::new(b"test".to_vec(), [Some(Answer::Handler(callback, Vec::new())), None]);
        assert_eq!(request.message, b"test");
        let reply = Display::Prompt { masked: true }.reply(Some(CTL_OK));
        let Some(Answer::Handler(handler, line)) = request.finish(reply, || b"typed".to_vec()) else { panic!() };
        assert!(std::ptr::fn_addr_eq(handler, callback as fn(&[u8])));
        assert_eq!(line, b"typed\0");
    }

    #[test]
    fn overwrite_owns_each_save_until_rejected_or_delivered() {
        use crate::editor::editor_actions::{PaintRef, SePaintKind};
        use crate::gamecpp::game_actions_cpp_host::GameAction;
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

        static MESSAGES: AtomicUsize = AtomicUsize::new(0);
        let message = || {
            PendingSave::Message(ee_net::net::server::OwnedMessage::new(7, |p| {
                assert_eq!(p, 7);
                MESSAGES.fetch_add(1, SeqCst);
            }))
        };
        let action = || {
            // held by the action, so it shows when the action is gone
            let paint = PaintRef::new(SePaintKind::Bulldozer);
            let action = GameAction::paint(&paint);
            (paint, PendingSave::Action(action))
        };
        let ask = |save| Request::new(Vec::new(), [Some(Answer::Save(save)), None]);
        let [yes, no] = [CTL_OK, CTL_NO].map(|button| Display::Question.reply(Some(button)));
        drop(message());
        let (rejected, pending) = action();
        assert_eq!(MESSAGES.load(SeqCst), 1);
        assert!(ask(pending).finish(no, || unreachable!()).is_none());
        assert_eq!(rejected.holders(), 1);
        assert!(ask(message()).finish(Display::Question.reply(None), || unreachable!()).is_none());
        assert_eq!(MESSAGES.load(SeqCst), 2);
        let (dismissed, pending) = action();
        drop(ask(pending));
        assert_eq!(dismissed.holders(), 1);
        let first = ask(message());
        let (accepted, pending) = action();
        let second = ask(pending);
        let Some(Answer::Save(PendingSave::Message(m))) = first.finish(yes, || unreachable!()) else { panic!() };
        let Some(Answer::Save(PendingSave::Action(a))) = second.finish(yes, || unreachable!()) else { panic!() };
        assert_eq!(a.mPaint.as_ref(), Some(&accepted));
        assert_eq!(MESSAGES.load(SeqCst), 2);
        assert_eq!(accepted.holders(), 2);
        drop((m, a));
        assert_eq!(MESSAGES.load(SeqCst), 3);
        assert_eq!(accepted.holders(), 1);
    }

    #[test]
    fn dialog_file_deletion_only_on_yes() {
        use crate::iced_ui::{nav::FileSource, nav::Nav, ScreenId};
        let mut nav = Nav::default();
        nav.push(ScreenId::SaveGame, &[]);
        let model = nav.model_mut().unwrap();
        model.fill_files(
            4,
            vec![b"game".to_vec()],
            FileSource { directory: b"save/".to_vec(), extension: b".ees".to_vec() },
        );
        model.list_select(4, 0, false);
        for button in [None, Some(CTL_NO), Some(CTL_OK)] {
            let file = nav.delete_question(crate::iced_ui::ScreenId::SaveGame, 4).unwrap();
            let r = Request::new(Vec::new(), [Some(Answer::Delete(file)), None]);
            match r.finish(Display::Question.reply(button), || unreachable!()) {
                Some(Answer::Delete(target)) => {
                    assert_eq!(button, Some(CTL_OK));
                    assert_eq!(target.path(), b"save/game.ees");
                    nav.file_deleted(target);
                }
                None => assert_ne!(button, Some(CTL_OK)),
                _ => panic!(),
            }
        }
        assert_eq!(nav.model_mut().unwrap().list_count(4), 0);
    }

    #[test]
    fn only_confirmation_returns_the_pending_localization() {
        use crate::editor::editor_selt::Localization;
        let job = Localization::Import { file: b"camp.lcl".to_vec(), validate: false };
        for pressed in [None, Some(CTL_NO), Some(CTL_OK)] {
            let request = Request::new(Vec::new(), [Some(Answer::Localization(job.clone())), None]);
            let answer = request.finish(Display::Question.reply(pressed), || unreachable!());
            if pressed == Some(CTL_OK) {
                assert!(matches!(answer,Some(Answer::Localization(result)) if result == job));
            } else {
                assert!(answer.is_none());
            }
        }
    }
}
