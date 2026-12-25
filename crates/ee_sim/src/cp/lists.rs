//! The computer player's lists as Rust's (the AI Thread cluster, round 2): the resource centres (`EECPResourceCenter`
//! whole: its members are [`CpCenter`], its members' bodies the forwarders below with their PLCE records), the
//! favourite types' history, the units to kill and the danger zones. `EEComputerPlayer`'s record owns them
//! ([`super::fields::EeCpFields::lists`], made after `Init`).
//!
//! [`Centers`] gives each centre a key when it joins the list, and the bodies (`resource_center`) hand that key round
//! as the C++ did the `EECPResourceCenter*`. The forwarders keep the C++ ones' PLCE scopes (TEST ONLY), through the
//! host's capture operations (`PlaceHost::scope_*`).

// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use super::file::{SaveFile, OK};
use super::place_host::{PlaceHost, Tile};
use super::resource_center as rc;
use crate::ids::{CenterHandle, ClassId, KeyIssuer, UnitHandle};

/// `EEUnitHandle`'s none.
pub const EE_CP_LISTS_NONE: u32 = 0xffff_ffff;

// the PLCE methods of the centres (ee/EECPPlaceCapture.h)
pub const EE_CP_PLCE_CENTER_ADD_UNIT: u32 = 60;
pub const EE_CP_PLCE_CENTER_CONTAINS: u32 = 61;
pub const EE_CP_PLCE_CENTER_ADOPT_DROP_SITE: u32 = 62;
pub const EE_CP_PLCE_CENTER_LOAD: u32 = 68;
pub const EE_CP_PLCE_CENTER_RESTORE: u32 = 69;
pub const EE_CP_PLCE_CENTER_IS_WITHIN_RADIUS: u32 = 70;
pub const EE_CP_PLCE_CENTER_SAVE: u32 = 71;
pub const EE_CP_PLCE_CENTER_SET_UNIT: u32 = 72;
pub const EE_CP_PLCE_CENTER_SET_ACTIVE: u32 = 73;
pub const EE_CP_PLCE_CENTER_RELEASE_UNIT: u32 = 74;
pub const EE_CP_PLCE_CENTER_GET_CENTER: u32 = 75;

/// A resource centre (`EECPResourceCenter`): its resource units (handles, in order; referenced), its main unit (a
/// handle; referenced), whether it is active.
#[derive(Clone, Debug, PartialEq)]
pub struct CpCenter {
    pub units: Vec<u32>,
    pub main: u32,
    pub active: bool,
}

impl Default for CpCenter {
    fn default() -> Self {
        CpCenter { units: Vec::new(), main: EE_CP_LISTS_NONE, active: false }
    }
}

/// A danger zone: a tile and the game time it was noted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCpDangerZone {
    pub x: i32,
    pub y: i32,
    pub time: u32,
}

/// The resource centres in list order, each under the key it got when it was made or listed.
#[derive(Debug, Default)]
pub struct Centers {
    records: Vec<CpCenter>,
    /// The records' keys, in the same order.
    keys: Vec<CenterHandle>,
    issuer: KeyIssuer<CenterHandle>,
}

impl Centers {
    /// A key for a centre that is still being built.
    pub(super) fn reserve(&mut self) -> CenterHandle {
        self.issuer.issue()
    }

    /// Lists a centre under its reserved key at the end or the front.
    pub(super) fn list(&mut self, key: CenterHandle, center: CpCenter, front: bool) {
        let at = if front { 0 } else { self.records.len() };
        self.records.insert(at, center);
        self.keys.insert(at, key);
    }

    pub fn push(&mut self, center: CpCenter) {
        let key = self.reserve();
        self.list(key, center, false);
    }

    /// Removes and returns every centre.
    pub fn take(&mut self) -> Vec<CpCenter> {
        self.keys.clear();
        std::mem::take(&mut self.records)
    }

    /// Put the centres in the order of `keys`, which names each of them once.
    pub(super) fn reorder(&mut self, keys: Vec<CenterHandle>) {
        let mut records: Vec<_> = std::mem::take(&mut self.records).into_iter().map(Some).collect();
        for key in &keys {
            let i = self.keys.iter().position(|k| k == key).expect("a sorted centre");
            self.records.push(records[i].take().expect("each centre once"));
        }
        self.keys = keys;
    }

    fn index_of(&self, center: CenterHandle) -> Option<usize> {
        self.keys.iter().position(|&key| key == center)
    }
}

impl std::ops::Deref for Centers {
    type Target = [CpCenter];

    fn deref(&self) -> &Self::Target {
        &self.records
    }
}

impl std::ops::DerefMut for Centers {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.records
    }
}

impl Extend<CpCenter> for Centers {
    fn extend<I: IntoIterator<Item = CpCenter>>(&mut self, centers: I) {
        for center in centers {
            self.push(center);
        }
    }
}

impl FromIterator<CpCenter> for Centers {
    fn from_iter<I: IntoIterator<Item = CpCenter>>(centers: I) -> Self {
        let mut list = Self::default();
        list.extend(centers);
        list
    }
}

impl IntoIterator for Centers {
    type Item = CpCenter;
    type IntoIter = std::vec::IntoIter<CpCenter>;

    fn into_iter(self) -> Self::IntoIter {
        self.records.into_iter()
    }
}

impl<'a> IntoIterator for &'a Centers {
    type Item = &'a CpCenter;
    type IntoIter = std::slice::Iter<'a, CpCenter>;

    fn into_iter(self) -> Self::IntoIter {
        self.records.iter()
    }
}

/// The copy is a list of its own, with keys of its own.
impl Clone for Centers {
    fn clone(&self) -> Self {
        self.records.iter().cloned().collect()
    }
}

/// Lists are equal when their centres are. The keys only tell the centres of one list apart.
impl PartialEq for Centers {
    fn eq(&self, other: &Self) -> bool {
        self.records == other.records
    }
}

/// The computer player's lists.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeCpLists {
    /// `mResourceCenters`
    pub centers: Centers,
    /// `mFavoriteTypeHistory`: (unit type, epoch)
    pub history: Vec<(ClassId, i32)>,
    /// `mUnitsToKill` (handles; referenced)
    pub kill: Vec<u32>,
    /// `mDangerZones`
    pub zones: Vec<EeCpDangerZone>,
}

/// Runs `f` on the live centre identified by handle `c` through the host's owned lists.
fn with_center<H: PlaceHost + ?Sized, R>(h: &mut H, c: CenterHandle, f: impl FnOnce(&mut CpCenter) -> R) -> R {
    let mut f = Some(f);
    let mut out = None;
    h.with_center_mut(c, &mut |cc| {
        if let Some(f) = f.take() {
            out = Some(f(cc));
        }
    });
    out.expect("live resource centre")
}

/// A new centre, not listed (`new EECPResourceCenter`); [`EeCpLists::list_center`] takes it.
pub fn new_center() -> CpCenter {
    CpCenter::default()
}

impl EeCpLists {
    /// Lists a centre made by [`new_center`] at the end or the front.
    pub fn list_center(&mut self, c: CpCenter, front: bool) {
        let key = self.centers.reserve();
        self.centers.list(key, c, front);
    }

    /// The centres' handles, in order.
    pub fn handles(&self) -> impl Iterator<Item = CenterHandle> + '_ {
        self.centers.keys.iter().copied()
    }

    /// Centre `i`'s handle.
    pub fn handle_at(&self, i: usize) -> CenterHandle {
        self.centers.keys[i]
    }

    /// The owned centre with handle `c`.
    pub fn center(&self, c: CenterHandle) -> Option<&CpCenter> {
        Some(&self.centers.records[self.centers.index_of(c)?])
    }

    /// The owned centre with handle `c`, to change it.
    pub fn center_mut(&mut self, c: CenterHandle) -> Option<&mut CpCenter> {
        self.centers.index_of(c).map(|i| &mut self.centers.records[i])
    }
}

// ---- the captured calls (the members' PLCE scopes: the scope's words only when it records)

struct Scope(u64);

fn open<H: PlaceHost + ?Sized>(h: &mut H, method: u32, unit: Option<UnitHandle>) -> Scope {
    Scope(h.scope_open(method, unit))
}

fn word<H: PlaceHost + ?Sized>(h: &mut H, s: &Scope, w: i64) {
    h.scope_word(s.0, w as u32);
}

/// `State(center)`: its units' ids, its main unit's id (not the active flag).
fn state_ref<H: PlaceHost + ?Sized>(h: &mut H, s: &Scope, cc: &CpCenter) {
    if !h.scope_on(s.0) {
        return;
    }
    let (units, main) = (cc.units.clone(), cc.main);
    word(h, s, units.len() as i64);
    for id in units {
        word(h, s, i64::from(id));
    }
    word(h, s, i64::from(main));
}

fn state<H: PlaceHost + ?Sized>(h: &mut H, s: &Scope, c: CenterHandle) {
    if !h.scope_on(s.0) {
        return;
    }
    let (units, main) = with_center(h, c, |cc| (cc.units.clone(), cc.main));
    word(h, s, units.len() as i64);
    for id in units {
        word(h, s, i64::from(id));
    }
    word(h, s, i64::from(main));
}

fn close<H: PlaceHost + ?Sized>(h: &mut H, s: Scope) {
    h.scope_close(s.0);
}

/// `AddUnit`: the unit referenced and listed.
pub fn add_unit<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) {
    let s = open(h, EE_CP_PLCE_CENTER_ADD_UNIT, Some(unit));
    h.unit_reference(unit);
    let handle = h.unit_handle(unit);
    with_center(h, c, |cc| cc.units.push(handle));
    state(h, &s, c);
    close(h, s);
}

/// `EECPResourceCenter(player, unit)`: a new centre (not listed) holding the unit if any.
pub fn create<H: PlaceHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>) -> CpCenter {
    let mut c = new_center();
    if let Some(unit) = unit {
        let s = open(h, EE_CP_PLCE_CENTER_ADD_UNIT, Some(unit));
        h.unit_reference(unit);
        let handle = h.unit_handle(unit);
        c.units.push(handle);
        state_ref(h, &s, &c);
        close(h, s);
    }
    c
}

/// `Contains`.
pub fn contains<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) -> bool {
    let s = open(h, EE_CP_PLCE_CENTER_CONTAINS, Some(unit));
    let r = rc::contains(h, c, unit);
    word(h, &s, i64::from(r));
    close(h, s);
    r
}

/// `AdoptDropSite`: the drop site becomes the main building of a centre with none within the drop-off distance of
/// one of its units.
pub fn adopt_drop_site<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) {
    let s = open(h, EE_CP_PLCE_CENTER_ADOPT_DROP_SITE, Some(unit));
    state(h, &s, c);
    if rc::adopt_drop_site(h, c, unit) {
        let handle = h.unit_handle(unit);
        with_center(h, c, |cc| cc.main = handle);
        h.unit_reference(unit);
    }
    state(h, &s, c);
    close(h, s);
}

/// `GetCenter` (`tile` in and out).
pub fn get_center<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, tile: &mut Tile) {
    let s = open(h, EE_CP_PLCE_CENTER_GET_CENTER, None);
    state(h, &s, c);
    let (has_units, main) = with_center(h, c, |cc| (!cc.units.is_empty(), cc.main));
    let set = has_units || h.resolve(main).is_some();
    rc::get_center(h, c, tile);
    word(h, &s, if set { i64::from(tile[0]) } else { 0 });
    word(h, &s, if set { i64::from(tile[1]) } else { 0 });
    close(h, s);
}

/// `IsWithinRadius`.
pub fn is_within_radius<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) -> bool {
    let s = open(h, EE_CP_PLCE_CENTER_IS_WITHIN_RADIUS, Some(unit));
    state(h, &s, c);
    let r = rc::is_within_radius(h, c, unit);
    word(h, &s, i64::from(r));
    close(h, s);
    r
}

/// Regroup installs a capitol only on a freshly created centre. There
/// is no previous main building to release at this point.
pub fn set_initial_unit<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) {
    let s = open(h, EE_CP_PLCE_CENTER_SET_UNIT, Some(unit));
    assert_eq!(with_center(h, c, |cc| cc.main), EE_CP_LISTS_NONE);
    let handle = h.unit_handle(unit);
    with_center(h, c, |cc| cc.main = handle);
    h.unit_reference(unit);
    state(h, &s, c);
    close(h, s);
}

/// `SetActive`: activating a centre also works its centre out (the result unused).
pub fn set_active<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, active: bool, arg: i32) {
    let s = open(h, EE_CP_PLCE_CENTER_SET_ACTIVE, None);
    word(h, &s, i64::from(active));
    word(h, &s, i64::from(arg));
    with_center(h, c, |cc| cc.active = active);
    if active {
        let mut t: Tile = [0, 0];
        rc::get_center(h, c, &mut t);
    }
    state(h, &s, c);
    close(h, s);
}

/// Read a centre before listing it. A short read still contributes the
/// partial centre and its capture words.
pub(super) fn load(major: u32, minor: u32, f: &mut SaveFile, mut word: impl FnMut(u32)) -> (i32, CpCenter) {
    let mut c = new_center();
    word(major);
    word(minor);
    let r = rc::load_into(f, minor, &mut c);
    word(r as u32);
    word(c.units.len() as u32);
    for &id in &c.units {
        word(id);
    }
    word(c.main);
    word(if minor >= rc::CP_ACTIVE_FLAG_VERSION && r == OK { u32::from(c.active) } else { 2 });
    (r, c)
}

// ---- the player's loops over its centres (the handles taken first: the forwarders change the centres, never the
// list)

/// `AdoptDropSite` by every centre (`UnitCompleted`, `UnitsSwapped`).
pub fn adopt_by_all<H: PlaceHost + ?Sized>(h: &mut H, centers: &[CenterHandle], unit: UnitHandle) {
    for &c in centers {
        adopt_drop_site(h, c, unit);
    }
}

// ---- TEST ONLY (PLCE, CPEV): the digests of the lists

fn fnv(h: &mut u64, v: i64) {
    for b in (v as u32).to_le_bytes() {
        *h = (*h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
}

const FNV_BASIS: u64 = 0xcbf29ce484222325;

/// `Centers(player)`: the centres' count and an FNV-1a 64 of their units' ids and main units' ids (low, high).
pub fn centers_digest(l: &EeCpLists) -> [u32; 3] {
    let mut h = FNV_BASIS;
    for c in &l.centers {
        fnv(&mut h, c.units.len() as i64);
        for &id in &c.units {
            fnv(&mut h, i64::from(id));
        }
        fnv(&mut h, i64::from(c.main));
    }
    [l.centers.len() as u32, h as u32, (h >> 32) as u32]
}

/// `Player(player)`'s lists part: the history's count and FNV-1a (low), the units to kill's and the danger zones'
/// counts, the centres' count and FNV-1a (low) of their units, main units and active flags.
pub fn lists_digest(l: &EeCpLists) -> [u32; 6] {
    let mut h = FNV_BASIS;
    for &(unit_type, epoch) in &l.history {
        fnv(&mut h, unit_type.raw().into());
        fnv(&mut h, epoch.into());
    }
    let history = h as u32;
    let mut h = FNV_BASIS;
    for c in &l.centers {
        fnv(&mut h, c.units.len() as i64);
        for &id in &c.units {
            fnv(&mut h, i64::from(id));
        }
        fnv(&mut h, i64::from(c.main));
        fnv(&mut h, i64::from(c.active));
    }
    [l.history.len() as u32, history, l.kill.len() as u32, l.zones.len() as u32, l.centers.len() as u32, h as u32]
}

/// A favourite types' history entry: (unit type, epoch).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCpHistoryEntry {
    pub unit_type: ClassId,
    pub epoch: i32,
}
