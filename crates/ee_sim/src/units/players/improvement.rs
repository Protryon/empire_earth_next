//! `EEUnitClassImprovement`'s bodies and `EEUnitClassUpgrade`'s saved-game members (the groups lane, round 2; were
//! EEUnitClassImprovement.cpp and EEUnitClassUpgrade.cpp): the constructor's levels, `CopyLevelsTo`, `Reapply`,
//! `Load` and `Save` over the record's levels (`levels`, 16 4-byte words, saved as 0x40 raw bytes) and points
//! spent (`mTotalCost`), and the upgrade's `Load` and `Save` (its name, then the levels).

use crate::game_ids::EEImprovementKind;
use crate::save_versions::SaveVersion;
use crate::world::{UnitClass, UnitClassUpgrade};
#[cfg(not(test))]
use ee_base::fs::ResultCode as _;

/// Class improvements and unit replacements use two signed maxima. Scenario effects read the
/// old maximum as an unsigned word and use a different conversion on overflow.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct StatChange {
    pub old: i32,
    pub new: i32,
}

impl StatChange {
    pub(super) fn between(old: i32, new: i32) -> Option<Self> {
        (old != new).then_some(Self { old, new })
    }

    pub(super) fn scaled(self, value: i32) -> f32 {
        value as f32 / self.old as f32 * self.new as f32
    }

    /// A replacement unit inherits the original fraction, rounded to the
    /// nearest integer with ties to even. Compute the fraction first in f32.
    pub(super) fn copied(self, value: i32) -> i32 {
        ee_base::math::um::lrintf(self.scaled(value))
    }

    /// Keep the float conversion after UMCeil. Callers apply their own
    /// integer conversion and eligibility check.
    pub(super) fn rounded_up(self, value: i32) -> f32 {
        ee_base::math::um::indefinite::ceil(self.scaled(value)) as f32
    }

    pub(super) fn positive(self, value: i32) -> Option<i32> {
        let value = self.rounded_up(value) as i32;
        (value > 0).then_some(value)
    }
}

impl crate::world::player_fields::EeUnitsQueued {
    /// The native and portable codecs both retain empty entries until the
    /// next advance. Repeated orders are distinct.
    pub(crate) fn validate_saved(&self) -> Result<(), &'static str> {
        if self.map.values().any(|(time, _)| !time.is_finite() || *time < 0.0) {
            return Err("invalid improvement queue");
        }
        Ok(())
    }

    /// The portable roster is installed before its upgrade table. Bind
    /// the saved indices once that table exists, before resuming the turn.
    pub(crate) fn check_classes(
        &self,
        world: &crate::World,
        player: &crate::world::Player,
    ) -> Result<(), &'static str> {
        for &class in self.map.keys() {
            let upgrade = player.objects.upgrades.get(class.index()).and_then(|&link| world.upgrade(link));
            if upgrade.and_then(|u| u.class_id()) != Some(class) {
                return Err("missing improvement class");
            }
        }
        Ok(())
    }
}

/// A live improvement record. Only records carrying a save stream can perform I/O.
pub struct Record<'a, File> {
    pub upgrade: &'a mut UnitClassUpgrade,
    pub data: &'a ee_data::tables::SimulationData,
    pub file: File,
    /// Both classes share the upgrade's world borrow. Level changes must not
    /// re-enter the world when resolving a projectile class.
    pub classes: (Option<&'a UnitClass>, Option<&'a UnitClass>),
}

impl<File> LevelHost for Record<'_, File> {
    fn levels(&self) -> &[i32; LEVELS] {
        &self.upgrade.levels
    }
    fn levels_mut(&mut self) -> &mut [i32; LEVELS] {
        &mut self.upgrade.levels
    }
    fn total(&self) -> i32 {
        self.upgrade.total_cost
    }
    fn set_total(&mut self, v: i32) {
        self.upgrade.total_cost = v;
    }
    fn change_level(&mut self, kind: EEImprovementKind, delta: i32) {
        let (cls, proj) = self.classes;
        change_level_with_classes(self.data, self.upgrade, cls, proj, kind, delta);
    }
}
#[cfg(not(test))]
impl ImprovementHost for Record<'_, &mut ee_base::fs::GameFile> {
    fn read_levels(&mut self, out: &mut [i32; LEVELS]) -> i32 {
        crate::units::save_prim::read_levels(self.file, out).code()
    }
    fn write_levels(&mut self, levels: &[i32; LEVELS]) -> i32 {
        crate::units::save_prim::write_levels(self.file, levels).code()
    }
    fn read_long(&mut self, value: &mut i32) -> i32 {
        crate::units::save_prim::SaveIo::read_long(self.file, value).code()
    }
    fn write_long(&mut self, value: i32) -> i32 {
        crate::units::save_prim::SaveIo::write_long(self.file, value).code()
    }
    fn name_load(&mut self) -> ee_base::fs::Result<()> {
        self.upgrade.name_mut().load(self.file)
    }
    fn name_save(&mut self) -> ee_base::fs::Result<()> {
        self.upgrade.name().save(self.file)
    }
}

pub fn change_level_with_classes(
    data: &ee_data::tables::SimulationData,
    upg: &mut UnitClassUpgrade,
    cls: Option<&UnitClass>,
    proj: Option<&UnitClass>,
    imp: EEImprovementKind,
    delta: i32,
) {
    let Some(cls) = cls else { return };
    let imps = cls.links.improvements.and_then(|table| table.fields(data));
    crate::units::improve::improve_change_level_records(
        &cls.fields,
        imps.as_ref(),
        &mut upg.fields,
        &cls.fields,
        proj.map(|p| &p.fields),
        &mut upg.levels,
        &mut upg.total_cost,
        imp,
        delta,
    );
}

pub const LEVELS: usize = 16;

/// Typed host for `EEUnitClassImprovement` / `EEUnitClassUpgrade` operations.
pub trait LevelHost {
    fn levels(&self) -> &[i32; LEVELS];
    fn levels_mut(&mut self) -> &mut [i32; LEVELS];
    fn total(&self) -> i32;
    fn set_total(&mut self, v: i32);
    fn change_level(&mut self, kind: EEImprovementKind, delta: i32);
}

pub trait ImprovementHost: LevelHost {
    fn read_levels(&mut self, out: &mut [i32; LEVELS]) -> i32;
    fn write_levels(&mut self, levels: &[i32; LEVELS]) -> i32;
    fn read_long(&mut self, value: &mut i32) -> i32;
    fn write_long(&mut self, value: i32) -> i32;
    fn name_load(&mut self) -> ee_base::fs::Result<()>;
    fn name_save(&mut self) -> ee_base::fs::Result<()>;
}

/// The constructor's: every level 1, no points spent.
pub fn reset(levels: &mut [i32; LEVELS], total: &mut i32) {
    *levels = [1; LEVELS];
    *total = 0;
}

/// `CopyLevelsTo(upgrade, target)`: the host's record (the target) raised one level at a time by each of
/// `source_levels` above 1.
pub fn copy_levels_to<H: LevelHost>(h: &mut H, source_levels: &[i32; LEVELS]) {
    for kind in EEImprovementKind::all() {
        for _ in 1..source_levels[kind as usize] {
            h.change_level(kind, 1);
        }
    }
}

/// `Reapply(class, upgrade)`: the points recounted from 0, each raised level back to 1 and raised again at once.
pub fn reapply<H: LevelHost>(h: &mut H) {
    h.set_total(0);
    for kind in EEImprovementKind::all() {
        let level = h.levels()[kind as usize];
        if level > 1 {
            h.levels_mut()[kind as usize] = 1;
            h.change_level(kind, level - 1);
        }
    }
}

/// `Load(class, upgrade, major, minor, file)`: the levels (an old save's 16 old words after them, its points
/// otherwise, read and cleared), applied to the upgrade's stats; saves up to minor 0xd8 drop leadership to 1. The
/// last read's status.
pub fn load<H: ImprovementHost>(h: &mut H, version: SaveVersion) -> i32 {
    let mut old = [0i32; LEVELS];
    let reset_leadership = version <= SaveVersion::minor(216);
    let result = if (SaveVersion::minor(24)..=SaveVersion::minor(106)).contains(&version) {
        let mut buf = *h.levels();
        h.read_levels(&mut buf);
        *h.levels_mut() = buf;
        h.read_levels(&mut old)
    } else {
        let mut buf = *h.levels();
        let mut first = h.read_levels(&mut buf);
        *h.levels_mut() = buf;
        if version > SaveVersion::minor(160) && first == 0 {
            let mut total = h.total();
            first = h.read_long(&mut total);
            h.set_total(total);
            h.set_total(0);
        }
        first
    };
    for kind in EEImprovementKind::all() {
        if reset_leadership && kind == EEImprovementKind::kImprovementLeadership {
            h.levels_mut()[kind as usize] = 1;
            continue;
        }
        let level = h.levels()[kind as usize];
        if level > 1 {
            h.levels_mut()[kind as usize] = 1;
            h.change_level(kind, level - 1);
        }
    }
    result
}

/// `Save(major, minor, file)`: the levels, then (written) the points; the first failed write's status.
pub fn save<H: ImprovementHost>(h: &mut H) -> i32 {
    let buf = *h.levels();
    let mut result = h.write_levels(&buf);
    if result == 0 {
        let total = h.total();
        result = h.write_long(total);
    }
    result
}

/// `EEUnitClassUpgrade::Load(major, minor, file)`: the name, then (read) the levels.
pub fn upgrade_load<H: ImprovementHost>(h: &mut H, version: SaveVersion) -> i32 {
    match h.name_load() {
        // the name's error joins the levels' status numbers
        Err(e) => e.code(),
        Ok(()) => load(h, version),
    }
}

/// `EEUnitClassUpgrade::Save(major, minor, file)`: the name, then (written) the levels.
pub fn upgrade_save<H: ImprovementHost>(h: &mut H) -> i32 {
    match h.name_save() {
        Err(e) => e.code(),
        Ok(()) => save(h),
    }
}

#[cfg(test)]
#[path = "improvement_tests.rs"]
mod tests;
