//! Tile visibility, shared sight, circle traversal and whole-map visibility edits.
//! A player transition commits one visibility word before its doppelganger
//! callback. Resume against the live alliance list after that callback.
//!
//! Two players share a visibility word. The count uses the low byte of the
//! player's 16-bit half, but increment and decrement operate on the word.

use crate::ids::{PlayerHandle, TileHandle};
use crate::units::load::um_floor;
use crate::units::physics::lrintf;
use crate::world::{view::Header, PlayerView, WorldView};
use crate::World;

/// Tile visibility is tested against the published player, which can still
/// be staged during setup. A missing tile never counts, even with sees-all.
#[derive(Clone, Copy)]
pub(crate) struct VisibleTile(pub Option<TileHandle>);

fn above(tile: &crate::world::map::Tile, player: &crate::world::Player, threshold: u32) -> bool {
    tile.visibility(player.raw_id() as usize) > threshold || player.rts.mSeesAll
}

impl crate::units::player::PlayerQuery for VisibleTile {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> bool {
        let Some(player) = world.player_by_handle(player) else {
            return false;
        };
        crate::world::view::TileView::from_world_handle(world, TileHandle::opt_u64(self.0))
            .is_some_and(|tile| above(tile.as_tile(), player, 0))
    }
}

impl VisibleTile {
    pub(super) fn for_owner(self, world: &crate::World, unit: impl crate::ids::UnitHandleKey) -> bool {
        use crate::units::{player::PlayerQuery, rec};
        let owner = rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer);
        self.read(world, owner.and_then(|id| world.player(id)).map(|player| player.handle()))
    }
}

/// The explored test permits sees-all, whereas the raw count test always
/// examines the tile words and defaults to slot zero for an absent player.
pub(crate) fn sees_tile_in(
    world: &crate::World,
    player: Option<PlayerHandle>,
    [x, y]: [i32; 2],
    explored: bool,
) -> bool {
    let Some(tile) = world.map().and_then(|map| map.tile(i64::from(x as u32), i64::from(y as u32))) else {
        return false;
    };
    let player = world.player_by_handle(player);
    if explored {
        player.is_some_and(|p| above(tile, p, 1))
    } else {
        tile.visibility(player.map_or(0, |p| p.rts.mPlayerID as usize)) > 1
    }
}

/// The largest radius the rings cover (`kMaxSightRadius`)
const MAX_SIGHT_RADIUS: f32 = 32.0;

/// The original scan visits x first and y second. For integer offsets the
/// ceiling of the distance is the first radius whose square covers the tile.
type Ring = &'static [(f32, f32)];

const fn ring<const R: i32, const N: usize>() -> [(f32, f32); N] {
    let mut points = [(0., 0.); N];
    let mut used = 0;
    let mut x = -R;
    while x <= R {
        let mut y = -R;
        while y <= R {
            let square = x * x + y * y;
            if square <= R * R && (R == 0 || square > (R - 1) * (R - 1)) {
                points[used] = (x as f32, y as f32);
                used += 1;
            }
            y += 1;
        }
        x += 1;
    }
    assert!(used == N);
    points
}

/// Immutable sight offsets for every supported radius. Array lengths are
/// checked during compilation, with no runtime initialization or allocation.
pub fn sight_rings() -> &'static [Ring; 33] {
    static RINGS: [Ring; 33] = [
        &ring::<0, 1>(),
        &ring::<1, 4>(),
        &ring::<2, 8>(),
        &ring::<3, 16>(),
        &ring::<4, 20>(),
        &ring::<5, 32>(),
        &ring::<6, 32>(),
        &ring::<7, 36>(),
        &ring::<8, 48>(),
        &ring::<9, 56>(),
        &ring::<10, 64>(),
        &ring::<11, 60>(),
        &ring::<12, 64>(),
        &ring::<13, 88>(),
        &ring::<14, 84>(),
        &ring::<15, 96>(),
        &ring::<16, 88>(),
        &ring::<17, 104>(),
        &ring::<18, 108>(),
        &ring::<19, 120>(),
        &ring::<20, 128>(),
        &ring::<21, 116>(),
        &ring::<22, 144>(),
        &ring::<23, 136>(),
        &ring::<24, 140>(),
        &ring::<25, 168>(),
        &ring::<26, 160>(),
        &ring::<27, 168>(),
        &ring::<28, 164>(),
        &ring::<29, 176>(),
        &ring::<30, 192>(),
        &ring::<31, 180>(),
        &ring::<32, 208>(),
    ];
    &RINGS
}

fn player_id(world: &World, player: Option<PlayerHandle>) -> usize {
    world.player_by_handle(player).map_or(0, |p| p.raw_id() as usize)
}

fn set_visibility(tile: &mut crate::world::Tile, id: usize, value: u32) {
    let shift = (id & 1) * 16;
    if let Some(word) = tile.visibility_words_mut().get_mut(id >> 1) {
        *word = (*word & !(0xffff << shift)) | (value << shift);
    }
}

fn first_sighting(world: &mut World, player: Option<PlayerHandle>) {
    use crate::units::player_stats::{EE_UNITS_STATS_EDITOR, EE_UNITS_STATS_LOADING, EE_UNITS_STATS_SHUTDOWN};
    if player.is_none() {
        return;
    }
    let editor = world.editor.active;
    let state = crate::world::WorldView::from_world(world);
    let flags = if world.shared.shutting_down() {
        EE_UNITS_STATS_SHUTDOWN
    } else if state.as_ref().map_or(world.native_restore, |v| v.loading_saved_game()) {
        EE_UNITS_STATS_LOADING
    } else if editor && !state.as_ref().is_some_and(|v| v.game_screen_active()) {
        EE_UNITS_STATS_EDITOR
    } else {
        0
    };
    let time = world.game_time_ms();
    if let Some(pl) = world.player_by_handle_mut(player) {
        pl.stats_store.raise(0x18, 1, time, flags);
    }
}

fn change_count(w: &mut World, tile: TileHandle, player: Option<PlayerHandle>, on: bool, track_first: bool) {
    let id = player_id(w, player);
    let count = w
        .map_for_tile(tile)
        .and_then(|map| map.tile_by_array_index(map.array_index_of_handle(tile)? as usize))
        .map_or(0, |tile| tile.visibility(id));
    if track_first && on && count == 0 {
        first_sighting(w, player);
    }
    // Reads can refer to an editor map, but only the active map accepts
    // visibility writes, including during a publication change.
    let Some(map) = w.map_mut() else { return };
    let Some(index) = map.array_index_of_handle(tile) else { return };
    let Some(tile) = map.tile_by_array_index_mut(index as usize) else { return };
    if on && count == 0 {
        set_visibility(tile, id, 2);
    } else if let Some(word) = tile.visibility_words_mut().get_mut(id >> 1) {
        let delta = 1u32 << ((id & 1) * 16);
        if on {
            *word = word.wrapping_add(delta);
        } else if count > 1 {
            *word = word.wrapping_sub(delta);
        }
    }
}

pub(super) fn tile_at(world: &World, view: Option<WorldView<'_>>, [x, y]: [i32; 2]) -> Option<TileHandle> {
    let map = match view {
        Some(view) => world.map_by_handle(view.map_handle().unwrap_or(0)),
        None => world.map(),
    };
    map.and_then(|m| m.tile(x.into(), y.into())).and_then(|tile| TileHandle::from_u64(tile.as_handle()))
}

pub(super) fn local_player(world: &World, view: Option<WorldView<'_>>) -> Option<PlayerHandle> {
    let current = match view {
        Some(view) => view.current_player_handle(),
        None => WorldView::from_world(world)?.current_player_handle(),
    };
    current.and_then(PlayerHandle::from_u64)
}

pub(super) fn shows(world: &World, local: Option<PlayerHandle>, player: Option<PlayerHandle>) -> bool {
    if local == player {
        return true;
    }
    let Some(a) = PlayerView::from_world_handle(world, local) else { return false };
    let Some(b) = PlayerView::from_world_handle(world, player) else { return false };
    a.shared_los() && b.shared_los() && a.enemy(b.id() as usize) == 0 && b.enemy(a.id() as usize) == 0
}

/// Cache the viewer decision for one sweep only. The map and destination
/// tile, unlike the viewer, must be resolved again after every notification.
pub(super) struct SweepView {
    player: Option<PlayerHandle>,
    visible: Option<bool>,
}

impl SweepView {
    pub fn new(player: Option<PlayerHandle>) -> Self {
        Self { player, visible: None }
    }

    pub fn visible(&mut self, w: &World, header: Option<Header>) -> bool {
        *self.visible.get_or_insert_with(|| shows(w, local_player(w, header.map(|header| header.of(w))), self.player))
    }
}

enum Recipient {
    CountOnly,
    Owner { shared: bool },
    Allies { remaining: Option<usize> },
    Done,
}

pub(super) struct Change {
    player: Option<PlayerHandle>,
    /// Outside: not looked up yet. Inside: there is no such tile.
    tile: Option<Option<TileHandle>>,
    pub at: [i32; 2],
    pub on: bool,
    next: Recipient,
}

impl Change {
    pub fn count_only(on: bool, tile: Option<TileHandle>, player: Option<PlayerHandle>) -> Self {
        Self { player, tile: Some(tile), at: [-1, -1], on, next: Recipient::CountOnly }
    }
    pub fn player(
        on: bool,
        shared: bool,
        player: Option<PlayerHandle>,
        tile: Option<Option<TileHandle>>,
        at: [i32; 2],
    ) -> Self {
        Self { player, tile, at, on, next: Recipient::Owner { shared } }
    }

    /// Advance to the next doppelganger callback, skipping nonsharing allies.
    /// Sample the original alliance count only after the owner's callback.
    pub fn advance(&mut self, w: &mut World, header: Option<Header>) -> Option<(TileHandle, Option<PlayerHandle>)> {
        self.advance_count(w, header, true)
    }

    /// Loading already restored the exploration statistics. Rebuild the
    /// visibility counts and reveal images without awarding a first sighting.
    pub(super) fn restore_next(&mut self, world: &mut World) -> Option<(TileHandle, Option<PlayerHandle>)> {
        self.advance_count(world, None, false)
    }

    fn advance_count(
        &mut self,
        w: &mut World,
        header: Option<Header>,
        track_first: bool,
    ) -> Option<(TileHandle, Option<PlayerHandle>)> {
        let tile = (*self.tile.get_or_insert_with(|| tile_at(w, header.map(|header| header.of(w)), self.at)))?;
        let (recipient, first) = match std::mem::replace(&mut self.next, Recipient::Done) {
            Recipient::CountOnly => {
                change_count(w, tile, self.player, self.on, false);
                return None;
            }
            Recipient::Owner { shared } => {
                self.next = if shared { Recipient::Allies { remaining: None } } else { Recipient::Done };
                (self.player, true)
            }
            Recipient::Allies { remaining } => {
                let source = PlayerView::from_world_handle(w, self.player)?;
                let n = match remaining {
                    Some(n) => n,
                    None if source.shared_los() => source.allies_len(),
                    None => return None,
                };
                let (i, ally) = (0..n).rev().find_map(|i| {
                    let ally = source.ally_handle(i);
                    w.player_by_handle(ally).is_some_and(|p| p.saved.mSharedLOS).then_some((i, ally))
                })?;
                self.next = if i == 0 { Recipient::Done } else { Recipient::Allies { remaining: Some(i) } };
                (PlayerHandle::from_u64(ally), false)
            }
            Recipient::Done => return None,
        };
        change_count(w, tile, recipient, self.on, first && track_first);
        Some((tile, recipient))
    }
    /// A sweep resolves its tile exactly once, even if callbacks later
    /// change the map. A missing tile has no display notification.
    pub fn has_tile(&self) -> bool {
        self.tile.flatten().is_some()
    }

    pub fn done(&self) -> bool {
        matches!(self.next, Recipient::Done)
    }
}

#[derive(Clone, Copy)]
pub(super) enum MapPass {
    Fog(Option<PlayerHandle>),
    Explore(Option<PlayerHandle>),
    PrepareSave,
}

impl MapPass {
    /// No callbacks occur while walking the grid, so all player indices
    /// and the active grid stay valid for the full pass.
    pub fn run(self, w: &mut World, header: Option<Header>) {
        let Some(map) = w.map() else { return };
        if header.is_some_and(|header| header.of(w).map_handle().unwrap_or(0) != map.as_handle()) {
            return;
        }
        let size = map.size();
        match self {
            Self::Fog(player) | Self::Explore(player) => {
                let id = player_id(w, player);
                let fog = matches!(self, Self::Fog(_));
                let map = w.map_mut().unwrap();
                for x in 0..size {
                    for y in 0..size {
                        let Some(tile) = map.tile_mut(x, y) else { continue };
                        if (tile.visibility(id) > 0) == fog {
                            set_visibility(tile, id, 1);
                        }
                    }
                }
            }
            Self::PrepareSave => {
                let ids: Vec<_> = (1..map.player_count() as usize)
                    .map(|i| {
                        let player = match header {
                            Some(header) => header.of(w).player_handle(i).and_then(PlayerHandle::from_u64),
                            None => crate::ids::PlayerId::from_index(i)
                                .and_then(|id| w.player(id))
                                .map(|player| player.handle()),
                        };
                        player_id(w, player)
                    })
                    .collect();
                let map = w.map_mut().unwrap();
                for y in 0..size {
                    for x in 0..size {
                        let Some(tile) = map.tile_mut(x, y) else { continue };
                        for &id in &ids {
                            if tile.visibility(id) == 1 {
                                set_visibility(tile, id, 0);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Precompute geometry only. Resolve each tile against the current map after
/// the previous tile's callbacks. A move samples local visibility twice.
#[derive(Clone, Copy)]
pub(super) struct Sweep {
    pub on: bool,
    center: [f32; 2],
    exclude: Option<[f32; 2]>,
    radius: f32,
}
impl Sweep {
    pub fn circle(on: bool, center: [f32; 2], radius: f32) -> Self {
        Self { on, center, radius, exclude: None }
    }
    pub fn ring(on: bool, old: [f32; 2], new: [f32; 2], radius: f32) -> Self {
        let (center, other) = if on { (new, old) } else { (old, new) };
        Self { on, center, radius, exclude: Some(other) }
    }
    pub fn movement(old: [f32; 2], new: [f32; 2], radius: f32) -> [Self; 2] {
        let dx = old[0] - new[0];
        let dy = old[1] - new[1];
        if dx.abs() > 1.0 || dy.abs() > 1.0 {
            [Self::circle(true, new, radius), Self::circle(false, old, radius)]
        } else {
            [Self::ring(true, old, new, radius), Self::ring(false, old, new, radius)]
        }
    }
    pub fn tiles(self) -> impl Iterator<Item = [i32; 2]> {
        let r = if self.exclude.is_some() && self.radius > MAX_SIGHT_RADIUS {
            lrintf(MAX_SIGHT_RADIUS)
        } else {
            lrintf(self.radius).min(lrintf(MAX_SIGHT_RADIUS))
        };
        let start = if self.exclude.is_some() { r.saturating_sub(1).max(0) } else { 0 };
        let squared = r as f32 * r as f32;
        (start..=r).flat_map(|i| sight_rings()[i as usize].iter()).filter_map(move |&(ox, oy)| {
            let x = ox + self.center[0];
            let y = oy + self.center[1];
            if let Some([other_x, other_y]) = self.exclude {
                let dx = x - other_x;
                let dy = y - other_y;
                let outside = dx * dx + dy * dy > squared;
                if !outside {
                    return None;
                }
            }
            Some([um_floor(x), um_floor(y)])
        })
    }
}

#[cfg(test)]
#[path = "tile_sight_tests.rs"]
mod tests;
