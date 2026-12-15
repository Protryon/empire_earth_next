//! The pooled-unit leak report.
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use ee_base::fs::spec::EeFsSpec;
use ee_base::fs::CppFile;

fn write_fs_str(spec: *mut EeFsSpec, s: &[u8]) {
    CppFile(spec.cast()).as_file_mut().write_bytes(s);
}

pub(crate) fn dump_unit_leaks(file: *mut EeFsSpec) {
    // Capture names and action kinds before writing to the filesystem.
    let leaks = crate::sim_world::with_world(|world| {
        let units = world.units();
        units
            .pooled_handles()
            .into_iter()
            .rev()
            .filter_map(|handle| {
                let u = units.get_by_handle(handle)?;
                let cname = u
                    .unit
                    .mUnitClass
                    .and_then(|id| world.class(id))
                    .map(|c| c.name_str().to_owned())
                    .unwrap_or_default();
                let command = ee_sim::units::script::command_kind(world, u.complex.mCommand);
                Some((u.rts.mTileX, u.rts.mTileY, u.rts.mUnitID, command, u.complex.mGrowth, cname))
            })
            .collect::<Vec<_>>()
    });
    write_fs_str(file, b"\n\n**********LEAKED UNITS*********\n\n");
    for (x, y, id, cmd_type, growth, cname) in leaks {
        let raw = ee_sim::units::script::action_name(cmd_type);
        let aname = String::from_utf8_lossy(raw.strip_suffix(b"\0").unwrap_or(raw));
        let line = format!(
            "Leaking Unit: {cname} at ({x},{y}). UnitID: {id} with action:{aname}, with {growth:.6} growth rate\n"
        );
        write_fs_str(file, line.as_bytes());
    }
}
