//! TEST ONLY (docs/RUST_PLAN.md R5b.1, tools/sim_capture.py): CNTQ, one record per outermost call of the continent
//! manager's queries and changes (a u32 kind, the inputs, the result: an area as its serial and type, 0xffffffff
//! and -1 for none; a change ends with the FNV-1a 64 of the whole state CNTR records), and CNTN, every
//! `GetTilesNextTo`'s inputs and outputs. Was EEAIContinentManager.cpp's `EEContinentQueryCapture`; only the outermost
//! query of each simulation world owns a record.

use crate::app::capture::Recording;
use crate::astar::continent_grid::TilePoint;
use std::sync::{atomic::Ordering, Arc};

use crate::app::capture_record::Record;
use crate::astar::cm::EeAStarCmRecord;
use crate::astar::cm_io;
use crate::ids::{AreaHandle, AreaRef};

/// "CNTQ", "CNTN"
pub(crate) const CNTQ: u32 = 0x5154_4e43;
pub(crate) const CNTN: u32 = 0x4e54_4e43;

/// Wire values written as the first word of each CNTQ record.
#[derive(Clone, Copy)]
#[repr(u32)]
pub(super) enum Kind {
    ConnectedIds = 1,
    AdjacentIds = 2,
    HasShoreTile = 3,
    InSameContinent = 4,
    InSameArea = 5,
    CanGetTo = 6,
    ChokePointAt = 7,
    ChokePoints = 8,
    ContinentCenter = 9,
    ContinentTiles = 10,
    ForestAt = 11,
    HillAt = 12,
    ConnectedForUnit = 13,
    Connected = 14,
    LargestContinent = 15,
    PathAreaAt = 16,
    Continent = 17,
    SubSectorAt = 18,
    RandomArea = 19,
    RandomContinent = 20,
    NextToArea = 21,
    RepairPathArea = 22,
    RemoveForestTile = 23,
    UpdateWallUnit = 24,
}

/// The outermost active query owns the record through nested calls.
pub struct Query {
    record: Option<(Arc<Recording>, Record)>,
}

impl Query {
    pub(super) fn new(manager: &EeAStarCmRecord, kind: Kind) -> Query {
        Self::begin(manager.tables().recording.as_ref(), kind)
    }

    pub(super) fn in_world(world: &crate::World, kind: Kind) -> Query {
        Self::begin(Some(&world.shared.recording), kind)
    }

    fn begin(owner: Option<&Arc<Recording>>, kind: Kind) -> Query {
        let record = owner
            .filter(|stream| stream.active() && !stream.continent_query.swap(true, Ordering::Relaxed))
            .map(|stream| {
                let mut record = Record::for_recording(CNTQ, stream.clone());
                record.u32(kind as u32);
                (stream.clone(), record)
            });
        Query { record }
    }
    /// Whether it records (the outermost query, the capture on).
    pub fn on(&self) -> bool {
        self.record.is_some()
    }
    pub fn i(&mut self, v: i64) {
        if let Some((_, record)) = &mut self.record {
            record.i32(v as i32);
        }
    }
    pub(super) fn unit(&mut self, id: Option<crate::ids::SavedUnitId>) {
        self.i(id.map_or(-1, |id| i64::from(id.raw())));
    }
    pub fn tile(&mut self, tile: TilePoint) {
        self.i(i64::from(tile.x));
        self.i(i64::from(tile.y));
    }
    /// An area as its serial and type, -1 -1 for none.
    pub(super) fn area_in(&mut self, world: &crate::World, area: Option<AreaRef>) {
        if !self.on() {
            return;
        }
        if area.is_none() {
            self.i(-1);
            self.i(-1);
        } else if let Some((serial, area_type)) =
            crate::astar::objects::inspect_area_in(world, area, |a, _| (a.serial, a.area_type))
        {
            self.i(i64::from(serial));
            self.i(area_type.map_or(0, |kind| kind as i64));
        }
    }
    pub fn shorts(&mut self, v: &[u16]) {
        self.i(v.len() as i64);
        for &s in v {
            self.i(s as i64);
        }
    }
    pub fn points(&mut self, tiles: &[TilePoint]) {
        if !self.on() {
            return;
        }
        self.i(tiles.len() as i64);
        for &tile in tiles {
            self.tile(tile);
        }
    }
    pub(super) fn areas_in(&mut self, world: &crate::World, v: &[Option<AreaHandle>]) {
        if !self.on() {
            return;
        }
        self.i(v.len() as i64);
        for &h in v {
            self.area_in(world, h.map(Into::into));
        }
    }
    pub(super) fn state_in(&mut self, world: &crate::World, r: &EeAStarCmRecord) {
        if self.on() {
            let d = cm_io::capture_digest_in(world, r);
            self.i(d as i64);
            self.i((d >> 32) as i64);
        }
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        if let Some((owner, record)) = self.record.take() {
            owner.continent_query.store(false, Ordering::Relaxed);
            record.commit();
        }
    }
}

/// CNTN: a `GetTilesNextTo` call's inputs and outputs.
pub fn next_to(manager: &EeAStarCmRecord, center: TilePoint, id: u16, result: bool, tiles: &[TilePoint]) {
    let Some(owner) = manager.tables().recording.as_ref().filter(|owner| owner.active()) else { return };
    let mut r = Record::for_recording(CNTN, owner.clone());
    r.i32(center.x);
    r.i32(center.y);
    r.u32(id as u32);
    r.u32(result as u32);
    r.u32(tiles.len() as u32);
    for tile in tiles {
        r.i32(tile.x);
        r.i32(tile.y);
    }
    r.commit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_outermost_query_owns_a_record() {
        use crate::app::capture::{record_bytes, tests::recorded};
        let bytes = recorded(|owner| {
            let mut manager = EeAStarCmRecord::new();
            manager.tables_mut().recording = Some(owner.clone());
            {
                let mut q = Query::new(&manager, Kind::Continent);
                q.tile(TilePoint::new(1, 2));
                {
                    let mut inner = Query::new(&manager, Kind::PathAreaAt);
                    assert!(!inner.on());
                    inner.i(7);
                }
                assert!(!Query::new(&manager, Kind::PathAreaAt).on());
                q.i(-1);
            }
            assert!(!owner.continent_query.load(Ordering::Relaxed));
        });
        let payload: Vec<u8> = [17u32, 1, 2, u32::MAX].into_iter().flat_map(u32::to_le_bytes).collect();
        assert_eq!(bytes, record_bytes(CNTQ, &payload));
    }

    #[test]
    fn suspended_query_resumes_its_own_record_after_another_world_runs() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        let first = crate::World::new();
        let second = crate::World::new();
        let expected = |values: [i32; 3]| {
            let bytes: Vec<_> = values.into_iter().flat_map(i32::to_le_bytes).collect();
            record_bytes(CNTQ, &bytes)
        };
        let outer = recorded_on("outer", first.shared.recording.clone(), |_| {
            let mut q = Query::in_world(&first, Kind::RandomArea);
            q.i(7);
            let inner = recorded_on("other", second.shared.recording.clone(), |_| {
                Query::in_world(&second, Kind::HillAt).tile(TilePoint::new(4, 2));
            });
            assert_eq!(inner, expected([Kind::HillAt as i32, 4, 2]));
            assert!(!Query::in_world(&first, Kind::HillAt).on());
            q.i(3);
        });
        assert_eq!(outer, expected([Kind::RandomArea as i32, 7, 3]));
    }

    #[test]
    fn movement_and_wall_queries_keep_their_wire_numbers() {
        use crate::app::capture::{record_bytes, tests::recorded};
        let bytes = recorded(|owner| {
            let mut manager = EeAStarCmRecord::new();
            manager.tables_mut().recording = Some(owner.clone());
            for kind in [Kind::CanGetTo, Kind::ConnectedForUnit, Kind::UpdateWallUnit] {
                let mut query = Query::new(&manager, kind);
                query.tile(TilePoint::new(-1, 7));
            }
        });
        let expected: Vec<_> = [6_u32, 13, 24]
            .into_iter()
            .flat_map(|kind| {
                let payload: Vec<_> = [kind, u32::MAX, 7].into_iter().flat_map(u32::to_le_bytes).collect();
                record_bytes(CNTQ, &payload)
            })
            .collect();
        assert_eq!(bytes, expected);
    }
}
