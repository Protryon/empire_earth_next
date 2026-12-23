//! Build fog-of-war images under the same borrow that publishes each
//! footprint. Media, minimap and replacement callbacks can mutate the
//! records, so resume by handle after each of those boundaries.

use super::{Footprint, HiddenTile, ImageManager, ImageSource, Origin, Records, ShownTile, Unseen};
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::dm_dop::ImageMedia;
use crate::units::dop_file::{PlaceImage, PreparedImage};
use crate::units::dop_records::{NewImage, RecordUpdate};

pub(super) trait ImageStore: Records {
    fn create_image(&mut self, source: ImageSource) -> Created;
    fn place_image(&mut self, image: u64, place: PlaceImage);
    fn change_tiles(&mut self, image: u64, footprint: Footprint);
}

pub(super) struct Created {
    pub id: u64,
    pub media: Option<ImageMedia>,
    pub place: Option<PlaceImage>,
}

impl ImageStore for crate::World {
    fn create_image(&mut self, ImageSource { unit, player }: ImageSource) -> Created {
        let image = NewImage::Live.apply(self, UnitHandle::from_u64(unit));
        let id = image.id;
        match image.initialize(self, UnitHandle::from_u64(unit), PlayerHandle::from_u64(player)) {
            PreparedImage::Simple(media, place) => {
                Created { id, media: media.model.is_some().then_some(media), place: Some(place) }
            }
            PreparedImage::Complex((assets, graphic)) => {
                Created { id, media: graphic.map(|g| ImageMedia { unit, model: Some((assets, g.raw())) }), place: None }
            }
        }
    }
    fn place_image(&mut self, image: u64, place: PlaceImage) {
        place.apply(self, image);
    }
    fn change_tiles(&mut self, image: u64, footprint: Footprint) {
        footprint.apply(self, image);
    }
}

pub(super) enum Images {
    Unseen(u64),
    Single { source: ImageSource, current: bool, airport: bool },
    Hidden(HiddenTile),
}

pub(in crate::units) enum PublicationStep {
    Create,
    AfterMedia { image: u64, place: Option<PlaceImage> },
    AfterMarker(u64),
}

pub(in crate::units) enum Event {
    Retire(ShownTile),
    Media { media: ImageMedia, image: u64, place: Option<PlaceImage> },
    Marker { image: u64, unit: u64, airport: bool },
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
                Images::Hidden(h) => (ImageSource { unit: h.part, player: h.player }, h.viewer.current, h.airport),
                Images::Single { source, current, airport } => (*source, *current, *airport),
                Images::Unseen(_) => unreachable!(),
            };
            let (image, place, marked) = match step {
                PublicationStep::AfterMarker(image) => (image, None, true),
                PublicationStep::AfterMedia { image, place } => (image, place, false),
                PublicationStep::Create => {
                    let Created { id, media, place } = store.create_image(source);
                    if let Some(media) = media {
                        return Some(Event::Media { media, image: id, place });
                    }
                    (id, place, false)
                }
            };
            if let Some(place) = place {
                store.place_image(image, place);
            }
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
            Event::Media { media, image, place } => {
                h.media(media, true, sim_world);
                PublicationStep::AfterMedia { image, place }
            }
            Event::Marker { image, unit, airport } => {
                h.add_marker(image, unit, airport, sim_world);
                PublicationStep::AfterMarker(image)
            }
        }
    }
}
