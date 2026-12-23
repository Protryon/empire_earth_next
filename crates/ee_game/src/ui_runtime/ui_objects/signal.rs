use super::FormKey;

/// UI notifications with scalar arguments only. The queue retains its original
/// message IDs and pointer-sized integer encoding.
#[derive(Clone, Copy)]
pub(crate) enum UiSignal {
    ThreadQuit,
    Quit,
    ShowEpochName,
    StartLoading { in_editor: bool },
    LoadPercent(u32),
    LoadingText(i32),
    QuickLoad(usize),
    Event(usize),
    EnterEditor { already_open: bool },
    CancelGame,
    PushForm(Option<FormKey>),
    RefreshGroup,
    Answer(usize),
    Capture { request: usize, plain: bool },
    ChangeRasterizer(i32, i32),
    GameCivilizationBuilder,
    Dialog(usize),
    HostMigrated,
    Restart,
    DisplayChanged,
    LoadErrorDismissed,
    LobbyPlayer(i32, i32),
    LobbyOptions,
    LobbyForm,
    TransferProgress(i32, i32),
    LagStatus { lag: u16, active: bool },
    PlayerLoadPercent { player: i32, percent: u32 },
    ScreenRequest,
    OpenForm(Option<FormKey>),
    CloseForm(Option<FormKey>),
    LoadSavedGame,
    CivilizationBuilder { source: usize, editor: bool },
    SelectTab { tab: u8, page: i32 },
    PauseInformation(bool),
    HideMessages,
    SaveAndTest,
    CloseEditor,
    TestScenario,
    QueueDone,
}

impl UiSignal {
    fn words(self) -> (u32, usize, usize) {
        match self {
            Self::ThreadQuit => (0x12, 0, 0),
            Self::Quit => (0x401, 0, 0),
            Self::ShowEpochName => (0x404, 0, 0),
            Self::StartLoading { in_editor } => (super::start_loading_message(in_editor), 0, 0),
            Self::LoadPercent(value) => (super::EE_SCREENS_UI_POST_LOAD_PERCENT, value as usize, 0),
            Self::LoadingText(id) => (0x40b, id as usize, 0),
            Self::QuickLoad(key) => (0x40c, key, 0),
            Self::Event(key) => (0x40e, key, 0),
            Self::EnterEditor { already_open } => (0x411, usize::from(already_open), 0),
            Self::CancelGame => (0x412, 0, 0),
            Self::PushForm(form) => (0x414, FormKey::word(form), 0),
            Self::RefreshGroup => (0x416, 0, 0),
            Self::Answer(key) => (0x417, 0, key),
            Self::Capture { request, plain } => (0x41b, request, usize::from(plain)),
            Self::ChangeRasterizer(a, b) => (0x41e, a as usize, b as usize),
            Self::GameCivilizationBuilder => (0x41f, 0, 0),
            Self::Dialog(key) => (0x422, key, 0),
            Self::HostMigrated => (0x426, 0, 0),
            Self::Restart => (0x428, 0, 0),
            Self::DisplayChanged => (0x429, 0, 0),
            Self::LoadErrorDismissed => (0x430, 0, 0),
            Self::LobbyPlayer(a, b) => (0x436, a as usize, b as usize),
            Self::LobbyOptions => (0x437, 0, 0),
            Self::LobbyForm => (0x438, 0, 0),
            Self::TransferProgress(a, b) => (0x439, a as usize, b as usize),
            Self::LagStatus { lag, active } => (0x442, usize::from(lag), usize::from(active)),
            Self::PlayerLoadPercent { player, percent } => (0x443, player as usize, percent as usize),
            Self::ScreenRequest => (crate::ui_runtime::ui_thread::EE_SCREENS_UI_MSG_SCREEN_REQUEST, 0, 0),
            Self::CloseForm(form) => (0x419, FormKey::word(form), 0),
            Self::LoadSavedGame => (0x408, 0, 0),
            Self::CivilizationBuilder { source, editor } => (0x420, source, usize::from(editor)),
            Self::OpenForm(form) => (0x40d, FormKey::word(form), 0),
            Self::SelectTab { tab, page } => (0x421, usize::from(tab), page as usize),
            Self::PauseInformation(paused) => (0x427, usize::from(paused), 0),
            Self::HideMessages => (0x432, 0, 0),
            Self::SaveAndTest => (0x40f, 0, 0),
            Self::CloseEditor => (0x410, 0, 0),
            Self::TestScenario => (0x415, 0, 0),
            Self::QueueDone => (0x431, 0, 0),
        }
    }

    /// Retain a single recipient when a signal refers to a queued object.
    /// The thread quit marker bypasses the ordinary message ID queue.
    pub(crate) fn post_to(self, owner: &super::EeScreensUserInterfaceFields) {
        if let Some(thread) = &owner.mThread {
            let (message, first, second) = self.words();
            thread.post(message, first, second, !matches!(self, Self::ThreadQuit));
        }
    }

    pub(crate) fn post(self) {
        if let Some(owner) = super::ui() {
            self.post_to(&owner);
        }
    }
}

#[test]
fn scalar_ui_signals_preserve_message_ids_and_parameter_width() {
    use UiSignal::*;
    for (signal, message) in [
        (ThreadQuit, 0x12),
        (Quit, 0x401),
        (ShowEpochName, 0x404),
        (StartLoading { in_editor: false }, 0x407),
        (StartLoading { in_editor: true }, 0x413),
        (CancelGame, 0x412),
        (RefreshGroup, 0x416),
        (GameCivilizationBuilder, 0x41f),
        (HostMigrated, 0x426),
        (Restart, 0x428),
        (DisplayChanged, 0x429),
        (LoadErrorDismissed, 0x430),
        (LobbyOptions, 0x437),
        (LobbyForm, 0x438),
        (ScreenRequest, 0x450),
        (QueueDone, 0x431),
    ] {
        assert_eq!(signal.words(), (message, 0, 0));
    }
    assert_eq!(LoadPercent(100).words(), (0x40a, 100, 0));
    assert_eq!(LoadingText(-1).words(), (0x40b, usize::MAX, 0));
    assert_eq!(QuickLoad(7).words(), (0x40c, 7, 0));
    assert_eq!(Event(7).words(), (0x40e, 7, 0));
    assert_eq!(EnterEditor { already_open: true }.words(), (0x411, 1, 0));
    assert_eq!(PushForm(FormKey::from_word(7)).words(), (0x414, 7, 0));
    assert_eq!(Answer(7).words(), (0x417, 0, 7));
    assert_eq!(Capture { request: 7, plain: true }.words(), (0x41b, 7, 1));
    assert_eq!(ChangeRasterizer(-1, 3).words(), (0x41e, usize::MAX, 3));
    assert_eq!(Dialog(7).words(), (0x422, 7, 0));
    assert_eq!(LobbyPlayer(4, -1).words(), (0x436, 4, usize::MAX));
    assert_eq!(TransferProgress(-1, 55).words(), (0x439, usize::MAX, 55));
    assert_eq!(LagStatus { lag: 900, active: true }.words(), (0x442, 900, 1));
    assert_eq!(PlayerLoadPercent { player: -1, percent: 100 }.words(), (0x443, usize::MAX, 100));
    assert_eq!(CloseForm(None).words(), (0x419, 0, 0));
    assert_eq!(LoadSavedGame.words(), (0x408, 0, 0));
    assert_eq!(CivilizationBuilder { source: 1, editor: false }.words(), (0x420, 1, 0));
    assert_eq!(CivilizationBuilder { source: 7, editor: true }.words(), (0x420, 7, 1));
    assert_eq!(OpenForm(FormKey::from_word(7)).words(), (0x40d, 7, 0));
    assert_eq!(SelectTab { tab: 3, page: -1 }.words(), (0x421, 3, usize::MAX));
    assert_eq!(PauseInformation(true).words(), (0x427, 1, 0));
    assert_eq!(PauseInformation(false).words(), (0x427, 0, 0));
    for (signal, message) in [(HideMessages, 0x432), (SaveAndTest, 0x40f), (CloseEditor, 0x410), (TestScenario, 0x415)]
    {
        assert_eq!(signal.words(), (message, 0, 0));
    }
}

#[test]
fn queued_signals_stay_with_the_selected_ui_in_order() {
    let scheduler = ee_base::ts::Scheduler::new();
    let first = scheduler.register_current();
    let second = scheduler.register_current();
    let original =
        super::construct(crate::sim_world::cell(), Some(first.clone()), 0, Default::default(), Default::default());
    let replacement =
        super::construct(crate::sim_world::cell(), Some(second.clone()), 0, Default::default(), Default::default());
    UiSignal::SelectTab { tab: 2, page: -1 }.post_to(&original);
    UiSignal::Answer(8).post_to(&replacement);
    UiSignal::ThreadQuit.post_to(&original);

    let tab = first.receive(&scheduler).unwrap();
    assert_eq!((tab.message, tab.first, tab.second), (0x421, 2, usize::MAX));
    assert_eq!(first.receive(&scheduler).unwrap().message, 0x12);
    let answer = second.receive(&scheduler).unwrap();
    assert_eq!((answer.message, answer.first, answer.second), (0x417, 0, 8));
    assert!(first.receive(&scheduler).is_err());
    assert!(second.receive(&scheduler).is_err());
}
