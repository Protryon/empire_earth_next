//! Unit AI script loading and presentation of simulation goal outputs.
use ee_base::fs::path_obj::FoundFile;

use ee_sim::units::rust_goal::EeUnitsGoalHost;
use ee_sim::units::script::{read_script, ScriptFile, ScriptSource};

use crate::gamecpp::wstr;

/// `IDS_HAS_STARTED_CONSTRUCTING_WONDER` (ee/EEStringIDs.h).
const IDS_HAS_STARTED_CONSTRUCTING_WONDER: i64 = 30478;
/// `kFileAccessRead` (lle/FSFile.h).
const FILE_ACCESS_READ: u32 = 1;
#[derive(Default)]
pub(super) struct UnitScript(Option<FoundFile>);
impl ScriptFile for UnitScript {
    fn find(&mut self, name: &[u8]) -> bool {
        self.0 = super::startup::with_data_path(|path| path.find_owned(name).ok()).flatten();
        self.0.is_some()
    }
    fn open(&mut self) -> bool {
        self.0.as_mut().is_some_and(|f| f.as_file_mut().open(FILE_ACCESS_READ).is_ok())
    }
    fn length(&self) -> u32 {
        self.0.as_ref().and_then(|f| f.as_file().length().ok()).unwrap_or(0)
    }
    fn read_bytes(&mut self, bytes: &mut [u8]) {
        if let Some(f) = &mut self.0 {
            let _ = f.as_file_mut().read(bytes);
        }
    }
    fn close(&mut self) {
        self.0 = None;
    }
}

impl ScriptSource for UnitScript {
    fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        read_script(self, name)
    }
}

/// `WonderStartedChat`: notice of another player's wonder in the chat log.
pub(crate) fn wonder_started_chat(player: &[u8], name_id: i32) {
    use crate::editor::editor_selt::{c_format, EeScreensSeltArg as Arg};
    let fmt = wstr::WStr::new();
    let name = wstr::WStr::new();
    wstr::resource(fmt.0, IDS_HAS_STARTED_CONSTRUCTING_WONDER);
    wstr::resource(name.0, i64::from(name_id));
    let out = c_format(&wstr::bytes(fmt.0), &[Arg::Text(player), Arg::Text(&wstr::bytes(name.0))]);
    wstr::add_chat_text(&out);
}

pub(crate) fn goal_dump(
    goal: Option<ee_sim::ids::GoalId>,
    sim_world: &mut ee_sim::World,
    world_cell: &crate::sim_world::WorldCell,
) -> String {
    let Some(goal) = goal else { return String::new() };
    let host = EeUnitsGoalHost::default();
    ee_sim::units::goal_obj::dump_goal(world_cell, goal, &host, sim_world);
    host.context.dump.into_inner()
}
