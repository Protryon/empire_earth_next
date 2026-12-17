//! The calamity class and tile file operations.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::c_void;

use super::persistent::Pf;
use super::P;

/// The class saved by id, or read by id and looked up.
pub fn ee_gamecpp_calamity_io_class(
    manager: &ee_sim::tech::calamity_record::Calamities,
    calamity: *mut c_void,
    file: ee_base::fs::FileHandle,
    loading: bool,
) -> i32 {
    let (c, f) = (calamity as P, file);
    if !loading {
        let id = crate::gamecpp::records::calamity_class(crate::gamecpp::records::calamity_links(c).mClass).mID;
        return Pf(f).write_ulong(id as u32) as i32;
    }
    let mut id: i32 = 0;
    let result = Pf(f).read_long(&mut id) as i32;
    let class = super::calamity_objects::ee_gamecpp_calamity_class_of(manager, id as u32).expose_provenance();
    crate::gamecpp::records::edit_calamity(c, |h| h.links.mClass = class);
    result
}

/// The place holder's coordinate saved as a long, or read into it.
pub fn ee_gamecpp_calamity_io_tile(
    calamity: *mut c_void,
    file: ee_base::fs::FileHandle,
    loading: bool,
    y: bool,
) -> i32 {
    let c = calamity as P;
    if !loading {
        let t = crate::gamecpp::records::with_calamity(c, |h| h.tail.mTilePlaceHolder1);
        return Pf(file).write_long(if y { t.mY } else { t.mX } as i32) as i32;
    }
    let mut value: i32 = 0;
    let result = Pf(file).read_long(&mut value) as i32;
    crate::gamecpp::records::edit_calamity(c, |h| {
        let t = &mut h.tail.mTilePlaceHolder1;
        *(if y { &mut t.mY } else { &mut t.mX }) = value as u32;
    });
    result
}
