//! Option strings and game-variant validation share the game's typed save stream.
use ee_sim::units::save_prim::SaveIo;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// The name of a slot's player, by the slot's place.
    Slot(usize),
    Campaign,
    Scenario,
    MapName,
}
pub trait LoadHost: SaveIo {
    fn load_text(&mut self, text: Text) -> ee_base::fs::Result<()>;
    fn variant_known(&mut self, variant: u32) -> bool;
}
pub trait SaveHost: SaveIo {
    fn save_text(&mut self, text: Text) -> ee_base::fs::Result<()>;
}
