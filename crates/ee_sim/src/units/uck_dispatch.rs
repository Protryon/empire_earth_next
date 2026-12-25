//! Unit-class behavior selected from the category's inherited kinds.

use super::unit_queries::DispatchClass;
use crate::ids::RecordedPlayer;
use crate::ids::{ClassId, PlayerHandle, PlayerId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use crate::units::kinds::*;
use ee_data::known;

#[derive(Debug, PartialEq, Eq)]
enum TilePlacement {
    Footprint,
    OwnTile,
    Ambient,
    Resource,
    Submerged,
    Base,
}
fn tile_placement(kinds: ClassKinds, add: bool) -> TilePlacement {
    use crate::units::kinds::*;
    if kinds.is(ClassKinds::FORTRESS | ClassKinds::BUILDING) {
        TilePlacement::Footprint
    } else if kinds.is(ClassKinds::HELICOPTER_PRIEST
        | ClassKinds::HELICOPTER_TRANSPORT
        | ClassKinds::NAVAL_TRANSPORT
        | ClassKinds::SPACE_TRANSPORT
        | ClassKinds::HELICOPTER
        | ClassKinds::LANDABLE
        | ClassKinds::NAVAL
        | ClassKinds::SPACESHIP)
    {
        TilePlacement::OwnTile
    } else if kinds.is(ClassKinds::SUBMERGED_NAVAL) {
        if add {
            TilePlacement::Submerged
        } else {
            TilePlacement::OwnTile
        }
    } else if add && kinds.is(ClassKinds::RESOURCE) {
        TilePlacement::Resource
    } else if kinds.is(ClassKinds::AMBIENT | ClassKinds::RESOURCE) {
        TilePlacement::Ambient
    } else {
        TilePlacement::Base
    }
}

/// Tile links made by begin_tiles. A zero-sized footprint still occupies its origin.
pub(super) fn footprint_size(class: &crate::world::UnitClass) -> i32 {
    match tile_placement(class_kinds_of(class.fields.category), true) {
        TilePlacement::Footprint | TilePlacement::Resource | TilePlacement::Ambient => class.fields.tile_size.max(1),
        TilePlacement::Base | TilePlacement::OwnTile | TilePlacement::Submerged => 1,
    }
}

pub(super) fn priest_media(kinds: ClassKinds) -> bool {
    use crate::units::kinds::*;
    kinds.is(ClassKinds::BUILDING_PRIEST | ClassKinds::BASIC_PRIEST)
}

/// Class-specific initialization after allocation. Specialized transport and
/// building kinds must take precedence over their shared base classes.
#[derive(Debug, PartialEq, Eq)]
enum Initializer {
    Base,
    AirAnimal,
    Fortress,
    Gate,
    Helicopter,
    HelicopterTransport,
    SpaceBuilding,
    SpaceTransport,
    Building,
    Land,
    Landable,
    Missile,
    Naval,
    Projectile,
    Transport,
}
fn initializer(kinds: ClassKinds) -> Initializer {
    use crate::units::kinds::*;
    if kinds.is(ClassKinds::AIR_ANIMAL) {
        Initializer::AirAnimal
    } else if kinds.is(ClassKinds::FORTRESS) {
        Initializer::Fortress
    } else if kinds.is(ClassKinds::GATE) {
        Initializer::Gate
    } else if kinds.is(ClassKinds::HELICOPTER_PRIEST | ClassKinds::HELICOPTER | ClassKinds::SPACESHIP) {
        Initializer::Helicopter
    } else if kinds.is(ClassKinds::HELICOPTER_TRANSPORT) {
        Initializer::HelicopterTransport
    } else if kinds.is(ClassKinds::NAVAL_BUILDING | ClassKinds::SPACE_BUILDING) {
        Initializer::SpaceBuilding
    } else if kinds.is(ClassKinds::SPACE_TRANSPORT) {
        Initializer::SpaceTransport
    } else if kinds.is(ClassKinds::BUILDING) {
        Initializer::Building
    } else if kinds.is(ClassKinds::LAND) {
        Initializer::Land
    } else if kinds.is(ClassKinds::LANDABLE) {
        Initializer::Landable
    } else if kinds.is(ClassKinds::MISSILE) {
        Initializer::Missile
    } else if kinds.is(ClassKinds::NAVAL) {
        Initializer::Naval
    } else if kinds.is(ClassKinds::PROJECTILE) {
        Initializer::Projectile
    } else if kinds.is(ClassKinds::TRANSPORT) {
        Initializer::Transport
    } else {
        Initializer::Base
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Creation {
    Mining,
    Naval,
    Space,
    Building,
    Submerged,
    Base,
}

fn creation_for_class(class: &crate::world::UnitClass) -> (UnitClassHandle, Creation) {
    (class.as_handle(), creation(class_kinds_of(class.fields.category)))
}

fn creation(k: ClassKinds) -> Creation {
    if k.is(ClassKinds::MINING_BUILDING) {
        Creation::Mining
    } else if k.is(ClassKinds::NAVAL_BUILDING
        | ClassKinds::NAVAL_CITIZEN
        | ClassKinds::NAVAL_PRIEST
        | ClassKinds::NAVAL_TRANSPORT
        | ClassKinds::NAVAL)
    {
        Creation::Naval
    } else if k.is(ClassKinds::SPACE_BUILDING) {
        Creation::Space
    } else if k.is(ClassKinds::BUILDING) {
        Creation::Building
    } else if k.is(ClassKinds::SUBMERGED_NAVAL) {
        Creation::Submerged
    } else {
        Creation::Base
    }
}

pub(super) const SURFACE_SHIPS: ClassKinds =
    ClassKinds::NAVAL_CITIZEN.or(ClassKinds::NAVAL_TRANSPORT).or(ClassKinds::NAVAL);

/// Apply the ground rules to a resolved class. Both the renderer and simulation
/// provide a terrain sampler, used only for submerged objects.
pub fn project_ground(
    category: EEUnitCategory,
    unit_type: ClassId,
    cruise: f32,
    p: &mut [f32; 3],
    mesh_z: impl FnOnce(f32, f32) -> f32,
) {
    let k = class_kinds_of(category);
    if k.is(ClassKinds::NAVAL_BUILDING) {
        p[2] = 0.;
    } else if k.is(SURFACE_SHIPS) {
        if p[2] < 0. {
            p[2] = 0.;
        }
    } else if k.is(ClassKinds::SPACE_BUILDING) {
        p[2] = cruise;
    } else if k.is(ClassKinds::AMBIENT) {
        if unit_type == known::unit::AMB_CATTAILS_1 {
            p[2] = 0.;
        }
    } else if k.is(ClassKinds::BUILDING) {
        if [known::unit::B_DOCK, known::unit::B_NAVY_YARD].contains(&unit_type) {
            p[2] = 0.;
        } else {
            p[2] += 0.001;
        }
    } else if k.is(ClassKinds::SUBMERGED_NAVAL) {
        let z = mesh_z(p[0], p[1]);
        if z >= p[2] {
            p[2] = z;
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum SoundKind {
    Air,
    HelicopterPriest,
    Moving,
    LandPriest,
    Base,
}
fn sound_kind(k: ClassKinds) -> SoundKind {
    if k.is(ClassKinds::AIR_ANIMAL) {
        SoundKind::Air
    } else if k.is(ClassKinds::HELICOPTER_PRIEST) {
        SoundKind::HelicopterPriest
    } else if k.is(ClassKinds::HELICOPTER_TRANSPORT | ClassKinds::HELICOPTER | ClassKinds::SPACESHIP) {
        SoundKind::Moving
    } else if k.is(ClassKinds::LAND_PRIEST) {
        SoundKind::LandPriest
    } else if k.is(ClassKinds::SPACE_TRANSPORT) {
        SoundKind::Moving
    } else if k.is(ClassKinds::LANDABLE) {
        SoundKind::Air
    } else {
        SoundKind::Base
    }
}

/// Copy the source and listener together. Project camera coordinates after
/// releasing the world, then run priest visibility after the Doppler note.
pub(crate) struct SpatialSound {
    sounds: std::sync::Arc<super::audio::Sounds>,
    point: [f32; 3],
    camera: Option<[f32; 3]>,
    motion: Option<Motion>,
    visibility: Option<Option<UnitHandle>>,
}

struct Motion {
    camera: [f32; 3],
    velocity: f32,
    location: [[f32; 4]; 4],
    noted_id: Option<i64>,
}

impl SpatialSound {
    pub(crate) fn read(world: &crate::World, unit: Option<UnitHandle>, class: DispatchClass) -> Self {
        Self::for_kind(world, unit, sound_kind(class_kinds(world, class.resolve(world, unit))))
    }

    fn for_kind(world: &crate::World, unit: Option<UnitHandle>, kind: SoundKind) -> Self {
        let source = world.units().get_by_handle(unit);
        let linked = source.and_then(|u| world.units().get(u.unit.complex_unit?));
        let point = if let Some(complex) = linked {
            let m = &complex.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        } else {
            let height = crate::world::UnitView::from_world_handle(world, unit)
                .and_then(|view| view.tile_in(world))
                .map_or(0., |t| t.height());
            let [x, y] = source.map_or([0.; 2], |u| u.rts.tile_or_far().map(|v| v as f32));
            [x, y, height]
        };
        let camera = super::audio::sound_camera(world, Some(point));
        let motion = match kind {
            SoundKind::Base | SoundKind::LandPriest => None,
            _ => {
                // Air uses the zero camera fallback and emits no UUTL entry.
                let noted = kind != SoundKind::Air;
                let listener = super::audio::sound_camera(world, None);
                (!noted || listener.is_some()).then(|| {
                    let movement = linked.map(|c| (c.complex.velocity, c.physical_model.location.m));
                    let (velocity, location) =
                        if noted { movement.expect("a unit's complex unit") } else { movement.unwrap_or_default() };
                    Motion {
                        camera: listener.unwrap_or_default(),
                        velocity,
                        location,
                        noted_id: noted.then(|| source.map_or(-2, |u| i64::from(u.rts.unit_id))),
                    }
                })
            }
        };
        let visibility = match kind {
            SoundKind::LandPriest => linked.map(crate::world::Unit::key),
            SoundKind::HelicopterPriest if source.is_some_and(|u| u.rts.tile_node.is_some()) => {
                Some(linked.and_then(crate::world::Unit::key))
            }
            _ => None,
        };
        Self { sounds: world.shared.sounds.clone(), point, camera, motion, visibility }
    }

    pub(crate) fn parameters(self, world: &crate::World, sound: crate::ids::SoundObjectHandle) -> [f32; 3] {
        let mut params = self.render(world, sound);
        if self.visibility.is_some_and(|unit| !crate::combat::leaves::seen_by_in(world, unit, None, true)) {
            params[0] = 0.;
        }
        params
    }

    fn render(&self, world: &crate::World, sound: crate::ids::SoundObjectHandle) -> [f32; 3] {
        let volume = self.sounds.volume(sound);
        let [volume, pan, mut pitch] = super::audio::project_audio(&world.camera, self.camera, volume, self.point);
        if let Some(motion) = &self.motion {
            let n = motion.noted_id.map(|id| {
                let n = super::uu_note::Note::begin(world, 83);
                n.i(id).f(volume).f(pitch);
                n
            });
            if let Some(p) = super::uu_world::doppler_pitch(
                volume,
                motion.velocity,
                &ee_base::math::types::GeTransformation { m: motion.location },
                motion.camera,
            ) {
                pitch = p;
            }
            if let Some(n) = n {
                n.f(pitch);
            }
        }
        [volume, pan, pitch]
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(super) struct SoundClass(pub DispatchClass, pub crate::ids::SoundObjectHandle);
#[cfg(not(test))]
impl super::cu_records::RecordQuery for SoundClass {
    type Value = [f32; 3];
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        SpatialSound::read(world, unit, self.0).parameters(world, self.1)
    }
}

pub(super) fn class_kinds(world: &crate::World, class: Option<UnitClassHandle>) -> ClassKinds {
    world.unit_classes().by_handle(class).map_or(ClassKinds::NONE, |c| class_kinds_of(c.fields.category))
}

/// A missing table entry aborts tile placement, whereas matrix placement
/// falls back to the base class. An explicit handle always passes through.
fn creation_at(
    world: &crate::World,
    source: super::rec::ClassRef,
    tile: Option<[i32; 2]>,
) -> Option<(Option<UnitClassHandle>, Creation, f32)> {
    use super::rec::{ClassRef, MapSource};
    let (handle, kind) = match source {
        ClassRef::Handle(h) => (h, creation(class_kinds(world, h))),
        ClassRef::Slot(_) => match source.resolve(world) {
            Some(class) => {
                let (handle, kind) = creation_for_class(class);
                (Some(handle), kind)
            }
            None if tile.is_none() => (None, Creation::Base),
            None => return None,
        },
    };
    let z = match (&kind, tile) {
        (Creation::Submerged, Some([x, y])) => {
            MapSource::Order.select(world).map_or(0., |map| map.terrain.z(x as u32, y as u32))
        }
        _ => 0.,
    };
    Some((handle, kind, z))
}

/// Only fortress cargo leaves its owner's population total while aboard.
pub(super) fn adjust_population(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    add: bool,
) -> Option<()> {
    use super::rec;
    let fortress = rec::unit_in(world, unit)?;
    let category = world.class(fortress.unit.unit_class?)?.fields.category;
    if !class_kinds_of(category).is(ClassKinds::FORTRESS) {
        return None;
    }
    let carried = rec::unit_in(world, cargo)?;
    let cost = world.class(carried.unit.unit_class?)?.fields.weight;
    let player = world.player_mut(fortress.rts.player?)?;
    if add {
        player.saved.population_count += cost;
    } else {
        player.saved.population_count -= cost;
    }
    Some(())
}

/// Building captures start before the first edit. Keep them alive through
/// final releases and ambient kills, then read the resulting tile chains.
struct FootprintNote {
    note: super::uu_note::OpenNote,
    at: [i32; 2],
    size: Option<i64>,
}

impl FootprintNote {
    fn begin(world: &crate::World, unit: Option<UnitHandle>, tag: u32) -> (super::uu::UuView, Self) {
        let record = super::uu::UuView(super::uu::unit_record(world, unit));
        let note = super::uu_note::Note::begin(world, tag);
        note.i(if record.obj().is_none() { -2 } else { i64::from(record.id()) });
        let size = record.0.class_fields.as_ref().map(|class| i64::from(class.tile_size));
        (record, Self { note: note.pause(), at: [record.tile_x(), record.tile_y()], size })
    }

    /// Note the occupants of the footprint. The call stays open.
    fn footprint(self, world: &crate::World) -> Self {
        let note = self.note.resume(world);
        if let Some(size) = self.size {
            note.foot(self.at[0].into(), self.at[1].into(), size);
        }
        Self { note: note.pause(), ..self }
    }

    fn end(self, world: &crate::World) {
        drop(self.note.resume(world));
    }
}

enum TileWork<I> {
    Done,
    Release { last: super::cu_records::FinalRelease, remaining: I, fixed_map: Option<Option<crate::ids::MapHandle>> },
}

fn edit_tiles<I: Iterator<Item = [i32; 2]>>(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    mut tiles: I,
    add: bool,
    fixed_map: Option<Option<crate::ids::MapHandle>>,
) -> TileWork<I> {
    // Buildings keep their initial map. Ambient units recheck the published
    // map after teardown. A base unit's tile uses the active map (`Some(None)`).
    let map = fixed_map.unwrap_or_else(|| super::rec::MapSource::Published.select(world).and_then(|m| m.key()));
    let step = super::step::UnitStep::for_tick(world, unit);
    if let Some(last) = super::uu_world::link_footprint(step, map, &mut tiles, add) {
        TileWork::Release { last, remaining: tiles, fixed_map }
    } else {
        TileWork::Done
    }
}

fn begin_tiles(
    world: &mut crate::World,
    actor: super::unit_queries::UnitQueries,
    add: bool,
    capture: &mut Option<FootprintNote>,
) -> TileWork<impl Iterator<Item = [i32; 2]>> {
    let placement = tile_placement(class_kinds(world, actor.class), add);
    let source = super::rec::unit_in(world, actor.unit);
    let origin = source.map_or([0, 0], |u| u.rts.tile_or_far());
    let (handle, at, size) = match placement {
        TilePlacement::Footprint => {
            let (record, note) = FootprintNote::begin(world, actor.unit, if add { 66 } else { 67 });
            let size = record.class().tile_size();
            let at = note.at;
            *capture = Some(note);
            (actor.unit, at, size)
        }
        TilePlacement::Base => {
            let Some(tile) = source.and_then(|u| u.rts.tile) else { return TileWork::Done };
            (actor.unit, [i32::from(tile.x), i32::from(tile.y)], 1)
        }
        TilePlacement::Submerged | TilePlacement::OwnTile => (super::rec::complex_of(world, actor.unit), origin, 1),
        TilePlacement::Resource | TilePlacement::Ambient => {
            if placement == TilePlacement::Resource && source.is_some_and(|u| u.rts.is_queued_for_delete) {
                return TileWork::Done;
            }
            let size = world.unit_classes().by_handle(actor.class).map_or(0, |c| c.fields.tile_size);
            (actor.unit, origin, size)
        }
    };
    let tiles = super::uu_world::footprint_order(at, size);
    let fixed_map = match placement {
        TilePlacement::Base => Some(None),
        TilePlacement::Footprint => Some(super::rec::MapSource::Published.select(world).and_then(|m| m.key())),
        _ => None,
    };
    edit_tiles(world, handle, tiles, add, fixed_map)
}

pub(super) fn part_left_out_in(world: &crate::World, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> bool {
    use crate::world::UnitView;
    if !class_kinds(world, class).is(ClassKinds::GATE) {
        return false;
    }
    let mut piece = UnitView::from_world_handle(world, unit);
    if piece.as_ref().and_then(|u| crate::combat::reads::side_part_in(world, u)) == Some(true) {
        return false;
    }
    while let Some(part) = piece {
        let Some(previous) = part.previous_part_key() else {
            return part.command_type() != EEUnitActionID::kActionClosed;
        };
        piece = UnitView::from_world_handle(world, previous);
    }
    true
}

/// A final tile release can retire the unit, remove its node or change its
/// class. Region removal follows the placement after those callbacks.
fn remaining_region(world: &crate::World, unit: Option<UnitHandle>) -> Option<Option<UnitClassHandle>> {
    let (row, class) = super::rec::unit_and_class_in(world, unit)?;
    row.rts.tile_node?;
    Some(class.map(crate::world::UnitClass::as_handle))
}

/// Adding a tile retains the unit, so the caller can continue placing it
/// without releasing the world. Only removal can trigger final destruction.
pub(super) fn add_to_tiles(world: &mut crate::World, actor: super::unit_queries::UnitQueries) {
    let mut capture = None;
    let result = begin_tiles(world, actor, true, &mut capture);
    debug_assert!(matches!(result, TileWork::Done));
    if let Some(note) = capture {
        note.footprint(world).end(world);
    }
}

fn centered_placement(at: ee_base::math::types::Ge3DPoint, size: i32) -> ee_base::math::types::GeTransformation {
    let half = size as f32 * 0.5;
    let mut transform = ee_base::math::types::GeTransformation::IDENTITY;
    crate::units::pm::set_position(
        &mut transform,
        ee_base::math::types::Ge3DPoint::new(at.x - half, at.y - half, at.z),
    );
    transform
}

/// An explicit attack point and creator selected before unit creation can
/// run callbacks. Preserve the exact point for the projectile launch.
pub(crate) struct DropSite {
    pub creator: Option<UnitHandle>,
    pub target: Option<UnitHandle>,
    pub at: ee_base::math::types::Ge3DPoint,
    pub class: super::rec::ClassRef,
    pub player: PlayerId,
}

enum CreationPlayer {
    Gaia,
    Explicit(RecordedPlayer),
    Producer,
    Handle(Option<PlayerHandle>),
}

impl CreationPlayer {
    fn resolve(self, world: &crate::World, creator: Option<UnitHandle>) -> Option<RecordedPlayer> {
        // The player at a staging slot need not have that slot as its gameplay number.
        Some(match self {
            Self::Gaia => RecordedPlayer::from(world.player(PlayerId::GAIA)?.player_id()),
            Self::Explicit(owner) => owner,
            Self::Producer => RecordedPlayer::from(super::uc_body::spawn_owner_in(world, creator)?),
            Self::Handle(player) => {
                let id = super::player::with_player_in(world, player, |p| p.player_id()).unwrap_or(PlayerId::GAIA);
                RecordedPlayer::from(id)
            }
        })
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::uc_body::UcHost;

    pub(crate) fn remove_from_tiles(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitClassHandle>> {
        membership(owner, unit, None, sim_world)
    }

    fn begin_region(
        world: &mut crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        add: bool,
    ) -> Option<(crate::units::uu::UuView, FootprintNote)> {
        let kinds = class_kinds(world, class);
        if !kinds.is(ClassKinds::FORTRESS | ClassKinds::BUILDING) {
            if !kinds.is(ClassKinds::MISSILE | ClassKinds::PROJECTILE) {
                crate::units::uc_anim::region(world, unit, add);
            }
            return None;
        }
        Some(FootprintNote::begin(world, unit, if add { 69 } else { 70 }))
    }

    /// Loading rebuilds spatial membership only. A fresh building's
    /// ambient kills and influence changes have already happened.
    pub(in crate::units) fn stage_region(
        world: &mut crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
    ) {
        if let Some((record, note)) = begin_region(world, class, unit, true) {
            crate::units::uu_world::BuildingClearance::register(world, record, true);
            note.footprint(world).end(world);
        }
    }

    pub(crate) fn region_membership(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        change: crate::cp::influence::InfluenceChange,
        sim_world: &mut crate::World,
    ) {
        membership(owner, unit, Some((class, change)), sim_world);
    }

    /// A removal keeps its tile iterator across final releases. A region
    /// change instead resumes after each ambient death. Only a completed
    /// region scan can publish influence, using the post-callback class.
    fn membership(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        region: Option<(Option<UnitClassHandle>, crate::cp::influence::InfluenceChange)>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitClassHandle>> {
        use crate::cp::influence::InfluenceChange;
        use crate::units::{uu_cases::OwnedOps, uu_world::BuildingClearance, uu_world_ops::kill_ambient};
        enum Boundary {
            Done(Option<Option<UnitClassHandle>>),
            Release(crate::units::cu_records::FinalRelease),
            Kill(Option<UnitHandle>),
        }
        {
            let mut resume = None;
            let mut capture = None;
            let mut state = None;
            let mut advance = |world: &mut crate::World| {
                if let Some((class, change)) = region {
                    let add = matches!(change, InfluenceChange::Place | InfluenceChange::Enter(..));
                    if state.is_none() {
                        state = begin_region(world, class, unit, add)
                            .map(|(record, note)| (note, BuildingClearance::begin(world, record, add)));
                    }
                    if let Some((_, scan)) = state.as_mut() {
                        if let Some(ambient) = scan.as_mut().and_then(|s| s.next_removal(world)) {
                            return Boundary::Kill(ambient);
                        }
                    }
                    // The influence change belongs to the noted call.
                    let note = state.take().map(|(note, _)| if add { note.footprint(world) } else { note });
                    if !matches!(change, InfluenceChange::Remove)
                        || crate::units::rec::unit_and_class_in(world, unit)
                            .and_then(|(_, c)| c)
                            .is_some_and(|c| c.fields.influence != 0)
                    {
                        change.apply_in(world, unit);
                    }
                    if let Some(note) = note {
                        note.end(world);
                    }
                    return Boundary::Done(None);
                }
                let work = match resume.take() {
                    None => {
                        let class = crate::units::rec::unit_class_handle_in(world, unit);
                        begin_tiles(world, crate::units::unit_queries::UnitQueries { unit, class }, false, &mut capture)
                    }
                    Some((handle, tiles, fixed_map)) => edit_tiles(world, handle, tiles, false, fixed_map),
                };
                match work {
                    TileWork::Done => {
                        if let Some(note) = capture.take() {
                            note.footprint(world).end(world);
                        }
                        Boundary::Done(remaining_region(world, unit))
                    }
                    TileWork::Release { last, remaining, fixed_map } => {
                        resume = Some((last.unit, remaining, fixed_map));
                        Boundary::Release(last)
                    }
                }
            };
            loop {
                match advance(sim_world) {
                    Boundary::Done(result) => break result,
                    Boundary::Release(last) => last.finish(owner, sim_world),
                    Boundary::Kill(ambient) => kill_ambient(&mut OwnedOps(owner), ambient, sim_world),
                }
            }
        }
    }
    pub(crate) fn call_paratroop_plane(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::{ucg_ground, unit_queries::UnitQueries};
        let Some(start) = (UnitQueries { unit, class }).inspect_link_for(
            owner,
            |world, u| {
                if !class_kinds(world, class).is(ClassKinds::LAND) {
                    return None;
                }
                let rts = &u?.rts;
                Some(ucg_ground::approach_tile(rts.tile_or_far(), |i, j| {
                    world.map().is_some_and(|m| m.tile(i64::from(i), i64::from(j)).is_some())
                }))
            },
            sim_world,
        ) else {
            return;
        };
        ucg_ground::call_paratroop_plane(
            &mut crate::units::uc_body::game::Game::for_owner(owner),
            class,
            unit,
            start,
            sim_world,
        );
    }
    pub(crate) fn has_sunk(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool {
        use crate::units::kinds::ClassKinds;
        use crate::units::{uai_fwd_view::SinkingModel, unit_queries::UnitQueries};
        let (model, space) = UnitQueries { unit, class }.inspect_target_for(
            owner,
            |target| {
                let kinds = class_kinds(target.world, class);
                let model = (kinds.is(ClassKinds::NAVAL_BUILDING)).then(|| SinkingModel::read(target));
                (model, kinds.is(ClassKinds::SPACE_BUILDING))
            },
            sim_world,
        );
        model.map_or(space, |model| model.top_z() < 0.)
    }
    /// Placement and initial health use the same live class. Only a panel
    /// refresh can intervene before resource fields are read.
    pub(in crate::units) fn initialize_simple(
        world: &mut crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
    ) -> Option<(crate::world::ui_posts::IconRefresh, bool)> {
        let target = (crate::units::unit_queries::UnitQueries { unit, class }).resolve(world);
        let resource = class_kinds(world, class).is(ClassKinds::RESOURCE);
        let maximum = if resource {
            target.view().and_then(|u| u.stats()).map(|stats| stats.max_hit_points())
        } else {
            target.stats().map(|stats| i64::from(stats.max_hit_points))
        };
        let panel = maximum.and_then(|max| crate::units::eu_body::set_points_in(world, unit, max));
        if let Some(panel) = panel {
            return Some((panel, resource));
        }
        if resource {
            crate::units::uc_body::UnitEdit::ResourceFrom(class).apply_in(world, unit);
        }
        None
    }
    pub(in crate::units) fn unit_created(
        host: &mut crate::units::uc_body::game::SessionGame<'_>,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::{
            uc_create, uca_air, ucb_gate, ucb_gate::game::OwnedGate, ucb_release, ucg_ground, ucs_shots, ucx_transports,
        };
        use ee_base::math::types::GeTransformation;
        use ucx_transports::Lift;
        let (init, pose) = host.map_records(
            |world| {
                let init = initializer(class_kinds(world, class));
                let pose = match init {
                    Initializer::Helicopter
                    | Initializer::HelicopterTransport
                    | Initializer::SpaceTransport
                    | Initializer::Naval => world
                        .units()
                        .get_by_handle(unit)
                        .map_or(GeTransformation::IDENTITY, |u| u.physical_model.location),
                    _ => GeTransformation::IDENTITY,
                };
                (init, pose)
            },
            sim_world,
        );
        match init {
            Initializer::AirAnimal => uca_air::air_animal_created(host, class, unit, sim_world),
            Initializer::Fortress => ucx_transports::fortress_created(host, class, unit, sim_world),
            Initializer::Gate => ucb_gate::gate_unit_created(
                &mut OwnedGate(host.records.owner),
                crate::units::unit_queries::UnitQueries { class, unit },
                sim_world,
            ),
            Initializer::Helicopter => Lift::Aircraft.create(host, class, unit, pose, sim_world),
            Initializer::HelicopterTransport => Lift::HelicopterTransport.create(host, class, unit, pose, sim_world),
            Initializer::SpaceBuilding => ucb_gate::space_unit_created(
                &mut OwnedGate(host.records.owner),
                crate::units::unit_queries::UnitQueries { class, unit },
                sim_world,
            ),
            Initializer::SpaceTransport => Lift::SpaceTransport.create(host, class, unit, pose, sim_world),
            Initializer::Building => ucb_release::unit_created(host, class, unit, sim_world),
            Initializer::Land => ucg_ground::land_created(host, class, unit, sim_world),
            Initializer::Landable => uca_air::landable_created(host, class, unit, sim_world),
            Initializer::Missile => ucs_shots::missile_created(host, class, unit, sim_world),
            Initializer::Naval => ucg_ground::naval_created(host, class, unit, pose, sim_world),
            Initializer::Projectile => ucs_shots::projectile_created(host, class, unit, sim_world),
            Initializer::Transport => ucx_transports::transport_created(host, class, unit, sim_world),
            Initializer::Base => uc_create::base_unit_created(host, class, unit, sim_world),
        }
    }

    enum Site {
        Tile([i32; 2]),
        Matrix([[f32; 4]; 4]),
    }
    pub(crate) struct Created {
        pub class: Option<UnitClassHandle>,
        pub unit: Option<UnitHandle>,
    }

    enum Placement {
        Centered(ee_base::math::types::Ge3DPoint),
        Exact(Site),
        Ground([f32; 2]),
    }

    struct UnitSpawn {
        class: crate::units::rec::ClassRef,
        creator: Option<UnitHandle>,
        placement: Placement,
        player: CreationPlayer,
        foundation: bool,
    }

    enum Spawn<'a> {
        Unit(UnitSpawn),
        Death { class: Option<UnitClassHandle>, unit: Option<UnitHandle> },
        Drop { links: &'a crate::tech::calamity_record::EeCalamityLinks, class: Option<crate::ids::ClassId> },
    }

    impl Spawn<'_> {
        fn resolve(self, world: &crate::World) -> Option<(UnitSpawn, Option<DropSite>)> {
            match self {
                Self::Unit(spawn) => Some((spawn, None)),
                Self::Death { class, unit } => {
                    let source = crate::units::unit_queries::UnitQueries { class, unit }.resolve(world);
                    let (death, owner, tile) = source.dispatch()?.immediate()?;
                    let spawn = UnitSpawn {
                        class: death.into(),
                        creator: None,
                        placement: Placement::Exact(Site::Tile(tile)),
                        player: CreationPlayer::Explicit(owner.into()),
                        foundation: false,
                    };
                    Some((spawn, None))
                }
                Self::Drop { links, class } => {
                    let drop = links.drop_site(world, class)?;
                    let tile = [drop.at.x, drop.at.y].map(ee_base::math::um::floor);
                    let spawn = UnitSpawn {
                        class: drop.class,
                        creator: drop.creator,
                        placement: Placement::Exact(Site::Tile(tile)),
                        player: CreationPlayer::Explicit(drop.player.into()),
                        foundation: false,
                    };
                    Some((spawn, Some(drop)))
                }
            }
        }
    }

    pub(in crate::units) fn create_death_class(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        // Read the dying unit's tile and Gaia slot with the linked class's
        // placement rules. Creation scripts still run after the borrow.
        let _ = spawn(owner, Spawn::Death { class, unit }, sim_world);
    }

    pub(crate) fn create_drop(
        owner: &dyn crate::world::game_hooks::GameWorld,
        links: &crate::tech::calamity_record::EeCalamityLinks,
        class: Option<crate::ids::ClassId>,
        sim_world: &mut crate::World,
    ) -> Option<(Created, DropSite)> {
        let (created, drop) = spawn(owner, Spawn::Drop { links, class }, sim_world)?;
        Some((created, drop?))
    }

    /// Resolve the placement and class in one session, then release the lookup before
    /// creation can re-enter the table. A missing slot can be reported to the caller.
    fn create_resolved(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: crate::units::rec::ClassRef,
        creator: Option<UnitHandle>,
        placement: Placement,
        player: CreationPlayer,
        foundation: bool,
        sim_world: &mut crate::World,
    ) -> Option<Created> {
        let request = UnitSpawn { class, creator, placement, player, foundation };
        spawn(owner, Spawn::Unit(request), sim_world).map(|(created, _)| created)
    }

    fn spawn(
        owner: &dyn crate::world::game_hooks::GameWorld,
        request: Spawn<'_>,
        sim_world: &mut crate::World,
    ) -> Option<(Created, Option<DropSite>)> {
        use crate::units::{uc_body::game::Game, uc_create, ucb_release, ucg_sea};
        use ee_base::math::types::GeTransformation;

        let h = &mut Game::for_owner(owner);
        let (site, player, (class, kind, z), (creator, foundation, drop)) = h.map_records(
            |world| {
                let (UnitSpawn { class, creator, placement, player, foundation }, drop) = request.resolve(world)?;
                let pending = (creator, foundation, drop);
                let site = match placement {
                    Placement::Exact(site) => site,
                    Placement::Centered(at) => {
                        let row = class.resolve(world)?;
                        let (handle, kind) = creation_for_class(row);
                        let site = Site::Matrix(centered_placement(at, row.fields.tile_size).m);
                        return Some((site, player.resolve(world, creator)?, (Some(handle), kind, 0.), pending));
                    }
                    Placement::Ground([x, y]) => {
                        let map = crate::units::rec::MapSource::Order.select(world).expect("terrain map");
                        let point = crate::terrain::ground::ground_point(
                            &map.terrain,
                            &ee_base::math::types::Ge3DPoint::new(x, y, 0.),
                        );
                        Site::Matrix(crate::units::uh_body::ground_transform([point.x, point.y, point.z]))
                    }
                };
                let tile = match site {
                    Site::Tile(xy) => Some(xy),
                    Site::Matrix(_) => None,
                };
                let slot = player.resolve(world, creator)?;
                Some((site, slot, creation_at(world, class, tile)?, pending))
            },
            sim_world,
        )?;
        let unit = match site {
            Site::Tile([x, y]) => match kind {
                Creation::Mining => ucb_release::mining_create_unit(
                    h,
                    class,
                    i64::from(x),
                    i64::from(y),
                    player,
                    foundation,
                    creator,
                    sim_world,
                ),
                Creation::Naval => {
                    ucg_sea::naval_citizen_create_unit(h, class, x, y, player, foundation, creator, sim_world)
                }
                Creation::Space => {
                    let mut t = ee_base::math::types::GeTransformation::IDENTITY;
                    t.m[0][3] = x as f32;
                    t.m[1][3] = y as f32;
                    ucb_release::space_create_unit(h, class, &mut t, player, foundation, creator, sim_world)
                }
                Creation::Building => ucb_release::create_unit(
                    h,
                    class,
                    i64::from(x),
                    i64::from(y),
                    player,
                    foundation,
                    creator,
                    sim_world,
                ),
                Creation::Submerged => ucg_sea::submerged_create_unit(
                    h,
                    class,
                    [x as f32, y as f32, z],
                    player,
                    foundation,
                    creator,
                    sim_world,
                ),
                Creation::Base => uc_create::base_create_unit(
                    h,
                    class,
                    i64::from(x),
                    i64::from(y),
                    player,
                    foundation,
                    creator,
                    sim_world,
                ),
            },
            Site::Matrix(m) => match kind {
                Creation::Mining => {
                    ucb_release::mining_create_unit_at(h, class, m, player, foundation, creator, sim_world)
                }
                Creation::Naval => {
                    ucg_sea::naval_priest_create_unit_at(h, class, &m, player, foundation, creator, sim_world)
                }
                Creation::Space => ucb_release::space_create_unit(
                    h,
                    class,
                    &mut GeTransformation { m },
                    player,
                    foundation,
                    creator,
                    sim_world,
                ),
                Creation::Building => ucb_release::create_unit_at(h, class, m, player, foundation, creator, sim_world),
                Creation::Submerged => {
                    ucg_sea::submerged_create_unit_at(h, class, &m, player, foundation, creator, sim_world)
                }
                Creation::Base => {
                    crate::units::uc_create::base_create_unit_at(h, class, m, player, foundation, creator, sim_world)
                }
            },
        };
        Some((Created { class, unit }, drop))
    }

    /// Resolve size and creation category from the same class row.
    pub(crate) fn create_centered(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: crate::ids::ClassId,
        at: ee_base::math::types::Ge3DPoint,
        player: RecordedPlayer,
        sim_world: &mut crate::World,
    ) -> Option<Created> {
        let class = crate::units::rec::ClassRef::Slot(class);
        create_resolved(owner, class, None, Placement::Centered(at), CreationPlayer::Explicit(player), false, sim_world)
    }

    pub(crate) fn create_for_gaia(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: crate::ids::ClassId,
        caster: Option<UnitHandle>,
        tile: [i32; 2],
        sim_world: &mut crate::World,
    ) -> Option<Created> {
        let class = crate::units::rec::ClassRef::Slot(class);
        create_resolved(
            owner,
            class,
            caster,
            Placement::Exact(Site::Tile(tile)),
            CreationPlayer::Gaia,
            false,
            sim_world,
        )
    }

    pub(crate) fn create_from_slot(
        owner: &dyn crate::world::game_hooks::GameWorld,
        id: crate::ids::ClassId,
        tile: [i32; 2],
        player: PlayerId,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        create_resolved(
            owner,
            crate::units::rec::ClassRef::Slot(id),
            None,
            Placement::Exact(Site::Tile(tile)),
            CreationPlayer::Explicit(player.into()),
            false,
            sim_world,
        )
        .map(|created| created.unit)
    }

    pub fn create_unit(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        tile: [i32; 2],
        player: impl Into<RecordedPlayer>,
        foundation: bool,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        create_resolved(
            owner,
            class.into(),
            creator,
            Placement::Exact(Site::Tile(tile)),
            CreationPlayer::Explicit(player.into()),
            foundation,
            sim_world,
        )
        .expect("creation by handle")
        .unit
    }

    pub(in crate::units) fn create_wall(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        tile: [i32; 2],
        foundation: bool,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        create_resolved(
            owner,
            class.into(),
            None,
            Placement::Exact(Site::Tile(tile)),
            CreationPlayer::Handle(player),
            foundation,
            sim_world,
        )
        .expect("creation by handle")
        .unit
    }

    pub(in crate::units) fn produce_at(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        matrix: [[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        create_resolved(
            owner,
            class.into(),
            unit,
            Placement::Exact(Site::Matrix(matrix)),
            CreationPlayer::Producer,
            false,
            sim_world,
        )
        .and_then(|created| created.unit)
    }

    pub(in crate::units) fn create_on_ground(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: crate::units::rec::ClassRef,
        player: PlayerId,
        point: [f32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        create_resolved(
            owner,
            class,
            None,
            Placement::Ground(point),
            CreationPlayer::Explicit(player.into()),
            false,
            sim_world,
        )
        .expect("ground placement resolves missing classes as base units")
        .unit
    }

    pub fn create_unit_at(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: impl Into<crate::units::rec::ClassRef>,
        creator: Option<UnitHandle>,
        mat: Option<[[f32; 4]; 4]>,
        player: PlayerId,
        foundation: bool,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let site = Site::Matrix(mat.unwrap_or(ee_base::math::types::GeTransformation::IDENTITY.m));
        create_resolved(
            owner,
            class.into(),
            creator,
            Placement::Exact(site),
            CreationPlayer::Explicit(player.into()),
            foundation,
            sim_world,
        )
        .expect("matrix placement resolves missing classes as base units")
        .unit
    }
    pub fn ground_location(world: &crate::World, class: Option<UnitClassHandle>, point: &mut [f32; 3]) {
        if let Some(c) = crate::units::rec::ClassRef::Handle(class).resolve(world) {
            let f = &c.fields;
            project_ground(f.category, f.unit_type, f.cruise_altitude, point, |x, y| {
                crate::units::rec::MapSource::Order.select(world).expect("terrain map").terrain.mesh_z(x, y)
            });
        }
    }

    pub use crate::units::ucs_impact::check_impact;
    pub use crate::units::ucs_shots::launch_projectile;
}

#[cfg(test)]
#[path = "uck_dispatch_tests.rs"]
mod tests;
