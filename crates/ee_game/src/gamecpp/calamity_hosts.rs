//! The calamity class and tile file operations.

use super::persistent::Pf;
use ee_sim::ids::CalamityClassHandle;
use ee_sim::world::heads::CalamityHead;

/// The class saved by id, or read by id and looked up.
pub fn ee_gamecpp_calamity_io_class(
    classes: &ee_sim::tech::calamity_record::CalamityClasses,
    c: &mut CalamityHead,
    file: ee_base::fs::FileHandle,
    loading: bool,
) -> i32 {
    let f = file;
    if !loading {
        let id = crate::gamecpp::records::calamity_class(CalamityClassHandle::opt_raw(c.links.mClass)).mID;
        return Pf(f).write_ulong(id as u32) as i32;
    }
    let mut id: i32 = 0;
    let result = Pf(f).read_long(&mut id) as i32;
    let class = super::calamity_objects::ee_gamecpp_calamity_class_of(classes, id as u32);
    c.links.mClass = class;
    result
}

/// The place holder's coordinate saved as a long, or read into it.
pub fn ee_gamecpp_calamity_io_tile(c: &mut CalamityHead, file: ee_base::fs::FileHandle, loading: bool, y: bool) -> i32 {
    if !loading {
        let t = c.tail.mTilePlaceHolder1;
        return Pf(file).write_long(if y { t.mY } else { t.mX } as i32) as i32;
    }
    let mut value: i32 = 0;
    let result = Pf(file).read_long(&mut value) as i32;
    let t = &mut c.tail.mTilePlaceHolder1;
    *(if y { &mut t.mY } else { &mut t.mX }) = value as u32;
    result
}
