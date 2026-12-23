//! Game UI manager startup and scenario editor setup.
//! The settings and random map models own their extra controls and layout.

use ee_sim::World;

// ---- the ids the port's controls use (the host `static_assert`s them against the game's names)

/// `kTextureResolutionControlID`: the settings' added controls' first id.
#[cfg(test)]
pub const EE_SCREENS_UM_TEXTURE_RESOLUTION_ID: i32 = 90001;
/// `kGameSettingsTextureResolutionComboBox`: the settings' added controls' first form index.
pub const EE_SCREENS_UM_TEXTURE_RESOLUTION_INDEX: i32 = 111;
/// `kTextureResolutionOriginalString`, `kTextureResolutionHelpString`.
pub const EE_SCREENS_UM_TEXTURE_RESOLUTION_STRING: i32 = 33100;
#[cfg(test)]
pub const EE_SCREENS_UM_TEXTURE_RESOLUTION_HELP: i32 = 33103;
/// `kFormLobby`.
#[cfg(test)]
pub const EE_SCREENS_UM_FORM_LOBBY: i32 = 26;
/// `kLobbyEngineControlID`, `kLobbyEngineHeader`, `kLobbyEngineCombo`, `kLobbyEngineLabel`.
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_ID: i32 = 90100;
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_HEADER: i32 = 274;
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_COMBO: i32 = 275;
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_LABEL: i32 = 291;
/// `kLobbyEngineClassicString`, `kLobbyEngineRandomString`, `kLobbyEngineHeaderString`, `kLobbyEngineHelpString`.
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_CLASSIC: i32 = 33170;
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_RANDOM: i32 = 33171;
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_HEADER_STRING: i32 = 33173;
#[cfg(test)]
pub const EE_SCREENS_UM_ENGINE_HELP: i32 = 33175;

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

/// One lobby slot configured at editor startup. The slot is also the colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EditorPlayer {
    pub slot: u32,
    /// The local player, a human. The others are computers.
    pub human: bool,
    pub starting_citizens: u32,
}

/// What the scenario editor's start asks, in its order.
pub(crate) trait EditorHost {
    fn lock_options(&mut self, world: &mut World);
    fn unlock_options(&mut self, world: &mut World);
    /// `mInScenarioEditor = true`, no multiplayer game.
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
    fn set_player(&mut self, player: EditorPlayer, world: &World);
    /// The server stops its ping and starts loading.
    fn start_loading(&mut self);
}

/// The port's settings controls after the texture resolution box: (template, form index, group, left, right, top,
/// lines (-1 for a one-line control), first string, last string, help string). Combo boxes are copies of the video
/// card's (151): their lines are their strings, the rectangles include the open list.
type PortControl = (i32, i32, u32, f32, f32, f32, f32, i32, i32, u32);
const PORT_CONTROLS: [PortControl; 12] = [
    (151, 112, 1, 0.2473, 0.4614, 0.160, 2.0, 33110, 33111, 33150),
    (151, 113, 1, 0.2473, 0.4614, 0.215, 8.0, 33112, 33119, 33151),
    (151, 114, 1, 0.2473, 0.4614, 0.270, 4.0, 33120, 33123, 33152),
    (151, 115, 1, 0.5400, 0.7540, 0.160, 4.0, 33124, 33127, 33153),
    (151, 116, 1, 0.5400, 0.7540, 0.215, 3.0, 33128, 33130, 33154),
    (151, 117, 1, 0.5400, 0.7540, 0.270, 7.0, 33131, 33137, 33155),
    (151, 118, 3, 0.2473, 0.4614, 0.340, 9.0, 33138, 33146, 33156),
    (182, 119, 2, 0.2473, 0.4614, 0.560, -1.0, 33147, 0, 33157),
    (183, 120, 2, 0.2473, 0.4614, 0.587, -1.0, 0, 0, 33157),
    (151, 121, 2, 0.5400, 0.7540, 0.587, 6.0, 33148, 33148, 33158),
    (804, 122, 2, 0.5400, 0.7540, 0.535, -1.0, 33149, 0, 33159),
    (151, 123, 1, 0.3130, 0.5270, 0.490, 6.0, 33160, 33165, 33166),
];

/// The template (its controls table row, `AddControlLike`'s first argument) of a settings control the port adds past
/// the database (`form_index` on the settings form): the texture resolution box and [`PORT_CONTROLS`]; `None` for
/// the database's own.
pub(crate) fn settings_control_template(form_index: u32) -> Option<u32> {
    if form_index as i32 == EE_SCREENS_UM_TEXTURE_RESOLUTION_INDEX {
        return Some(TEXTURE_RESOLUTION_TEMPLATE as u32);
    }
    PORT_CONTROLS.iter().find(|c| c.1 as u32 == form_index).map(|c| c.0 as u32)
}

/// The settings controls the port adds past the database: (form index, template row, first and last string), the
/// texture resolution box first, then [`PORT_CONTROLS`] (the settings form's model makes them as the toolkit did).
pub(crate) fn settings_port_controls() -> impl Iterator<Item = (u32, u32, [i32; 2])> {
    let texture = (
        EE_SCREENS_UM_TEXTURE_RESOLUTION_INDEX as u32,
        TEXTURE_RESOLUTION_TEMPLATE as u32,
        [EE_SCREENS_UM_TEXTURE_RESOLUTION_STRING, EE_SCREENS_UM_TEXTURE_RESOLUTION_STRING + 2],
    );
    core::iter::once(texture).chain(PORT_CONTROLS.iter().map(|c| (c.1 as u32, c.0 as u32, [c.7, c.8])))
}

/// The texture resolution box's template: the video card combo box.
const TEXTURE_RESOLUTION_TEMPLATE: i32 = 151;

/// `EEUIManager::EEUIManager` (0x671319) after its base loads the database, finds the main game form and sets music volume.
pub(crate) fn construct(h: &mut impl ManagerHost, world: &mut World) {
    h.load_database(world);
    h.attach_forms(world);
    h.set_music_volume();
}

/// `EEUIManager::StartScenarioEditor` (0x674e69): a local server; under the lobby options' lock, the options' defaults, a
/// ready local human in slot 0 (colour 0) and ready computers in slots 1..15 (colour = slot), each with the default
/// starting citizens; then the load.
///
/// The original replaced the server under the lock too. The old server's threads take that lock for a player's ping or
/// slot, and replacing the server waits for them to end.
pub(crate) fn start_scenario_editor<H: EditorHost>(h: &mut H, world: &mut World) {
    h.enter_editor(world);
    h.replace_server();
    crate::ui_host::game_calls::with_lobby_options(
        h,
        H::lock_options,
        H::unlock_options,
        |h, world| {
            h.set_default_options(world);
            for slot in 0..16 {
                match slot {
                    0 => h.load_name(EditorName::Human),
                    1 => h.load_name(EditorName::Computer),
                    _ => {}
                }
                let starting_citizens = h.starting_citizens();
                h.set_player(EditorPlayer { slot, human: slot == 0, starting_citizens }, world);
            }
            h.start_loading();
        },
        world,
    );
}

#[cfg(test)]
mod legacy;
#[cfg(test)]
mod tests;
