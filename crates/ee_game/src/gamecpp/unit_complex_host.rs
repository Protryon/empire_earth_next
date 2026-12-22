//! The pooled-unit leak report.
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use ee_base::fs::FileHandle;

fn write_fs_str(file: FileHandle, s: &[u8]) {
    let _ = ee_base::fs::FsWrite::write_bytes(&mut { file }, s);
}

pub(crate) fn dump_unit_leaks(file: FileHandle, leaks: Vec<ee_sim::units::player_rest::LeakedUnit>) {
    use ee_sim::units::player_rest::LeakedUnit;
    write_fs_str(file, b"\n\n**********LEAKED UNITS*********\n\n");
    for LeakedUnit { tile: [x, y], id, command: cmd_type, growth, class_name: cname } in leaks {
        let raw = ee_sim::units::script::action_name(cmd_type);
        let aname = String::from_utf8_lossy(raw.strip_suffix(b"\0").unwrap_or(raw));
        let line = format!(
            "Leaking Unit: {cname} at ({x},{y}). UnitID: {id} with action:{aname}, with {growth:.6} growth rate\n"
        );
        write_fs_str(file, line.as_bytes());
    }
}
