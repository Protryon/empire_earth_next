//! The calamity class and tile file operations.

use ee_base::fs::{FsFile as _, FsWrite as _, ResultCode as _};
use ee_sim::world::heads::CalamityHead;

/// The class saved by id, or read by id and looked up.
pub fn ee_gamecpp_calamity_io_class(
    sim_world: &ee_sim::World,
    c: &mut CalamityHead,
    file: &mut ee_base::fs::GameFile,
    loading: bool,
) -> i32 {
    if !loading {
        let id = crate::gamecpp::records::calamity_class(c.links.mClass, sim_world).mID;
        return file.write_u32(id as u32).code();
    }
    let mut id: i32 = 0;
    let result = file.read_i32().store_in(&mut id);
    let class = super::calamity_objects::ee_gamecpp_calamity_class_of(&sim_world.calamity_classes, id as u32);
    c.links.mClass = class;
    result
}

/// The place holder's coordinate saved as a long, or read into it.
pub fn ee_gamecpp_calamity_io_tile(
    c: &mut CalamityHead,
    file: &mut ee_base::fs::GameFile,
    loading: bool,
    y: bool,
) -> i32 {
    if !loading {
        let t = c.tail.mTilePlaceHolder1;
        return file.write_u32(if y { t.mY } else { t.mX }).code();
    }
    let mut value: i32 = 0;
    let result = file.read_i32().store_in(&mut value);
    let t = &mut c.tail.mTilePlaceHolder1;
    *(if y { &mut t.mY } else { &mut t.mX }) = value as u32;
    result
}
