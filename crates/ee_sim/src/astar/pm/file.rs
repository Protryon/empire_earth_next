//! The path manager's records in a saved game.

use super::*;

// ---- the saved game

/// One typed value of the file (the layouts below are these in order).
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    U32(u32),
    I32(i32),
    U16(u16),
    Bool(bool),
    F32(f32),
    Bytes(Vec<u8>),
}

/// A typed writer (the saved game's file, or a test's list).
pub trait FileOut {
    fn put(&mut self, item: Item);
}

impl FileOut for Vec<Item> {
    fn put(&mut self, item: Item) {
        self.push(item);
    }
}

/// A typed reader: `Err(code)` for the file's error.
pub trait FileIn {
    fn u32(&mut self) -> Result<u32, i32>;
    fn i32(&mut self) -> Result<i32, i32>;
    fn u16(&mut self) -> Result<u16, i32>;
    fn bool(&mut self) -> Result<bool, i32>;
    fn f32(&mut self) -> Result<f32, i32>;
    fn bytes(&mut self, len: usize) -> Result<Vec<u8>, i32>;
}

/// A saved game's file: each typed value as the bytes of its C++ type (the memory and disk
/// files' typed calls write `sizeof(T)` bytes of the value, as these do); a read answers the file's status.
pub struct CFile<'f>(pub &'f mut GameFile);

impl CFile<'_> {
    pub(super) fn get<const N: usize>(&mut self) -> Result<[u8; N], i32> {
        let mut b = [0u8; N];
        FsFile::read_bytes(self.0, &mut b).map(|_| b).map_err(|e| e.code())
    }
}

impl FileOut for CFile<'_> {
    fn put(&mut self, item: Item) {
        let _ = match item {
            Item::U32(v) => self.0.write_u32(v),
            Item::I32(v) => self.0.write_u32(v as u32),
            Item::U16(v) => self.0.write_bytes(&v.to_le_bytes()).map(drop),
            Item::Bool(v) => self.0.write_bytes(&[u8::from(v)]).map(drop),
            Item::F32(v) => self.0.write_u32(v.to_bits()),
            Item::Bytes(b) => self.0.write_bytes(&b).map(drop),
        };
    }
}

impl FileIn for CFile<'_> {
    fn u32(&mut self) -> Result<u32, i32> {
        self.0.read_u32().map_err(|e| e.code())
    }
    fn i32(&mut self) -> Result<i32, i32> {
        self.u32().map(|v| v as i32)
    }
    fn u16(&mut self) -> Result<u16, i32> {
        self.get::<2>().map(u16::from_le_bytes)
    }
    fn bool(&mut self) -> Result<bool, i32> {
        self.get::<1>().map(|b| b[0] != 0)
    }
    fn f32(&mut self) -> Result<f32, i32> {
        self.u32().map(f32::from_bits)
    }
    fn bytes(&mut self, len: usize) -> Result<Vec<u8>, i32> {
        super::super::cm_file::read_sized(self.0, len).map_err(|e| e.code())?.ok_or(1)
    }
}

/// A list of items read back (the tests).
impl FileIn for VecDeque<Item> {
    fn u32(&mut self) -> Result<u32, i32> {
        match self.pop_front() {
            Some(Item::U32(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn i32(&mut self) -> Result<i32, i32> {
        match self.pop_front() {
            Some(Item::I32(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn u16(&mut self) -> Result<u16, i32> {
        match self.pop_front() {
            Some(Item::U16(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn bool(&mut self) -> Result<bool, i32> {
        match self.pop_front() {
            Some(Item::Bool(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn f32(&mut self) -> Result<f32, i32> {
        match self.pop_front() {
            Some(Item::F32(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn bytes(&mut self, len: usize) -> Result<Vec<u8>, i32> {
        match self.pop_front() {
            Some(Item::Bytes(v)) if v.len() == len => Ok(v),
            _ => Err(-1),
        }
    }
}

fn put_points(w: &mut dyn FileOut, points: &[[i32; 2]]) {
    w.put(Item::U32(points.len() as u32));
    for p in points {
        w.put(Item::I32(p[0]));
        w.put(Item::I32(p[1]));
    }
}

fn get_points(r: &mut dyn FileIn) -> Result<Vec<[i32; 2]>, i32> {
    let count = r.u32()?;
    let mut out = Vec::new();
    for _ in 0..count {
        out.push([r.i32()?, r.i32()?]);
    }
    Ok(out)
}

fn put_bytes(w: &mut dyn FileOut, bytes: &[u8]) {
    w.put(Item::U32(bytes.len() as u32));
    if !bytes.is_empty() {
        w.put(Item::Bytes(bytes.to_vec()));
    }
}

fn get_bytes(r: &mut dyn FileIn) -> Result<Vec<u8>, i32> {
    let len = r.u32()? as usize;
    if len == 0 {
        Ok(Vec::new())
    } else {
        r.bytes(len)
    }
}

/// The running state of `SaveRunningState`: the record, then `mLCC`, `mNextRequestID`, `mNextRegionTime`,
/// `mIsUpdatingRegions`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunningState {
    pub record: PathRecord,
    pub lcc: i32,
    pub next_request_id: i32,
    pub next_region_time: u32,
    pub updating_regions: bool,
}

impl RunningState {
    pub fn write(&self, w: &mut dyn FileOut) {
        for v in self.record.save_words() {
            w.put(Item::U32(v));
        }
        w.put(Item::I32(self.lcc));
        w.put(Item::I32(self.next_request_id));
        w.put(Item::U32(self.next_region_time));
        w.put(Item::Bool(self.updating_regions));
    }

    pub fn read(r: &mut dyn FileIn) -> Result<RunningState, i32> {
        // (a failed read inside the record is the original's kErrorBeyondEnd, whatever the file said)
        let record = PathRecord::load_words(|| r.u32().ok()).ok_or(EE_PATH_ERROR_BEYOND_END)?;
        Ok(RunningState {
            record,
            lcc: r.i32()?,
            next_request_id: r.i32()?,
            next_region_time: r.u32()?,
            updating_regions: r.bool()?,
        })
    }
}

/// `kErrorBeyondEnd`, `LoadRunningState`'s answer for a short record.
pub const EE_PATH_ERROR_BEYOND_END: i32 = 0xa;

/// A path request as the saved game holds it (save 0.277, `EESaveAutoPathRequest`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePathRequestRecord {
    pub from: [i32; 2],
    pub to: [i32; 2],
    pub player: i32,
    pub id: i32,
    pub length: i32,
    pub done: bool,
    pub flags_player: i32,
    pub flags: [bool; 17],
}

/// A request's record and its path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RequestRecord {
    pub r: EePathRequestRecord,
    pub path: Vec<[i32; 2]>,
}

impl RequestRecord {
    pub fn write(&self, w: &mut dyn FileOut) {
        let r = &self.r;
        for v in [r.from[0], r.from[1], r.to[0], r.to[1], r.player, r.id, r.length] {
            w.put(Item::I32(v));
        }
        w.put(Item::Bool(r.done));
        w.put(Item::I32(r.flags_player));
        for f in r.flags {
            w.put(Item::Bool(f));
        }
        put_points(w, &self.path);
    }

    pub fn read(rd: &mut dyn FileIn) -> Result<RequestRecord, i32> {
        let mut r = EePathRequestRecord {
            from: [rd.i32()?, rd.i32()?],
            to: [rd.i32()?, rd.i32()?],
            player: rd.i32()?,
            id: rd.i32()?,
            length: rd.i32()?,
            done: rd.bool()?,
            flags_player: rd.i32()?,
            ..EePathRequestRecord::default()
        };
        for f in r.flags.iter_mut() {
            *f = rd.bool()?;
        }
        Ok(RequestRecord { r, path: get_points(rd)? })
    }
}

/// A tile search's machine and goal as the saved game holds them (save 0.276; the C++ fills and applies it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePathSavedMachine {
    pub tile: [i32; 2],
    /// `kind`, `mRevs`, `mNumRuns`, `mSteps`, `mMapWidth`, `mMapHeight`, the storage's `mWidth`, `height`
    pub fields: [i32; 8],
    pub check_corners: bool,
    pub found: bool,
    pub start: [i32; 2],
    pub goal: [i32; 2],
    pub rev_limit: i32,
    pub max_revs: i32,
    /// `mSearchFailed`, `mB29`, `mAcceptNearest`, `mB2B`, `mB2C`, `mTookNearest`
    pub flags: [bool; 6],
    /// `mBounds24`, `mGoalBounds`, `mStartBounds`: bottom, left, right, top
    pub bounds: [[i32; 4]; 3],
    pub destination: [i32; 2],
    pub l64: i32,
    pub offset: [f32; 2],
    pub continent: u16,
    pub bounded: bool,
    pub avoid_units: bool,
}

/// The lists a saved search carries beside its record (the C++ fills them through `ee_path_saved_*`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EePathSavedLists {
    pub blocked: Vec<[i32; 2]>,
    pub unit_tiles: Vec<[i32; 2]>,
    pub storage: Vec<u8>,
}

/// A unit's tile search as saved (`SaveSearches`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedSearch {
    pub unit: u32,
    pub tile: [i32; 2],
    /// `mPasses`, `mL04`, `l20`, `l24`, `l28`, `l2c`
    pub node: [i32; 6],
    pub m: EePathSavedMachine,
    pub lists: EePathSavedLists,
}

impl SavedSearch {
    pub(in crate::astar) fn from_node(node: &Node) -> Self {
        Self {
            unit: node.unit,
            tile: [node.tile.0, node.tile.1],
            node: [node.passes, node.l04, node.l20, node.l24, node.l28, node.l2c],
            ..Self::default()
        }
    }

    pub fn write(&self, w: &mut dyn FileOut) {
        let m = &self.m;
        w.put(Item::U32(self.unit));
        w.put(Item::I32(self.tile[0]));
        w.put(Item::I32(self.tile[1]));
        for v in self.node {
            w.put(Item::I32(v));
        }
        w.put(Item::I32(m.tile[0]));
        w.put(Item::I32(m.tile[1]));
        for v in m.fields {
            w.put(Item::I32(v));
        }
        w.put(Item::Bool(m.check_corners));
        w.put(Item::Bool(m.found));
        for v in [m.start[0], m.start[1], m.goal[0], m.goal[1], m.rev_limit, m.max_revs] {
            w.put(Item::I32(v));
        }
        for f in m.flags {
            w.put(Item::Bool(f));
        }
        put_points(w, &self.lists.blocked);
        put_points(w, &self.lists.unit_tiles);
        for b in m.bounds {
            for v in b {
                w.put(Item::I32(v));
            }
        }
        w.put(Item::I32(m.destination[0]));
        w.put(Item::I32(m.destination[1]));
        w.put(Item::I32(m.l64));
        w.put(Item::F32(m.offset[0]));
        w.put(Item::F32(m.offset[1]));
        w.put(Item::U16(m.continent));
        w.put(Item::Bool(m.bounded));
        w.put(Item::Bool(m.avoid_units));
        put_bytes(w, &self.lists.storage);
    }

    pub fn read(r: &mut dyn FileIn) -> Result<SavedSearch, i32> {
        let mut s = SavedSearch { unit: r.u32()?, tile: [r.i32()?, r.i32()?], ..SavedSearch::default() };
        for v in s.node.iter_mut() {
            *v = r.i32()?;
        }
        let m = &mut s.m;
        m.tile = [r.i32()?, r.i32()?];
        for v in m.fields.iter_mut() {
            *v = r.i32()?;
        }
        m.check_corners = r.bool()?;
        m.found = r.bool()?;
        m.start = [r.i32()?, r.i32()?];
        m.goal = [r.i32()?, r.i32()?];
        m.rev_limit = r.i32()?;
        m.max_revs = r.i32()?;
        for f in m.flags.iter_mut() {
            *f = r.bool()?;
        }
        s.lists.blocked = get_points(r)?;
        s.lists.unit_tiles = get_points(r)?;
        let m = &mut s.m;
        for b in m.bounds.iter_mut() {
            for v in b.iter_mut() {
                *v = r.i32()?;
            }
        }
        m.destination = [r.i32()?, r.i32()?];
        m.l64 = r.i32()?;
        m.offset = [r.f32()?, r.f32()?];
        m.continent = r.u16()?;
        m.bounded = r.bool()?;
        m.avoid_units = r.bool()?;
        s.lists.storage = get_bytes(r)?;
        Ok(s)
    }
}

/// The graph search's modifier kinds (`EEGraphModifierKind`; 3..8, the deleted sub groups' route planners, unused).
pub const EE_PATH_MODIFIER_NONE: i32 = 0;

pub const EE_PATH_MODIFIER_STORM_RAIN: i32 = 9;

pub const EE_PATH_MODIFIER_STORM_SNOW: i32 = 10;

/// A graph search's machine, goal and modifier as the saved game holds them (save 0.278).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePathSavedGraph {
    /// `tile`'s x, y, `kind`, `mRevs`, `mNumRuns`, `mSteps`, `mSector`, `mNodeCount`, `count`
    pub machine: [i32; 9],
    pub found: bool,
    /// start x, y, goal x, y, `mPoint38`, `mPoint40`, `player_id`, `mRevLimit`, `mMaxRevs`, `mGoalSector`,
    /// `mStartSector`, `mL70`, the goal unit's id (-1 none), the from and to sub sectors (-1 none)
    pub goal: [i32; 17],
    /// `mSearchFailed`, `mB31`, `mAcceptNearest`, `mB33`, `mB34`, `mTookNearest`
    pub flags: [bool; 6],
    pub path_flags_player: i32,
    pub path_flags: [bool; 17],
    pub modifier: i32,
    pub weights: [f32; 15],
    pub modifier_player: u32,
    pub modifier_enemy: u32,
    pub continents: [u16; 2],
    pub any_continent: bool,
    pub avoid_friendly_blockers: bool,
    pub sub_group: bool,
}

impl EePathSavedGraph {
    fn has_influence(&self) -> bool {
        self.modifier != EE_PATH_MODIFIER_NONE
            && self.modifier != EE_PATH_MODIFIER_STORM_RAIN
            && self.modifier != EE_PATH_MODIFIER_STORM_SNOW
    }
}

/// A graph search as saved (`SaveGraphSearches`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedGraph {
    /// -1 none
    pub unit: i32,
    pub request: Option<RequestRecord>,
    /// `mL04`, tile x, y, `l20`, `l24`, `l28`, `l2c`, `mPasses`, `mL34`
    pub node: [i32; 9],
    pub g: EePathSavedGraph,
    pub storage: Vec<u8>,
}

impl SavedGraph {
    /// The queue entry and the search machine have distinct owners.
    /// Restore only the value fields after binding those owners.
    pub(super) fn restore_fields(&self, node: &mut Node) {
        let [l04, x, y, l20, l24, l28, l2c, passes, l34] = self.node;
        node.l04 = l04;
        node.tile = (x, y);
        node.l20 = l20;
        node.l24 = l24;
        node.l28 = l28;
        node.l2c = l2c;
        node.passes = passes;
        node.l34 = l34;
    }

    pub fn write(&self, w: &mut dyn FileOut) {
        let g = &self.g;
        w.put(Item::I32(self.unit));
        w.put(Item::Bool(self.request.is_some()));
        if let Some(r) = &self.request {
            r.write(w);
        }
        for v in self.node {
            w.put(Item::I32(v));
        }
        for v in g.machine {
            w.put(Item::I32(v));
        }
        w.put(Item::Bool(g.found));
        for v in g.goal {
            w.put(Item::I32(v));
        }
        for f in g.flags {
            w.put(Item::Bool(f));
        }
        w.put(Item::I32(g.path_flags_player));
        for f in g.path_flags {
            w.put(Item::Bool(f));
        }
        w.put(Item::I32(g.modifier));
        if g.has_influence() {
            for v in g.weights {
                w.put(Item::F32(v));
            }
            w.put(Item::U32(g.modifier_player));
            w.put(Item::U32(g.modifier_enemy));
            w.put(Item::U16(g.continents[0]));
            w.put(Item::U16(g.continents[1]));
            w.put(Item::Bool(g.any_continent));
            w.put(Item::Bool(g.avoid_friendly_blockers));
            w.put(Item::Bool(g.sub_group));
        }
        put_bytes(w, &self.storage);
    }

    /// The search read (the caller makes its request's object).
    pub fn read(r: &mut dyn FileIn) -> Result<SavedGraph, i32> {
        let unit = r.i32()?;
        let request = if r.bool()? { Some(RequestRecord::read(r)?) } else { None };
        let mut s = SavedGraph { unit, request, ..SavedGraph::default() };
        {
            for v in s.node.iter_mut() {
                *v = r.i32()?;
            }
            let g = &mut s.g;
            for v in g.machine.iter_mut() {
                *v = r.i32()?;
            }
            g.found = r.bool()?;
            for v in g.goal.iter_mut() {
                *v = r.i32()?;
            }
            for f in g.flags.iter_mut() {
                *f = r.bool()?;
            }
            g.path_flags_player = r.i32()?;
            for f in g.path_flags.iter_mut() {
                *f = r.bool()?;
            }
            g.modifier = r.i32()?;
            if g.has_influence() {
                for v in g.weights.iter_mut() {
                    *v = r.f32()?;
                }
                g.modifier_player = r.u32()?;
                g.modifier_enemy = r.u32()?;
                g.continents = [r.u16()?, r.u16()?];
                g.any_continent = r.bool()?;
                g.avoid_friendly_blockers = r.bool()?;
                g.sub_group = r.bool()?;
            }
            s.storage = get_bytes(r)?;
        }
        Ok(s)
    }
}
