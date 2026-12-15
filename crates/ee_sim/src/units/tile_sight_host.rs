//! Tile visibility and shared sight changes. Each transition runs in its TSGT capture scope.

#![cfg(not(test))]

use crate::app::sight_capture::{map_recording, Scope, Sight};
use crate::units::dm_body;
use crate::units::tile_sight::{self, SightWorld};
use crate::world::game_hooks::GameWorld;
use crate::world::{RecordRead, WorldRead};

pub(crate) struct Game<'t> {
    pub(crate) token: &'t WorldRead,
}

pub(crate) struct OwnedGame<'t> {
    pub(crate) owner: Option<&'t dyn GameWorld>,
    pub(crate) token: &'t WorldRead,
}

pub(super) trait SightScope<'t> {
    fn read_token(&self) -> &'t WorldRead;
    fn world_owner(&self) -> Option<&dyn GameWorld>;

    fn notify_minimap(&self, x: i32, y: i32, on: bool) {
        let Some(map) = self.read_token().view().and_then(|w| w.map()) else { return };
        if let Some(display) = map.as_map().sight_display.as_ref() {
            crate::app::minimap::live::count_cell(display, self.read_token().view(), x, y, on);
        }
    }

    fn show_scope_tile(&mut self, x: i32, y: i32, on: bool) {
        self.notify_minimap(x, y, on);
        crate::units::rec::MapSource::terrain(0)
            .edit(|m| {
                if on {
                    m.terrain.reference_tile(x as u32, y as u32);
                } else {
                    m.terrain.dereference_tile(x as u32, y as u32);
                }
            })
            .expect("sight terrain");
    }
}

impl<'t> SightScope<'t> for Game<'t> {
    fn read_token(&self) -> &'t WorldRead {
        self.token
    }
    fn world_owner(&self) -> Option<&dyn GameWorld> {
        None
    }
}

impl<'t> SightScope<'t> for OwnedGame<'t> {
    fn read_token(&self) -> &'t WorldRead {
        self.token
    }
    fn world_owner(&self) -> Option<&dyn GameWorld> {
        self.owner
    }
}

impl Game<'_> {
    /// Both visibility paths update the minimap before the matching terrain reference.
    pub(super) fn show_tile(&mut self, x: i32, y: i32, on: bool) {
        self.show_scope_tile(x, y, on);
    }
}

impl<'t, S: SightScope<'t>> SightWorld for S {
    fn tile(&mut self, x: i64, y: i64) -> u64 {
        self.read_token().view().and_then(|w| w.map()).and_then(|m| m.tile(x, y)).map_or(0, |t| t.handle())
    }
    fn map_size(&mut self) -> i64 {
        self.read_token().view().and_then(|w| w.map()).map_or(0, |m| m.size())
    }
    fn map_players(&mut self) -> u64 {
        self.read_token().view().and_then(|w| w.map()).map_or(0, |m| m.player_count())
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
        self.read_token().view().and_then(|w| w.current_player()).map_or(0, |p| p.handle())
    }
    fn world_player(&mut self, i: usize) -> u64 {
        self.read_token().view().and_then(|w| w.player(i)).map_or(0, |p| p.handle())
    }
    fn tile_shown(&mut self, tile: u64, x: i64, y: i64, player: u64) {
        dm_body::tile_shown(
            &mut dm_body::game::Game::for_optional_owner(self.world_owner()),
            tile,
            x as i32 as i64,
            y as i32 as i64,
            player,
        );
    }
    fn tile_hidden(&mut self, tile: u64, player: u64) {
        dm_body::tile_hidden(&mut dm_body::game::Game::for_optional_owner(self.world_owner()), tile, player);
    }
    fn first_sighting(&mut self, player: u64) {
        crate::units::player_stats::series(player, 0x18).raise(1);
    }
    fn show(&mut self, on: bool, x: i64, y: i64) {
        self.show_scope_tile(x as i32, y as i32, on);
    }
}

/// Retain the publishing game for the whole change, including changes to
/// allies' visibility. No player reference crosses the callbacks.
pub(super) fn with_player_owned(owner: Option<&dyn GameWorld>, player: u64, f: impl FnOnce(&mut OwnedGame<'_>)) {
    let publication = match owner {
        Some(owner) => owner.inspect(|world| {
            let p =
                world.player_id_of_addr(player as usize).and_then(|id| crate::world::PlayerView::from_world(world, id));
            crate::world::view::WorldPublication::for_player(p)
        }),
        None => RecordRead::scope(|t| {
            crate::world::view::WorldPublication::for_player(crate::world::PlayerView::of(t, player))
        }),
    };
    let token = publication.read();
    f(&mut OwnedGame { owner, token: &token });
}

pub(super) fn with_player(player: u64, f: impl FnOnce(&mut Game<'_>)) {
    let owner = RecordRead::scope(|t| {
        crate::world::view::WorldPublication::for_player(crate::world::PlayerView::of(t, player))
    });
    let token = owner.read();
    f(&mut Game { token: &token });
}

pub(super) fn tile<'t>(g: &mut impl SightScope<'t>, on: bool, tile: u64, player: u64) {
    let sight = if on { Sight::TileAdd } else { Sight::TileRemove };
    let token = g.read_token();
    Scope::tile(sight, player, tile, [-1, -1])
        .run(token, map_recording(token.view()).as_deref(), || tile_sight::tile_sight(g, on, tile, player));
}

pub(super) fn player_change<'t>(
    g: &mut impl SightScope<'t>,
    player: u64,
    tile: u64,
    at: [i32; 2],
    shared: bool,
    add: bool,
) {
    let sight = match (shared, add) {
        (true, true) => Sight::SharedAdd,
        (true, false) => Sight::SharedRemove,
        (false, true) => Sight::OwnAdd,
        (false, false) => Sight::OwnRemove,
    };
    let token = g.read_token();
    Scope::tile(sight, player, tile, if add { at } else { [-1, -1] }).run(
        token,
        map_recording(token.view()).as_deref(),
        || {
            let [x, y] = if add { at } else { [0, 0] };
            tile_sight::player_sight(g, add, shared, player, tile, x.into(), y.into());
        },
    );
}

pub fn player_sight_for(owner: Option<&dyn GameWorld>, player: u64, tile: u64, at: [i32; 2], shared: bool, add: bool) {
    with_player_owned(owner, player, |g| player_change(g, player, tile, at, shared, add));
}

pub fn player_sight(player: u64, tile: u64, at: [i32; 2], shared: bool, add: bool) {
    player_sight_for(None, player, tile, at, shared, add);
}

/// A circle change and its capture share one set of arguments.
pub(super) fn circle<'t>(g: &mut impl SightScope<'t>, sight: Sight, player: u64, [x0, y0, x1, y1, radius]: [f32; 5]) {
    let token = g.read_token();
    Scope::circle(sight, player, [x0, y0, x1, y1, radius]).run(token, map_recording(token.view()).as_deref(), || {
        match sight {
            Sight::CircleAdd | Sight::CircleRemove => {
                tile_sight::circle(g, sight == Sight::CircleAdd, x0, y0, radius, player)
            }
            Sight::RingAdd | Sight::RingRemove => {
                tile_sight::ring_step(g, sight == Sight::RingAdd, x0, y0, x1, y1, radius, player)
            }
            Sight::CircleMove => tile_sight::move_circle(g, x0, y0, x1, y1, radius, player),
            _ => unreachable!("expected a sight circle operation"),
        }
    });
}

/// Clear the explored flags for every player on the save map.
pub fn prepare_save_for(owner: Option<&dyn GameWorld>, token: &WorldRead) {
    tile_sight::prepare_save(&mut OwnedGame { owner, token })
}

pub fn prepare_save(token: &WorldRead) {
    prepare_save_for(None, token)
}

pub fn fog_seen_for(owner: Option<&dyn GameWorld>, player: u64) {
    with_player_owned(owner, player, |g| {
        let rec = map_recording(g.token.view());
        crate::app::sight_capture::whole(g.token, rec.as_deref(), Sight::FogSeen, player, || {
            tile_sight::fog_or_explore(g, true, player)
        })
    });
}

pub fn fog_seen(player: u64) {
    fog_seen_for(None, player);
}

pub fn explore_unseen_for(owner: Option<&dyn GameWorld>, player: u64) {
    with_player_owned(owner, player, |g| {
        let rec = map_recording(g.token.view());
        crate::app::sight_capture::whole(g.token, rec.as_deref(), Sight::ExploreUnseen, player, || {
            tile_sight::fog_or_explore(g, false, player)
        })
    });
}

pub fn explore_unseen(player: u64) {
    explore_unseen_for(None, player);
}

/// Hold only handles across player changes. Each terrain borrow ends before the next
/// operation, as changing visibility can trigger other map updates.
struct Nearby<'a, 't> {
    game: &'a mut OwnedGame<'t>,
    source: crate::units::rec::MapSource,
    player: u64,
}

impl crate::app::map::SightMap for Nearby<'_, '_> {
    fn sight_enabled(&mut self) -> bool {
        crate::units::uu_cases::sight_updates_enabled_for(self.game.owner)
    }

    fn local_sees(&mut self, shared: bool) -> bool {
        let local = self.game.current_player();
        local == self.player || (shared && crate::world::player_fields::relation(local, self.player).shared_sight)
    }

    fn tiles_near(&mut self, x: f32, y: f32, radius: f32, out: &mut Vec<[i32; 2]>) {
        crate::units::uu_ffi::tiles_near_point([x, y, 0.0], radius, out);
    }

    fn valid_water_tile(&mut self, x: u32, y: u32) -> bool {
        self.source.read(|_, m| m.terrain.is_valid_tile(x, y) && m.terrain.is_water_tile(x, y)).expect("sight terrain")
    }

    fn sight_at(&mut self, x: i32, y: i32, add: bool, shared: bool) {
        let tile = self.game.tile(x.into(), y.into());
        player_change(self.game, self.player, tile, [x, y], shared, add);
    }

    fn count_cell(&mut self, x: i32, y: i32, on: bool) {
        self.game.notify_minimap(x, y, on);
    }

    fn reference_tile(&mut self, x: u32, y: u32, on: bool) {
        self.source
            .edit(|m| if on { m.terrain.reference_tile(x, y) } else { m.terrain.dereference_tile(x, y) })
            .expect("sight terrain");
    }
}

pub fn sight_near_for(
    owner: Option<&dyn GameWorld>,
    player: u64,
    [x, y]: [f32; 2],
    radius: f32,
    shared: bool,
    add: bool,
) {
    with_player_owned(owner, player, |game| {
        let rec = map_recording(game.token.view());
        Scope::near(player, [x, y], radius, shared, add).run(game.token, rec.as_deref(), || {
            let map = game.token.view().and_then(|w| w.map()).map_or(0, |m| m.handle());
            let mut near = Nearby { game, source: crate::units::rec::MapSource::Installed(map), player };
            crate::app::map::sight(&mut near, x, y, radius, shared, add);
        })
    });
}

/// EEMap::AddSight and RemoveSight. Keep TSGT around the walk and MAPS after it.
pub fn sight_near(player: u64, [x, y]: [f32; 2], radius: f32, shared: bool, add: bool) {
    sight_near_for(None, player, [x, y], radius, shared, add);
}
