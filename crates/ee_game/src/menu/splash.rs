//! Populate the loading screen with registration text and one progress row
//! per human player or observer.

use ee_sim::app::options_fields::PlayerKind;
use ee_sim::ids::LobbySeat;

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
            Self::PlayerBar(row) => row.wrapping_add(20),
        }
    }
}

#[derive(Clone, Copy)]
pub enum SplashText {
    Title,
    Copyright,
    RegisteredName,
    SeatName(LobbySeat),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplashSlot {
    pub kind: PlayerKind,
    pub local: bool,
}

pub trait SplashHost {
    fn human_count(&mut self, world: &mut ee_sim::World) -> u32;
    fn slot(&mut self, seat: LobbySeat, world: &mut ee_sim::World) -> SplashSlot;
    fn set_local_row(&mut self, row: u32, world: &mut ee_sim::World);
    fn show(&mut self, control: Control, world: &mut ee_sim::World);
    fn init_bar(&mut self, bar: Control, seat: Option<LobbySeat>, world: &mut ee_sim::World);
    /// The backdrop behind that many rows. Iced derives it from the visible rows at draw time.
    fn layout_rows(&mut self, _rows: Option<u32>) {}
    fn text(&mut self, source: SplashText, world: &mut ee_sim::World) -> Vec<u8>;
    fn label(&mut self, control: Control, text: &[u8], world: &mut ee_sim::World);
}

/// Fill the loading screen when it opens.
pub fn open<H: SplashHost + ?Sized>(h: &mut H, world: &mut ee_sim::World) {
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
    for seat in LobbySeat::all() {
        let player = h.slot(seat, world);
        // The original records the local index before skipping hidden slots.
        if player.local {
            h.set_local_row(count, world);
        }
        let coloured = match player.kind {
            PlayerKind::Human => Some(seat),
            PlayerKind::Observer => None,
            PlayerKind::Computer | PlayerKind::Open | PlayerKind::Closed | PlayerKind::Unknown => continue,
        };
        let (label, bar) = (Control::PlayerName(count), Control::PlayerBar(count));
        h.show(label, world);
        let name = h.text(SplashText::SeatName(seat), world);
        h.label(label, &name, world);
        h.show(bar, world);
        h.init_bar(bar, coloured, world);
        count += 1;
    }
    h.layout_rows(Some(count));
}

#[cfg(test)]
mod golden;
