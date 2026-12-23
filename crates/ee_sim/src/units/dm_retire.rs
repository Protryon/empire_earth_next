//! Remove an image, yielding only for the destructor of a unit it held last.

use super::{Footprint, Records, Removal};
use crate::units::cu_records::FinalRelease;
use crate::units::dop_records::RecordUpdate;

pub(super) struct Retirement<'a> {
    footprint: Option<Footprint>,
    released: bool,
    next: Option<Removal<'a>>,
}

impl<'a> Retirement<'a> {
    pub(super) fn new(footprint: Option<Footprint>, next: Option<Removal<'a>>) -> Self {
        Self { footprint, released: false, next }
    }
}

impl RecordUpdate<u64> for &mut Retirement<'_> {
    type Output = Option<FinalRelease>;

    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        let image = crate::units::obj_fields::doppelganger_id(target);
        if !std::mem::replace(&mut self.released, true) {
            let restored = image.is_some_and(|id| world.map_mut().is_some_and(|map| map.unlink_restored_image(id)));
            if let Some(footprint) = self.footprint.take().filter(|_| !restored) {
                footprint.apply(world, target);
            }
            let unit = world.image(target).unit;
            if unit != 0 {
                // The destructor still sees the image's link.
                if let Some(last) = FinalRelease::take(world, crate::ids::UnitHandle::from_u64(unit)) {
                    return Some(last);
                }
            }
        }
        if let Some(image) = image {
            world.remove_doppelganger(image);
            if let Some(next) = self.next.as_mut() {
                next.advance(world);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Unit;

    #[test]
    fn the_final_release_sees_the_link_and_a_reused_slot_survives() {
        use crate::units::dm_dop::Links;
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(Unit::new(false)), true);
        let id = world.register_doppelganger(Default::default());
        let target = id.to_raw();
        Links { unit: Some(unit), ..Default::default() }.apply(&mut world, target);
        let mut retirement = Retirement::new(None, None);
        let last = (&mut retirement).apply(&mut world, target).expect("the final release");
        assert_eq!(last.unit, crate::ids::UnitHandle::from_u64(unit));
        assert_eq!(world.units().holders(key), Some(1)); // the final holder lives through the destructor
        assert_eq!(world.image(target).unit, unit);
        assert!((&mut retirement).apply(&mut world, target).is_none());
        assert!(world.doppelganger(id).is_none());
        let other = world.register_doppelganger(Default::default());
        assert!((&mut retirement).apply(&mut world, target).is_none());
        assert!(world.doppelganger(other).is_some());
    }
}
