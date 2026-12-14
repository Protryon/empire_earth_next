//! Complex unit callbacks for game services.
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use ee_sim::units::cu_body::ComplexService;

use ee_base::fs::spec::EeFsSpec;
use ee_base::fs::CppFile;

use crate::gamecpp::records::{self as rec};
use crate::gamecpp::wstr;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    pub(crate) use crate::screens::civ_whole_ffi::ee_screens_aem_collect;
}

pub(crate) fn insurance_notice(player: u64, text: &[u8]) {
    wstr::add_chat_line(crate::gamecpp::pcolor(player as usize), b"", text, 5000, 2);
}

fn write_fs_str(spec: *mut EeFsSpec, s: &[u8]) {
    CppFile(spec.cast()).as_file_mut().write_bytes(s);
}

pub(crate) fn dump_unit_leaks(file: *mut EeFsSpec) {
    let handles = rec::with_units(ee_sim::world::unit::Units::pooled_handles);
    write_fs_str(file, b"\n\n**********LEAKED UNITS*********\n\n");
    for handle in handles.into_iter().rev() {
        let lu = handle as usize;
        let Some((x, y, id, cmd, growth)) = rec::try_with_unit(lu, |unit| {
            (unit.rts.mTileX, unit.rts.mTileY, unit.rts.mUnitID, unit.complex.mCommand, unit.complex.mGrowth)
        }) else {
            continue;
        };
        let cname = rec::try_with_unit_class(lu, |class| class.name_str().to_owned()).unwrap_or_default();
        let cmd_type =
            ee_sim::units::script::action_kind(ee_sim::ids::ActionHandle::opt_raw(cmd) as u64).unwrap_or_default();
        let raw = ee_sim::units::script::action_name(cmd_type);
        let aname = String::from_utf8_lossy(raw.strip_suffix(b"\0").unwrap_or(raw));
        let line = format!(
            "Leaking Unit: {cname} at ({x},{y}). UnitID: {id} with action:{aname}, with {growth:.6} growth rate\n"
        );
        write_fs_str(file, line.as_bytes());
    }
}

pub(crate) fn service(request: ComplexService<'_>) {
    match request {
        ComplexService::Create { heap, unit } => {
            #[cfg(not(test))]
            {
                *unit = super::unit_objs::create_complex(heap);
            }
        }
        ComplexService::Delete { unit } => {
            #[cfg(not(test))]
            super::unit_objs::delete_complex(unit);
        }
        ComplexService::UpdateJit => super::msg_direct::ui_update_jit(),
        ComplexService::Replant { unit_id } => {
            let msg = super::mrecord::new_record(
                ee_sim::message_ids::EEMessageID::kMessageReplantFarms as u8,
                &[super::mrecord::EeGamecppMrValue::integer(i64::from(unit_id))],
            );
            super::net::global().local_input(msg, 0xff);
        }
        ComplexService::Collect { unit, radius, point: [x, y], player } => {
            #[cfg(not(test))]
            sys::ee_screens_aem_collect(radius, x, y, player, unit as usize);
        }
        ComplexService::Template { effect, result } => {
            *result = crate::screens::area_effect_obj::affecting_template(effect.raw());
        }
    }
}
