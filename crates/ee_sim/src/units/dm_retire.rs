//! Remove an image, yielding only for the destructor of a unit it held last.

use super::{Footprint, Records, Removal};
use crate::ids::DoppelgangerId;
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

impl RecordUpdate<DoppelgangerId> for &mut Retirement<'_> {
    type Output = Option<FinalRelease>;

    fn apply(self, world: &mut crate::World, image: DoppelgangerId) -> Self::Output {
        if !std::mem::replace(&mut self.released, true) {
            let restored = world.map_mut().is_some_and(|map| map.unlink_restored_image(image));
            if let Some(footprint) = self.footprint.take().filter(|_| !restored) {
                footprint.apply(world, image);
            }
            let unit = world.image(image).unit;
            // The destructor still sees the image's link.
            if let Some(last) = unit.and_then(|unit| FinalRelease::take(world, Some(unit))) {
                return Some(last);
            }
        }
        world.remove_doppelganger(image);
        if let Some(next) = self.next.as_mut() {
            next.advance(world);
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
        use crate::units::obj_fields::ImageLink;
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert_unit(Box::new(Unit::new(false)), true);
        let target = world.register_doppelganger(Default::default());
        Links { unit: Some(ImageLink::Live(unit)), ..Default::default() }.apply(&mut world, target);
        let mut retirement = Retirement::new(None, None);
        let last = (&mut retirement).apply(&mut world, target).expect("the final release");
        assert_eq!(last.unit, Some(unit));
        assert_eq!(world.units().holders(key), Some(1)); // the final holder lives through the destructor
        assert_eq!(world.image(target).unit, Some(unit));
        assert!((&mut retirement).apply(&mut world, target).is_none());
        assert!(world.doppelganger(target).is_none());
        let other = world.register_doppelganger(Default::default());
        assert!((&mut retirement).apply(&mut world, target).is_none());
        assert!(world.doppelganger(other).is_some());
    }
}
