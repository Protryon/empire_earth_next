//! Tile visibility and shared sight changes. Each transition runs in its TSGT capture scope.

#![cfg_attr(test, allow(dead_code))]

use super::player::PlayerQuery;
use crate::app::sight_capture::{map_recording, Scope, Sight};
use crate::ids::{PlayerHandle, TileHandle};
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use crate::units::dm_body;
use crate::units::dop_records::RecordUpdate;
#[cfg(test)]
use crate::units::player_stats::Statistic;
use crate::units::rec::MapSource;
use crate::units::sight::{Footprint, Recipients};
use crate::units::tile_sight::{self, Change, MapPass, Sweep, SweepView};
use crate::world::game_hooks::GameWorld;
use crate::world::{view::Header, PlayerView, WorldRead};

pub(crate) struct OwnedGame<'t> {
    pub(crate) owner: &'t dyn GameWorld,
    pub(crate) token: &'t WorldRead<'t>,
}

impl OwnedGame<'_> {
    fn notify_minimap(&self, x: i32, y: i32, on: bool, world: &mut crate::World) {
        if self.token.view_in(world).is_some_and(|v| v.in_arena(world).map().is_some()) {
            world.minimap.count_cell([x, y], on);
        }
    }

    fn scope_map(&self) -> MapSource {
        if self.token.header().is_some() {
            MapSource::Published
        } else {
            MapSource::Active(None)
        }
    }

    pub(super) fn show_scope_tile(&self, x: i32, y: i32, on: bool, sim_world: &mut crate::World) {
        self.show(self.scope_map(), x, y, on, sim_world);
    }

    fn show(&self, source: MapSource, x: i32, y: i32, on: bool, sim_world: &mut crate::World) {
        self.notify_minimap(x, y, on, sim_world);
        self.single(Visibility::Terrain { source, at: [x, y], on }, sim_world);
    }

    /// Drain callback-free tiles in a single borrow. A display update follows
    /// the *last* image callback for a tile, before resolving the next tile.
    fn apply(
        &self,
        mut edits: impl Iterator<Item = Visibility>,
        viewer: Option<SweepView>,
        sim_world: &mut crate::World,
    ) {
        let mut batch = VisibilityBatch { pending: edits.next(), edits, viewer };
        while batch.pending.is_some() {
            match batch.commit_in(self.owner, self.token.header(), sim_world) {
                Some(Notification::Show { images, .. }) => {
                    images.apply(&mut dm_body::game::Game::for_owner(self.owner), sim_world)
                }
                Some(Notification::Hide { images, .. }) => {
                    images.apply(&mut dm_body::game::Game::for_owner(self.owner), sim_world)
                }
                Some(Notification::Display { at, on }) => {
                    // The minimap can change the published map. Resolve terrain
                    // after it returns, in the same phase as the next tile.
                    let source = self.scope_map();
                    self.notify_minimap(at[0], at[1], on, sim_world);
                    batch.pending = Some(Visibility::Terrain { source, at, on });
                }
                None => break,
            }
        }
    }

    fn sweep(&self, player: Option<PlayerHandle>, sweep: Sweep, sim_world: &mut crate::World) {
        let tiles = sweep.tiles().map(|at| Visibility::Tile(Change::player(sweep.on, true, player, None, at)));
        self.apply(tiles, Some(SweepView::new(player)), sim_world);
    }

    /// A headless match has no displayed map. Resolve its tiles and
    /// sparse player slots inside the edits that change visibility.
    pub(super) fn installed_footprint(&self, area: Footprint, recipients: Recipients, sim_world: &mut crate::World) {
        let on = area.on;
        let edits = move |recipient| area.tiles().map(move |at| Visibility::Installed { recipient, at, on });
        match recipients {
            Recipients::Sharer { player, .. } => self.apply(edits(InstalledRecipient::Sharer(player)), None, sim_world),
            Recipients::Owner { player, .. } => self.apply(edits(InstalledRecipient::Owner(player)), None, sim_world),
            Recipients::Everyone => {
                let slots = (1..crate::ids::PlayerId::MAX_SLOTS)
                    .filter_map(crate::ids::PlayerId::from_index)
                    .map(InstalledRecipient::Slot);
                self.apply(slots.flat_map(edits), None, sim_world);
            }
        }
    }

    fn single(&self, edit: Visibility, sim_world: &mut crate::World) {
        self.apply(std::iter::once(edit), None, sim_world);
    }
}

pub(super) fn terrain_sight(world: &mut crate::World, source: MapSource, at: [i32; 2], on: bool) {
    let map = source.select_mut(world).expect("sight terrain");
    let [x, y] = at.map(|v| v as u32);
    if on {
        map.terrain.reference_tile(x, y);
    } else {
        map.terrain.dereference_tile(x, y);
    }
}

struct VisibilityBatch<I> {
    edits: I,
    pending: Option<Visibility>,
    viewer: Option<SweepView>,
}

impl<I: Iterator<Item = Visibility>> RecordUpdate<Option<Header>> for &mut VisibilityBatch<I> {
    type Output = Option<Notification>;
    fn apply(self, world: &mut crate::World, header: Option<Header>) -> Self::Output {
        // Recheck admission only when returning from an image callback.
        let mut installed = None;
        while let Some(edit) = &mut self.pending {
            if matches!(edit, Visibility::Installed { .. })
                && !*installed.get_or_insert_with(|| super::rec::standalone_orders(world))
            {
                return None;
            }
            let event = edit.advance(world, header, self.viewer.as_mut());
            if matches!(
                event,
                None | Some(Notification::Show { resume: false, .. } | Notification::Hide { resume: false, .. })
            ) {
                self.pending = self.edits.next();
            }
            if event.is_some() {
                return event;
            }
        }
        None
    }
}

#[derive(Clone, Copy)]
enum InstalledRecipient {
    Sharer(PlayerHandle),
    Owner(PlayerHandle),
    Slot(crate::ids::PlayerId),
}

enum Visibility {
    Installed { recipient: InstalledRecipient, at: [i32; 2], on: bool },
    Terrain { source: MapSource, at: [i32; 2], on: bool },
    Tile(Change),
}

impl Visibility {
    /// Count every ally, even when already visible. Without images there
    /// is nothing to remove on a reveal. A missing tile never reaches the display.
    fn advance(
        &mut self,
        world: &mut crate::World,
        header: Option<Header>,
        viewer: Option<&mut SweepView>,
    ) -> Option<Notification> {
        // Resolve each tile once. A doppelganger callback can replace
        // the map or a later slot but must resume this same tile.
        if let Self::Installed { recipient, at, on } = *self {
            let change = match recipient {
                InstalledRecipient::Sharer(player) => {
                    let tile = tile_sight::tile_at(world, None, at);
                    Change::count_only(on, tile, Some(player))
                }
                InstalledRecipient::Owner(player) => Change::player(on, true, Some(player), None, at),
                InstalledRecipient::Slot(slot) => {
                    Change::player(on, true, Some(world.player(slot)?.handle()), None, at)
                }
            };
            *self = Self::Tile(change);
        }
        if let Self::Terrain { source, at, on } = *self {
            terrain_sight(world, source, at, on);
            return None;
        }
        let Self::Tile(change) = self else { unreachable!("resolved visibility edit") };
        let display = viewer.is_some_and(|v| v.visible(world, header));
        while !change.done() {
            let Some((tile, player)) = change.advance(world, header) else { break };
            let resume = display || !change.done();
            if change.on {
                let [x, y] = change.at;
                if let Some(images) = dm_body::ShownTile::prepare(world, tile, player, (i64::from(x), i64::from(y))) {
                    return Some(Notification::Show { images, resume });
                }
            } else if let Some(images) = dm_body::HiddenTile::prepare(world, tile, player) {
                return Some(Notification::Hide { images, resume });
            }
        }
        (display && change.has_tile()).then_some(Notification::Display { at: change.at, on: change.on })
    }
}

enum Notification {
    Show { images: dm_body::ShownTile, resume: bool },
    Hide { images: dm_body::HiddenTile, resume: bool },
    Display { at: [i32; 2], on: bool },
}

/// StartGame's reveal visits tiles in row order. Briefly seeing each tile
/// leaves it explored, creates remembered images and preserves alert counts.
/// Only the roster and map extent are fixed across image callbacks.
pub(super) struct NativeReveal {
    size: i32,
    players: Vec<PlayerHandle>,
}

impl NativeReveal {
    pub(super) fn prepare(world: &crate::World) -> Option<Self> {
        if !world.standalone_options.as_ref()?.reveal_map {
            return None;
        }
        let size = world.map()?.size() as i32;
        let players = world.players().filter(|(id, _)| id.index() != 0).map(|(_, player)| player.handle()).collect();
        Some(Self { size, players })
    }

    pub(super) fn run(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        let tiles = (0..self.size).flat_map(|y| (0..self.size).map(move |x| [x, y]));
        let edits = tiles.flat_map(|at| {
            self.players.iter().flat_map(move |&player| {
                [true, false]
                    .into_iter()
                    .map(move |on| Visibility::Tile(Change::player(on, false, Some(player), None, at)))
            })
        });
        let token = crate::world::view::WorldPublication::for_player(None).read_for(owner);
        OwnedGame { owner, token: &token }.apply(edits, None, sim_world);
    }
}

pub(super) struct SightPublication;

impl super::player::PlayerQuery for SightPublication {
    type Output = crate::world::view::WorldPublication;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let p = world.player_by_handle(player).map(PlayerView::from_player);
        crate::world::view::WorldPublication::for_player(p)
    }
}

/// Retain the publishing game for the whole change, including changes to
/// allies' visibility. No player reference crosses the callbacks.
fn with_player_in(
    owner: &dyn GameWorld,
    player: Option<PlayerHandle>,
    f: impl FnOnce(&mut OwnedGame<'_>, &mut crate::World),
    sim_world: &mut crate::World,
) {
    let publication = if player.is_none() {
        crate::world::view::WorldPublication::for_player(None)
    } else {
        SightPublication.read(sim_world, player)
    };
    let token = publication.read_for(owner);
    f(&mut OwnedGame { owner, token: &token }, sim_world);
}

pub(super) fn tile(
    g: &mut OwnedGame<'_>,
    on: bool,
    tile: Option<TileHandle>,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) {
    let sight = if on { Sight::TileAdd } else { Sight::TileRemove };
    let token = g.token;
    Scope::tile(sight, player, tile, [-1, -1]).run(
        token,
        map_recording(token.view_in(sim_world).map(|v| v.in_arena(sim_world))).as_deref(),
        sim_world,
        |sim_world| {
            g.single(Visibility::Tile(Change::count_only(on, tile, player)), sim_world);
        },
    );
}

pub(super) fn player_change(
    g: &mut OwnedGame<'_>,
    player: Option<PlayerHandle>,
    tile: Option<TileHandle>,
    at: [i32; 2],
    shared: bool,
    add: bool,
    sim_world: &mut crate::World,
) {
    let sight = match (shared, add) {
        (true, true) => Sight::SharedAdd,
        (true, false) => Sight::SharedRemove,
        (false, true) => Sight::OwnAdd,
        (false, false) => Sight::OwnRemove,
    };
    let token = g.token;
    Scope::tile(sight, player, tile, if add { at } else { [-1, -1] }).run(
        token,
        map_recording(token.view_in(sim_world).map(|v| v.in_arena(sim_world))).as_deref(),
        sim_world,
        |sim_world| {
            g.single(Visibility::Tile(Change::player(add, shared, player, Some(tile), at)), sim_world);
        },
    );
}

pub fn player_sight_in(
    owner: &dyn GameWorld,
    player: Option<PlayerHandle>,
    tile: Option<TileHandle>,
    at: [i32; 2],
    shared: bool,
    add: bool,
    sim_world: &mut crate::World,
) {
    with_player_in(owner, player, |g, sim_world| player_change(g, player, tile, at, shared, add, sim_world), sim_world);
}

/// A circle change and its capture share one set of arguments.
pub(super) fn circle(
    g: &mut OwnedGame<'_>,
    sight: Sight,
    player: Option<PlayerHandle>,
    [x0, y0, x1, y1, radius]: [f32; 5],
    sim_world: &mut crate::World,
) {
    let token = g.token;
    Scope::circle(sight, player, [x0, y0, x1, y1, radius]).run(
        token,
        map_recording(token.view_in(sim_world).map(|v| v.in_arena(sim_world))).as_deref(),
        sim_world,
        |sim_world| {
            let old = [x0, y0];
            let new = [x1, y1];
            match sight {
                Sight::CircleAdd | Sight::CircleRemove => {
                    g.sweep(player, Sweep::circle(sight == Sight::CircleAdd, old, radius), sim_world)
                }
                Sight::RingAdd | Sight::RingRemove => {
                    g.sweep(player, Sweep::ring(sight == Sight::RingAdd, old, new, radius), sim_world)
                }
                Sight::CircleMove => {
                    for sweep in Sweep::movement(old, new, radius) {
                        g.sweep(player, sweep, sim_world);
                    }
                }
                _ => unreachable!("expected a sight circle operation"),
            }
        },
    );
}

/// A whole-map pass has no callbacks. Resolve the player's publication,
/// walk the terrain and record its final visibility in the same edit.
impl RecordUpdate<Option<Header>> for MapPass {
    type Output = ();
    fn apply(self, world: &mut crate::World, saved: Option<Header>) {
        let (player, kind) = match self {
            Self::Fog(player) => (player, Sight::FogSeen),
            Self::Explore(player) => (player, Sight::ExploreUnseen),
            Self::PrepareSave => return self.run(world, saved),
        };
        let seat = world.player_by_handle(player).map(PlayerView::from_player);
        let header = crate::world::view::WorldPublication::for_player(seat).header();
        self.run(world, header);
        crate::app::sight_capture::record_pass(world, header.map(|header| header.of(world)), kind, player);
    }
}

/// Clear the explored flags for every player on the save map.
pub fn prepare_save_in(owner: &dyn GameWorld, token: &WorldRead, sim_world: &mut crate::World) {
    MapPass::PrepareSave.commit_in(owner, token.header(), sim_world)
}

pub fn fog_seen_in(owner: &dyn GameWorld, player: Option<PlayerHandle>, sim_world: &mut crate::World) {
    MapPass::Fog(player).commit_in(owner, None, sim_world)
}

pub fn explore_unseen_in(owner: &dyn GameWorld, player: crate::ids::PlayerHandle, sim_world: &mut crate::World) {
    MapPass::Explore(Some(player)).commit_in(owner, None, sim_world)
}

pub(crate) fn explore_unseen(world: &mut crate::World, player: PlayerHandle) {
    MapPass::Explore(Some(player)).apply(world, None)
}

/// Hold only handles across player changes. Each terrain borrow ends before the next
/// operation, as changing visibility can trigger other map updates.
struct Nearby<'a, 't> {
    game: &'a mut OwnedGame<'t>,
    source: crate::units::rec::MapSource,
    player: Option<PlayerHandle>,
}

struct WaterSearch<'a> {
    scan: &'a mut crate::app::map::SightScan,
    source: &'a mut MapSource,
    view: Option<crate::world::WorldView<'a>>,
}

impl super::player::PlayerQuery for WaterSearch<'_> {
    type Output = Option<(Option<TileHandle>, [i32; 2])>;
    fn read(self, w: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let Self { scan, source, view } = self;
        scan.prepare(|[x, y], radius, shared| {
            if !w.sight_updates_enabled {
                return None;
            }
            let map = match view.and_then(|v| v.in_arena(w).map()) {
                Some(m) => m.key(),
                None => w.map().and_then(crate::world::Map::key),
            };
            *source = MapSource::Installed(map);
            let local = tile_sight::local_player(w, view);
            let visible = local == player
                || (shared
                    && w.player_by_handle(local)
                        .zip(w.player_by_handle(player))
                        .is_some_and(|(a, b)| a.is_allied_with(b) && a.saved.shared_los && b.saved.shared_los));
            let mut tiles = Vec::new();
            #[cfg(not(test))]
            crate::units::uu_ffi::tiles_near_point_recorded(w, [x, y, 0.], radius, &mut tiles);
            #[cfg(test)]
            crate::units::uu_tiles::tiles_near_point(x, y, radius, &mut tiles);
            Some((visible, tiles))
        })?;
        // Hold this terrain only while skipping dry cells. Changing a
        // water tile can replace the map, so reacquire after each result.
        let map = source.select(w);
        scan.next_water(|at| {
            let terrain = &map.expect("sight terrain").terrain;
            let [x, y] = at.map(|i| i as u32);
            (terrain.is_valid_tile(x, y) && terrain.is_water_tile(x, y)).then(|| tile_sight::tile_at(w, view, at))
        })
    }
}

impl crate::app::map::SightMap for Nearby<'_, '_> {
    fn next_water(
        &mut self,
        scan: &mut crate::app::map::SightScan,
        sim_world: &crate::World,
    ) -> Option<(Option<TileHandle>, [i32; 2])> {
        {
            let world = sim_world;
            WaterSearch { scan, source: &mut self.source, view: self.game.token.view_in(world) }
                .read(world, self.player)
        }
    }
    fn sight_at(
        &mut self,
        tile: Option<TileHandle>,
        at: [i32; 2],
        add: bool,
        shared: bool,
        sim_world: &mut crate::World,
    ) {
        player_change(self.game, self.player, tile, at, shared, add, sim_world);
    }
    fn show(&mut self, [x, y]: [i32; 2], on: bool, sim_world: &mut crate::World) {
        self.game.show(self.source, x, y, on, sim_world);
    }
}

pub fn sight_near_in(
    owner: &dyn GameWorld,
    player: Option<PlayerHandle>,
    [x, y]: [f32; 2],
    radius: f32,
    shared: bool,
    add: bool,
    sim_world: &mut crate::World,
) {
    with_player_in(
        owner,
        player,
        |game, sim_world| {
            let rec = map_recording(game.token.view_in(sim_world).map(|v| v.in_arena(sim_world)));
            Scope::near(player, [x, y], radius, shared, add).run(game.token, rec.as_deref(), sim_world, |sim_world| {
                let mut near = Nearby { game, source: MapSource::Active(None), player };
                crate::app::map::sight(&mut near, x, y, radius, shared, add, sim_world);
            })
        },
        sim_world,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;
    use crate::ids::{ClassId, PlayerId, TilePos, UnitId};
    use crate::units::dm_body::{has_doppelganger, DmHost, Records};
    use crate::units::kinds::ObjectKind;
    use crate::world::game_hooks::WorldAccess;
    use crate::world::{Map, Player, Unit, UnitClass};
    use std::panic::Location;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct TestOwner(Mutex<WorldAccess>, AtomicUsize);

    impl GameWorld for TestOwner {
        fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.0.try_lock().expect("non-reentrant World read").read(caller, f);
        }
        fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.1.fetch_add(1, Ordering::Relaxed);
            self.0.try_lock().expect("non-reentrant World write").write(caller, f);
        }
    }

    struct SightFixture {
        unit_id: UnitId,
        unit: UnitHandle,
        tile: TileHandle,
        player: PlayerHandle,
    }

    fn build_sight_world(hit_points: i32) -> (TestOwner, SightFixture) {
        let mut world = crate::World::new();

        let class_id = ClassId::new(1);
        let mut cls = UnitClass::new();
        cls.fields.category = EEUnitCategory::kUnitCategoryBuilding;
        cls.fields.unit_type = ClassId::new(43);
        cls.fields.tile_size = 1;
        cls.fields.scale = 1.0;
        world.unit_classes_mut().insert(class_id, cls);

        let mut map = Box::new(Map::new(1.0));
        world.name_map(&mut map);
        map.rts.size = 2;
        map.set_player_count(2);
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (idx, tile) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 0, Some(idx));

        let mut sim_player = Box::new(Player::new());
        sim_player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        sim_player.rts.save_vis_map = true;
        let player = world.name_player(&mut sim_player);
        let player_id = PlayerId::new(1).unwrap();
        world.set_player(player_id, sim_player);

        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind = ObjectKind::ComplexUnit;
        u.rts.unit_id = 0x0100_0001;
        u.rts.is_valid = true;
        u.rts.player = Some(player_id);
        u.rts.tile = Some(TilePos::new(0, 0));
        u.rts.tile_xy = Some([0, 0]);
        u.unit.hit_points = hit_points;
        u.unit.unit_class = Some(class_id);
        u.complex.is_built = true;
        u.physical_model.scale = 1.0;
        let (unit_id, unit) = world.units_mut().insert(u, true);
        world.units_mut().get_mut(unit_id).unwrap().unit.complex_unit = Some(unit_id);
        map.tile_by_array_index_mut(idx as usize).unwrap().add_unit_raw(unit);
        world.install_map(map);

        (
            TestOwner(Mutex::new(WorldAccess::new(world)), AtomicUsize::new(0)),
            SightFixture { unit_id, unit, tile: tile.unwrap(), player },
        )
    }

    #[test]
    fn terrain_pass_respects_the_installed_grid_and_rechecks_the_active_one() {
        let mut world = crate::World::new();
        let [editor, game] = [1., 2.].map(|scale| {
            let mut map = Box::new(Map::new(scale));
            map.terrain.create_flat_mesh(4, 4);
            Some(world.install_map(map))
        });
        for source in [MapSource::Installed(editor), MapSource::Active(None), MapSource::Installed(editor)] {
            let mut edit = Visibility::Terrain { source, at: [4, 3], on: true };
            assert!(edit.advance(&mut world, None, None).is_none());
        }
        assert_eq!(world.map_by_handle(editor).unwrap().terrain.tile(4, 3).reference_count, 3);
        assert_eq!(world.map_by_handle(game).unwrap().terrain.tile(4, 3).reference_count, 2);
        world.remove_map(game);
        terrain_sight(&mut world, MapSource::Active(None), [4, 3], false);
        assert_eq!(world.map_by_handle(editor).unwrap().terrain.tile(4, 3).reference_count, 2);
    }

    #[test]
    fn installed_footprints_count_sharers_and_share_wonders_across_sparse_slots() {
        let (owner, a) = build_sight_world(150);
        let session = &owner as &dyn GameWorld;
        let area = Footprint { origin: [0, 0], size: 2, on: true };
        let sharer = Recipients::Sharer { player: a.player, visible: false };
        let apply = |footprint, who| {
            session.update(|sim_world| {
                with_player_in(
                    session,
                    Some(a.player),
                    |g, sim_world| g.installed_footprint(footprint, who, sim_world),
                    sim_world,
                )
            })
        };
        let seen = |slot| dm_body::game::Game::for_owner(session).read(|world| world.visibility(a.tile, slot));
        apply(area, sharer);
        assert_eq!(seen(1), 0, "an unpublished staged map has no footprint");
        session.update(|world| {
            world.set_standalone_rate(2, 1.);
            let mut other = Box::new(Player::new());
            other.rts.player_id = crate::ids::PlayerId::new(4).unwrap();
            world.set_player(PlayerId::new(4).unwrap(), other);
            world.map_mut().unwrap().tile_by_array_index_mut(0).unwrap().resize_visibility(3);
        });
        apply(area, sharer);
        assert_eq!(seen(1), 2);
        assert_eq!(
            session.inspect(|w| w
                .player(PlayerId::new(1).unwrap())
                .unwrap()
                .stats_store
                .last(Statistic::TilesExplored)),
            0
        );
        let writes = owner.1.load(Ordering::Relaxed);
        apply(area, Recipients::Everyone);
        assert_eq!(owner.1.load(Ordering::Relaxed), writes + 1, "one edit without image callbacks");
        assert_eq!([seen(1), seen(2), seen(4)], [3, 0, 2]);
        assert_eq!(
            session.inspect(|w| w
                .player(PlayerId::new(4).unwrap())
                .unwrap()
                .stats_store
                .last(Statistic::TilesExplored)),
            1
        );
        apply(Footprint { on: false, ..area }, sharer);
        assert_eq!(seen(1), 2);
        apply(area, Recipients::Owner { player: a.player, visible: false });
        assert_eq!([seen(1), seen(4)], [3, 2]);
    }

    #[test]
    fn installed_footprint_images_are_found_and_retired_through_their_viewer_slot() {
        let (owner, a) = build_sight_world(150);
        let session = &owner as &dyn GameWorld;
        let held = session.update(|w| {
            w.set_standalone_rate(2, 1.);
            w.units_mut().add_holder(a.unit_id).unwrap()
        });
        for on in [true, false] {
            session.update(|sim_world| {
                with_player_in(
                    session,
                    Some(a.player),
                    |g, sim_world| {
                        g.installed_footprint(
                            Footprint { origin: [0, 0], size: 1, on },
                            Recipients::Owner { player: a.player, visible: false },
                            sim_world,
                        )
                    },
                    sim_world,
                )
            });
        }
        let sweep = session.inspect(|w| {
            assert!(dm_body::has_doppelganger_of(w, a.tile, a.unit, 1));
            assert!(!dm_body::has_doppelganger_of(w, a.tile, a.unit, 0));
            assert_eq!(w.units().holders(a.unit_id), Some(held + 1));
            dm_body::ImageSweep::prepare(w, Some(a.player))
        });
        session.update(|sim_world| sweep.apply(&mut dm_body::game::Game::for_owner(session), sim_world));
        session.inspect(|w| {
            assert!(!has_doppelganger(w, a.tile, a.unit));
            assert_eq!(w.units().holders(a.unit_id), Some(held));
        });
    }

    #[test]
    fn circle_skips_empty_cells_without_reopening_the_world() {
        let (owner, a) = build_sight_world(150);
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_player_in(
                &owner,
                Some(a.player),
                |g, sim_world| g.sweep(Some(a.player), Sweep::circle(true, [0.5, 0.5], 2.0), sim_world),
                sim_world,
            )
        });
        assert_eq!(owner.1.load(Ordering::Relaxed), 1);
        assert_eq!(dm_body::game::Game::for_owner(&owner).read(|w| w.visibility(a.tile, 1)), 2);
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_player_in(
                &owner,
                Some(a.player),
                |g, sim_world| g.sweep(Some(a.player), Sweep::circle(false, [0.5, 0.5], 2.0), sim_world),
                sim_world,
            )
        });
        assert!(dm_body::game::Game::for_owner(&owner).read(|w| has_doppelganger(w, a.tile, a.unit)));
    }

    #[test]
    fn native_reveal_explores_the_sparse_map_without_keeping_units_visible() {
        let (owner, a) = build_sight_world(150);
        let session = &owner as &dyn GameWorld;
        session.update(|world| {
            world.native_restore = true;
            world.set_player(PlayerId::new(0).unwrap(), Box::new(Player::new()));
            world.standalone_options = Some(Default::default());
            assert!(NativeReveal::prepare(world).is_none());
            world.standalone_options.as_mut().unwrap().reveal_map = true;
        });
        session.update(|sim_world| NativeReveal::prepare(sim_world).unwrap().run(session, sim_world));
        session.inspect(|world| {
            let map = world.map().unwrap();
            assert!(map.tile(1, 1).is_none());
            let tile = map.tile(0, 0).unwrap();
            assert_eq!(tile.visibility(0), 0);
            assert_eq!(tile.visibility(1), 1);
            assert_eq!(world.player(PlayerId::new(1).unwrap()).unwrap().stats_store.last(Statistic::TilesExplored), 0);
        });
        assert!(dm_body::game::Game::for_owner(session).read(|w| has_doppelganger(w, a.tile, a.unit)));

        session
            .update(|sim_world| player_sight_in(session, Some(a.player), Some(a.tile), [0, 0], false, true, sim_world));
        session.update(|sim_world| NativeReveal::prepare(sim_world).unwrap().run(session, sim_world));
        assert_eq!(dm_body::game::Game::for_owner(session).read(|w| w.visibility(a.tile, 1)), 2);
    }

    #[test]
    fn shared_reveal_without_images_finishes_in_one_write() {
        let (owner, a) = build_sight_world(150);
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| player_sight_in(&owner, Some(a.player), Some(a.tile), [0, 0], true, true, sim_world));
        assert_eq!(owner.1.load(Ordering::Relaxed), 1);
        assert_eq!(dm_body::game::Game::for_owner(&owner).read(|w| w.visibility(a.tile, 1)), 2);
    }

    #[test]
    fn sight_transitions_and_doppelgangers_isolate_across_two_independent_worlds() {
        let (owner_a, a) = build_sight_world(150);
        let (owner_b, b) = build_sight_world(275);
        assert_eq!(a.unit_id, b.unit_id);

        // Revealing tile (0, 0) for player 1 in world A raises sight and records first sighting only in world A.
        (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            player_sight_in(&owner_a, Some(a.player), Some(a.tile), [0, 0], false, true, sim_world)
        });
        assert_eq!(dm_body::game::Game::for_owner(&owner_a).read(|w| w.visibility(a.tile, 1)), 2);
        assert_eq!(dm_body::game::Game::for_owner(&owner_b).read(|w| w.visibility(b.tile, 1)), 0);
        let explored_a = (&owner_a as &dyn GameWorld)
            .inspect(|w| w.player(PlayerId::new(1).unwrap()).unwrap().stats_store.last(Statistic::TilesExplored));
        let explored_b = (&owner_b as &dyn GameWorld)
            .inspect(|w| w.player(PlayerId::new(1).unwrap()).unwrap().stats_store.last(Statistic::TilesExplored));
        assert_eq!((explored_a, explored_b), (1, 0));

        // Dropping sight in world A transitions tile (0, 0) to explored (1) and leaves a doppelganger only in world A.
        (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            player_sight_in(&owner_a, Some(a.player), Some(a.tile), [0, 0], false, false, sim_world)
        });
        assert_eq!(dm_body::game::Game::for_owner(&owner_a).read(|w| w.visibility(a.tile, 1)), 1);
        assert!(dm_body::game::Game::for_owner(&owner_a).read(|w| has_doppelganger(w, a.tile, a.unit)));
        assert!(!dm_body::game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));

        // Exploring unseen tiles in world B transitions world B's tile to explored (1),
        // then showing and hiding it spawns world B's own doppelganger ID 1.
        (&owner_b as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| explore_unseen_in(&owner_b, b.player, sim_world));
        assert_eq!(dm_body::game::Game::for_owner(&owner_b).read(|w| w.visibility(b.tile, 1)), 1);
        (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            player_sight_in(&owner_b, Some(b.player), Some(b.tile), [0, 0], false, true, sim_world)
        });
        assert_eq!(dm_body::game::Game::for_owner(&owner_b).read(|w| w.visibility(b.tile, 1)), 2);
        (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            player_sight_in(&owner_b, Some(b.player), Some(b.tile), [0, 0], false, false, sim_world)
        });
        assert_eq!(dm_body::game::Game::for_owner(&owner_b).read(|w| w.visibility(b.tile, 1)), 1);
        let dop_a = dm_body::game::Game::for_owner(&owner_a).read(|w| w.slot(a.tile, 0).unwrap());
        let dop_b = dm_body::game::Game::for_owner(&owner_b).read(|w| w.slot(b.tile, 0).unwrap());
        assert_eq!(dop_a, dop_b);
        let dop_id = dop_a;

        let hp_a = dm_body::game::Game::for_owner(&owner_a)
            .read(|w| w.doppelganger(dop_id).unwrap().complex.packed_hit_points);
        let hp_b = dm_body::game::Game::for_owner(&owner_b)
            .read(|w| w.doppelganger(dop_id).unwrap().complex.packed_hit_points);
        assert_eq!(hp_a & i32::MAX, 150);
        assert_eq!(hp_b & i32::MAX, 275);

        // Re-showing tile (0, 0) in world A clears world A's doppelganger while leaving world B's intact;
        // fog_seen_in then returns world A's visibility back to explored (1) without touching world B.
        (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            player_sight_in(&owner_a, Some(a.player), Some(a.tile), [0, 0], false, true, sim_world)
        });
        assert_eq!(dm_body::game::Game::for_owner(&owner_a).read(|w| w.visibility(a.tile, 1)), 2);
        assert!(!dm_body::game::Game::for_owner(&owner_a).read(|w| has_doppelganger(w, a.tile, a.unit)));
        assert!(dm_body::game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
        (&owner_a as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fog_seen_in(&owner_a, Some(a.player), sim_world));
        assert_eq!(dm_body::game::Game::for_owner(&owner_a).read(|w| w.visibility(a.tile, 1)), 1);
        assert!(dm_body::game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
    }
}
