//! The recorded calls' numbers, and the historical settings and lobby edits and virtual input calls of the C++ replay.

use super::*;

// the constructor's and the editor start's calls
pub const EE_SCREENS_UM_OP_LOAD_DATABASE: u32 = 2;
pub const EE_SCREENS_UM_OP_FORMS: u32 = 6;
pub const EE_SCREENS_UM_OP_MUSIC: u32 = 7;
/// a 1 locks, 0 unlocks.
pub const EE_SCREENS_UM_OP_LOBBY_LOCK: u32 = 10;
pub const EE_SCREENS_UM_OP_EDITOR_ON: u32 = 11;
pub const EE_SCREENS_UM_OP_NEW_SERVER: u32 = 12;
pub const EE_SCREENS_UM_OP_LOBBY_DEFAULTS: u32 = 13;
/// a 0 the human's name, 1 the computers'.
pub const EE_SCREENS_UM_OP_NAME: u32 = 14;
pub const EE_SCREENS_UM_OP_CITIZENS: u32 = 15;
pub const EE_SCREENS_UM_OP_SET_PLAYER: u32 = 16;
pub const EE_SCREENS_UM_OP_SERVER_LOAD: u32 = 17;

/// `gISKeyboard->GetEntity(key a)->JustPressed()` (a an `EE_SCREENS_UM_KEY_*`).
pub const EE_SCREENS_UM_OP_KEY_PRESSED: u32 = 20;
// (21, 22, 23: the playing movie's test, stop and wait, gone with the movies)
/// `GetCurrentForm() != NULL && !GetCurrentForm()->GetIsKeyboardCaptured() && !gLoadingSavedGame`.
pub const EE_SCREENS_UM_OP_KEYS_FREE: u32 = 24;
/// `EEPostF9Key()`.
pub const EE_SCREENS_UM_OP_POST_F9: u32 = 25;
/// `UIManager::UpdateKeyboard()`: its result.
pub const EE_SCREENS_UM_OP_BASE_KEYBOARD: u32 = 26;
// (27: the mouse press that stopped a movie)
/// `UIManager::UpdateMouse(the call's mouse location)`: its result.
pub const EE_SCREENS_UM_OP_BASE_MOUSE: u32 = 28;

/// The key `UpdateKeyboard` tests (EE_SCREENS_UM_OP_KEY_PRESSED's a; 0..2, Escape, Return and Space, stopped a movie).
pub const EE_SCREENS_UM_KEY_F9: i64 = 3;

/// `EEUIManager::UpdateKeyboard` (0x6750a9): F9 just pressed outside text entry (and not while a saved game loads)
/// posts the screenshot and ends the update (0); otherwise the base manager's keyboard update. (The original first
/// stopped a playing movie on Escape, Return or Space; no movie plays.)
pub fn update_keyboard(h: &mut impl RecordHost) -> i64 {
    if h.op(EE_SCREENS_UM_OP_KEYS_FREE, 0) != 0 && h.op(EE_SCREENS_UM_OP_KEY_PRESSED, EE_SCREENS_UM_KEY_F9) != 0 {
        h.op(EE_SCREENS_UM_OP_POST_F9, 0);
        return 0;
    }
    h.op(EE_SCREENS_UM_OP_BASE_KEYBOARD, 0)
}

/// `EEUIManager::UpdateMouse` (0x6751ab): the base manager's mouse update. (The original first stopped a playing
/// movie on a left or right press; no movie plays.)
pub fn update_mouse(h: &mut impl RecordHost) -> i64 {
    h.op(EE_SCREENS_UM_OP_BASE_MOUSE, 0)
}

/// `UIControlsTable::AddControlLike(this, ...)` of the [`EeScreensManagerControl`] at c.
pub const EE_SCREENS_UM_OP_ADD_LIKE: u32 = 3;
/// `UIControlsTable::MoveControlsHorizontally(...)`.
pub const EE_SCREENS_UM_OP_MOVE: u32 = 4;
/// `EECPEngineChoiceCount()`.
pub const EE_SCREENS_UM_OP_ENGINE_COUNT: u32 = 5;

/// One `UIControlsTable::AddControlLike`'s arguments.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensManagerControl {
    pub template_id: i32,
    pub id: i32,
    pub form_index: i32,
    pub group: u32,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    pub string_begin: i32,
    pub string_end: i32,
    pub help: u32,
}

/// The lobby's player column narrowed by this much, the columns right of it moved left by as much.
const LOBBY_PLAYER_SHRINK: f32 = 0.022;
/// The engine column's open list: at most this many lines, each this tall.
const ENGINE_LIST_LINES_MAX: u32 = 8;
const ENGINE_LIST_LINE: f32 = 0.034;
/// The lobby's slot rows (the database's: 0.1043 + slot * 0.0391) and their height.
const ENGINE_ROW_TOP: f32 = 0.104_302_48;
const ENGINE_ROW_STEP: f32 = 0.039_113_43;
const ENGINE_ROW_HEIGHT: f32 = 0.024_771_84;

/// A host that answers the numbered calls. Some carry a record's words.
pub(super) trait RecordHost {
    fn record(&mut self, op: u32, a: i64, b: i64, words: Vec<u32>) -> i64;
    fn op(&mut self, op: u32, a: i64) -> i64 {
        self.record(op, a, 0, Vec::new())
    }
}

impl<T: RecordHost> ManagerHost for T {
    fn load_database(&mut self, _: &mut World) {
        self.op(EE_SCREENS_UM_OP_LOAD_DATABASE, 0);
    }
    fn attach_forms(&mut self, _: &mut World) {
        self.op(EE_SCREENS_UM_OP_FORMS, 0);
    }
    fn set_music_volume(&mut self) {
        self.op(EE_SCREENS_UM_OP_MUSIC, 0);
    }
}

impl<T: RecordHost> EditorHost for T {
    fn lock_options(&mut self, _: &mut World) {
        self.op(EE_SCREENS_UM_OP_LOBBY_LOCK, 1);
    }
    fn unlock_options(&mut self, _: &mut World) {
        self.op(EE_SCREENS_UM_OP_LOBBY_LOCK, 0);
    }
    fn enter_editor(&mut self, _: &mut World) {
        self.op(EE_SCREENS_UM_OP_EDITOR_ON, 0);
    }
    fn replace_server(&mut self) {
        self.op(EE_SCREENS_UM_OP_NEW_SERVER, 0);
    }
    fn set_default_options(&mut self, _: &mut World) {
        self.op(EE_SCREENS_UM_OP_LOBBY_DEFAULTS, 0);
    }
    fn load_name(&mut self, name: EditorName) {
        self.op(EE_SCREENS_UM_OP_NAME, name as i64);
    }
    fn starting_citizens(&mut self) -> u32 {
        self.op(EE_SCREENS_UM_OP_CITIZENS, 0) as u32
    }
    fn set_player(&mut self, p: EditorPlayer, _: &World) {
        // the slot, the colour, the type, the citizens, then a byte each: local, ready, the name
        let flags = u32::from_le_bytes([p.human as u8, 1, !p.human as u8, 0]);
        self.record(
            EE_SCREENS_UM_OP_SET_PLAYER,
            0,
            0,
            vec![p.slot, p.slot, p.human as u32, p.starting_citizens, flags],
        );
    }
    fn start_loading(&mut self) {
        self.op(EE_SCREENS_UM_OP_SERVER_LOAD, 0);
    }
}

fn add_like(h: &mut impl RecordHost, c: EeScreensManagerControl) {
    h.record(
        EE_SCREENS_UM_OP_ADD_LIKE,
        0,
        0,
        vec![
            c.template_id as u32,
            c.id as u32,
            c.form_index as u32,
            c.group,
            c.left.to_bits(),
            c.right.to_bits(),
            c.top.to_bits(),
            c.bottom.to_bits(),
            c.string_begin as u32,
            c.string_end as u32,
            c.help,
        ],
    );
}

fn move_h(h: &mut impl RecordHost, first: i32, last: i32, left_delta: f32, right_delta: f32) {
    h.record(
        EE_SCREENS_UM_OP_MOVE,
        0,
        0,
        vec![FORM_LOBBY, first as u32, last as u32, left_delta.to_bits(), right_delta.to_bits()],
    );
}

/// `kTextureResolutionControlID`: the first id of the settings' added controls.
const FIRST_ADDED_ID: i32 = 90001;

/// Where the toolkit's form had the [`ADDED_CONTROLS`]: group, left, right, top, lines (-1 for a one-line control, a
/// combo box's rectangle includes its open list) and the help string.
type AddedPlace = (u32, f32, f32, f32, f32, u32);
const ADDED_PLACES: [AddedPlace; ADDED_CONTROLS.len()] = [
    (1, 0.2473, 0.4614, 0.325, 3.0, 33103),
    (1, 0.2473, 0.4614, 0.160, 2.0, 33150),
    (1, 0.2473, 0.4614, 0.215, 8.0, 33151),
    (1, 0.2473, 0.4614, 0.270, 4.0, 33152),
    (1, 0.5400, 0.7540, 0.160, 4.0, 33153),
    (1, 0.5400, 0.7540, 0.215, 3.0, 33154),
    (1, 0.5400, 0.7540, 0.270, 7.0, 33155),
    (3, 0.2473, 0.4614, 0.340, 9.0, 33156),
    (2, 0.2473, 0.4614, 0.560, -1.0, 33157),
    (2, 0.2473, 0.4614, 0.587, -1.0, 33157),
    (2, 0.5400, 0.7540, 0.587, 6.0, 33158),
    (2, 0.5400, 0.7540, 0.535, -1.0, 33159),
    (1, 0.3130, 0.5270, 0.490, 6.0, 33166),
];

// the lobby form's engine column: its first control id, its form indexes and its strings
const FORM_LOBBY: u32 = 26;
const ENGINE_ID: i32 = 90100;
const ENGINE_HEADER: i32 = 274;
const ENGINE_COMBO: i32 = 275;
const ENGINE_LABEL: i32 = 291;
const ENGINE_CLASSIC: i32 = 33170;
const ENGINE_RANDOM: i32 = 33171;
const ENGINE_HEADER_STRING: i32 = 33173;
const ENGINE_HELP: u32 = 33175;

pub(super) fn add_port_controls(h: &mut impl RecordHost) {
    // the settings': the texture resolution box in the video tab's right column below the weather effects check box,
    // then the modern display settings, the zoom-out, the master volume, the output device, the background mute
    for ((id, control), &(group, left, right, top, lines, help)) in
        (FIRST_ADDED_ID..).zip(ADDED_CONTROLS).zip(&ADDED_PLACES)
    {
        let bottom = if lines >= 0.0 { top + 0.025 + lines * 0.022 } else { top + 0.0245 };
        add_like(
            h,
            EeScreensManagerControl {
                template_id: control.template as i32,
                id,
                form_index: control.form_index as i32,
                group,
                left,
                right,
                top,
                bottom,
                string_begin: control.strings[0],
                string_end: control.strings[1],
                help,
            },
        );
    }
    // the lobby's player column narrower (the name combo boxes 30..45 and labels 46..61), the columns right of it
    // (the headers 3..6, the slots' controls 62..173) moved left by as much
    move_h(h, 30, 61, 0.0, -LOBBY_PLAYER_SHRINK);
    move_h(h, 3, 6, -LOBBY_PLAYER_SHRINK, -LOBBY_PLAYER_SHRINK);
    move_h(h, 62, 173, -LOBBY_PLAYER_SHRINK, -LOBBY_PLAYER_SHRINK);
    // the lobby's engine column where the ping column is: the header a copy of the ping label (2507), per slot a
    // combo box like the citizens combo (2629) and a label like the citizens label (2645)
    let left = 0.4282 - LOBBY_PLAYER_SHRINK;
    let right = 0.5200 - LOBBY_PLAYER_SHRINK;
    let lines = (h.op(EE_SCREENS_UM_OP_ENGINE_COUNT, 0) as u32).min(ENGINE_LIST_LINES_MAX);
    add_like(
        h,
        EeScreensManagerControl {
            template_id: 2507,
            id: ENGINE_ID,
            form_index: ENGINE_HEADER,
            group: 0,
            left,
            right,
            top: 0.058_670_145,
            bottom: 0.102_998_696,
            string_begin: ENGINE_HEADER_STRING,
            string_end: 0,
            help: ENGINE_HELP,
        },
    );
    for slot in 0..16i32 {
        let top = ENGINE_ROW_TOP + slot as f32 * ENGINE_ROW_STEP;
        add_like(
            h,
            EeScreensManagerControl {
                template_id: 2629,
                id: ENGINE_ID + 1 + slot,
                form_index: ENGINE_COMBO + slot,
                group: 1,
                left,
                right,
                top,
                bottom: top + 0.025 + lines as f32 * ENGINE_LIST_LINE,
                string_begin: ENGINE_CLASSIC,
                string_end: ENGINE_RANDOM,
                help: ENGINE_HELP,
            },
        );
        add_like(
            h,
            EeScreensManagerControl {
                template_id: 2645,
                id: ENGINE_ID + 17 + slot,
                form_index: ENGINE_LABEL + slot,
                group: 1,
                left,
                right,
                top,
                bottom: top + ENGINE_ROW_HEIGHT,
                string_begin: ENGINE_CLASSIC,
                string_end: 0,
                help: ENGINE_HELP,
            },
        );
    }
}
