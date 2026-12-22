//! The target walks and screens (R5b.2, second round): the line of fire (`EEIsLineToUnitBlocked`), splash damage's
//! choice of victims (`EEUnitClass::ApplyAreaDamage`) and the new target search (`EEFindNewTarget` with the region
//! walk under it, `EEUUGetUnitsInArea`).
//!
//! A splash scan keeps only the current tile's handles across damage callbacks.
//! The next candidate's links and fields always come from the current World.

use crate::combat::ceil;

/// An opaque C++ object (a unit, a tile node); 0 is none.
pub type EeCombatHandle = u64;

// ---- EEIsLineToUnitBlocked

/// `EEIsLineToUnitBlocked`'s inputs (`inUnit` shooting at `inTarget`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatLineIn {
    pub from_x: i32,
    pub from_y: i32,
    pub to_x: i32,
    pub to_y: i32,
    /// the shooter's class `mSkipsLineOfFireCheck`
    pub skips_check: i32,
    /// the target's hit points are positive
    pub target_alive: i32,
    /// the shooter's class `mIsMelee`: the walls' bare test, no shot height
    pub bare: i32,
}

/// The target's top, as the C++ reads it (`EeCombatLineHost::target_top`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatTargetTop {
    /// the target is a complex unit (else nothing below is read)
    pub present: i32,
    /// the z of its model's bounding box's top right back corner at its frame
    pub box_top: f32,
    /// its stats' `GetScale`
    pub scale: f32,
    pub built: i32,
    pub hit_points: i32,
    pub max_hit_points: i32,
    /// its location's z
    pub z: f32,
}

/// The result: blocked, and the last tile reached.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatLineOut {
    pub blocked: i32,
    pub x: i32,
    pub y: i32,
}

/// The world `line_blocked` asks.
pub trait LineHost {
    /// The shot's start height: the shooter's z, or (not bare) its weapon tag point's z.
    fn start_height(&mut self, bare: bool, sim_world: &crate::World) -> f32;
    /// `EEGetTileLine(from, to, inEnds 0, inThin 1)`.
    fn tile_line(&mut self, from_x: i32, from_y: i32, to_x: i32, to_y: i32) -> Vec<(i32, i32)>;
    fn target_top(&mut self, sim_world: &crate::World) -> EeCombatTargetTop;
    /// `EEIsTileTopAbove(x, y, height, &blocker, bare)` (the host keeps the blocker for the caller).
    fn tile_top_above(&mut self, x: i32, y: i32, height: f32, bare: bool) -> bool;
}

/// `EEIsLineToUnitBlocked`: the walls on the tile line from the shooter to the target, at the shot's height rising
/// from the weapon to the target's top (a diagonal step is blocked by two pieces at its corners).
pub fn line_blocked(i: &EeCombatLineIn, host: &mut dyn LineHost, sim_world: &crate::World) -> EeCombatLineOut {
    let bare = i.bare != 0;
    let mut blocked = false;
    let (mut x, mut y) = (0i32, 0i32);
    let distance =
        i.from_x.wrapping_sub(i.to_x).wrapping_abs().wrapping_add(i.from_y.wrapping_sub(i.to_y).wrapping_abs());
    if i.skips_check == 0 && distance > 1 && i.target_alive != 0 {
        let height = host.start_height(bare, sim_world);
        let tiles = host.tile_line(i.from_x, i.from_y, i.to_x, i.to_y);
        let mut step = 0.0f32;
        if !bare {
            let t = host.target_top(sim_world);
            if t.present != 0 {
                let mut top = t.box_top * t.scale;
                if t.built == 0 {
                    top *= t.hit_points as f32 / t.max_hit_points as f32;
                }
                top += t.z;
                // `(theTop - theHeight) / (theTiles.size() + 1)`: the count converted to float
                step = if !tiles.is_empty() { (top - height) / (tiles.len() + 1) as f32 } else { 0.0 };
            }
        }
        x = i.from_x;
        y = i.from_y;
        let mut z = height;
        for (n, &(tile_x, tile_y)) in tiles.iter().enumerate() {
            if blocked {
                break;
            }
            if !bare {
                z = (n + 1) as f32 * step + height;
            }
            if tile_x.wrapping_sub(x).wrapping_abs() == 1 && tile_y.wrapping_sub(y).wrapping_abs() == 1 {
                let corner = z - step * 0.5;
                if host.tile_top_above(tile_x, y, corner, bare) && host.tile_top_above(x, tile_y, corner, bare) {
                    blocked = true;
                    x = tile_x;
                    continue;
                }
            }
            blocked = host.tile_top_above(tile_x, tile_y, z, bare);
            x = tile_x;
            y = tile_y;
        }
        if !blocked
            && i.to_x.wrapping_sub(x).wrapping_abs() == 1
            && i.to_y.wrapping_sub(y).wrapping_abs() == 1
            && host.tile_top_above(i.to_x, y, z, bare)
            && host.tile_top_above(x, i.to_y, z, bare)
        {
            blocked = true;
            x = i.to_x;
        }
    }
    EeCombatLineOut { blocked: blocked as i32, x, y }
}

// ---- EEUnitClass::ApplyAreaDamage

/// `ApplyAreaDamage`'s inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatAreaIn {
    /// the attacker's tile
    pub tile_x: i32,
    pub tile_y: i32,
    pub radius: f32,
    /// the damaging class's (the launcher's) `mFriendlyDamageFactor`
    pub friendly_factor: f32,
    /// the direct target's complex unit (counted as hit already), or 0 (a `EeCombatHandle`)
    pub target: u64,
}

/// One uninterrupted read up to the next hit.
pub(super) trait AreaRead {
    fn occupants(&self, x: i32, y: i32) -> Vec<EeCombatHandle>;
    fn parent(&self, unit: EeCombatHandle) -> EeCombatHandle;
    fn distance(&self, unit: EeCombatHandle) -> f32;
    fn targetable(&self, unit: EeCombatHandle) -> bool;
    fn same_player(&self, unit: EeCombatHandle) -> bool;
}

/// Scan columns before rows. The direct target is already accounted for.
/// Keep each tile's original order, but resolve a handle only at its turn.
pub(super) struct AreaScan {
    next_tile: Option<[i32; 2]>,
    top: i32,
    end: [i32; 2],
    occupants: std::vec::IntoIter<u64>,
    radius_squared: f32,
    friendly: bool,
    target: u64,
    pub(super) victims: Vec<u64>,
}

impl AreaScan {
    pub(super) fn new(input: EeCombatAreaIn) -> Self {
        let range = ceil(input.radius);
        let start = [input.tile_x.wrapping_sub(range), input.tile_y.wrapping_sub(range)];
        let end = [input.tile_x.wrapping_add(range), input.tile_y.wrapping_add(range)];
        Self {
            next_tile: (start[0] <= end[0] && start[1] <= end[1]).then_some(start),
            top: start[1],
            end,
            occupants: Vec::new().into_iter(),
            radius_squared: input.radius * input.radius,
            friendly: input.friendly_factor > 0.,
            target: input.target,
            victims: Vec::new(),
        }
    }

    pub(super) fn next(&mut self, map: &impl AreaRead) -> Option<u64> {
        loop {
            for handle in self.occupants.by_ref() {
                let unit = map.parent(handle);
                if unit == 0
                    || unit == self.target
                    || self.victims.contains(&unit)
                    || map.distance(unit) > self.radius_squared
                    || !map.targetable(unit)
                    || (map.same_player(unit) && !self.friendly)
                {
                    continue;
                }
                self.victims.push(unit);
                return Some(unit);
            }
            let [x, y] = self.next_tile?;
            self.next_tile = if y < self.end[1] {
                Some([x, y + 1])
            } else if x < self.end[0] {
                Some([x + 1, self.top])
            } else {
                None
            };
            self.occupants = map.occupants(x, y).into_iter();
        }
    }
}

// ---- EEFindNewTarget

/// `EEFindNewTarget`'s inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatFindTargetIn {
    /// the area's tiles, inclusive (the tile less and plus the radius)
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Pure eligibility checks before any attack query or targeting callback.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TargetCheck {
    pub enemy: bool,
    pub nature: bool,
    pub kind_six: bool,
}
impl TargetCheck {
    pub(crate) fn acceptable(self, attacked: impl FnOnce() -> bool) -> bool {
        self.enemy && (!self.nature || attacked()) && !self.kind_six
    }
}

impl EeCombatFindTargetIn {
    pub(crate) fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

/// Only the sorting key and footprint flag need to outlive screening.
pub struct RegionCandidate {
    pub id: u32,
    pub multiple: bool,
}

pub trait TargetHost {
    fn screen(
        &mut self,
        unit: EeCombatHandle,
        area: &EeCombatFindTargetIn,
        sim_world: &mut crate::World,
    ) -> Option<RegionCandidate>;
    /// Recheck eligibility after the region walk, including the ignored list
    /// whose expired entries may be removed during this call.
    fn eligible(&mut self, unit: EeCombatHandle, skip_kind: bool, sim_world: &mut crate::World) -> bool;
}

/// `EEUUGetUnitsInArea`: the units of the area's unit regions (column by column, each region from its back) whose
/// tile is in the area and that pass the screen; sorted by id and made unique when one of a class bigger than a tile
/// was among them.
pub fn units_in_area(
    i: &EeCombatFindTargetIn,
    regions: &super::regions::EeCombatUnitRegions,
    host: &mut impl TargetHost,
    sim_world: &mut crate::World,
) -> Vec<EeCombatHandle> {
    let mut out = Vec::new();
    let (left, top, right, bottom) = regions.rect(i.left, i.top, i.right, i.bottom);
    let mut multiple = false;
    for x in left..=right {
        for y in top..=bottom {
            let Some(region) = regions.region(x as u32, y as u32) else { continue };
            for &unit in region.iter().rev() {
                if let Some(hit) = host.screen(unit, i, sim_world) {
                    multiple |= hit.multiple;
                    out.push((hit.id, unit));
                }
            }
        }
    }
    if multiple {
        // `EESortUnique(EEUUUnitIDLess, EEUUUnitIDEqual)`: equal ids are the same unit, so any sort gives this
        out.sort_by_key(|&(id, _)| id);
        out.dedup_by_key(|&mut (id, _)| id);
    }
    out.into_iter().map(|(_, unit)| unit).collect()
}

/// `EEFindNewTarget`'s choice among the candidates (in their order): the first enemy that is not disabled (nor an
/// animal that did not attack the unit), not of a kind-6 technology, targetable, no foundation, seen, not a part
/// left out, of a class the unit attacks and not ignored. Returns its index.
pub fn choose_target(
    candidates: &[EeCombatHandle],
    skip_kind: bool,
    host: &mut impl TargetHost,
    sim_world: &mut crate::World,
) -> Option<usize> {
    candidates.iter().position(|&unit| host.eligible(unit, skip_kind, sim_world))
}
