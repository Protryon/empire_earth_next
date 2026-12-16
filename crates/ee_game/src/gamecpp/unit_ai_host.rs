//! Unit AI script loading and presentation of simulation goal outputs.
use ee_base::fs::path_obj::FoundFile;
use ee_base::ustring::EeUWideStringObj;

use ee_sim::units::rust_goal::EeUnitsGoalHost;
use ee_sim::units::script::{read_script, ScriptFile, ScriptSource};

use crate::gamecpp::{wstr, P};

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
        self.0.as_mut().is_some_and(|f| f.file_mut().open(FILE_ACCESS_READ) == 0)
    }
    fn length(&self) -> u32 {
        let mut len = 0;
        if let Some(f) = &self.0 {
            f.file().length(&mut len);
        }
        len
    }
    fn read_bytes(&mut self, bytes: &mut [u8]) {
        if let Some(f) = &mut self.0 {
            f.file_mut().read_bytes(bytes);
        }
    }
    fn close(&mut self) {
        self.0 = None;
    }
}

impl ScriptSource for UnitScript {
    fn departure(&self) -> ee_sim::units::script::AircraftDeparture {
        ee_sim::units::script::AircraftDeparture {
            distance: 1000.0,
            flight_time_ms: 1_000_000,
            transfer_to_neutral: |owner, unit| ee_sim::units::uu_body::game::convert(owner, unit, 0, false),
        }
    }

    fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        read_script(self, name)
    }
}

/// `WonderStartedChat`: notice of another player's wonder in the chat log.
pub(crate) fn wonder_started_chat(player: &[u8], name_id: i32) {
    use crate::screens::editor_selt::{c_format, EeScreensSeltArg as Arg};
    let mut fmt = EeUWideStringObj::new();
    let mut name = EeUWideStringObj::new();
    wstr::resource(&mut fmt as *mut _ as P, IDS_HAS_STARTED_CONSTRUCTING_WONDER);
    wstr::resource(&mut name as *mut _ as P, i64::from(name_id));
    let out = c_format(fmt.bytes(), &[Arg::Text(player), Arg::Text(name.bytes())]);
    wstr::add_chat_text(&out);
    wstr::free_wide(&mut fmt);
    wstr::free_wide(&mut name);
}

pub(crate) fn goal_dump(goal: usize) -> String {
    if goal == 0 {
        return String::new();
    }
    let host = EeUnitsGoalHost::default();
    ee_sim::units::goal_obj::dump_goal(crate::sim_world::cell(), goal as u64, &host);
    host.context.dump.into_inner()
}
