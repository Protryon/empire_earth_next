//! The minimap owns its CPU layers, camera geometry, terrain lock and battle flags.
//! The graphics thread builds its GPU image from those same layers.

use ee_base::math::types::{Ge2DPoint, GeTransformation};

use ee_sim::units::obj_fields::EeCxxPlayer;
use ee_sim::world::cxx::EeCxxMap;

use crate::app::minimap::EeAppMiniMap;

use ee_base::ts::safe::OwnedSection;
use std::sync::Arc;

/// World state shared by the minimap renderer and game simulation.
#[allow(non_snake_case)]
#[derive(Default)]
pub struct EeRtsMiniMapFields {
    /// the view trapezoid's corners (bottom left, bottom right, top left, top right; EEMiniMap::Refresh)
    pub mCorner0: Ge2DPoint,
    pub mCorner1: Ge2DPoint,
    pub mCorner2: Ge2DPoint,
    pub mCorner3: Ge2DPoint,
    pub layers: Box<EeAppMiniMap>,
    /// the viewing player (`RTSPlayer` is EEPlayer; EEMiniMap's constructor passes gGameState's player)
    pub mViewingPlayer: *mut EeCxxPlayer,
    /// the 0x40 x 0x40 battle-flag grid (Rust's allocation)
    pub mBattleFlags: Option<Box<[u8; FLAGS_BYTES]>>,
    pub mTerrainCriticalSection: Arc<OwnedSection>,
    /// the battle grid's row length and height (0x40)
    pub mBattleFlagsWidth: i32,
    pub mBattleFlagsHeight: i32,
    /// The active flare in world coordinates.
    pub mU1216C: Ge2DPoint,
    /// SetMap's map (RefreshView refreshes only with one)
    pub mL12174: *mut EeCxxMap,
    pub mB12185: bool,
}

const FLAGS_BYTES: usize = 64 * 64;

impl EeRtsMiniMapFields {
    pub(crate) fn new(player: *mut EeCxxPlayer) -> Self {
        Self {
            mViewingPlayer: player,
            mBattleFlags: Some(Box::new([0; FLAGS_BYTES])),
            mBattleFlagsWidth: 64,
            mBattleFlagsHeight: 64,
            ..Self::default()
        }
    }
}

/// The live map is installed and removed under the game frame guard.
/// Read only owned results and never retain the map across host calls.
pub(crate) fn with_map<R>(read: impl FnOnce(&EeRtsMiniMapFields) -> R) -> Option<R> {
    let map = crate::gamecpp::globals::get!(gMiniMap).cast::<EeRtsMiniMapFields>();
    // SAFETY: MiniMapCreate installs a boxed map and MiniMapDelete clears
    // the slot before freeing it. The world/UI frame excludes deletion.
    unsafe { map.as_ref() }.map(read)
}

/// `GETransformation::Apply(const GE2DPoint&, GE2DPoint&)` (the header's inline arithmetic, in its order).
fn apply(t: &GeTransformation, p: Ge2DPoint) -> Ge2DPoint {
    let m = &t.m;
    Ge2DPoint { x: p.y * m[0][1] + p.x * m[0][0] + m[0][3], y: p.x * m[1][0] + p.y * m[1][1] + m[1][3] }
}

/// `RTSMiniMap::Ping`: the cell under a map point (its centre through the map-to-cell transformation, truncated to
/// bytes) flagged as a fresh battle (8). (The original also queued a newly flagged cell in a list nothing read; the
/// list is gone.)
pub fn ping(m: &mut EeRtsMiniMapFields, point: Ge2DPoint) {
    let center = Ge2DPoint { x: point.x + 0.5, y: point.y + 0.5 };
    let cell = apply(&m.layers.map_to_cell, center);
    // Check both coordinates before flattening. Off-map pings must not
    // wrap into the next row or touch an already destroyed grid.
    if !(0.0..m.mBattleFlagsWidth as f32).contains(&cell.x) || !(0.0..m.mBattleFlagsHeight as f32).contains(&cell.y) {
        return;
    }
    let index = cell.y as usize * m.mBattleFlagsWidth as usize + cell.x as usize;
    if let Some(flag) = m.mBattleFlags.as_mut().and_then(|grid| grid.get_mut(index)) {
        *flag = 8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> GeTransformation {
        let mut m = [[0.0f32; 4]; 4];
        for (i, row) in m.iter_mut().enumerate() {
            row[i] = 1.0;
        }
        GeTransformation { m }
    }

    fn record() -> EeRtsMiniMapFields {
        let mut map = EeRtsMiniMapFields::new(core::ptr::null_mut());
        map.layers.map_to_cell = identity();
        map
    }

    #[test]
    fn a_new_map_owns_its_pixels_and_drops_the_lock_after_the_last_reader() {
        let map = record();
        assert!(map.mBattleFlags.as_ref().unwrap().iter().all(|&b| b == 0));
        assert_eq!((map.mBattleFlagsWidth, map.mBattleFlagsHeight), (64, 64));
        assert!(map.layers.cell_pixels.iter().all(|&cell| cell == 0xf000));
        let terrain = Arc::downgrade(&map.mTerrainCriticalSection);
        let guard = map.mTerrainCriticalSection.lock();
        drop(map);
        assert!(terrain.upgrade().is_some());
        drop(guard);
        assert!(terrain.upgrade().is_none());
    }

    #[test]
    fn ping_flags_the_cell_under_the_point() {
        let mut r = record();
        // the cell transformation halves the map coordinates
        r.layers.map_to_cell.m[0][0] = 0.5;
        r.layers.map_to_cell.m[1][1] = 0.5;
        ping(&mut r, Ge2DPoint { x: 6.0, y: 9.0 });
        // (6.5 / 2, 9.5 / 2) -> (3, 4)
        let flags = r.mBattleFlags.as_ref().unwrap();
        assert_eq!(flags[4 * 0x40 + 3], 8);
        assert_eq!(flags.iter().filter(|&&b| b != 0).count(), 1);
    }

    #[test]
    fn off_map_pings_do_not_alias_live_cells() {
        let mut r = record();
        for (x, y) in [(64.0, 0.0), (0.0, 64.0), (-1.0, 0.0), (1.0, -1.0), (256.0, 0.0), (f32::NAN, 1.0)] {
            ping(&mut r, Ge2DPoint { x, y });
        }
        ping(&mut r, Ge2DPoint { x: 63.0, y: 63.0 });
        let flags = r.mBattleFlags.as_ref().unwrap();
        assert_eq!(flags[FLAGS_BYTES - 1], 8);
        assert_eq!(flags.iter().filter(|&&b| b != 0).count(), 1);
    }
}
