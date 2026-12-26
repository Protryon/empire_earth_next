//! The lobby's shell: the window the multiplayer lobby's iced screens draw in, from the main menu's Multiplayer to
//! the main menu again (docs/progress/lan-on-lobby-protocol-plan.md L6).
//!
//! - Open and shown: the lobby takes the game's window (the game's input suspended, the pointer moved between the
//!   back buffer's pixels and the window's) and the game's pump drives it ([`driving`]) until it is left or a game
//!   is launched from it.
//! - The page: the Internet page (its login and rooms, `protocol_live`) or the LAN page (`lan_protocol_live`) with
//!   its tabs; the Options and Help tabs are the shell's ([`super::prefs`], [`super::help`]).
//! - Its own dialogs, over either page: the LAN name and port, a message (a game dissolved while it was played).
//! - A run ends at the end of a pump ([`dispatch`]): left (the lobby closes), or launched (a hosted game's start
//!   posted, the lobby hidden until the game returns: [`return_from_game`]).
//!
//! The shell's state belongs to the UI thread. Graphics and fixtures can read the current window state.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};

use super::types::{HelpAction, HelpBrowserState, LanTab, LobbyOptionFlag};
use super::{help, prefs};

/// The lobby stays open while a launched game owns the window. Only the UI thread
/// publishes transitions. Its readers never need to borrow the UI thread's shell.
#[derive(Clone, Copy)]
enum Visibility {
    Closed,
    Hidden,
    Shown,
}

struct AtomicVisibility(AtomicU8);

impl AtomicVisibility {
    const fn closed() -> Self {
        Self(AtomicU8::new(Visibility::Closed as u8))
    }

    fn is(&self, state: Visibility) -> bool {
        self.0.load(Ordering::Acquire) == state as u8
    }

    fn publish(&self, state: Visibility) {
        self.0.store(state as u8, Ordering::Release);
    }

    /// Claim the shell before resetting it. A second open leaves a visible lobby visible.
    fn open(&self) -> bool {
        self.0
            .compare_exchange(Visibility::Closed as u8, Visibility::Hidden as u8, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

static WINDOW: AtomicVisibility = AtomicVisibility::closed();

/// The lobby's page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The Internet page: its login, then its rooms.
    #[default]
    Internet,
    /// The LAN page and its tabs.
    Lan,
}

/// The shell's dialogs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// A message with an OK.
    Message { title: String, details: String },
    /// The LAN name to add (Options -> Add).
    LanName,
    /// The LAN broadcast port (Options -> Change).
    LanPort,
}

impl Dialog {
    /// Its name on the fixture's `lobbyview` line.
    pub fn name(&self) -> &'static str {
        match self {
            Dialog::Message { .. } => "message_box",
            Dialog::LanName => "lan_name",
            Dialog::LanPort => "lan_port",
        }
    }
}

/// How a run of the lobby ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Back to the main menu.
    Leave,
    /// Into a game launched from the lobby (the host's start posted first).
    Launched { hosted: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Run {
    /// Not driven (closed, or a game is played).
    Stopped,
    Running,
    /// Ends at the end of this pump.
    Ending(End),
}

/// A joining player's start of loading may arrive before its own launch has hidden the lobby. It waits then until the
/// lobby is hidden, so the game form does not open under the lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, allow(dead_code))]
pub(crate) enum JoinLoad {
    Idle,
    Connecting,
    Pending,
}

impl JoinLoad {
    fn defer(&mut self) -> bool {
        if *self == Self::Idle {
            return false;
        }
        *self = Self::Pending;
        true
    }

    fn finish(&mut self) -> bool {
        std::mem::replace(self, Self::Idle) == Self::Pending
    }
}

/// This player's game room, the page's Game tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Room {
    /// The LAN page's tab the game was entered from.
    entered_from: LanTab,
    /// The Game tab is selected. Otherwise another tab is, and the room stays open behind it.
    shown: bool,
}

struct Shell {
    page: Page,
    /// The LAN page's tab (never `Game`).
    tab: LanTab,
    /// The game room, while this player is in one.
    room: Option<Room>,
    /// The Help tab's page, read once a visit.
    help: Option<String>,
    dialogs: Vec<Dialog>,
    run: Run,
    /// A launched game returns to the lobby when its form closes ([`take_game_return`]).
    return_after_game: bool,
    /// The game ended while it was played (the host left): said when the lobby shows again.
    game_done: bool,
    /// The back buffer's size when the lobby was last shown over it.
    back_buffer: [i32; 2],
    join_load: JoinLoad,
}

impl Shell {
    const fn new() -> Self {
        Shell {
            page: Page::Internet,
            tab: LanTab::Lan,
            room: None,
            help: None,
            dialogs: Vec::new(),
            run: Run::Stopped,
            return_after_game: false,
            game_done: false,
            back_buffer: [0; 2],
            join_load: JoinLoad::Idle,
        }
    }

    /// As it is before the lobby opens.
    #[cfg(not(test))]
    fn reset(&mut self) {
        *self = Shell { back_buffer: self.back_buffer, ..Shell::new() };
    }

    fn driving(&self) -> bool {
        self.run != Run::Stopped
    }

    /// A game entered selects the Game tab. A game left goes back to the tab it was entered from, unless the player
    /// has another tab open.
    fn watch_room(&mut self, in_room: bool) {
        match (in_room, self.room) {
            (true, None) => self.room = Some(Room { entered_from: self.tab, shown: true }),
            (false, Some(room)) => {
                if room.shown {
                    self.tab = room.entered_from;
                }
                self.room = None;
            }
            _ => {}
        }
    }

    fn show_room(&mut self, shown: bool) {
        if let Some(room) = &mut self.room {
            room.shown = shown;
        }
    }

    fn select_tab(&mut self, tab: LanTab) {
        if tab != LanTab::Game {
            self.tab = tab;
        }
        self.show_room(tab == LanTab::Game);
    }

    /// Another tab than the game room's is open over the room.
    fn browsing(&self) -> bool {
        self.room.is_some_and(|room| !room.shown)
    }

    /// Pops the top dialog when `matches` takes it.
    fn answer(&mut self, matches: impl FnOnce(&Dialog) -> bool) -> bool {
        if !self.dialogs.last().is_some_and(matches) {
            return false;
        }
        self.dialogs.pop();
        true
    }

    /// Asks a driven run to end. False when none is driven or its end is already asked for.
    fn end_run(&mut self, end: End) -> bool {
        if self.run != Run::Running {
            return false;
        }
        self.run = Run::Ending(end);
        true
    }

    /// The run's end (at the end of a pump), if one was asked for.
    fn take_end(&mut self) -> Option<End> {
        let Run::Ending(end) = self.run else { return None };
        self.run = Run::Stopped;
        // the dialogs do not outlive the run
        self.dialogs.clear();
        if let End::Launched { .. } = end {
            self.return_after_game = true;
            self.game_done = false;
        }
        Some(end)
    }

    fn take_game_return(&mut self) -> bool {
        std::mem::take(&mut self.return_after_game)
    }
}

/// The shell, for one use of it. `f` must not come back here.
fn with<R>(f: impl FnOnce(&mut Shell) -> R) -> R {
    thread_local! {
        static SHELL: RefCell<Shell> = const { RefCell::new(Shell::new()) };
    }
    crate::ui_runtime::ui_objects::check_ui_thread("the lobby's shell");
    SHELL.with_borrow_mut(f)
}

#[cfg(not(test))]
pub(crate) fn set_join_load(state: JoinLoad) {
    with(|shell| shell.join_load = state);
}

/// The start of loading is there: true when it waits for the lobby to hide (a client still connecting).
#[cfg(not(test))]
pub(crate) fn defer_join_loading() -> bool {
    with(|shell| shell.join_load.defer())
}

/// The lobby is open (from the main menu's Multiplayer until it is left, a launched game included).
pub fn is_open() -> bool {
    !WINDOW.is(Visibility::Closed)
}

/// The lobby has the game's window.
pub fn is_shown() -> bool {
    WINDOW.is(Visibility::Shown)
}

/// The game's pump drives the lobby (it is open and no game is played).
pub fn driving() -> bool {
    with(|s| s.driving())
}

pub fn page() -> Page {
    with(|s| s.page)
}

/// The lobby shows its Internet page.
pub fn on_internet_page() -> bool {
    is_open() && page() == Page::Internet
}

/// The lobby shows its LAN page.
pub fn on_lan_page() -> bool {
    is_open() && page() == Page::Lan
}

/// The LAN page's tab.
pub fn lan_tab() -> LanTab {
    with(|s| s.tab)
}

/// Shows the Internet page.
pub fn show_internet() {
    if is_open() {
        with(|s| s.page = Page::Internet);
    }
}

/// Shows the LAN page on `tab`.
pub fn show_lan(tab: LanTab) {
    if is_open() {
        with(|s| {
            if s.page != Page::Lan {
                s.page = Page::Lan;
                s.help = None;
            }
        });
        set_lan_tab(tab);
    }
}

/// Selects a tab of the LAN page (`Game`: the staging room, while this player is in one).
pub fn set_lan_tab(tab: LanTab) {
    with(|s| s.select_tab(tab));
}

/// Once a pump: whether this player is in a game's staging room on the page.
#[cfg(not(test))]
pub(crate) fn watch_room(in_room: bool) {
    with(|s| s.watch_room(in_room));
}

/// Another tab is open over the staging room.
#[cfg(not(test))]
pub(crate) fn browsing() -> bool {
    with(|s| s.browsing())
}

/// Opens a tab over the staging room.
#[cfg(not(test))]
pub(crate) fn browse(page: super::types::StagingBrowser) {
    use super::types::StagingBrowser;
    match page {
        StagingBrowser::Lan(tab) => set_lan_tab(tab),
        StagingBrowser::Internet => with(|s| s.show_room(false)),
    }
}

/// Back to the staging room from another tab.
#[cfg(not(test))]
pub(crate) fn return_to_room() {
    with(|s| s.show_room(true));
}

/// The game screen type the fixture reports: the LAN tab 1, Direct Connect 3, else 0.
pub fn screen_type() -> i32 {
    if !on_lan_page() {
        return 0;
    }
    match lan_tab() {
        LanTab::Lan => 1,
        LanTab::DirectConnect => 3,
        _ => 0,
    }
}

// ---- the dialogs

/// The top dialog (none while the lobby is closed).
pub fn dialog() -> Option<Dialog> {
    if !is_open() {
        return None;
    }
    with(|s| s.dialogs.last().cloned())
}

pub fn has_dialog() -> bool {
    dialog().is_some()
}

fn ask(dialog: Dialog) {
    if is_open() {
        with(|s| s.dialogs.push(dialog));
    }
}

/// Closes the top dialog (its Cancel or OK).
pub fn end_dialog() {
    with(|s| s.dialogs.pop());
}

pub fn ask_lan_name() {
    ask(Dialog::LanName);
}

pub fn ask_lan_port() {
    ask(Dialog::LanPort);
}

/// The LAN name dialog's OK: the name chosen. False when that dialog is not open.
pub fn submit_lan_name(name: &str) -> bool {
    let answered = with(|s| s.answer(|d| *d == Dialog::LanName));
    if answered {
        prefs::set_lan_name(name);
    }
    answered
}

/// The LAN port dialog's OK. False when that dialog is not open.
pub fn submit_lan_port(port: u16) -> bool {
    let answered = with(|s| s.answer(|d| *d == Dialog::LanPort));
    if answered {
        prefs::set_lan_port(port);
    }
    answered
}

/// The LAN port dialog's ports: the broadcast port it edits and the game's port it must differ from.
#[cfg(not(target_arch = "wasm32"))]
pub fn lan_port_dialog_ports() -> (u16, u16) {
    (prefs::lan_port(), prefs::game_port())
}

// ---- the Options and Help tabs

/// An Options tab switch: saved, the lobby music started or stopped at once.
pub fn set_option_flag(flag: LobbyOptionFlag, value: bool) {
    prefs::set_flag(flag, value);
    if flag == LobbyOptionFlag::LobbyMusic && is_shown() {
        #[cfg(not(test))]
        game::lobby_music(value);
    }
}

/// The Help tab: its home page, read once a visit.
pub fn help_state() -> HelpBrowserState {
    with(|s| {
        if s.page != Page::Lan || s.tab != LanTab::Help {
            return HelpBrowserState::default();
        }
        HelpBrowserState { text: s.help.get_or_insert_with(help::home_page).clone(), ..Default::default() }
    })
}

/// The Help tab's viewer has one page: Home and Refresh read it again.
pub fn help_action(action: HelpAction) {
    if matches!(action, HelpAction::Home | HelpAction::Refresh) {
        with(|s| s.help = None);
    }
}

// ---- the run

/// Leaves the lobby for the main menu (at the end of this pump).
pub fn exit() {
    with(|s| s.end_run(End::Leave));
}

/// Ends the run into a game the lobby launched (its network session made, its players connected): at the end of
/// this pump the host's start is posted and the lobby hidden until the game returns. False when no run is driven.
pub fn launch_external(hosted: bool) -> bool {
    with(|s| s.end_run(End::Launched { hosted }))
}

/// Convert a system cursor in client pixels to the scene's back-buffer coordinates.
/// Minimized windows and surfaces being resized can have no usable extent.
pub(crate) fn lobby_pointer(
    [x, y]: [i32; 2],
    [cw, ch]: [i32; 2],
    [w, h]: [i32; 2],
) -> Option<ee_base::math::types::Ge2DPoint> {
    if cw <= 0 || ch <= 0 || w <= 0 || h <= 0 {
        return None;
    }
    Some(ee_base::math::types::Ge2DPoint { x: x as f32 * w as f32 / cw as f32, y: y as f32 * h as f32 / ch as f32 })
}

/// Input before the screens see it: the window's close leaves the lobby, unless this player is in a game's room. That is
/// left first (`UiSignal::QuitAfterGoodbye`), and the lobby is closed when the program ends.
pub fn observe_input(event: &ee_base::plat_ui::event::Event) {
    use ee_base::plat_ui::event::Event;
    match event {
        Event::Close if crate::iced_ui::in_lobby_game() => {}
        Event::Close => exit(),
        // port: the screens hit-test where the game's pointer is, which the lobby's suspended game input leaves
        // where the lobby opened: it follows the system pointer while the lobby is shown
        #[cfg(not(test))]
        Event::MouseMove { x, y, .. }
        | Event::MouseDown(ee_base::plat_ui::event::MouseButtonEvent { x, y, .. })
        | Event::MouseUp(ee_base::plat_ui::event::MouseButtonEvent { x, y, .. }) => game::pointer_moved(*x, *y),
        _ => {}
    }
}

/// The game's form closed: true once after a launched game (the lobby comes back).
pub fn take_game_return() -> bool {
    with(Shell::take_game_return)
}

/// `EESetQuitFlag`: the game ended while the lobby was hidden (said when it shows again).
pub fn set_quit_flag() {
    if !is_shown() {
        with(|s| s.game_done = true);
    }
}

#[cfg(not(test))]
pub use game::{dispatch, open, post_return_from_game, return_from_game, run_transition, shutdown};

/// The shell on the game: the window, its input and pointer, the music, the transitions.
#[cfg(not(test))]
mod game {
    use super::{is_open, is_shown, prefs, with, Dialog, End, Run, Shell, Visibility, WINDOW};
    use crate::commands::queue::LobbyTransition;
    use crate::rts::mouse::{GameMouse, PointerShape};
    use ee_base::input::system as input;
    use ee_base::plat_winit::{self as plat, GameWindow};

    fn music_volume(volume: f32) {
        if let Some(manager) = ee_audio::sound::managerobj::current() {
            ee_audio::sound::menu_music::set_volume(manager, volume);
        }
    }

    fn menu_volume() -> f32 {
        crate::gamecpp::global_objects::with_settings(|settings| settings.music_volume)
    }

    /// The lobby's music: the menu music at the player's volume, or silent.
    pub(super) fn lobby_music(on: bool) {
        music_volume(if on { menu_volume() } else { 0.0 });
    }

    fn game_window() -> Option<GameWindow> {
        crate::ui_host::obj_direct::game_window()
    }

    fn game_mouse() -> Option<&'static GameMouse> {
        crate::ui_runtime::ui_objects::mouse().filter(|mouse| mouse.present())
    }

    fn client_size() -> [i32; 2] {
        GameWindow::current().map_or((0, 0), GameWindow::client_size).into()
    }

    fn back_buffer_size() -> Option<[i32; 2]> {
        let (width, height) =
            crate::ui_runtime::ui_objects::ui()?.owner.graphics().settings().with_screen(|s| s.frame)??;
        Some([width as i32, height as i32])
    }

    /// The lobby in the game's place: the game's input suspended, the system pointer where the game's was.
    fn show() {
        if !WINDOW.is(Visibility::Hidden) {
            return;
        }
        let window = game_window();
        let mouse = game_mouse();
        let mut cursor = [0.0f32; 2];
        if let Some(mouse) = mouse {
            let at = mouse.position();
            cursor = [at.x, at.y];
            mouse.set_pointer(PointerShape::Hidden);
        }
        let shown_over = back_buffer_size();
        let [w, h] = with(|s| {
            s.back_buffer = shown_over.unwrap_or(s.back_buffer);
            s.back_buffer
        });
        WINDOW.publish(Visibility::Shown);
        input::keyboard().inspect(|k| k.suspend());
        input::mouse().inspect(|m| m.suspend());
        plat::start_text_input();
        plat::show_cursor(true);
        if let Some(window) = window.filter(|_| mouse.is_some() && w > 0 && h > 0) {
            // the game's pointer is in back buffer pixels, the window's in client pixels
            let [cw, ch] = client_size();
            let x = (cursor[0] * cw as f32 / w as f32) as i32;
            let y = (cursor[1] * ch as f32 / h as f32) as i32;
            let _ = window.warp_mouse(x, y);
        }
    }

    /// port: the system pointer at `x`, `y` (client pixels) over the shown lobby: the game's pointer there, in back
    /// buffer pixels (the scaling of [`hide`]).
    pub(super) fn pointer_moved(x: i32, y: i32) {
        if let Some(mouse) = game_mouse().filter(|_| is_shown()) {
            update_pointer(mouse, [x, y], client_size());
        }
    }

    fn update_pointer(mouse: &GameMouse, pointer: [i32; 2], client: [i32; 2]) {
        // A lobby page can change the back-buffer size after the lobby opens.
        let size = back_buffer_size().unwrap_or_else(|| with(|s| s.back_buffer));
        if let Some(at) = super::lobby_pointer(pointer, client, size) {
            mouse.set_position(at);
        }
    }

    /// The game's window back: its input resumed, its pointer where the system pointer is.
    fn hide() {
        if !is_shown() {
            return;
        }
        let window = game_window();
        let (pointer, size) = if window.is_some() { (plat::mouse_state().0, client_size()) } else { ([0; 2], [0; 2]) };
        WINDOW.publish(Visibility::Hidden);
        input::keyboard().inspect(|k| k.resume());
        input::mouse().inspect(|m| m.resume());
        plat::reset_cursor();
        plat::show_cursor(false);
        if let Some(mouse) = game_mouse() {
            update_pointer(mouse, pointer, size);
            mouse.set_pointer(PointerShape::Normal);
        }
        // a joining player's start of loading that came before the launch's end
        if with(|shell| shell.join_load.finish()) {
            crate::ui_runtime::ui_objects::ui_post_start_loading();
        }
    }

    /// The main menu's Multiplayer: the lobby opened on its Internet page, shown, its music on (when the player
    /// has it on), driven.
    pub fn open() {
        if !WINDOW.open() {
            return;
        }
        with(Shell::reset);
        show();
        lobby_music(prefs::flag(crate::lobby::types::LobbyOptionFlag::LobbyMusic));
        with(|s| s.run = Run::Running);
    }

    /// The lobby closed: the game's window, cursor and menu music back.
    fn close() {
        if !is_open() {
            return;
        }
        hide();
        WINDOW.publish(Visibility::Closed);
        with(Shell::reset);
        plat::show_cursor(false);
        music_volume(menu_volume());
    }

    /// `EELobbyShutdown()`: the game is quitting.
    pub fn shutdown() {
        close();
    }

    /// Once a pump, after the screens: a run asked to end ends.
    pub fn dispatch() {
        let end = with(Shell::take_end);
        match end {
            None => {}
            Some(End::Leave) => {
                // before the window is the game's: a start of loading that waited for it would begin the game
                #[cfg(not(target_arch = "wasm32"))]
                crate::iced_ui::lobby_left();
                close();
            }
            Some(End::Launched { hosted }) => {
                if hosted {
                    crate::commands::runtime::post_lobby(LobbyTransition::StartHostedGame);
                }
                lobby_music(false);
                hide();
            }
        }
    }

    /// Back from a launched game: the lobby shown again (a dissolved game said), driven.
    pub fn return_from_game() {
        if !is_open() {
            return;
        }
        show();
        lobby_music(prefs::flag(crate::lobby::types::LobbyOptionFlag::LobbyMusic));
        with(|s| {
            if std::mem::take(&mut s.game_done) {
                let text = |name| crate::lobby::strings::text("RoutingLogic", name);
                s.dialogs
                    .push(Dialog::Message { title: text("GameDissolvedTitle"), details: text("GameDissolvedDetails") });
            }
            s.run = Run::Running;
        });
    }

    /// The game's form closed after a launched game: the lobby's return queued after the summary's swap.
    pub fn post_return_from_game() {
        crate::commands::runtime::post_lobby(LobbyTransition::ReturnFromGame);
    }

    /// A lobby transition the user interface thread runs.
    pub fn run_transition(transition: LobbyTransition, sim_world: &ee_sim::World) {
        #[cfg(target_os = "emscripten")]
        let _ = sim_world;
        match transition {
            LobbyTransition::Open => open(),
            LobbyTransition::ReturnFromGame if !crate::iced_ui::defer_lobby_return() => {
                #[cfg(not(target_arch = "wasm32"))]
                crate::iced_ui::lobby_game_returned();
                return_from_game();
            }
            LobbyTransition::ReturnFromGame => {}
            #[cfg(target_os = "emscripten")]
            LobbyTransition::StartHostedGame => unreachable!("desktop lobby in a worker"),
            #[cfg(not(target_arch = "wasm32"))]
            LobbyTransition::StartHostedGame => crate::lobby::launch::session::start_hosted_game(sim_world),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lobby_keeps_its_window_state_across_duplicate_opens_and_game_return() {
        let window = AtomicVisibility::closed();
        assert!(window.is(Visibility::Closed));
        assert!(window.open());
        assert!(window.is(Visibility::Hidden));
        assert!(!window.open());
        window.publish(Visibility::Shown);
        assert!(!window.open());
        assert!(window.is(Visibility::Shown));
        window.publish(Visibility::Hidden);
        assert!(!window.is(Visibility::Closed));
        assert!(!window.is(Visibility::Shown));
        window.publish(Visibility::Shown);
        assert!(window.is(Visibility::Shown));
        window.publish(Visibility::Closed);
        assert!(window.open());
    }

    #[test]
    fn lobby_pointer_tracks_each_axis_after_a_resize() {
        let at = lobby_pointer([200, 150], [800, 600], [1280, 720]).unwrap();
        assert_eq!([at.x, at.y], [320.0, 180.0]);
        let resized = lobby_pointer([200, 150], [800, 600], [1024, 768]).unwrap();
        assert_eq!([resized.x, resized.y], [256.0, 192.0]);
        let subpixel = lobby_pointer([1, 1], [800, 600], [1200, 750]).unwrap();
        assert_eq!([subpixel.x, subpixel.y], [1.5, 1.25]);
    }

    #[test]
    fn lobby_pointer_ignores_unusable_client_and_buffer_sizes() {
        for size in [[0, 600], [800, 0], [-1, 600], [800, -1]] {
            assert!(lobby_pointer([20, 10], size, [1280, 720]).is_none());
            assert!(lobby_pointer([20, 10], [800, 600], size).is_none());
        }
    }

    #[test]
    fn a_run_ends_once_and_a_launch_returns_once() {
        let mut shell = Shell { run: Run::Running, ..Shell::new() };
        assert!(shell.driving());
        assert!(shell.end_run(End::Launched { hosted: true }));
        assert!(!shell.end_run(End::Launched { hosted: false }), "one end a run");
        assert!(!shell.end_run(End::Leave));
        assert_eq!(shell.take_end(), Some(End::Launched { hosted: true }));
        assert!(!shell.driving());
        assert_eq!(shell.take_end(), None);
        assert!(shell.take_game_return());
        assert!(!shell.take_game_return());
    }

    #[test]
    fn a_game_is_a_tab_of_its_own_while_the_player_is_in_it() {
        let mut shell = Shell { tab: LanTab::DirectConnect, ..Shell::new() };
        shell.select_tab(LanTab::Game);
        assert_eq!((shell.tab, shell.room), (LanTab::DirectConnect, None), "no game, no Game tab");
        shell.watch_room(true);
        assert!(!shell.browsing(), "the game's room opens");
        for tab in [LanTab::Options, LanTab::Help, LanTab::Lan] {
            shell.select_tab(tab);
            shell.watch_room(true);
            assert!(shell.browsing());
            assert_eq!(shell.tab, tab);
            shell.select_tab(LanTab::Game);
            assert!(!shell.browsing());
        }
        shell.watch_room(false);
        assert_eq!((shell.tab, shell.room), (LanTab::DirectConnect, None), "back to the tab it was entered from");
        assert!(!shell.browsing());
    }

    #[test]
    fn a_game_that_ends_behind_another_tab_leaves_that_tab_open() {
        let mut shell = Shell::new();
        shell.watch_room(true);
        shell.select_tab(LanTab::Options);
        shell.watch_room(false);
        assert_eq!((shell.tab, shell.browsing()), (LanTab::Options, false));
        // the next game opens its room again
        shell.watch_room(true);
        assert!(!shell.browsing());
    }

    #[test]
    fn join_loading_posts_once_in_either_order() {
        let mut early = JoinLoad::Connecting;
        assert!(early.defer());
        assert!(early.finish());
        assert!(!early.finish());
        assert!(!early.defer(), "the signal that finish posts again is not deferred");

        let mut late = JoinLoad::Connecting;
        assert!(!late.finish());
        assert!(!late.defer());
    }

    #[test]
    fn dialogs_are_answered_by_their_own_kind() {
        let mut shell = Shell { dialogs: vec![Dialog::LanPort], ..Shell::new() };
        assert_eq!(Dialog::LanPort.name(), "lan_port");
        assert!(!shell.answer(|d| *d == Dialog::LanName));
        assert!(shell.answer(|d| *d == Dialog::LanPort));
        assert!(shell.dialogs.is_empty());
    }
}
