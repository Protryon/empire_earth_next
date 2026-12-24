//! The calamity class and tile file operations.

use ee_base::fs::{FsFile as _, FsWrite as _, ResultCode as _};
use ee_sim::ids::CalamityId;
use ee_sim::world::heads::CalamityHead;

/// The class saved by id, or read by id and looked up.
pub fn ee_gamecpp_calamity_io_class(
    sim_world: &ee_sim::World,
    c: &mut CalamityHead,
    file: &mut ee_base::fs::GameFile,
    loading: bool,
) -> i32 {
    if !loading {
        let id = crate::gamecpp::records::calamity_class(c.links.class, sim_world).id;
        return file.write_u32(id as u32).code();
    }
    let mut id: i32 = 0;
    let result = file.read_i32().store_in(&mut id);
    let classes = &sim_world.calamity_classes;
    let calamity = u16::try_from(id).ok().map(CalamityId::new);
    c.links.class = calamity.and_then(|id| super::calamity_objects::ee_gamecpp_calamity_class_of(classes, id));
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
        let t = c.tail.tile_place_holder1;
        return file.write_u32(if y { t.y } else { t.x }).code();
    }
    let mut value: i32 = 0;
    let result = file.read_i32().store_in(&mut value);
    let t = &mut c.tail.tile_place_holder1;
    *(if y { &mut t.y } else { &mut t.x }) = value as u32;
    result
}
