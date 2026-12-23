//! Player-owned upgrades and class queries. The world owns the backing
//! classes and upgrades, including staged players during a reload.

/// `mUnitClassUpgrades[i]`, or zero for a missing slot.
pub fn at(world: &crate::World, player: Option<PlayerHandle>, i: usize) -> u64 {
    world.player_by_handle(player).and_then(|p| p.objects.upgrades.get(i)).copied().unwrap_or(0)
}

/// A save can refer to a hole in the class table. Bounds alone gate the
/// player's upgrade, while class presence gates media and definition reads.
pub(super) struct ClassSlot {
    pub count: usize,
    pub handle: Option<UnitClassHandle>,
    pub details: Option<(u32, i32)>,
    pub(super) upgrade: u64,
}

pub(super) struct SlotAt(pub usize);

impl PlayerQuery for SlotAt {
    type Output = ClassSlot;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> ClassSlot {
        let index = self.0;
        let table = world.unit_classes();
        let count = table.len();
        let class = u16::try_from(index).ok().and_then(|id| table.get(crate::ids::ClassId::new(id)));
        let upgrade = if player.is_some() && index < count {
            world.player_by_handle(player).and_then(|p| p.objects.upgrades.get(index)).copied().unwrap_or(0)
        } else {
            0
        };
        ClassSlot {
            count,
            handle: class.map(crate::world::UnitClass::as_handle),
            details: class.map(|c| (c.fields.mUnitType, c.fields.mIsComplex)),
            upgrade,
        }
    }
}

use super::player::{Class, Improvement, PlayerQuery};
use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};

/// ResearchAll skips empty class slots, but still drops queued improvements
/// for classes without a player upgrade. Resolve both from the same world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchClass {
    pub index: usize,
    pub class: UnitClassHandle,
    pub upgrade: u64,
}

pub fn next_research_class(world: &crate::World, player: Option<PlayerHandle>, start: usize) -> Option<ResearchClass> {
    let table = world.unit_classes();
    let (index, class) = (start..table.len()).find_map(|i| Some((i, table.handle_at(i)?)))?;
    let upgrade = at(world, player, index);
    Some(ResearchClass { index, class, upgrade })
}

/// Resume a player's upgrade walk after a health change. Player slots and
/// the class table can change while the game applies the previous factor.
#[derive(Debug, Clone, Copy)]
pub struct HealthUpgrade {
    pub index: usize,
    pub upgrade: u64,
    pub unit_type: u32,
    pub factor: f32,
}

struct NextUpgrade(usize);
impl NextUpgrade {
    fn find(
        self,
        world: &crate::World,
        player: Option<PlayerHandle>,
    ) -> Option<(usize, u64, Option<crate::ids::ClassId>)> {
        let upgrades = &world.player_by_handle(player)?.objects.upgrades;
        upgrades
            .iter()
            .take(world.class_count())
            .enumerate()
            .skip(self.0)
            .find_map(|(index, &handle)| Some((index, handle, world.upgrade(handle)?.class_id())))
    }
}

pub fn next_upgrade(world: &crate::World, player: Option<PlayerHandle>, start: usize) -> Option<HealthUpgrade> {
    let (index, upgrade, class) = NextUpgrade(start).find(world, player)?;
    let unit_type = class.map_or(0, |id| u32::from(id.raw()));
    let factor = super::player_civ::variant_factor(world, unit_type);
    Some(HealthUpgrade { index, upgrade, unit_type, factor })
}

/// Keep only identifiers across a loader callback. The unit type for
/// unloading is read afterwards from the original upgrade, as in LoadAllClassMedia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadedClass {
    pub index: usize,
    pub stats: u64,
    pub class: Option<UnitClassHandle>,
}

/// Finish the previous media callback before deciding which class is next.
/// Both the class behind the upgrade and the later slots can change.
pub(super) fn next_loaded_media(
    world: &mut crate::World,
    player: Option<PlayerHandle>,
    previous: Option<LoadedClass>,
) -> Option<LoadedClass> {
    let start = if let Some(media) = previous {
        let kind = world
            .upgrade(media.stats)
            .and_then(|u| world.class(u.class_id()?))
            .map_or(0, |class| class.fields.mUnitType as u64);
        let lists =
            world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
        lists[super::player_lists::PlayerList::SoundClasses].push(kind);
        media.index + 1
    } else {
        0
    };
    LoadedMedia(start).read(world, player)
}

/// Returns the next slot with live media. Re-enter at the following index
/// after a media callback since the callback can change the table.
pub(super) struct LoadedMedia(pub usize);
impl PlayerQuery for LoadedMedia {
    type Output = Option<LoadedClass>;
    fn read(self, w: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let upgrades = &w.player_by_handle(player)?.objects.upgrades;
        let end = w.unit_classes().len().min(upgrades.len());
        upgrades.get(self.0..end)?.iter().enumerate().find_map(|(i, &stats)| {
            let upgrade = w.upgrade(stats)?;
            if upgrade.fields.mMediaCount == 0 {
                return None;
            }
            let class = upgrade.class_id().and_then(|id| w.class(id)).map(crate::world::UnitClass::as_handle);
            Some(LoadedClass { index: self.0 + i, stats, class })
        })
    }
}

pub(super) struct MissingMedia {
    pub class: i32,
    pub buttons: bool,
}
impl PlayerQuery for MissingMedia {
    type Output = Option<Vec<u8>>;
    fn read(self, w: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let index = self.class as u32 as usize;
        let slot = SlotAt(index).read(w, player);
        if slot.upgrade == 0 {
            return None;
        }
        let count = w.upgrade(slot.upgrade).map_or(0, |up| {
            if self.buttons {
                up.fields.mButtonLoadCount
            } else {
                up.fields.mMediaCount
            }
        });
        if count != 0 {
            return None;
        }
        let name = w.unit_classes().by_handle(slot.handle).map_or(&[][..], |c| c.name_str().as_bytes());
        let id = w.player_by_handle(player)?.raw_id();
        Some(super::player_rest::media_warning(name, self.buttons, id))
    }
}

/// Lookup by class table position. The linked class of an upgrade may differ
/// from this class during reload, so the two are resolved independently.
pub(crate) struct ClassAt(pub usize);
impl PlayerQuery for ClassAt {
    type Output = Option<Class>;
    fn read(self, w: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = w.class(crate::ids::ClassId::new(self.0.try_into().ok()?))?;
        let f = &class.fields;
        Some(Class {
            handle: Some(class.as_handle()),
            tech: w.technology_of(w.player_by_handle(player), class),
            weight: f.mWeight as i64,
            population: f.mWeight,
            teleporter: f.mUnitType == ee_data::known::unit::B_TELEPORTER as u32,
            hero: f.mAIKind == 0x1b,
            improvements: class.links.mImprovements.raw() != 0,
        })
    }
}

/// End of upgrades and an empty slot are distinct during a wonder scan.
pub(crate) struct UpgradeAt(pub usize);
impl PlayerQuery for UpgradeAt {
    type Output = Option<Option<u32>>;
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let up = *w.player_by_handle(p)?.objects.upgrades.get(self.0)?;
        Some(w.upgrade(up).and_then(|u| w.class(u.class_id()?)).map(|c| c.fields.mUnitType))
    }
}

pub(crate) struct UpgradeStats(pub usize);
impl PlayerQuery for UpgradeStats {
    type Output = Option<[i32; 4]>;
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = w.class(crate::ids::ClassId::new(self.0.try_into().ok()?))?;
        let u = w.upgrade(*w.player_by_handle(p)?.objects.upgrades.get(self.0)?)?;
        Some([class.fields.mFlightTime, u.fields.mFlightTime, u.fields.mPower, u.fields.mMaxHitPoints])
    }
}

pub(crate) struct UpgradeLevel(pub u32, pub i32);
impl PlayerQuery for UpgradeLevel {
    type Output = Option<i32>;
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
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
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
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
        self.max_level = table.map_or(0, |t| t.mMaxLevel);
        if let Some(f) = table.and_then(|t| t.mFactors.get(index)) {
            self.step = if index == 12 { 0. } else { f.mOffset };
            self.factor = f.mScale;
        }
        self
    }
}

/// The selected producer may have changed during the free-unit draw.
/// Copy both classes and the current complex link from its live generation.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Production {
    pub producer_class: UnitClassHandle,
    pub producer: u64,
    pub product_class: Option<UnitClassHandle>,
}
impl super::unit_queries::Target<'_> {
    pub(super) fn production(&self, made: usize) -> Option<Production> {
        let unit = self.unit()?;
        Some(Production {
            producer_class: self.world.class(unit.unit.mUnitClass?)?.as_handle(),
            producer: self.world.units().handle_of_opt(unit.unit.mComplexUnit),
            product_class: self.world.unit_classes().handle_at(made),
        })
    }
}

pub(crate) struct UnitTechnology(pub u64);
impl PlayerQuery for UnitTechnology {
    type Output = Option<(Option<crate::ids::TechTreeId>, i32)>;
    fn read(self, w: &crate::World, _: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let unit = super::rec::unit_in(w, self.0)?;
        let owner = w.player_key(unit.rts.mPlayer?);
        Some((w.player_by_handle(owner)?.objects.mTechnologies, w.class(unit.unit.mUnitClass?)?.fields.mTechnology))
    }
}

pub(crate) struct UpgradeLink(pub usize);
impl PlayerQuery for UpgradeLink {
    type Output = (u64, Option<crate::ids::ClassId>);
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let handle = w.player_by_handle(p).and_then(|p| p.objects.upgrades.get(self.0)).copied().unwrap_or(0);
        let kind = w.upgrade(handle).and_then(|u| u.links.mUnitClass);
        (handle, kind)
    }
}

/// Resolve a unit, class and player together. The reload's explicit player
/// can be staged alongside a different player occupying its numbered slot.
pub(super) fn class_upgrade_in(world: &crate::World, unit: UnitHandle, player: Option<PlayerHandle>) -> Option<u64> {
    let u = crate::units::rec::unit_in(world, unit)?;
    let class = u.unit.mUnitClass?;
    let ty = world.class(class)?.fields.mUnitType as usize;
    let owner = player.or_else(|| world.player_key(u.rts.mPlayer?));
    Some(world.player_by_handle(owner).and_then(|p| p.objects.upgrades.get(ty)).copied().unwrap_or(0))
}

/// Health scales with the owning player's upgrade, including a staged
/// player whose world slot still contains the previous game.
pub(super) fn max_hit_points_in(world: &crate::World, unit: UnitHandle) -> Option<i32> {
    let handle = class_upgrade_in(world, unit, None)?;
    Some(world.upgrade(handle)?.fields.mMaxHitPoints)
}

/// During reload use the owner supplied to Init, before it replaces the
/// previous player in the world's slot.
pub(super) fn assign_stats_in(world: &mut crate::World, unit: UnitHandle, owner: Option<PlayerHandle>) -> Option<()> {
    let upgrade = class_upgrade_in(world, unit, owner)?;
    crate::units::rec::unit_mut_in(world, unit)?.unit.mStats = crate::ids::StatsHandle::from_u64(upgrade);
    Some(())
}

/// The class remains usable before its player upgrade is installed.
#[derive(Default)]
pub(crate) struct Launcher {
    pub unit_type: u64,
    pub pitch: f32,
    pub speed: Option<f32>,
}

pub(crate) fn launcher_in(world: &crate::World, unit: UnitHandle) -> Option<Launcher> {
    let u = crate::units::rec::unit_in(world, unit)?;
    let class = world.class(u.complex.mLauncherClass?)?;
    let kind = class.fields.mUnitType;
    let owner = u.rts.mPlayer.and_then(|id| world.player_key(id));
    let speed = world
        .player_by_handle(owner)
        .and_then(|player| player.objects.upgrades.get(kind as usize))
        .and_then(|handle| world.upgrade(*handle))
        .map(|upgrade| upgrade.fields.mLaunchSpeed);
    Some(Launcher { unit_type: u64::from(kind), pitch: class.fields.mLaunchPitch, speed })
}

#[cfg(test)]
#[path = "player_upgrades_tests.rs"]
mod tests;
