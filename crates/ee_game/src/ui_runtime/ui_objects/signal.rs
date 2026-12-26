use super::{EeScreensUserInterfaceFields, FormKey, QueuedDialog};
use crate::input::mouse_modes::MouseMode;
use crate::menu::chat_log::ChatLogEntry;
use crate::menu::dialog::request::Answer;
use crate::ui_runtime::game_event::UiEvent;
use crate::ui_runtime::ui_game::BuilderRequest;
use crate::ui_runtime::ui_thread::LobbyUpdate;
use ee_base::fs::spec::TempSpec;

/// What the UI thread is asked to do, with what it needs for it. A signal that is never handled drops with its UI.
pub(crate) enum UiSignal {
    Quit,
    /// The window is closed in a game with other people: they are told before the program ends.
    QuitAfterGoodbye,
    ShowEpochName,
    /// The game set up in the lobby is loaded behind the loading screen.
    StartLoading,
    /// The scenario of the open editor is loaded.
    LoadFromEditor,
    LoadSavedGame(TempSpec),
    LoadPercent(u32),
    LoadingText(u32),
    /// The editor's quick save is ready to load. The save is held until then.
    QuickLoad,
    Event(UiEvent),
    EnterEditor {
        already_open: bool,
    },
    CloseEditor,
    SaveAndTest,
    TestScenario,
    CancelGame,
    Restart,
    OpenForm(Option<FormKey>),
    PushForm(Option<FormKey>),
    /// The map is loaded: the HUD, or the editor, takes the loading screen's place.
    ShowMainScreen {
        game: bool,
    },
    /// The simulation set the HUD's mode, and the cursor locked or free.
    HudMode {
        mode: MouseMode,
        cursor_locked: Option<bool>,
    },
    /// The letterbox is gone, or covers the screen: the HUD's backgrounds shown or hidden.
    HudBackgrounds(bool),
    /// A world is loaded over the editor's: its selected units are gone.
    EditorSelectionGone,
    /// The player's own hot key chose another selection: its commands are shown.
    SelectionRecalled,
    /// The local player's dock, for its hot key (`None`: no dock on this map).
    DockShortcut(Option<ee_sim::ids::ClassId>),
    /// Close the top form, or every form over this one.
    CloseForm(Option<FormKey>),
    /// `SwitchToForm` or `OpenForm` of a model-backed screen (`iced_ui::nav`): it has no form to name, so the request
    /// waits on the screen stack's own queue.
    ScreenRequest,
    /// The chosen answer of a message box that has closed.
    Answer(Answer),
    Chat(ChatLogEntry),
    /// A scenario's dialog; the physics are told by its key when it is over.
    Dialog {
        key: usize,
        dialog: QueuedDialog,
    },
    Capture {
        /// The whole map's width in pixels; -1 for the view as it is.
        width: i32,
        plain: bool,
    },
    ChangeRasterizer,
    DisplayChanged,
    LoadErrorDismissed,
    HostMigrated,
    Lobby(LobbyUpdate),
    LagStatus {
        lag: u16,
        active: bool,
    },
    PlayerLoadPercent {
        player: u32,
        percent: u32,
    },
    CivilizationBuilder(BuilderRequest),
    SelectTab {
        tab: u8,
        page: i32,
    },
    PauseInformation(bool),
    HideMessages,
    RefreshGroup,
    SavedGroup(i64),
    IconBar,
    /// Answer the poster, which waits until the queue was handled up to here.
    QueueDone(std::sync::mpsc::Sender<()>),
}

impl UiSignal {
    /// To one UI, for a signal that belongs to it.
    pub(crate) fn post_to(self, ui: &EeScreensUserInterfaceFields) {
        ui.posts.post(self);
    }

    pub(crate) fn post(self) {
        if let Some(ui) = super::ui() {
            self.post_to(ui);
        }
    }
}

#[test]
fn queued_signals_stay_with_the_selected_ui_in_order() {
    let original = super::construct(crate::sim_world::cell(), 0, Default::default(), Default::default());
    let replacement = super::construct(crate::sim_world::cell(), 0, Default::default(), Default::default());
    UiSignal::SelectTab { tab: 2, page: -1 }.post_to(&original);
    UiSignal::LoadPercent(8).post_to(&replacement);
    UiSignal::Quit.post_to(&original);

    assert!(matches!(original.posts.next(), Some(UiSignal::SelectTab { tab: 2, page: -1 })));
    assert!(matches!(original.posts.next(), Some(UiSignal::Quit)));
    assert!(matches!(replacement.posts.next(), Some(UiSignal::LoadPercent(8))));
    assert!(original.posts.next().is_none() && replacement.posts.next().is_none());
}
