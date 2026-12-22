//! Unit placement and movement for `SewKind::PlaceUnit` and `SewKind::MoveUnit`.
//! - the placement queues a unit for each placeable ghost (a building on its tiles, a unit boarding the fitting
//!   transport under the mouse; a blocked granary ghost among others cancels all; an airport's ghost ends the list),
//!   then creates them: each pitched with the terrain when its class pitches (the pitch kept for the next units, as
//!   the original's), turned to its yaw, made, built and powered, loaded into its transport;
//! - the move picks a unit up (every part), lifts it off the map and shows its ghost at the mouse; put down, each part
//!   goes where its ghost is (into a transport under the mouse, or on its tile pitched and levelled, an airport's
//!   parts aligned); cancelled, the picked-up unit is deleted.
//!
//! Units are held by their saved id and referenced while held. The world is the host's ([`PlacementHost`]).

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_sim::ids::{ClassId, PlayerId, SavedUnitId, UnitId};
use ee_sim::unit_ids::EEUnitTypeID::{
    kUnitTypeAirport, kUnitTypeCameraObject, kUnitTypeGranary, kUnitTypeGranaryImproved,
};
use ee_sim::units::cls_dispatch::{class_flies_over, class_is_land_building};
use ee_sim::world::Unit;
use ee_sim::World;

/// A placement ghost with the facts of its class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    pub can_place: bool,
    pub class: ClassId,
    pub tile: [i32; 2],
    pub tile_size: i32,
    pub animation: i32,
    pub t: GeTransformation,
    /// Stands where the ghost is, not on a corner tile: at most one tile large and no land building.
    pub small: bool,
    pub airport: bool,
    pub granary: bool,
    /// The cruise altitude of a class that flies over.
    pub altitude: Option<f32>,
}

impl Default for Ghost {
    /// What a moved part without a ghost of its own goes by: the map's corner.
    fn default() -> Self {
        Self {
            can_place: false,
            class: ClassId::new(0),
            tile: [0; 2],
            tile_size: 0,
            animation: 0,
            t: GeTransformation::IDENTITY,
            small: false,
            airport: false,
            granary: false,
            altitude: None,
        }
    }
}

impl Ghost {
    /// The ghost at `index`; none past the last one.
    pub(crate) fn read(world: &World, index: usize) -> Option<Self> {
        let ghost = ee_sim::units::obj_fields::GhostKey::Index(index).snapshot_in(world)?;
        let id = ClassId::new(ghost.class.kind as u16);
        let class = world.class(id)?;
        let (fields, handle) = (&class.fields, class.as_handle());
        let kind = fields.mUnitType;
        Some(Self {
            can_place: ghost.fields.mCanPlace,
            class: id,
            tile: [ghost.fields.mTileX, ghost.fields.mTileY],
            tile_size: ghost.class.size as i32,
            animation: ghost.fields.mAnimation,
            t: ghost.transformation,
            small: fields.mTileSize <= 1 && !class_is_land_building(handle, world),
            airport: kind == kUnitTypeAirport as u32,
            granary: kind == kUnitTypeGranary as u32 || kind == kUnitTypeGranaryImproved as u32,
            altitude: class_flies_over(handle, world).then_some(fields.mCruiseAltitude),
        })
    }
}

/// Whose transports a unit may board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boarding {
    Player(PlayerId),
    /// The player of this unit.
    OwnerOf(SavedUnitId),
}

/// The complex unit of `under` when a unit of `class` may board it: a transport of `player` with room for the class.
pub(crate) fn transport(world: &World, under: &Unit, player: Option<PlayerId>, class: ClassId) -> Option<UnitId> {
    let id = under.unit.mComplexUnit?;
    let carrier = world.units().get(id)?;
    let passenger = &world.class(class)?.fields;
    let fits = carrier.rts.mPlayer == player
        && world.class(under.unit.mUnitClass?)?.fields.mTransportCapacity > 0
        && carrier.complex.mCargoRoom >= passenger.mWeight
        && ee_sim::units::cls_answers::ee_units_cls_can_enter(
            passenger,
            &world.class(carrier.unit.mUnitClass?)?.fields,
        ) != 0;
    fits.then_some(id)
}

/// The complex unit of a moved part, with the facts that say how it is put down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovedUnit {
    pub location: GeTransformation,
    /// Its class pitches with the terrain and does not fly over.
    pub pitches: bool,
    pub airport: bool,
    /// A land building other than a camera object: the ground is levelled under it.
    pub building: bool,
}

impl MovedUnit {
    /// None for a simple unit.
    pub(crate) fn read(world: &World, unit: &Unit) -> Option<Self> {
        let class = unit.unit.mUnitClass.and_then(|class| world.class(class));
        let complex = world.units().get(unit.unit.mComplexUnit?)?;
        let complex_class = complex.unit.mUnitClass.and_then(|class| world.class(class));
        let is = |kind: u32| complex_class.is_some_and(|class| class.fields.mUnitType == kind);
        Some(Self {
            location: complex.physical_model.location,
            pitches: class
                .is_some_and(|class| class.fields.mPitchesWithTerrain && !class_flies_over(class.as_handle(), world)),
            airport: is(kUnitTypeAirport as u32),
            building: complex_class.is_some_and(|class| class_is_land_building(class.as_handle(), world))
                && !is(kUnitTypeCameraObject as u32),
        })
    }
}

/// Every part of the unit, or the simple unit itself.
pub(crate) fn parts(world: &World, unit: &Unit) -> Vec<UnitId> {
    let Some(first) = unit.unit.mComplexUnit else {
        return world.units().id_of_handle(unit.as_handle()).into_iter().collect();
    };
    std::iter::successors(Some(first), |&part| world.units().get(part)?.complex.mNextPart).collect()
}

/// The complex unit of a new unit with the power of the unit's own stats, when they have any: a linked part can carry
/// stats of its own.
pub(crate) fn unit_power(world: &World, id: UnitId) -> Option<(UnitId, i32)> {
    let unit = &world.units().get(id)?.unit;
    let power = world.upgrade(ee_sim::ids::StatsHandle::opt_u64(unit.mStats))?.fields.mPower;
    (power > 0).then_some((unit.mComplexUnit?, power))
}

/// The world as a placement or a move needs it.
pub trait PlacementHost {
    /// Hold this session's placement lock for the entire operation, including any post.
    fn with_placement<R: Default>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R;
    /// Post the action that owns this placement.
    fn post_placement(&mut self, action: usize);

    fn ghost_count(&self, world: &World) -> usize;
    fn ghost(&self, index: usize, world: &World) -> Option<Ghost>;
    fn clear_ghosts(&mut self, world: &mut World);
    /// Show the ghosts of `unit` at the mouse, turned to `yaw`.
    fn show_ghost(&mut self, unit: SavedUnitId, yaw: f32, world: &mut World);

    /// The height of a tile on the map.
    fn tile_height(&self, tile: [i32; 2], world: &World) -> Option<f32>;
    fn class_pitches(&self, class: ClassId, world: &World) -> bool;
    /// The terrain's pitch under `t`.
    fn terrain_pitch(&self, t: &GeTransformation, world: &World) -> f32;

    /// The transport under the mouse that a unit of `class` may board, referenced.
    fn board(&mut self, boarding: Boarding, class: ClassId, world: &mut World) -> Option<SavedUnitId>;
    fn load_class_media(&mut self, player: PlayerId, class: ClassId, world: &mut World);
    /// Make a queued unit, built and powered, inside its transport when it has one. The media and the transport are
    /// released.
    fn create(&mut self, unit: SepPlaced, world: &mut World);

    /// Reference every part of a unit; none when the unit is gone.
    fn hold_parts(&mut self, unit: SavedUnitId, world: &mut World) -> Vec<SavedUnitId>;
    fn release(&mut self, unit: SavedUnitId, world: &mut World);
    /// Move a unit off the map.
    fn lift(&mut self, unit: SavedUnitId, world: &mut World);
    /// The unit's complex unit; none for a simple unit and for one that is gone.
    fn moved_unit(&self, unit: SavedUnitId, world: &World) -> Option<MovedUnit>;
    /// Load a unit into a transport, select the transport and release it.
    fn load_into(&mut self, unit: SavedUnitId, transport: SavedUnitId, world: &mut World);
    fn move_to(&mut self, unit: SavedUnitId, tile: [i32; 2], world: &mut World);
    fn set_location(&mut self, unit: SavedUnitId, t: &GeTransformation, world: &mut World);
    /// Turn an airport's parts to its facing quarter and level their ground, from the height `z` on; returns the last
    /// height.
    fn align_airport(&mut self, unit: SavedUnitId, z: f32, world: &mut World) -> f32;
    /// Level the ground under a building on `tile`; returns its height.
    fn level_ground(&mut self, unit: SavedUnitId, tile: [i32; 2], z: f32, world: &mut World) -> f32;
    /// Post the deletion of a unit.
    fn delete_unit(&mut self, unit: SavedUnitId, world: &mut World);
}

/// The tile a large ghost puts its unit on: `(unsigned long)(tile - (long)(size * 0.5f)) + 0.5f`.
fn snapped(tile: i32, size: i32) -> f32 {
    let offset = (size as f32 * 0.5) as i32;
    tile.wrapping_sub(offset) as u32 as f32 + 0.5
}

fn set_position(t: &mut GeTransformation, x: f32, y: f32, z: f32) {
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
}

/// One queued unit (`EESEAPlacedUnit`).
#[derive(Clone, Debug, PartialEq)]
pub struct SepPlaced {
    /// The transport it goes into, referenced.
    pub container: Option<SavedUnitId>,
    pub t: GeTransformation,
    pub player: PlayerId,
    pub class: ClassId,
    pub animation: i32,
}

/// `EESEAPlaceUnit`'s queue.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SepPlace {
    pub units: Vec<SepPlaced>,
}

impl SepPlace {
    /// `Place(player)`: a unit queued for each placeable ghost and the action (`owner`) posted; whether any was.
    pub fn place<H: PlacementHost + ?Sized>(
        &mut self,
        h: &mut H,
        owner: usize,
        player: PlayerId,
        world: &mut World,
    ) -> bool {
        let mut placed = false;
        h.with_placement(|h| {
            let count = h.ghost_count(world);
            for k in 0..count {
                let Some(g) = h.ghost(k, world) else { continue };
                if !g.can_place {
                    if g.granary && count > 1 {
                        self.units.clear();
                        placed = false;
                        break;
                    }
                    continue;
                }
                let mut t = g.t;
                if !g.small {
                    // a ghost at the map's low edge has its corner tile off the map: skipped (the port's guard)
                    let offset = (g.tile_size as f32 * 0.5) as i32;
                    if g.tile[0] < offset || g.tile[1] < offset {
                        continue;
                    }
                    let [x, y] = g.tile.map(|v| snapped(v, g.tile_size));
                    let Some(z) = h.tile_height([x as i32, y as i32], world) else { continue };
                    set_position(&mut t, x, y, z);
                }
                let container = h.board(Boarding::Player(player), g.class, world);
                h.load_class_media(player, g.class, world);
                self.units.push(SepPlaced { container, t, player, class: g.class, animation: g.animation });
                placed = true;
                if g.airport {
                    break;
                }
            }
            if placed {
                h.post_placement(owner);
            }
            placed
        })
    }

    /// `Virtual4`: each queued unit made, the last queued first.
    pub fn run<H: PlacementHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        let mut pitch = 0.0f32;
        while let Some(mut e) = self.units.pop() {
            if h.class_pitches(e.class, world) {
                pitch = h.terrain_pitch(&e.t, world);
            }
            let yaw = e.t.orientation().yaw;
            e.t.set_orientation(RotationOrder::Ypr, yaw, pitch, 0.0);
            h.create(e, world);
        }
    }
}

/// One picked-up part (`EESEAMoveUnitEntry`).
#[derive(Clone, Debug, PartialEq)]
pub struct SepMoved {
    pub t: GeTransformation,
    pub unit: SavedUnitId,
    pub container: Option<SavedUnitId>,
    pub tile: [i32; 2],
}

/// `EESEAMoveUnit`'s parts and state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SepMove {
    pub entries: Vec<SepMoved>,
    pub moving: bool,
}

impl SepMove {
    /// `PickUp(id)`: every part of the unit held and the move (`owner`) posted.
    pub fn pick_up<H: PlacementHost + ?Sized>(&mut self, h: &mut H, owner: usize, id: SavedUnitId, world: &mut World) {
        let parts = h.hold_parts(id, world);
        if parts.is_empty() {
            return;
        }
        self.entries.extend(parts.into_iter().map(|unit| SepMoved {
            t: GeTransformation::IDENTITY,
            unit,
            container: None,
            tile: [0; 2],
        }));
        self.moving = true;
        h.post_placement(owner);
    }

    /// `PutDown`: when the first ghost can be placed, each part's place from its ghost (and the transport under the
    /// mouse it may board), then the drop posted.
    pub fn put_down<H: PlacementHost + ?Sized>(&mut self, h: &mut H, owner: usize, world: &mut World) {
        h.with_placement(|h| {
            if !h.ghost(0, world).is_some_and(|g| g.can_place) {
                return;
            }
            self.moving = false;
            for (k, e) in self.entries.iter_mut().enumerate() {
                let g = h.ghost(k, world).unwrap_or_default();
                e.t = g.t;
                if let Some(altitude) = g.altitude {
                    e.t.m[2][3] = altitude;
                }
                e.tile = if g.small { g.tile } else { g.tile.map(|v| snapped(v, g.tile_size) as i32) };
                e.container = h.board(Boarding::OwnerOf(e.unit), g.class, world);
            }
            h.post_placement(owner);
        });
    }

    /// `Cancel`: the picked-up unit deleted, every part let go.
    pub fn cancel<H: PlacementHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        if !self.moving || self.entries.is_empty() {
            return;
        }
        let first = self.entries.remove(0);
        h.delete_unit(first.unit, world);
        h.release(first.unit, world);
        while let Some(e) = self.entries.pop() {
            if let Some(container) = e.container {
                h.release(container, world);
            }
            h.release(e.unit, world);
        }
        self.moving = false;
    }

    /// `Virtual4`: lifting the parts and showing the first one's ghost, or putting each down.
    pub fn run<H: PlacementHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        h.with_placement(|h| {
            if self.moving {
                self.lift(h, world);
            } else {
                self.settle(h, world);
            }
        });
    }

    fn lift<H: PlacementHost + ?Sized>(&self, h: &mut H, world: &mut World) {
        for e in &self.entries {
            h.lift(e.unit, world);
        }
        if let Some(first) = self.entries.first() {
            h.clear_ghosts(world);
            let yaw = h.moved_unit(first.unit, world).map_or(0.0, |unit| unit.location.orientation().yaw);
            h.show_ghost(first.unit, yaw, world);
        }
    }

    fn settle<H: PlacementHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        // the height the levelling passes on (the original's one variable for every part)
        let mut z = 0.0f32;
        while let Some(mut e) = self.entries.pop() {
            match (h.moved_unit(e.unit, world), e.container) {
                // (long)x, (long)y: truncated
                (None, _) => h.move_to(e.unit, [e.t.m[0][3] as i32, e.t.m[1][3] as i32], world),
                (Some(_), Some(container)) => h.load_into(e.unit, container, world),
                (Some(unit), None) => {
                    let yaw = e.t.orientation().yaw;
                    let pitch = if unit.pitches { h.terrain_pitch(&e.t, world) } else { 0.0 };
                    e.t.set_orientation(RotationOrder::Ypr, yaw, pitch, 0.0);
                    h.move_to(e.unit, e.tile, world);
                    h.set_location(e.unit, &e.t, world);
                    if unit.airport {
                        z = h.align_airport(e.unit, z, world);
                    }
                    if unit.building {
                        z = h.level_ground(e.unit, e.tile, e.t.m[2][3], world);
                        e.t.m[2][3] = z;
                        h.set_location(e.unit, &e.t, world);
                    }
                }
            }
            h.release(e.unit, world);
        }
        h.clear_ghosts(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::unit_ids::EEUnitCategory;
    use ee_sim::world::UnitClass;

    fn id(n: u32) -> SavedUnitId {
        SavedUnitId::new(n)
    }

    fn player(n: usize) -> PlayerId {
        PlayerId::from_index(n).unwrap()
    }

    const HOUSE: ClassId = ClassId::new(37);
    const CITIZEN: ClassId = ClassId::new(32);

    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        ghosts: Vec<Ghost>,
        /// The unit under the mouse boards everything: as the transport 1000 above it.
        under: Option<u32>,
        parts: Vec<SavedUnitId>,
        /// Simple units have no complex unit.
        simple: bool,
        building: Option<SavedUnitId>,
    }

    impl Rec {
        fn note(&mut self, line: impl std::fmt::Debug) {
            self.log.push(format!("{line:?}"));
        }
        fn names(&self) -> Vec<&str> {
            self.log.iter().map(|l| l.trim_matches(|c| "(\"".contains(c)).split('"').next().unwrap()).collect()
        }
    }

    impl PlacementHost for Rec {
        fn with_placement<R: Default>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
            self.note("enter");
            let result = work(self);
            self.note("leave");
            result
        }
        fn post_placement(&mut self, action: usize) {
            self.note(("post", action));
        }
        fn ghost_count(&self, _: &World) -> usize {
            self.ghosts.len()
        }
        fn ghost(&self, index: usize, _: &World) -> Option<Ghost> {
            self.ghosts.get(index).copied()
        }
        fn clear_ghosts(&mut self, _: &mut World) {
            self.note("clear ghosts");
        }
        fn show_ghost(&mut self, unit: SavedUnitId, yaw: f32, _: &mut World) {
            self.note(("show ghost", unit.raw(), yaw));
        }
        fn tile_height(&self, _: [i32; 2], _: &World) -> Option<f32> {
            Some(2.5)
        }
        fn class_pitches(&self, _: ClassId, _: &World) -> bool {
            true
        }
        fn terrain_pitch(&self, _: &GeTransformation, _: &World) -> f32 {
            0.25
        }
        fn board(&mut self, boarding: Boarding, class: ClassId, _: &mut World) -> Option<SavedUnitId> {
            let under = self.under?;
            self.note(("board", under, boarding, class.raw()));
            Some(id(under + 1000))
        }
        fn load_class_media(&mut self, player: PlayerId, class: ClassId, _: &mut World) {
            self.note(("load media", player.raw(), class.raw()));
        }
        fn create(&mut self, unit: SepPlaced, _: &mut World) {
            let container = unit.container.map(SavedUnitId::raw);
            self.note(("create", unit.player.raw(), unit.class.raw(), unit.animation, container));
        }
        fn hold_parts(&mut self, _: SavedUnitId, _: &mut World) -> Vec<SavedUnitId> {
            self.parts.clone()
        }
        fn release(&mut self, unit: SavedUnitId, _: &mut World) {
            self.note(("release", unit.raw()));
        }
        fn lift(&mut self, unit: SavedUnitId, _: &mut World) {
            self.note(("lift", unit.raw()));
        }
        fn moved_unit(&self, unit: SavedUnitId, _: &World) -> Option<MovedUnit> {
            (!self.simple).then_some(MovedUnit {
                location: GeTransformation::IDENTITY,
                pitches: true,
                airport: false,
                building: self.building == Some(unit),
            })
        }
        fn load_into(&mut self, unit: SavedUnitId, transport: SavedUnitId, _: &mut World) {
            self.note(("load into", unit.raw(), transport.raw()));
        }
        fn move_to(&mut self, unit: SavedUnitId, tile: [i32; 2], _: &mut World) {
            self.note(("move", unit.raw(), tile));
        }
        fn set_location(&mut self, unit: SavedUnitId, t: &GeTransformation, _: &mut World) {
            self.note(("locate", unit.raw(), t.m[2][3]));
        }
        fn align_airport(&mut self, _: SavedUnitId, _: f32, _: &mut World) -> f32 {
            unreachable!("no airport here")
        }
        fn level_ground(&mut self, unit: SavedUnitId, tile: [i32; 2], z: f32, _: &mut World) -> f32 {
            self.note(("level", unit.raw(), tile));
            z + 1.0
        }
        fn delete_unit(&mut self, unit: SavedUnitId, _: &mut World) {
            self.note(("delete", unit.raw()));
        }
    }

    /// A placeable ghost turned by half a radian.
    fn ghost(class: ClassId, tile: [i32; 2], tile_size: i32, position: [f32; 3]) -> Ghost {
        let mut g = Ghost { can_place: true, class, tile, tile_size, animation: 7, ..Ghost::default() };
        g.t.set_orientation(RotationOrder::Ypr, 0.5, 0.0, 0.0);
        set_position(&mut g.t, position[0], position[1], position[2]);
        g
    }

    fn position(t: &GeTransformation) -> [f32; 3] {
        [t.m[0][3], t.m[1][3], t.m[2][3]]
    }

    #[test]
    fn place_snaps_buildings_and_boards_transports() {
        let world = &mut World::new();
        let mut h = Rec { under: Some(42), ..Rec::default() };
        h.ghosts = vec![
            Ghost { animation: 3, ..ghost(HOUSE, [10, 12], 2, [0.0; 3]) },
            Ghost { small: true, ..ghost(CITIZEN, [4, 5], 1, [4.5, 5.5, 1.0]) },
        ];
        let mut p = SepPlace::default();
        assert!(p.place(&mut h, 0x77, player(1), world));
        assert_eq!(p.units.len(), 2);
        assert_eq!(position(&p.units[0].t), [9.5, 11.5, 2.5]);
        assert_eq!(position(&p.units[1].t), [4.5, 5.5, 1.0]);
        assert_eq!(p.units[1].container, Some(id(1042)));
        assert_eq!(p.units[0].animation, 3);
        assert_eq!(h.names(), ["enter", "board", "load media", "board", "load media", "post", "leave"]);
        assert!(h.log.contains(&format!("{:?}", ("board", 42, Boarding::Player(player(1)), 32))));
        h.log.clear();
        p.run(&mut h, world);
        // the citizen first (the last queued)
        assert_eq!(h.log, [r#"("create", 1, 32, 7, Some(1042))"#, r#"("create", 1, 37, 3, Some(1042))"#]);
        assert!(p.units.is_empty());
    }

    #[test]
    fn a_blocked_granary_among_ghosts_cancels_and_an_airport_ends_the_list() {
        let world = &mut World::new();
        let mut h = Rec::default();
        h.ghosts = vec![
            Ghost { small: true, ..ghost(CITIZEN, [4, 5], 1, [1.0; 3]) },
            Ghost { can_place: false, granary: true, ..ghost(ClassId::new(5), [1, 1], 3, [0.0; 3]) },
        ];
        let mut p = SepPlace::default();
        assert!(!p.place(&mut h, 1, player(1), world));
        assert!(p.units.is_empty());
        assert!(!h.names().contains(&"post"));
        h.ghosts = vec![
            Ghost { airport: true, ..ghost(ClassId::new(66), [20, 20], 4, [0.0; 3]) },
            ghost(ClassId::new(67), [24, 20], 2, [0.0; 3]),
        ];
        assert!(p.place(&mut h, 1, player(1), world));
        assert_eq!(p.units.len(), 1);
        // a large ghost at the low edge is skipped
        let mut q = SepPlace::default();
        h.ghosts = vec![ghost(HOUSE, [0, 5], 2, [0.0; 3])];
        assert!(!q.place(&mut h, 1, player(1), world));
    }

    #[test]
    fn move_picks_up_puts_down_and_cancels() {
        let world = &mut World::new();
        let mut h = Rec { parts: vec![id(5), id(6)], ..Rec::default() };
        let mut m = SepMove::default();
        m.pick_up(&mut h, 9, id(5), world);
        assert!(m.moving);
        assert_eq!(m.entries.iter().map(|e| e.unit).collect::<Vec<_>>(), h.parts);
        h.log.clear();
        m.run(&mut h, world);
        assert_eq!(h.names(), ["enter", "lift", "lift", "clear ghosts", "show ghost", "leave"]);
        // put down on placeable ghosts (a flier's altitude kept from its class)
        h.ghosts = vec![
            Ghost { small: true, altitude: Some(30.0), ..ghost(CITIZEN, [8, 9], 1, [8.5, 9.5, 0.0]) },
            ghost(CITIZEN, [8, 9], 2, [0.0; 3]),
        ];
        m.put_down(&mut h, 9, world);
        assert!(!m.moving);
        assert_eq!(m.entries[0].tile, [8, 9]);
        assert_eq!(m.entries[0].t.m[2][3], 30.0);
        assert_eq!(m.entries[1].tile, [7, 8]);
        h.log.clear();
        m.run(&mut h, world);
        assert!(m.entries.is_empty());
        assert!(h.log.contains(&r#"("move", 6, [7, 8])"#.to_string()), "{:?}", h.log);
        // cancel deletes the first part and lets the rest go
        let mut c = SepMove::default();
        c.pick_up(&mut h, 9, id(5), world);
        h.log.clear();
        c.cancel(&mut h, world);
        assert_eq!(h.log, [r#"("delete", 5)"#, r#"("release", 5)"#, r#"("release", 6)"#]);
        assert!(!c.moving);
    }

    #[test]
    fn parts_board_the_transport_under_the_mouse_and_simple_units_go_to_their_ghost() {
        let world = &mut World::new();
        let mut h = Rec { parts: vec![id(5)], under: Some(42), ..Rec::default() };
        h.ghosts = vec![Ghost { small: true, ..ghost(CITIZEN, [8, 9], 1, [8.5, 9.5, 0.0]) }];
        let mut m = SepMove::default();
        m.pick_up(&mut h, 9, id(5), world);
        m.put_down(&mut h, 9, world);
        assert!(h.log.contains(&format!("{:?}", ("board", 42, Boarding::OwnerOf(id(5)), 32))));
        h.log.clear();
        let mut simple = m.clone();
        m.run(&mut h, world);
        assert_eq!(h.log[1], r#"("load into", 5, 1042)"#);
        h.log.clear();
        h.simple = true;
        simple.run(&mut h, world);
        assert_eq!(h.log[1], r#"("move", 5, [8, 9])"#);
    }

    #[test]
    fn a_part_without_a_ghost_goes_to_the_corner_of_the_map() {
        let world = &mut World::new();
        let mut h = Rec { parts: vec![id(5), id(6)], ..Rec::default() };
        h.ghosts = vec![ghost(CITIZEN, [8, 9], 2, [0.0; 3])];
        let mut m = SepMove::default();
        m.pick_up(&mut h, 9, id(5), world);
        m.put_down(&mut h, 9, world);
        assert_eq!((m.entries[1].tile, m.entries[1].t), ([0, 0], GeTransformation::IDENTITY));
    }

    #[test]
    fn a_building_put_down_is_levelled() {
        let world = &mut World::new();
        let mut h = Rec { building: Some(id(7)), ..Rec::default() };
        let mut m = SepMove::default();
        m.entries.push(SepMoved { t: GeTransformation::IDENTITY, unit: id(7), container: None, tile: [3, 4] });
        m.run(&mut h, world);
        // the level raised z by one: the second location has it
        assert_eq!(
            h.log[1..6],
            [
                r#"("move", 7, [3, 4])"#,
                r#"("locate", 7, 0.0)"#,
                r#"("level", 7, [3, 4])"#,
                r#"("locate", 7, 1.0)"#,
                r#"("release", 7)"#
            ]
        );
    }

    #[test]
    fn snapping_is_the_originals_unsigned_arithmetic() {
        assert_eq!(snapped(10, 2), 9.5);
        assert_eq!(snapped(10, 3), 9.5);
        assert_eq!(snapped(10, 4), 8.5);
    }

    fn class(world: &mut World, id: u16, category: EEUnitCategory, edit: impl FnOnce(&mut UnitClass)) -> ClassId {
        let mut class = UnitClass::new();
        class.fields.mUnitType = id.into();
        class.fields.mCategory = category as u32;
        class.fields.mTileSize = 1;
        edit(&mut class);
        let id = ClassId::new(id);
        world.unit_classes_mut().insert(id, class);
        id
    }

    /// A complex unit made of itself.
    fn complex(world: &mut World, class: ClassId, edit: impl FnOnce(&mut Unit)) -> UnitId {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mUnitClass = Some(class);
        edit(&mut unit);
        let (id, _) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        id
    }

    #[test]
    fn a_ghost_carries_the_facts_of_its_class() {
        let mut world = World::new();
        let airport = kUnitTypeAirport as u16;
        class(&mut world, airport, EEUnitCategory::kUnitCategoryBuilding, |_| {});
        class(&mut world, 9, EEUnitCategory::kUnitCategoryHelicopter, |class| class.fields.mCruiseAltitude = 9.0);
        for kind in [airport, 9] {
            let mut ghost = ee_sim::units::obj_fields::GhostObj::default();
            ghost.fields.mUnitClass = Some(ClassId::new(kind));
            ghost.fields.mCanPlace = true;
            (ghost.fields.mTileX, ghost.fields.mTileY, ghost.fields.mAnimation) = (5, 6, 2);
            ghost.transformation.m[0][3] = 42.0;
            let id = world.register_ghost(ghost);
            ee_sim::app::ghosts::push_in(&mut world, id);
        }
        let building = Ghost::read(&world, 0).unwrap();
        assert!(building.can_place && building.airport && !building.small && !building.granary);
        assert_eq!((building.tile, building.tile_size, building.animation), ([5, 6], 1, 2));
        assert_eq!((building.altitude, building.t.m[0][3]), (None, 42.0));
        let helicopter = Ghost::read(&world, 1).unwrap();
        assert!(helicopter.small && !helicopter.airport);
        assert_eq!(helicopter.altitude, Some(9.0));
        assert_eq!(Ghost::read(&world, 2), None);
    }

    #[test]
    fn only_the_players_own_transport_with_room_is_boarded() {
        let mut world = World::new();
        let land = class(&mut world, 1, EEUnitCategory::kUnitCategoryLand, |class| {
            class.fields.mWeight = 2;
            class.fields.mCanEnterLandTransports = true;
        });
        let carrier = class(&mut world, 2, EEUnitCategory::kUnitCategoryLandTransport, |class| {
            class.fields.mTransportCapacity = 4;
        });
        let ship = complex(&mut world, carrier, |unit| {
            unit.rts.mPlayer = Some(player(1));
            unit.complex.mCargoRoom = 2;
        });
        let soldier = complex(&mut world, land, |unit| unit.rts.mPlayer = Some(player(1)));
        let boards = |world: &World, under: UnitId, owner| {
            transport(world, world.units().get(under).unwrap(), Some(player(owner)), land)
        };
        assert_eq!(boards(&world, ship, 1), Some(ship));
        assert_eq!(boards(&world, ship, 2), None, "another player's");
        assert_eq!(boards(&world, soldier, 1), None, "carries nothing");
        world.units_mut().get_mut(ship).unwrap().complex.mCargoRoom = 1;
        assert_eq!(boards(&world, ship, 1), None, "no room");
    }

    #[test]
    fn a_moved_unit_and_its_parts() {
        let mut world = World::new();
        let airport = kUnitTypeAirport as u16;
        let airport = class(&mut world, airport, EEUnitCategory::kUnitCategoryBuilding, |class| {
            class.fields.mPitchesWithTerrain = true;
        });
        let camera = kUnitTypeCameraObject as u16;
        let camera = class(&mut world, camera, EEUnitCategory::kUnitCategoryBuilding, |_| {});
        let helicopter = class(&mut world, 9, EEUnitCategory::kUnitCategoryHelicopter, |class| {
            class.fields.mPitchesWithTerrain = true;
        });
        let second = complex(&mut world, airport, |_| {});
        let first = complex(&mut world, airport, |unit| unit.complex.mNextPart = Some(second));
        let read = |world: &World, id| MovedUnit::read(world, world.units().get(id).unwrap()).unwrap();
        let unit = read(&world, first);
        assert!(unit.airport && unit.building && unit.pitches);
        let camera = complex(&mut world, camera, |_| {});
        assert!(!read(&world, camera).building, "no ground is levelled under a camera object");
        let helicopter = complex(&mut world, helicopter, |_| {});
        assert!(!read(&world, helicopter).pitches, "a flier keeps level");
        assert_eq!(parts(&world, world.units().get(first).unwrap()), [first, second]);
        let (simple, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let unit = world.units().get(simple).unwrap();
        assert_eq!((MovedUnit::read(&world, unit), parts(&world, unit)), (None, vec![simple]));
    }

    #[test]
    fn power_comes_from_the_selected_part_and_goes_to_its_complex_unit() {
        let mut world = World::new();
        let mut stats = ee_sim::world::UnitClassUpgrade::new(None);
        stats.fields.mPower = 37;
        let handle = world.register_upgrade(stats);
        let (target, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(target);
        part.unit.mStats = ee_sim::ids::StatsHandle::from_u64(handle);
        let (source, _) = world.units_mut().insert(part, false);
        assert_eq!(unit_power(&world, source), Some((target, 37)));
        world.remove_upgrade(handle);
        assert_eq!(unit_power(&world, source), None);
    }
}
