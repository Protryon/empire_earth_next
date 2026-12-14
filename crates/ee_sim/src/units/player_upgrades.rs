//! Player-owned upgrades and class queries. The world owns the backing
//! classes and upgrades, including staged players during a reload.

/// The number of slots (the vector's `size()`).
pub fn slots(player: u64) -> usize {
    crate::units::player::with_player(player, |p| p.objects.upgrades.len()).unwrap_or(0)
}

/// `mUnitClassUpgrades[i]`, or zero for a missing slot.
pub fn at(player: u64, i: usize) -> u64 {
    crate::units::player::with_player(player, |p| p.objects.upgrades.get(i).copied().unwrap_or(0)).unwrap_or(0)
}

/// `mUnitClassUpgrades.resize(n)`: the first entries kept, the new ones null (`Reset`).
pub fn resize(player: u64, n: usize) {
    crate::units::player::with_player_mut(player, |p| p.objects.upgrades.resize(n, 0));
}

/// `mUnitClassUpgrades.clear()` (the upgrades themselves deleted before).
pub fn clear(player: u64) {
    crate::units::player::with_player_mut(player, |p| p.objects.upgrades.clear());
}

/// The player's upgrade of unit class `class` (`GetUpgrade`; 0 past the vector or for none): EETechTree.cpp's
/// `TkUpgrade`.
pub fn upgrade(player: u64, class: i64) -> u64 {
    usize::try_from(class).map_or(0, |c| at(player, c))
}

/// A save can refer to a hole in the class table. Bounds alone gate the
/// player's upgrade, while class presence gates media and definition reads.
pub(super) struct ClassSlot {
    pub count: usize,
    pub handle: u64,
    pub details: Option<(u32, i32)>,
    pub(super) upgrade: u64,
}

pub(super) fn class_slot(index: usize, player: u64) -> ClassSlot {
    crate::world::game_hooks::with_world(|world| {
        let table = world.unit_classes();
        let count = table.len();
        let class = u16::try_from(index).ok().and_then(|id| table.get(crate::ids::ClassId::new(id)));
        let upgrade = if player != 0 && index < count {
            world.player_by_handle(player).and_then(|p| p.objects.upgrades.get(index)).copied().unwrap_or(0)
        } else {
            0
        };
        ClassSlot {
            count,
            handle: class.map_or(0, crate::world::UnitClass::as_handle),
            details: class.map(|c| (c.fields.mUnitType, c.fields.mIsComplex)),
            upgrade,
        }
    })
}

/// The body host's statement `op` of player `p`.
pub fn body(op: i32, p: u64, b: i64) -> Option<i64> {
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
    use crate::units::player_body::{
        EE_UNITS_PLAYER_BODY_CLASS_STATS, EE_UNITS_PLAYER_BODY_UPGRADES_CLEAR, EE_UNITS_PLAYER_BODY_UPGRADES_RESIZE,
    };
    Some(match op {
        EE_UNITS_PLAYER_BODY_UPGRADES_RESIZE => {
            resize(p, b as usize);
            0
        }
        EE_UNITS_PLAYER_BODY_UPGRADES_CLEAR => {
            clear(p);
            0
        }
        // the class's upgrade, none past the classes (EEPlayer.cpp's EEPlayerClassStats)
        EE_UNITS_PLAYER_BODY_CLASS_STATS => {
            let class = b as u32 as usize;
            class_slot(class, p).upgrade as i64
        }
        _ => return None,
    })
}

use super::player::{Class, Improvement, PlayerQuery};

/// Lookup by class table position. The linked class of an upgrade may differ
/// from this class during reload, so the two are resolved independently.
pub(crate) struct ClassAt(pub usize);
impl PlayerQuery for ClassAt {
    type Output = Option<Class>;
    fn read(self, w: &crate::World, _: u64) -> Self::Output {
        let class = w.class(crate::ids::ClassId::new(self.0.try_into().ok()?))?;
        let f = &class.fields;
        Some(Class {
            handle: class.as_handle(),
            tech: f.mTechnology,
            weight: f.mWeight as i64,
            population: f.mWeight as i32,
            teleporter: f.mUnitType == 0x313,
            hero: f.mAIKind == 0x1b,
            improvements: class.links.mImprovements.raw() != 0,
        })
    }
}

/// End of upgrades and an empty slot are distinct during a wonder scan.
pub(crate) struct UpgradeAt(pub usize);
impl PlayerQuery for UpgradeAt {
    type Output = Option<Option<u32>>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let up = *w.player_by_handle(p)?.objects.upgrades.get(self.0)?;
        Some(w.upgrade(up).and_then(|u| w.class(u.class_id()?)).map(|c| c.fields.mUnitType))
    }
}

pub(crate) struct UpgradeStats(pub usize);
impl PlayerQuery for UpgradeStats {
    type Output = Option<[i32; 4]>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let class = w.class(crate::ids::ClassId::new(self.0.try_into().ok()?))?;
        let u = w.upgrade(*w.player_by_handle(p)?.objects.upgrades.get(self.0)?)?;
        Some([
            class.fields.mFlightTime as i32,
            u.fields.mFlightTime as i32,
            u.fields.mPower as i32,
            u.fields.mMaxHitPoints as i32,
        ])
    }
}

pub(crate) struct UpgradeLevel(pub u32, pub i32);
impl PlayerQuery for UpgradeLevel {
    type Output = Option<i32>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        w.class(crate::ids::ClassId::new(self.0.try_into().ok()?))?;
        let up = w.upgrade(*w.player_by_handle(p)?.objects.upgrades.get(self.0 as usize)?)?;
        Some(up.levels.get(self.1 as usize).copied().unwrap_or(0))
    }
}

/// Table data is read after releasing the world. Only the linked class
/// determines upgrade eligibility.
pub(crate) struct Quote(pub u32, pub i32);
impl PlayerQuery for Quote {
    type Output = Option<(usize, Improvement)>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let class = w.class(crate::ids::ClassId::new(self.0.try_into().ok()?))?;
        let up = w.upgrade(*w.player_by_handle(p)?.objects.upgrades.get(self.0 as usize)?)?;
        let can = up
            .class_id()
            .and_then(|id| w.class(id))
            .is_some_and(|linked| super::improve::ee_units_improve_can_upgrade_class(&linked.fields, self.1));
        Some((
            class.links.mImprovements.raw(),
            Improvement {
                can_upgrade: can,
                cost: super::improve::cost(self.1),
                total: up.total_cost,
                level: up.levels.get(self.1 as usize).copied().unwrap_or(0),
                ..Default::default()
            },
        ))
    }
}

impl Improvement {
    pub(crate) fn priced(
        mut self,
        index: usize,
        table: Option<&ee_data::tables::EeDataUpgradeFields>,
        limit: i32,
    ) -> Self {
        self.points_max = limit;
        self.max_level = table.map_or(0, |t| t.mMaxLevel as i32);
        if let Some(f) = table.and_then(|t| t.mFactors.get(index)) {
            self.step = if index == 12 { 0. } else { f.mOffset };
            self.factor = f.mScale;
        }
        self
    }
}

pub(crate) struct Production {
    pub source: u64,
    pub made: usize,
}
impl PlayerQuery for Production {
    type Output = Option<(u64, u64, u64)>;
    fn read(self, w: &crate::World, _: u64) -> Self::Output {
        let unit = super::rec::unit_in(w, self.source)?;
        Some((
            w.class(unit.unit.mUnitClass?)?.as_handle(),
            w.units().handle_of_opt(unit.unit.mComplexUnit),
            w.unit_classes().handle_at(self.made).unwrap_or(0),
        ))
    }
}

pub(crate) struct UnitTechnology(pub u64);
impl PlayerQuery for UnitTechnology {
    type Output = Option<(Option<crate::ids::TechTreeId>, i32)>;
    fn read(self, w: &crate::World, _: u64) -> Self::Output {
        let unit = super::rec::unit_in(w, self.0)?;
        let owner = w.player_handle(unit.rts.mPlayer?);
        Some((w.player_by_handle(owner)?.objects.mTechnologies, w.class(unit.unit.mUnitClass?)?.fields.mTechnology))
    }
}

pub(crate) struct UpgradeLink(pub usize);
impl PlayerQuery for UpgradeLink {
    type Output = (u64, i64);
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let handle = w.player_by_handle(p).and_then(|p| p.objects.upgrades.get(self.0)).copied().unwrap_or(0);
        let kind = w.upgrade(handle).and_then(|u| u.links.mUnitClass).map_or(0, |id| i64::from(id.raw()));
        (handle, kind)
    }
}

/// Resolve a unit, class and player together. The reload's explicit player
/// can be staged alongside a different player occupying its numbered slot.
fn class_upgrade_in(world: &crate::World, unit: u64, player: u64, launcher: bool) -> Option<u64> {
    let u = crate::units::rec::unit_in(world, unit)?;
    let class = if launcher { u.complex.mLauncherClass } else { u.unit.mUnitClass }?;
    let ty = world.class(class)?.fields.mUnitType as usize;
    let owner = if player == 0 { crate::units::rec::player_handle_in(world, u.rts.mPlayer) } else { player };
    Some(world.player_by_handle(owner).and_then(|p| p.objects.upgrades.get(ty)).copied().unwrap_or(0))
}

/// Health scales with the owning player's upgrade, including a staged
/// player whose world slot still contains the previous game.
pub(super) fn max_hit_points_in(world: &crate::World, unit: u64) -> Option<i32> {
    let handle = class_upgrade_in(world, unit, 0, false)?;
    Some(world.upgrade(handle)?.fields.mMaxHitPoints)
}

/// During reload use the owner supplied to Init, before it replaces the
/// previous player in the world's slot.
pub(super) fn assign_stats_in(world: &mut crate::World, unit: u64, owner: u64) -> Option<()> {
    let upgrade = class_upgrade_in(world, unit, owner, false)?;
    crate::units::rec::unit_mut_in(world, unit)?.unit.mStats = crate::ids::StatsHandle::from_u64(upgrade);
    Some(())
}

/// The shots' host statement `op` on complex unit `unit` (EEUnitClassShots.cpp `ee_units_ucs_host`): f0 = its
/// player's upgrade of its launcher class's `mLaunchSpeed`.
pub fn ucs(op: i32, unit: u64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::ucs_shots::{EE_UNITS_UCS_LAUNCH_SPEED, EE_UNITS_UCS_UPGRADE_LAUNCH_SPEED};
    if op != EE_UNITS_UCS_LAUNCH_SPEED && op != EE_UNITS_UCS_UPGRADE_LAUNCH_SPEED {
        return None;
    }
    f[0] = crate::world::game_hooks::with_world(|world| {
        let handle = class_upgrade_in(world, unit, 0, true)?;
        Some(world.upgrade(handle)?.fields.mLaunchSpeed)
    })?;
    Some(0)
}

#[cfg(test)]
#[path = "player_upgrades_tests.rs"]
mod tests;
