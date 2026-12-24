//! Resolve only the requested records. Collection snapshots own their
//! contents so the World is released before the first primitive write.
use crate::ids::UnitHandle;
use crate::units::dop_records::{RecordUpdate, UnitEdit};
use crate::units::save_prim::SaveIo;
use crate::units::unit_save::*;
use crate::world::view::UnitView;

/// `(unsigned long)-1`, the original's "no unit" id
const NONE: u32 = u32::MAX;

/// A section's values gathered from one World borrow, then written through the host (no view across its calls).
pub(super) enum Section {
    /// `long` count, then the `unsigned long` ids (the cargo, the held units)
    Ids(Vec<u32>),
    /// `long` count, then `long`s (the unit variables)
    Longs(Vec<i64>),
    /// `long` count, then (`long` technology, `unsigned long` flag) (the build queue)
    BuildQueue(Vec<(i64, i64)>),
    /// `unsigned long` count, then (`long` x, `long` y) (the bounded path tiles)
    Tiles(Vec<(i64, i64)>),
    /// `unsigned long` count (the list's own), then the `unsigned long` ids (the contacts)
    Contacts(u64, Vec<u32>),
}

/// An absent link needs no work. A stale link still needs clearing after
/// the release phase, but must never dereference its replacement.
#[derive(Clone, Copy)]
pub(super) enum RetainedLink {
    LastAttacker,
    Owner,
}
impl RetainedLink {
    pub(super) fn clear(self) -> UnitEdit {
        match self {
            Self::LastAttacker => UnitEdit::ClearLastAttacker,
            Self::Owner => UnitEdit::ClearOwner,
        }
    }

    fn retained_in(self, world: &crate::World, source: UnitHandle) -> Option<Option<UnitHandle>> {
        let cx = &world.units().get_by_handle(source)?.complex;
        let id = match self {
            Self::LastAttacker => cx.last_attacker,
            Self::Owner => cx.owner,
        }?;
        Some(world.units().key_of(id))
    }
}

/// Only a final release requires the original link to remain visible for
/// a destructor. Otherwise clear the link in the same edit that found it.
impl RecordUpdate for RetainedLink {
    type Output = Option<super::cu_records::FinalRelease>;
    fn apply(self, world: &mut crate::World, source: UnitHandle) -> Self::Output {
        let handle = self.retained_in(world, source)?;
        if let Some(last) = super::cu_records::FinalRelease::take(world, handle) {
            return Some(last);
        }
        self.clear().apply(super::rec::unit_mut_in(world, source)?);
        None
    }
}

/// The serialized id of a linked unit. Stale links have the same sentinel as missing links.
fn saved_unit_id(world: &crate::World, id: Option<crate::ids::UnitId>) -> u32 {
    id.and_then(|id| world.units().get(id)).map_or(NONE, |o| o.rts.unit_id)
}

pub(super) fn maximum(world: &crate::World, u: &UnitView<'_>, key: Maximum) -> Option<i64> {
    if !u.is_unit() {
        return None;
    }
    Some(match key {
        Maximum::HitPoints => u.stats()?.upgrade().fields.max_hit_points as i64,
        Maximum::FlightTime => u.stats()?.upgrade().fields.flight_time as i64,
        Maximum::Power => u.stats()?.upgrade().fields.power as i64,
        Maximum::Garrison => u.class_in(world)?.unit_class().fields.garrison_capacity as i64,
    })
}
pub(super) fn saved_id(world: &crate::World, u: &UnitView<'_>, key: SavedId) -> Option<i64> {
    if !u.is_complex() {
        return None;
    }
    let id = match key {
        SavedId::Frame => u.model_frame() as u32,
        SavedId::LauncherClass => {
            u.launcher_class_id().and_then(|id| world.class(id)).map(|c| c.fields.unit_type).unwrap_or_default()
        }
        SavedId::PatrolGroup => match u.patrol_group_id() {
            None => NONE,
            Some(id) => world.patrol_groups().get(id).map_or(0, |g| g.id()),
        },
        SavedId::PreviousPart => saved_unit_id(world, u.previous_part_id()),
        SavedId::NextPart => saved_unit_id(world, u.next_part_id()),
        SavedId::HomeBase => saved_unit_id(world, u.home_base_id()),
        SavedId::Container => match u.container_id().and_then(|id| UnitView::from_world_id(world, id)) {
            Some(c) if c.class_in(world)?.unit_class().fields.transport_capacity != 0 => c.id(),
            _ => NONE,
        },
        SavedId::Command => u.command_type() as u32,
        SavedId::GatheredResource => saved_unit_id(world, u.gathered_resource_id()),
        SavedId::LastAttacker => saved_unit_id(world, u.last_attacker_id()),
        SavedId::BlockingUnit => saved_unit_id(world, u.complex_fields().blocking_unit),
        SavedId::Owner => saved_unit_id(world, u.owner_id()),
        SavedId::Mine => saved_unit_id(world, u.mine_id()),
        SavedId::Herd => world.areas().herd_fields(u.complex_fields().herd).map_or(0, |f| u32::from(f.id)),
        SavedId::Holder => saved_unit_id(world, u.holder_id()),
        SavedId::Behavior => u.behavior_id().filter(|b| b.raw() < 8).map_or(8, |b| u32::from(b.raw())),
        SavedId::LastResource => saved_unit_id(world, u.last_resource_id()),
        SavedId::ConversionEffect => return Some(i64::from(u.conversion_effect() as i32)),
        SavedId::HealEffect => return Some(i64::from(u.heal_effect() as i32)),
    };
    Some(i64::from(id))
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Collection {
    BuildQueue,
    Cargo,
    HeldUnits,
    UnitVariables,
    BoundedPathTiles,
    Contacts,
}
pub(super) fn section(world: &crate::World, u: &UnitView<'_>, index: Collection) -> Option<Section> {
    if !u.is_complex() {
        return None;
    }
    let ids_from_unit_ids = |unit_ids: &[Option<crate::ids::UnitId>]| -> Option<Vec<u32>> {
        unit_ids.iter().map(|&id| Some(world.units().get(id?)?.rts.unit_id)).collect()
    };
    Some(match index {
        Collection::BuildQueue => Section::BuildQueue(u.build_queue()),
        Collection::Cargo => Section::Ids(ids_from_unit_ids(&u.complex_fields().cargo)?),
        Collection::HeldUnits => Section::Ids(ids_from_unit_ids(u.held_unit_ids())?),
        Collection::UnitVariables => Section::Longs(u.unit_variables()),
        Collection::BoundedPathTiles => Section::Tiles(u.bounded_path_tiles()),
        Collection::Contacts => {
            let contacts = world.units().get(u.unit_id()?)?.contacts();
            let ids =
                contacts.iter().map(|&h| Some(world.units().get_by_handle(h)?.rts.unit_id)).collect::<Option<_>>()?;
            Section::Contacts(contacts.len() as u64, ids)
        }
    })
}
impl Section {
    pub(super) fn write(self, file: &mut impl SaveIo) -> i32 {
        match self {
            Section::Ids(v) => {
                let mut r = file.write_long(v.len() as i32);
                for id in v {
                    if r != 0 {
                        break;
                    }
                    r = file.write_ulong(id);
                }
                r
            }
            Section::Longs(v) => {
                let mut r = file.write_long(v.len() as i32);
                for x in v {
                    if r != 0 {
                        break;
                    }
                    r = file.write_long(x as i32);
                }
                r
            }
            Section::BuildQueue(v) => {
                let mut r = file.write_long(v.len() as i32);
                for (tech, flag) in v {
                    if r != 0 {
                        break;
                    }
                    r = file.write_long(tech as i32);
                    if r == 0 {
                        // `unsigned long theSecond = flag` (a long)
                        r = file.write_ulong(flag as u32);
                    }
                }
                r
            }
            Section::Tiles(v) => {
                let mut r = file.write_ulong(v.len() as u32);
                for (x, y) in v {
                    if r != 0 {
                        break;
                    }
                    r = file.write_long(x as i32);
                    if r == 0 {
                        r = file.write_long(y as i32);
                    }
                }
                r
            }
            Section::Contacts(count, v) => {
                let mut r = file.write_ulong(count as u32);
                for id in v {
                    if r != 0 {
                        break;
                    }
                    r = file.write_ulong(id);
                }
                r
            }
        }
    }
}
#[cfg(test)]
#[path = "unit_save_views_tests.rs"]
mod tests;
