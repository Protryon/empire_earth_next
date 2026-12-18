//! Scenario localization and text stream ownership at the editor boundary.
use crate::screens::panel_groups::{c_printf, PrintArg};
use ee_sim::scenario::text_file::{Action, ErrorArgs, Transfer};

pub(crate) fn transfer_text(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    view: Option<ee_sim::world::WorldView<'_>>,
    manager: Option<ee_sim::ids::ScenarioManagerId>,
    file: &mut ee_base::fs::spec::FileSpec,
    action: Action,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut transfer = Transfer::new(view, manager, file, action);
    let mut pending = None;
    loop {
        match transfer.resume(sim_world, pending.take()) {
            Ok(status) => return status,
            Err(error) => {
                let (resource, args) = error.details();
                pending = Some(format(resource, args));
            }
        }
    }
}

fn format(resource: u16, args: ErrorArgs<'_>) -> Vec<u8> {
    let mut fmt = ee_base::util::strings::resource_string_for_get(resource).unwrap_or_else(|| {
        ee_base::error::record_native_error(1814);
        Vec::new()
    });
    if let Some(pos) = fmt.iter().position(|&b| b == 0) {
        fmt.truncate(pos);
    }
    let args = match args {
        ErrorArgs::Id(id, line) => [PrintArg::Number(i64::from(id)), PrintArg::Text(line)],
        ErrorArgs::Name(line, name) => [PrintArg::Text(line), PrintArg::Text(name)],
    };
    c_printf(&fmt, &args)
}
