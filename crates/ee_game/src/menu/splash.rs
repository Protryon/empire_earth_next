//! Populate the loading screen with registration text and one progress row
//! per human player or observer while holding the lobby options read lock.

/// Recorded lock transition in the legacy screen replay.
#[cfg(test)]
pub const EE_SCREENS_GAME_SS_LOCK: u32 = 0x300;

/// The controls of the loading screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    RegisteredTo,
    Copyright,
    LoadStatus,
    LoadLabel,
    /// The name on a player's row, and the row's progress bar.
    PlayerName(u32),
    PlayerBar(u32),
}

impl Control {
    /// The number of its `dbuicontrols` row.
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::RegisteredTo => 0,
            Self::Copyright => 1,
            Self::LoadStatus => 2,
            Self::LoadLabel => 3,
            Self::PlayerName(row) => 4 + row,
            Self::PlayerBar(row) => 20 + row,
        }
    }
}

#[derive(Clone, Copy)]
pub enum SplashText {
    Title,
    Copyright,
    RegisteredName,
    SlotName(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    fn show(&mut self, control: Control, world: &mut ee_sim::World);
    fn init_bar(&mut self, bar: Control, player_slot: Option<u32>, world: &mut ee_sim::World);
    /// The backdrop behind that many rows. Iced derives it from the visible rows at draw time.
    fn layout_rows(&mut self, _rows: Option<u32>) {}
    fn text(&mut self, source: SplashText, world: &mut ee_sim::World) -> Vec<u8>;
    fn label(&mut self, control: Control, text: &[u8], world: &mut ee_sim::World);
}

/// Fill the loading screen when it opens.
pub fn open<H: SplashHost + ?Sized>(h: &mut H, world: &mut ee_sim::World) {
    crate::ui_host::game_calls::with_lobby_options(h, H::lock_options, H::unlock_options, populate, world);
}

fn populate<H: SplashHost + ?Sized>(h: &mut H, world: &mut ee_sim::World) {
    let mut title = h.text(SplashText::Title, world);
    let copyright = h.text(SplashText::Copyright, world);
    title.extend_from_slice(&h.text(SplashText::RegisteredName, world));
    h.label(Control::RegisteredTo, &title, world);
    h.label(Control::Copyright, &copyright, world);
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
        let (label, bar) = (Control::PlayerName(count), Control::PlayerBar(count));
        h.show(label, world);
        let name = h.text(SplashText::SlotName(slot), world);
        h.label(label, &name, world);
        h.show(bar, world);
        h.init_bar(bar, colour_slot, world);
        count += 1;
    }
    h.layout_rows(Some(count));
}

#[cfg(test)]
mod golden;
