//! Build fog-of-war images under the same borrow that publishes each
//! footprint. Minimap and replacement callbacks can mutate the
//! records, so resume by handle after each of those boundaries.

use super::{Footprint, HiddenTile, ImageManager, ImageSource, Origin, Records, ShownTile, Unseen};
use crate::ids::{DoppelgangerId, UnitHandle};
use crate::units::dop_records::{NewImage, RecordUpdate};

pub(super) trait ImageStore: Records {
    fn create_image(&mut self, source: ImageSource) -> DoppelgangerId;
    fn change_tiles(&mut self, image: DoppelgangerId, footprint: Footprint);
}

impl ImageStore for crate::World {
    fn create_image(&mut self, ImageSource { unit, player }: ImageSource) -> DoppelgangerId {
        let image = NewImage::Live.apply(self, Some(unit));
        let id = image.id;
        image.initialize(self, unit, player);
        id
    }
    fn change_tiles(&mut self, image: DoppelgangerId, footprint: Footprint) {
        footprint.apply(self, image);
    }
}

pub(super) enum Images {
    Unseen(UnitHandle),
    Single { source: ImageSource, current: bool, airport: bool },
    Hidden(HiddenTile),
}

pub(in crate::units) enum PublicationStep {
    Create,
    AfterMarker(DoppelgangerId),
}

pub(in crate::units) enum Event {
    Retire(ShownTile),
    Marker { image: DoppelgangerId, unit: UnitHandle, airport: bool },
}

pub struct ImageWalk {
    images: Images,
}

impl RecordUpdate<PublicationStep> for &mut ImageWalk {
    type Output = Option<Event>;
    fn apply(self, world: &mut crate::World, step: PublicationStep) -> Self::Output {
        self.advance(world, step)
    }
}

impl ImageWalk {
    pub(super) fn new(images: Images) -> Self {
        Self { images }
    }

    pub(super) fn advance(&mut self, store: &mut impl ImageStore, mut step: PublicationStep) -> Option<Event> {
        if let Images::Unseen(unit) = self.images {
            let Unseen { player, shown, current, airport } = Unseen::prepare(store, unit)?;
            let source = ImageSource { unit, player };
            self.images = Images::Single { source, current, airport };
            if let Some(mut shown) = shown {
                shown.replacement = Some(source);
                return Some(Event::Retire(shown));
            }
        }

        loop {
            let (source, current, airport) = match &self.images {
                Images::Hidden(h) => {
                    let unit = h.part.expect("a hidden tile stops at a part");
                    (ImageSource { unit, player: h.player }, h.viewer.current, h.airport)
                }
                Images::Single { source, current, airport } => (*source, *current, *airport),
                Images::Unseen(_) => unreachable!(),
            };
            let (image, marked) = match step {
                PublicationStep::AfterMarker(image) => (image, true),
                PublicationStep::Create => (store.create_image(source), false),
            };
            if current && !marked {
                return Some(Event::Marker { image, unit: source.unit, airport });
            }
            store.change_tiles(image, Footprint { origin: Origin::Unit(source.unit), runways: airport, add: true });
            // Link before advancing so a duplicate roster entry sees the new image.
            let Images::Hidden(hidden) = &mut self.images else { return None };
            if !hidden.advance(store) {
                return None;
            }
            step = PublicationStep::Create;
        }
    }

    pub(super) fn resume(
        &mut self,
        h: &mut impl ImageManager,
        event: Event,
        sim_world: &mut crate::World,
    ) -> PublicationStep {
        match event {
            Event::Retire(shown) => {
                let (airport, current) = shown.remove(h, sim_world).expect("replacement after final removal");
                let Images::Single { source, .. } = self.images else { unreachable!() };
                self.images = Images::Single { source, airport, current };
                PublicationStep::Create
            }
            Event::Marker { image, unit, airport } => {
                h.add_marker(image, unit, airport, sim_world);
                PublicationStep::AfterMarker(image)
            }
        }
    }
}
