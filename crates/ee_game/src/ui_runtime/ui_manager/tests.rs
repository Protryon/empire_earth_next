use super::*;

/// What a host was asked, in order.
#[derive(Clone, Debug, PartialEq)]
enum Asked {
    Database,
    Forms,
    MusicVolume,
    EnterEditor,
    NewServer,
    DefaultOptions,
    Name(EditorName),
    StartingCitizens,
    Player(EditorPlayer),
    StartLoading,
}

/// Every question for the starting citizens gets another answer.
#[derive(Default)]
struct Log {
    asked: Vec<Asked>,
    citizens: u32,
}

impl ManagerHost for Log {
    fn load_database(&mut self, _: &mut World) {
        self.asked.push(Asked::Database);
    }
    fn attach_forms(&mut self, _: &mut World) {
        self.asked.push(Asked::Forms);
    }
    fn set_music_volume(&mut self) {
        self.asked.push(Asked::MusicVolume);
    }
}

impl EditorHost for Log {
    fn enter_editor(&mut self, _: &mut World) {
        self.asked.push(Asked::EnterEditor);
    }
    fn replace_server(&mut self) {
        self.asked.push(Asked::NewServer);
    }
    fn set_default_options(&mut self, _: &mut World) {
        self.asked.push(Asked::DefaultOptions);
    }
    fn load_name(&mut self, name: EditorName) {
        self.asked.push(Asked::Name(name));
    }
    fn starting_citizens(&mut self) -> u32 {
        self.asked.push(Asked::StartingCitizens);
        self.citizens += 3;
        self.citizens
    }
    fn set_player(&mut self, player: EditorPlayer, _: &mut World) {
        self.asked.push(Asked::Player(player));
    }
    fn start_loading(&mut self) {
        self.asked.push(Asked::StartLoading);
    }
}

/// The original constructor's order (all 72 of its recorded runs), without the settings and lobby controls it added,
/// which the models own.
#[test]
fn startup_only_loads_database_forms_and_music() {
    let mut log = Log::default();
    construct(&mut log, &mut World::new());
    assert_eq!(log.asked, [Asked::Database, Asked::Forms, Asked::MusicVolume]);
    assert!(!crate::iced_ui::creates_toolkit_form(crate::iced_ui::FORM_RANDOM_MAP));
    assert!(!crate::iced_ui::creates_toolkit_form(crate::iced_ui::FORM_SETTINGS));
}

/// The original's order: its 111 recorded starts differed only in the numbers of citizens.
#[test]
fn the_editor_starts_with_a_human_and_fifteen_computers() {
    let mut log = Log::default();
    start_scenario_editor(&mut log, &mut World::new());
    let mut expected = vec![Asked::EnterEditor, Asked::NewServer, Asked::DefaultOptions];
    for (index, seat) in LobbySeat::all().enumerate() {
        match index {
            0 => expected.push(Asked::Name(EditorName::Human)),
            1 => expected.push(Asked::Name(EditorName::Computer)),
            _ => {}
        }
        expected.push(Asked::StartingCitizens);
        let starting_citizens = 3 * (index as u32 + 1);
        expected.push(Asked::Player(EditorPlayer { seat, human: index == 0, starting_citizens }));
    }
    expected.push(Asked::StartLoading);
    assert_eq!(expected.len(), 38);
    assert_eq!(log.asked, expected);
}
