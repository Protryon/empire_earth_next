//! Game UI manager startup and scenario editor setup.
//! The settings and random map models own their extra controls and layout.

use ee_sim::ids::LobbySeat;
use ee_sim::World;

/// What the manager's constructor asks, in its order.
pub(crate) trait ManagerHost {
    /// `LoadDatabase(gDataPath, UString())`.
    fn load_database(&mut self, world: &mut World);
    /// The main game form found, no scenario editor.
    fn attach_forms(&mut self, world: &mut World);
    /// The music at its setting's volume, 0 when it is off.
    fn set_music_volume(&mut self);
}

/// The localized names of the editor's players.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EditorName {
    Human,
    Computer,
}

/// One seat of the lobby at the editor's start. Its number is also the colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EditorPlayer {
    pub seat: LobbySeat,
    /// The local player, a human. The others are computers.
    pub human: bool,
    pub starting_citizens: u32,
}

/// What the scenario editor's start asks, in its order.
pub(crate) trait EditorHost {
    /// `in_scenario_editor = true`, no multiplayer game.
    fn enter_editor(&mut self, world: &mut World);
    /// The old communications deleted; a local server made, its threads started, no load responses.
    fn replace_server(&mut self);
    /// The lobby options' map size 1, load type 3, the prehistoric epoch, variant 0.
    fn set_default_options(&mut self, world: &mut World);
    /// The string for the name, read once and used by every player of the kind.
    fn load_name(&mut self, name: EditorName);
    /// `gWorldTable.GetLongValue(kWorldStartingCitizensDefault)`.
    fn starting_citizens(&mut self) -> u32;
    /// A ready player.
    fn set_player(&mut self, player: EditorPlayer, world: &mut World);
    /// The server stops its ping and starts loading.
    fn start_loading(&mut self);
}

/// `EEUIManager::EEUIManager` (0x671319) after its base loads the database, finds the main game form and sets music volume.
pub(crate) fn construct(h: &mut impl ManagerHost, world: &mut World) {
    h.load_database(world);
    h.attach_forms(world);
    h.set_music_volume();
}

/// `EEUIManager::StartScenarioEditor` (0x674e69): a local server; the options' defaults, a
/// ready local human in slot 0 (colour 0) and ready computers in slots 1..15 (colour = slot), each with the default
/// starting citizens; then the load.
pub(crate) fn start_scenario_editor<H: EditorHost>(h: &mut H, world: &mut World) {
    h.enter_editor(world);
    h.replace_server();
    h.set_default_options(world);
    for seat in LobbySeat::all() {
        match seat.index() {
            0 => h.load_name(EditorName::Human),
            1 => h.load_name(EditorName::Computer),
            _ => {}
        }
        let starting_citizens = h.starting_citizens();
        h.set_player(EditorPlayer { seat, human: seat == LobbySeat::HOST, starting_citizens }, world);
    }
    h.start_loading();
}

#[cfg(test)]
mod tests;
