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

/// A settings control the port adds past the database, as the settings form's model makes it.
#[derive(Clone, Copy)]
pub(crate) struct AddedControl {
    /// Its index on the settings form.
    pub form_index: u32,
    /// The row of the controls table it is a copy of (`AddControlLike`'s first argument).
    pub template: u32,
    /// Its first and last string: a combo box's lines are its strings.
    pub strings: [i32; 2],
}

const fn added(template: u32, form_index: u32, strings: [i32; 2]) -> AddedControl {
    AddedControl { form_index, template, strings }
}

/// The settings controls the port adds, in the form's order. Combo boxes are copies of the video card's (151). The
/// first is the texture resolution box.
pub(crate) const ADDED_CONTROLS: [AddedControl; 13] = [
    added(151, 111, [33100, 33102]),
    added(151, 112, [33110, 33111]),
    added(151, 113, [33112, 33119]),
    added(151, 114, [33120, 33123]),
    added(151, 115, [33124, 33127]),
    added(151, 116, [33128, 33130]),
    added(151, 117, [33131, 33137]),
    added(151, 118, [33138, 33146]),
    added(182, 119, [33147, 0]),
    added(183, 120, [0, 0]),
    added(151, 121, [33148, 33148]),
    added(804, 122, [33149, 0]),
    added(151, 123, [33160, 33165]),
];

/// The template of a settings control the port adds past the database; `None` for the database's own.
pub(crate) fn settings_control_template(form_index: u32) -> Option<u32> {
    ADDED_CONTROLS.iter().find(|c| c.form_index == form_index).map(|c| c.template)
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
mod legacy;
#[cfg(test)]
mod tests;
