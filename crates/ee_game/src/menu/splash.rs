//! Populate the loading screen with registration text and one progress row
//! per human player or observer while holding the lobby options read lock.

/// The loading screen's open event (`kFormEventSSFormOpen`).
pub const EE_SCREENS_SS_OPEN: u32 = 0x1701;

/// Recorded lock transition in the legacy screen replay.
#[cfg(test)]
pub const EE_SCREENS_GAME_SS_LOCK: u32 = 0x300;
/// -> `gCommunications->GetNumHumanPlayers()`.
pub const EE_SCREENS_GAME_SS_HUMANS: u32 = 0x301;
/// (slot) -> the lobby slot's type in bits 0..7, 1 << 8 when it is the local player's.
pub const EE_SCREENS_GAME_SS_PLAYER: u32 = 0x302;
/// (index) `gUserInterface->mLocalPlayer = index`.
pub const EE_SCREENS_GAME_SS_LOCAL: u32 = 0x303;
/// (bar, slot) `SetStatusBarColor(EEGetPlayerColor(the slot's colour))`.
pub const EE_SCREENS_OP_SS_BAR_PLAYER_COLOUR: u32 = 0x304;
/// Texts in: the decrypted registered-to line, the decrypted copyright line, the registered name (`gU530BC8`), a lobby
/// slot's name.
pub const EE_SCREENS_TEXT_SS_TITLE: u32 = 0x92;
pub const EE_SCREENS_TEXT_SS_COPYRIGHT: u32 = 0x93;
pub const EE_SCREENS_TEXT_SS_SUFFIX: u32 = 0x94;
pub const EE_SCREENS_TEXT_SS_NAME: u32 = 0x95;

const SS_REGISTERED_TO: u32 = 0;
const SS_COPYRIGHT: u32 = 1;
#[derive(Clone, Copy)]
pub enum SplashText {
    Title,
    Copyright,
    RegisteredName,
    SlotName(u32),
}

#[derive(Clone, Copy)]
pub enum SlotKind {
    Human,
    Observer,
    Other,
}

impl From<u8> for SlotKind {
    fn from(kind: u8) -> Self {
        match kind {
            1 => Self::Human,
            2 => Self::Observer,
            _ => Self::Other,
        }
    }
}

pub struct SplashSlot {
    pub kind: SlotKind,
    pub local: bool,
}

pub trait SplashHost {
    fn lock_options(&mut self, world: &mut ee_sim::World);
    fn unlock_options(&mut self, world: &mut ee_sim::World);
    fn human_count(&mut self, world: &mut ee_sim::World) -> u32;
    fn slot(&mut self, index: u32, world: &mut ee_sim::World) -> SplashSlot;
    fn set_local_row(&mut self, row: u32, world: &mut ee_sim::World);
    fn show(&mut self, control: u32, world: &mut ee_sim::World);
    fn init_bar(&mut self, bar: u32, player_slot: Option<u32>, world: &mut ee_sim::World);
    /// Iced derives the backdrop from the visible rows at draw time.
    fn layout_rows(&mut self, _last_label: Option<u32>) {}
    fn text(&mut self, source: SplashText, world: &mut ee_sim::World) -> Vec<u8>;
    fn label(&mut self, control: u32, text: &[u8], world: &mut ee_sim::World);
}

fn open<H: SplashHost + ?Sized>(h: &mut H, world: &mut ee_sim::World) {
    crate::ui_host::game_calls::with_lobby_options(h, H::lock_options, H::unlock_options, populate, world);
}

fn populate<H: SplashHost + ?Sized>(h: &mut H, world: &mut ee_sim::World) {
    let mut title = h.text(SplashText::Title, world);
    let copyright = h.text(SplashText::Copyright, world);
    title.extend_from_slice(&h.text(SplashText::RegisteredName, world));
    h.label(SS_REGISTERED_TO, &title, world);
    h.label(SS_COPYRIGHT, &copyright, world);
    if h.human_count(world) <= 1 {
        h.layout_rows(None);
        return;
    }

    let mut count = 0;
    for slot in 0..16 {
        let player = h.slot(slot, world);
        // The original records the local index before skipping hidden slots.
        if player.local {
            h.set_local_row(count, world);
        }
        let colour_slot = match player.kind {
            SlotKind::Human => Some(slot),
            SlotKind::Observer => None,
            SlotKind::Other => continue,
        };
        let (label, bar) = (count + 4, count + 0x14);
        h.show(label, world);
        let name = h.text(SplashText::SlotName(slot), world);
        h.label(label, &name, world);
        h.show(bar, world);
        h.init_bar(bar, colour_slot, world);
        count += 1;
    }
    h.layout_rows(Some(count + 3));
}

/// The loading screen's event; `None` for another form's.
pub fn dispatch<H: SplashHost + ?Sized>(h: &mut H, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    if event != EE_SCREENS_SS_OPEN {
        return None;
    }
    open(h, sim_world);
    Some(0)
}

#[cfg(test)]
mod golden;
