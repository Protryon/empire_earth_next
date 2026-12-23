//! Remove an image, yielding only for media and last-holder callbacks.
//! The pool destructor clears the links again after the first model unload.
//! That callback may have installed another source or retired the image.

use super::{Footprint, Records, Removal};
use crate::units::cu_records::FinalRelease;
use crate::units::dm_dop::{ImageMedia, Links};
use crate::units::dop_records::{ModelView, RecordEdit, RecordUpdate, RetireImage};
use crate::world::unit_class_fields::GraphicObjectHandle;

#[derive(Clone, Copy)]
enum Pass {
    Detach,
    Destructor,
}

enum Stage {
    Start(Option<Footprint>),
    Release(Pass, u64),
    Clear,
    ResetModel,
    Retire(RetireImage),
}

pub(super) enum Delivery {
    Media(ImageMedia),
    Final(FinalRelease),
    Model(std::sync::Arc<crate::tech::area_records::AreaRecords>, GraphicObjectHandle),
}

pub(super) struct Retirement<'a> {
    stage: Stage,
    assets: Option<std::sync::Arc<crate::tech::area_records::AreaRecords>>,
    next: Option<Removal<'a>>,
}

impl<'a> Retirement<'a> {
    fn begin_pass(&mut self, world: &crate::World, target: u64, pass: Pass) -> Option<Delivery> {
        let image = world.image(target);
        self.stage = Stage::Release(pass, image.unit);
        if image.unit != 0 && !image.complex {
            let media = ImageMedia::read(world, image.unit, false);
            if media.model.is_some() {
                return Some(Delivery::Media(media));
            }
        }
        None
    }

    pub(super) fn new(footprint: Option<Footprint>, next: Option<Removal<'a>>) -> Self {
        Self { stage: Stage::Start(footprint), next, assets: None }
    }
}

impl RecordUpdate<u64> for &mut Retirement<'_> {
    type Output = Option<Delivery>;

    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        // Both model unloads belong to the original image's session.
        let assets = self.assets.get_or_insert_with(|| world.shared.areas.clone()).clone();
        loop {
            match std::mem::replace(&mut self.stage, Stage::Retire(RetireImage::AfterUnload)) {
                Stage::Start(footprint) => {
                    let restored = crate::ids::DoppelgangerId::from_raw(target)
                        .is_some_and(|id| world.map_mut().is_some_and(|map| map.unlink_restored_image(id)));
                    if let Some(footprint) = footprint.filter(|_| !restored) {
                        footprint.apply(world, target);
                    }
                    if let Some(media) = self.begin_pass(world, target, Pass::Detach) {
                        return Some(media);
                    }
                }
                Stage::ResetModel => {
                    ImageEdit::Model(ModelView::Unloaded).apply(world, target);
                    if let Some(media) = self.begin_pass(world, target, Pass::Destructor) {
                        return Some(media);
                    }
                }
                Stage::Release(pass, unit) => {
                    self.stage = match pass {
                        Pass::Detach => Stage::Clear,
                        Pass::Destructor => Stage::Retire(RetireImage::Unlink),
                    };
                    if unit != 0 {
                        if let Some(last) = FinalRelease::take(world, crate::ids::UnitHandle::from_u64(unit)) {
                            return Some(Delivery::Final(last));
                        }
                    }
                }
                Stage::Clear => {
                    if let Some(fields) = Links::CLEAR.apply(world, target).complex {
                        self.stage = Stage::ResetModel;
                        if !fields.mModel.is_null() {
                            return Some(Delivery::Model(assets, fields.mModel));
                        }
                    } else {
                        self.stage = Stage::Retire(RetireImage::Unlink);
                    }
                }
                Stage::Retire(step) => {
                    if target != 0 {
                        if let Some(model) = step.apply(world, target) {
                            return Some(Delivery::Model(assets, model));
                        }
                        if let Some(next) = self.next.as_mut() {
                            next.advance(world);
                        }
                    }
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{unit_class_upgrade::UnitClassUpgrade, Unit};

    #[test]
    fn simple_media_precedes_the_final_release_and_both_see_the_link() {
        let mut world = crate::World::new();
        let mut source = Box::new(Unit::new(false));
        source.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(UnitClassUpgrade::new(None)));
        let (key, unit) = world.units_mut().insert(source, true);
        let id = world.register_doppelganger(Default::default());
        let target = id.to_raw();
        Links { unit: Some(unit), ..Default::default() }.apply(&mut world, target);
        let mut retirement = Retirement::new(None, None);
        let Some(Delivery::Media(media)) = (&mut retirement).apply(&mut world, target) else {
            panic!("missing simple media");
        };
        assert_eq!(media.unit, unit);
        assert_eq!(world.units().holders(key), Some(1));
        assert_eq!(world.image(target).unit, unit);
        let Some(Delivery::Final(last)) = (&mut retirement).apply(&mut world, target) else {
            panic!("missing final release");
        };
        assert_eq!(last.unit, crate::ids::UnitHandle::from_u64(unit));
        assert_eq!(world.units().holders(key), Some(1)); // the final holder lives through the destructor
        assert_eq!(world.image(target).unit, unit);
        assert!((&mut retirement).apply(&mut world, target).is_none());
        assert!(world.doppelganger(id).is_none());
    }

    #[test]
    fn model_unload_can_install_a_second_link_and_its_release_can_install_another_model() {
        let mut world = crate::World::new();
        let (first, unit) = world.units_mut().insert(Box::new(Unit::new(false)), true);
        world.units_mut().add_holder(first);
        let (second, replacement) = world.units_mut().insert(Box::new(Unit::new(false)), true);
        let id = world.register_doppelganger(Default::default());
        let target = id.to_raw();
        let image = world.doppelganger_mut(id).unwrap();
        image.base.mIsComplex = true;
        image.complex.mModel = GraphicObjectHandle::from_raw(40);
        image.complex.mFrame = 77;
        image.complex.mTransformation.m[1][3] = 5.;
        image.complex.mIsFoundation = true;
        Links { unit: Some(unit), ..Default::default() }.apply(&mut world, target);
        let mut retirement = Retirement::new(None, None);
        let Some(Delivery::Model(_, model)) = (&mut retirement).apply(&mut world, target) else {
            panic!("missing unload");
        };
        assert_eq!(model.raw(), 40);
        assert_eq!(world.image(target).unit, 0);
        assert_eq!(world.doppelganger(id).unwrap().complex.mFrame, 77);
        assert_eq!(world.units().holders(first), Some(1));
        Links { unit: Some(replacement), ..Default::default() }.apply(&mut world, target);
        let Some(Delivery::Final(last)) = (&mut retirement).apply(&mut world, target) else {
            panic!("missing second release");
        };
        assert_eq!(last.unit, crate::ids::UnitHandle::from_u64(replacement));
        assert_eq!(world.units().holders(second), Some(1));
        let record = &mut world.doppelganger_mut(id).unwrap().complex;
        assert_eq!((record.mTileX, record.mTileY, record.mFrame), (-10000, -10000, 0));
        assert_eq!(record.mTransformation.m[1][3], 5.);
        assert!(record.mModel.is_null() && !record.mIsFoundation);
        record.mModel = GraphicObjectHandle::from_raw(99);
        let Some(Delivery::Model(_, model)) = (&mut retirement).apply(&mut world, target) else {
            panic!("missing destructor unload");
        };
        assert_eq!(model.raw(), 99);
        assert_eq!(world.image(target).unit, 0);
        world.remove_doppelganger(id).unwrap();
        let other = world.register_doppelganger(Default::default());
        assert!((&mut retirement).apply(&mut world, target).is_none());
        assert!(world.doppelganger(other).is_some());
    }
}
