//! The tile sight's world in the game (tile_sight.rs): the map, tiles and players read through the world views
//! (ee_sim::world), the visibility words written through each tile's `mVisibility`, and the C++ calls through
//! the sight host `ee_units_sight_host` (EEComplexUnit.cpp; units round 14: was `ee_units_tile_sight_host`). The entry
//! points the C++ forwarders and the sight bodies call, each inside its TSGT capture scope (app/sight_capture.rs;
//! units round 14: were EESightRings.cpp's helpers). Absent from a test binary.

#![cfg(not(test))]

use crate::app::sight_capture::{Scope, Sight};
use crate::units::sight_host::{
    EE_UNITS_SIGHT_SHOW, EE_UNITS_SIGHT_SHOW_OFF, EE_UNITS_SIGHT_SHOW_TILE, EE_UNITS_SIGHT_SHOW_TILE_OFF,
};
use crate::units::tile_sight::{self, SightWorld};
use crate::world::{WorldRead, WorldView};

/// `gDoppelgangerManager.TileShown(tile a, x c, y d, player b)`
pub const EE_UNITS_TILE_SIGHT_SHOWN: i32 = 14040;
/// `gDoppelgangerManager.TileHidden(tile a, player b)`
pub const EE_UNITS_TILE_SIGHT_HIDDEN: i32 = 14041;
/// player a's `mSavedGroups.Reset(0x18, 1)`
pub const EE_UNITS_TILE_SIGHT_FIRST: i32 = 14042;
// (the minimap's and the terrain mesh's counts are the sight host's EE_UNITS_SIGHT_SHOW* statements)

pub(crate) struct Game<'t> {
    pub(crate) world: Option<WorldView<'t>>,
    pub(super) token: &'t WorldRead,
}

impl<'t> Game<'t> {
    fn host(&mut self, op: i32, a: u64, b: u64, c: i64, d: i64) {
        // SAFETY: all sight ops are answered in Rust
        {
            let _ = crate::units::host_fwd::sight(op, a, b, c, d, &mut [0.0; 3]);
        }
    }
}

impl SightWorld for Game<'_> {
    fn tile(&mut self, x: i64, y: i64) -> u64 {
        self.world.and_then(|w| w.map()).and_then(|m| m.tile(x, y)).map_or(0, |t| t.handle())
    }
    fn map_size(&mut self) -> i64 {
        self.world.and_then(|w| w.map()).map_or(0, |m| m.size())
    }
    fn map_players(&mut self) -> u64 {
        self.world.and_then(|w| w.map()).map_or(0, |m| m.player_count())
    }
    fn word(&mut self, tile: u64, w: usize) -> u32 {
        crate::units::rec::with_tile(tile, |t| t.visibility_word(w)).flatten().unwrap_or(0)
    }
    fn set_word(&mut self, tile: u64, w: usize, value: u32) {
        crate::units::rec::with_tile_mut(tile, |t| t.set_visibility_word(w, value));
    }
    fn player_id(&mut self, player: u64) -> u32 {
        crate::units::rec::with_player(player, |p| p.id()).unwrap_or(0)
    }
    fn shared_los(&mut self, player: u64) -> bool {
        crate::units::rec::with_player(player, |p| p.shared_los()).unwrap_or(false)
    }
    fn enemy(&mut self, player: u64, id: u32) -> u64 {
        crate::units::rec::with_player(player, |p| p.enemy(id as usize)).unwrap_or(0)
    }
    fn allies(&mut self, player: u64) -> usize {
        crate::units::rec::with_player(player, |p| p.allies_len()).unwrap_or(0)
    }
    fn ally(&mut self, player: u64, i: usize) -> u64 {
        crate::units::rec::with_player(player, |p| p.ally_handle(i)).unwrap_or(0)
    }
    fn current_player(&mut self) -> u64 {
        self.world.and_then(|w| w.current_player()).map_or(0, |p| p.handle())
    }
    fn world_player(&mut self, i: usize) -> u64 {
        self.world.and_then(|w| w.player(i)).map_or(0, |p| p.handle())
    }
    fn tile_shown(&mut self, tile: u64, x: i64, y: i64, player: u64) {
        self.host(EE_UNITS_TILE_SIGHT_SHOWN, tile, player, x, y);
    }
    fn tile_hidden(&mut self, tile: u64, player: u64) {
        self.host(EE_UNITS_TILE_SIGHT_HIDDEN, tile, player, 0, 0);
    }
    fn first_sighting(&mut self, player: u64) {
        self.host(EE_UNITS_TILE_SIGHT_FIRST, player, 0, 0, 0);
    }
    fn show(&mut self, on: bool, x: i64, y: i64) {
        let (count, mesh) = if on {
            (EE_UNITS_SIGHT_SHOW, EE_UNITS_SIGHT_SHOW_TILE)
        } else {
            (EE_UNITS_SIGHT_SHOW_OFF, EE_UNITS_SIGHT_SHOW_TILE_OFF)
        };
        self.host(count, 0, 0, x, y);
        self.host(mesh, 0, 0, x, y);
    }
}

pub(crate) fn with_game(f: impl FnOnce(&mut Game<'_>)) {
    crate::units::rec::with_read(|token| {
        let world = WorldView::global(token);
        f(&mut Game { world, token });
    });
}

pub(super) fn tile(g: &mut Game<'_>, on: bool, tile: u64, player: u64) {
    let sight = if on { Sight::TileAdd } else { Sight::TileRemove };
    Scope::tile(sight, player, tile, [-1, -1]).run(|| tile_sight::tile_sight(g, on, tile, player));
}

pub(super) fn player_change(g: &mut Game<'_>, player: u64, tile: u64, at: [i32; 2], shared: bool, add: bool) {
    let sight = match (shared, add) {
        (true, true) => Sight::SharedAdd,
        (true, false) => Sight::SharedRemove,
        (false, true) => Sight::OwnAdd,
        (false, false) => Sight::OwnRemove,
    };
    Scope::tile(sight, player, tile, if add { at } else { [-1, -1] }).run(|| {
        let [x, y] = if add { at } else { [0, 0] };
        tile_sight::player_sight(g, add, shared, player, tile, x.into(), y.into());
    });
}

pub fn player_sight(player: u64, tile: u64, at: [i32; 2], shared: bool, add: bool) {
    with_game(|g| player_change(g, player, tile, at, shared, add));
}

pub fn player_sight_at(player: u64, at: [i32; 2], shared: bool, add: bool) {
    with_game(|g| {
        if g.world.is_none() {
            return;
        }
        let tile = g.tile(at[0].into(), at[1].into());
        player_change(g, player, tile, at, shared, add);
    });
}

/// A circle change and its capture share one set of arguments.
pub(super) fn circle(g: &mut Game<'_>, sight: Sight, player: u64, [x0, y0, x1, y1, radius]: [f32; 5]) {
    Scope::circle(sight, player, [x0, y0, x1, y1, radius]).run(|| match sight {
        Sight::CircleAdd | Sight::CircleRemove => {
            tile_sight::circle(g, sight == Sight::CircleAdd, x0, y0, radius, player)
        }
        Sight::RingAdd | Sight::RingRemove => {
            tile_sight::ring_step(g, sight == Sight::RingAdd, x0, y0, x1, y1, radius, player)
        }
        Sight::CircleMove => tile_sight::move_circle(g, x0, y0, x1, y1, radius, player),
        _ => unreachable!("expected a sight circle operation"),
    });
}

/// `RTSMap::FogSeen(player)` (kind 0), `ExploreUnseen(player)` (1), `EEMap::PrepareSave`'s visibility pass (2)
/// of map `map`
pub fn map_sight(kind: Sight, player: u64) {
    with_game(|g| match kind {
        Sight::FogSeen | Sight::ExploreUnseen => tile_sight::fog_or_explore(g, kind == Sight::FogSeen, player),
        Sight::PrepareSave => tile_sight::prepare_save(g),
        _ => unreachable!("expected a whole-map operation"),
    });
}

/// Explore previously unseen tiles in a single whole-map sight capture.
pub fn explore_unseen(player: u64) {
    crate::app::sight_capture::whole(Sight::ExploreUnseen, player, || map_sight(Sight::ExploreUnseen, player));
}

/// Hold only handles across player changes. Each terrain borrow ends before the next
/// operation, as changing visibility can trigger other map updates.
struct Nearby<'a, 't> {
    game: &'a mut Game<'t>,
    source: crate::units::rec::MapSource,
    player: u64,
}

impl crate::app::map::SightMap for Nearby<'_, '_> {
    fn sight_enabled(&mut self) -> bool {
        crate::units::uu_cases::sight_updates_enabled()
    }

    fn local_sees(&mut self, shared: bool) -> bool {
        let local = self.game.current_player();
        local == self.player
            || (shared
                && crate::world::player_fields::allied_with(local, self.player)
                && [local, self.player]
                    .into_iter()
                    .all(|p| crate::world::PlayerView::of(self.game.token, p).is_some_and(|pl| pl.shared_los())))
    }

    fn tiles_near(&mut self, x: f32, y: f32, radius: f32, out: &mut Vec<[i32; 2]>) {
        crate::units::uu_ffi::tiles_near_point([x, y, 0.0], radius, out);
    }

    fn valid_water_tile(&mut self, x: u32, y: u32) -> bool {
        self.source.read(|m| m.terrain.is_valid_tile(x, y) && m.terrain.is_water_tile(x, y)).expect("sight terrain")
    }

    fn sight_at(&mut self, x: i32, y: i32, add: bool, shared: bool) {
        let tile = self.game.tile(x.into(), y.into());
        player_change(self.game, self.player, tile, [x, y], shared, add);
    }

    fn count_cell(&mut self, x: i32, y: i32, on: bool) {
        crate::app::minimap::live::count_cell(x, y, on);
    }

    fn reference_tile(&mut self, x: u32, y: u32, on: bool) {
        self.source
            .edit(|m| if on { m.terrain.reference_tile(x, y) } else { m.terrain.dereference_tile(x, y) })
            .expect("sight terrain");
    }
}

/// EEMap::AddSight and RemoveSight. Keep TSGT around the walk and MAPS after it.
pub fn sight_near(player: u64, [x, y]: [f32; 2], radius: f32, shared: bool, add: bool) {
    Scope::near(player, [x, y], radius, shared, add).run(|| {
        with_game(|game| {
            let map = game.world.and_then(|w| w.map()).map_or(0, |m| m.handle());
            let mut near = Nearby { game, source: crate::units::rec::MapSource::Installed(map), player };
            crate::app::map::sight(&mut near, x, y, radius, shared, add);
        })
    });
}
