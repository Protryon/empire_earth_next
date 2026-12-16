//! Build fog-of-war images under the same borrow that publishes each
//! footprint. Media, minimap and replacement callbacks can mutate the
//! records, so resume by handle after each of those boundaries.

use super::{Footprint, HiddenTile, ImageManager, ImageSource, Origin, Records, ShownTile, Unseen};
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
        let image = NewImage::Live.apply(self, unit);
        let id = image.id;
        match image.initialize(self, unit, player) {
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

enum Resume {
    Media { image: u64, place: Option<PlaceImage> },
    Marker(u64),
}

pub(super) enum Event {
    Retire(ShownTile),
    Media(ImageMedia),
    Marker { image: u64, unit: u64, airport: bool },
}

pub struct ImageWalk {
    images: Images,
    pending: Option<Resume>,
}

impl ImageWalk {
    pub(super) fn new(images: Images) -> Self {
        Self { images, pending: None }
    }

    pub(super) fn advance(&mut self, store: &mut impl ImageStore) -> Option<Event> {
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
            let (image, place, marked) = match self.pending.take() {
                Some(Resume::Marker(image)) => (image, None, true),
                Some(Resume::Media { image, place }) => (image, place, false),
                None => {
                    let Created { id, media, place } = store.create_image(source);
                    if let Some(media) = media {
                        self.pending = Some(Resume::Media { image: id, place });
                        return Some(Event::Media(media));
                    }
                    (id, place, false)
                }
            };
            if let Some(place) = place {
                store.place_image(image, place);
            }
            if current && !marked {
                self.pending = Some(Resume::Marker(image));
                return Some(Event::Marker { image, unit: source.unit, airport });
            }
            store.change_tiles(image, Footprint { origin: Origin::Unit(source.unit), runways: airport, add: true });
            // Link before advancing so a duplicate roster entry sees the new image.
            let Images::Hidden(hidden) = &mut self.images else { return None };
            if !hidden.advance(store) {
                return None;
            }
        }
    }

    pub(super) fn resume(&mut self, h: &mut impl ImageManager, event: Event) {
        match event {
            Event::Retire(shown) => {
                let (airport, current) = shown.remove(h).expect("replacement after final removal");
                let Images::Single { source, .. } = self.images else { unreachable!() };
                self.images = Images::Single { source, airport, current };
            }
            Event::Media(media) => h.media(media, true),
            Event::Marker { image, unit, airport } => h.add_marker(image, unit, airport),
        }
    }
}
