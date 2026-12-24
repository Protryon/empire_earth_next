//! The path manager's two bounded searches as their callers make them (the paths lane's round 1; were
//! `EEPathManager::FindPath` and `FindBoundedPath` in EEPathManager.cpp): each one its PMRQ record (kinds 3 and 4: the
//! inputs, then the outputs, in the C++'s word order) around the manager's call (27, 28).

use crate::astar::continent_grid::TilePoint;
use crate::astar::kinds::MachineType;
use crate::astar::path_splice::EePathPoint;
use crate::ids::UnitHandle;

/// A bounded tile search's window (`EEAIAStarBounds`: top, left, bottom, right).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EePathWindow {
    pub top: i32,
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
}

/// The PMRQ words of a search's inputs and outputs (pm_capture.rs's open scope).
pub(crate) struct Words(pub Vec<u32>);

impl Words {
    pub fn i(&mut self, v: i32) -> &mut Self {
        self.0.push(v as u32);
        self
    }
    pub fn tile(&mut self, x: i32, y: i32) -> &mut Self {
        self.i(x).i(y)
    }
    pub fn tiles(&mut self, t: &[TilePoint]) -> &mut Self {
        self.i(t.len() as i32);
        for p in t {
            self.tile(p.x, p.y);
        }
        self
    }
    pub fn points(&mut self, p: &[EePathPoint]) -> &mut Self {
        self.i(p.len() as i32);
        for q in p {
            self.0.extend([q.x.to_bits(), q.y.to_bits(), q.z.to_bits()]);
        }
        self
    }
}

/// `FindPath`'s input words: the unit's id, the ends, the window (top, left, bottom, right), the kind, the step
/// limit, whether there is a modifier and whether the visited tiles are asked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn find_path_inputs(
    unit_id: u32,
    from: (i32, i32),
    to: (i32, i32),
    b: EePathWindow,
    kind: MachineType,
    revs: i32,
    modifier: bool,
    visited: bool,
) -> Vec<u32> {
    let mut w = Words(Vec::new());
    w.i(unit_id as i32).tile(from.0, from.1).tile(to.0, to.1).i(b.top).i(b.left).i(b.bottom).i(b.right);
    w.i(kind.raw()).i(revs).i(modifier as i32).i(visited as i32);
    w.0
}

/// `FindBoundedPath`'s input words: the unit's id, the kind, the ends, the margin and the (empty) path.
pub(crate) fn bounded_inputs(
    unit_id: u32,
    kind: MachineType,
    from: (i32, i32),
    to: (i32, i32),
    margin: i32,
) -> Vec<u32> {
    let mut w = Words(Vec::new());
    w.i(unit_id as i32).i(kind.raw()).tile(from.0, from.1).tile(to.0, to.1).i(margin).points(&[]);
    w.0
}

pub(crate) struct WindowSearch {
    pub unit: Option<UnitHandle>,
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub window: EePathWindow,
    pub kind: MachineType,
    pub revs: i32,
    pub modifier: Option<crate::astar::modifier_obj::TilePlan>,
    pub visited: bool,
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::astar::pm_capture::{bounded, EntryPoint};
    use crate::ids::MapHandle;
    fn put(record: &mut crate::app::capture_record::Record, words: &[u32]) {
        for &word in words {
            record.u32(word);
        }
    }

    /// `FindPath(unit, map, from, to, window, path, kind, revs, modifier, visited)` of the game's manager: the
    /// path, and the visited tiles when `visited`.
    ///
    /// # Safety
    /// `unit` 0 or a live complex unit, `map` the live map.
    #[allow(clippy::too_many_arguments)]
    pub fn find_path_visited(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        map: Option<MapHandle>,
        from: (i32, i32),
        to: (i32, i32),
        b: EePathWindow,
        kind: MachineType,
        revs: i32,
        modifier: Option<crate::astar::modifier_obj::TilePlan>,
        visited: bool,
        sim_world: &mut crate::World,
    ) -> (Vec<TilePoint>, Vec<TilePoint>) {
        let search = WindowSearch { unit, from, to, window: b, kind, revs, modifier, visited };
        find_path_with_map(owner, search, |_| (map, ()), sim_world).1
    }

    pub(crate) fn find_path_with_map<I>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        search: WindowSearch,
        select_map: impl FnOnce(&crate::World) -> (Option<MapHandle>, I),
        sim_world: &mut crate::World,
    ) -> (I, (Vec<TilePoint>, Vec<TilePoint>)) {
        let WindowSearch { unit, from, to, window: b, kind, revs, modifier, visited } = search;
        let (input, result) = bounded(
            owner,
            EntryPoint::FindPath,
            unit,
            [from, to],
            select_map,
            |id, record| {
                put(record, &find_path_inputs(id, from, to, b, kind, revs, modifier.is_some(), visited));
            },
            |host, route, capture, sim_world| {
                let (path, seen) = crate::astar::pm_bounded::find_path(host, route, search, sim_world);
                if let Some(record) = capture {
                    let mut w = Words(Vec::new());
                    w.tiles(&path);
                    if visited {
                        w.tiles(&seen);
                    }
                    put(record, &w.0);
                }
                (path, seen)
            },
            sim_world,
        );
        (input, result.unwrap_or_default())
    }

    /// [`find_path_visited`] without the visited tiles.
    ///
    /// # Safety
    /// As [`find_path_visited`].
    #[allow(clippy::too_many_arguments)]
    pub fn find_path(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        map: Option<MapHandle>,
        from: (i32, i32),
        to: (i32, i32),
        b: EePathWindow,
        kind: MachineType,
        revs: i32,
        modifier: Option<crate::astar::modifier_obj::TilePlan>,
        sim_world: &mut crate::World,
    ) -> Vec<TilePoint> {
        // SAFETY: the caller's contract
        find_path_visited(owner, unit, map, from, to, b, kind, revs, modifier, false, sim_world).0
    }

    /// `FindBoundedPath(unit, map, kind, from, to, path, margin)`: whether it reached `to`, and the path (start first).
    ///
    /// # Safety
    /// `unit` 0 or a live complex unit, `map` the live map.
    #[allow(clippy::too_many_arguments)]
    pub fn find_bounded_path(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        map: Option<MapHandle>,
        kind: MachineType,
        from: (i32, i32),
        to: (i32, i32),
        margin: i32,
        sim_world: &mut crate::World,
    ) -> (bool, Vec<EePathPoint>) {
        bounded(
            owner,
            EntryPoint::FindBoundedPath,
            unit,
            [from, to],
            |_| (map, ()),
            |id, record| {
                put(record, &bounded_inputs(id, kind, from, to, margin));
            },
            |host, route, capture, sim_world| {
                let (reached, path) =
                    crate::astar::pm_bounded::find_bounded_path(host, unit, route, kind, margin, sim_world);
                if let Some(record) = capture {
                    let mut w = Words(Vec::new());
                    w.i(reached as i32).points(&path);
                    put(record, &w.0);
                }
                (reached, path)
            },
            sim_world,
        )
        .1
        .unwrap_or_default()
    }
}

#[cfg(not(test))]
pub use game::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_paths_inputs_in_the_cpp_order() {
        let b = EePathWindow { top: 1, left: 2, bottom: 3, right: 4 };
        let w = find_path_inputs(0xffff_ffff, (5, 6), (7, 8), b, MachineType::ATTACK, 200, true, false);
        assert_eq!(w, vec![0xffff_ffff, 5, 6, 7, 8, 1, 2, 3, 4, 0xb, 200, 1, 0]);
        let w = find_path_inputs(9, (-1, 0), (0, 0), b, MachineType::BOUNDED, 0x6e, false, true);
        assert_eq!(&w[..3], &[9, (-1i32) as u32, 0]);
        assert_eq!(&w[11..], &[0, 1]);
    }

    #[test]
    fn bounded_inputs_end_with_the_empty_path() {
        assert_eq!(bounded_inputs(3, MachineType::WATER, (1, 1), (4, 5), 50), vec![3, 2, 1, 1, 4, 5, 50, 0]);
    }

    #[test]
    fn the_outputs_words() {
        let mut w = Words(Vec::new());
        w.tiles(&[TilePoint { x: 1, y: -2 }]).points(&[EePathPoint { x: 1.5, y: 0.0, z: -0.25 }]);
        assert_eq!(w.0, vec![1, 1, (-2i32) as u32, 1, 1.5f32.to_bits(), 0, (-0.25f32).to_bits()]);
    }
}
