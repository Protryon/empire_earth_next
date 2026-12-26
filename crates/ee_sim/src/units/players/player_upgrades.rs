//! Player-owned upgrades and class queries. The world owns the backing
//! classes and upgrades, including staged players during a reload.

/// `mUnitClassUpgrades[i]`, none for an empty or a missing slot.
pub fn at(world: &crate::World, player: Option<PlayerHandle>, i: usize) -> Option<StatsHandle> {
    world.player_by_handle(player).and_then(|p| p.objects.upgrades.get(i)).copied().flatten()
}

/// A save can refer to a hole in the class table. Bounds alone gate the
/// player's upgrade, while class presence gates media and definition reads.
pub(super) struct ClassSlot {
    pub count: usize,
    pub handle: Option<UnitClassHandle>,
    pub details: Option<(ClassId, i32)>,
    pub(super) upgrade: Option<StatsHandle>,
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
            world.player_by_handle(player).and_then(|p| p.objects.upgrades.get(index)).copied().flatten()
        } else {
            None
        };
        ClassSlot {
            count,
            handle: class.map(crate::world::UnitClass::as_handle),
            details: class.map(|c| (c.fields.unit_type, c.fields.is_complex)),
            upgrade,
        }
    }
}

use super::player::ImprovementOrder;
use super::player::{Class, Improvement, PlayerQuery};
use super::player_units::Capacity;
use crate::game_ids::EEImprovementKind;
use crate::ids::{ClassId, PlayerHandle, StatsHandle, TechnologyId, UnitClassHandle, UnitHandle};
use ee_data::known;

/// ResearchAll skips empty class slots, but still drops queued improvements
/// for classes without a player upgrade. Resolve both from the same world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchClass {
    pub id: ClassId,
    pub class: UnitClassHandle,
    pub upgrade: Option<StatsHandle>,
}

pub fn next_research_class(world: &crate::World, player: Option<PlayerHandle>, start: usize) -> Option<ResearchClass> {
    let table = world.unit_classes();
    let (index, class) = (start..table.len()).find_map(|i| Some((i, table.handle_at(i)?)))?;
    let id = ClassId::new(u16::try_from(index).ok()?);
    let upgrade = at(world, player, index);
    Some(ResearchClass { id, class, upgrade })
}

/// Resume a player's upgrade walk after a health change. Player slots and
/// the class table can change while the game applies the previous factor.
#[derive(Debug, Clone, Copy)]
pub struct HealthUpgrade {
    pub index: usize,
    pub upgrade: StatsHandle,
    pub unit_type: ClassId,
    pub factor: f32,
}

struct NextUpgrade(usize);
impl NextUpgrade {
    fn find(
        self,
        world: &crate::World,
        player: Option<PlayerHandle>,
    ) -> Option<(usize, StatsHandle, Option<crate::ids::ClassId>)> {
        let upgrades = &world.player_by_handle(player)?.objects.upgrades;
        upgrades
            .iter()
            .take(world.class_count())
            .enumerate()
            .skip(self.0)
            .find_map(|(index, &handle)| Some((index, handle?, world.upgrade(handle)?.class_id())))
    }
}

pub fn next_upgrade(world: &crate::World, player: Option<PlayerHandle>, start: usize) -> Option<HealthUpgrade> {
    let (index, upgrade, class) = NextUpgrade(start).find(world, player)?;
    let unit_type = class.unwrap_or_default();
    let factor = super::player_civ::variant_factor(world, unit_type);
    Some(HealthUpgrade { index, upgrade, unit_type, factor })
}

/// Lookup by class table position. The linked class of an upgrade may differ
/// from this class during reload, so the two are resolved independently.
pub(crate) struct ClassAt(pub ClassId);
impl PlayerQuery for ClassAt {
    type Output = Option<Class>;
    fn read(self, w: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = w.class(self.0)?;
        let f = &class.fields;
        Some(Class {
            handle: Some(class.as_handle()),
            tech: w.technology_of(w.player_by_handle(player), class),
            weight: f.weight as i64,
            population: f.weight,
            teleporter: f.unit_type == known::unit::B_TELEPORTER,
            hero: f.ai_kind == crate::unit_ids::AiKind::HERO,
            improvements: class.links.improvements.is_some(),
        })
    }
}

/// End of upgrades and an empty slot are distinct during a wonder scan.
pub(crate) struct UpgradeAt(pub usize);
impl PlayerQuery for UpgradeAt {
    type Output = Option<Option<ClassId>>;
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let up = *w.player_by_handle(p)?.objects.upgrades.get(self.0)?;
        Some(w.upgrade(up).and_then(|u| w.class(u.class_id()?)).map(|c| c.fields.unit_type))
    }
}

/// A class improvement rescales either flying time or power. The base
/// class selects the field, even if the linked upgrade uses another class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UpgradeLimits {
    pub capacity: Capacity,
    pub hit_points: i32,
}

pub(crate) struct UpgradeStats(pub ClassId);
impl PlayerQuery for UpgradeStats {
    type Output = Option<UpgradeLimits>;
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = w.class(self.0)?;
        let u = w.upgrade(*w.player_by_handle(p)?.objects.upgrades.get(self.0.index())?)?;
        let capacity = if class.fields.flight_time > 0 {
            Capacity::Flight(u.fields.flight_time)
        } else {
            Capacity::Power(u.fields.power)
        };
        Some(UpgradeLimits { capacity, hit_points: u.fields.max_hit_points })
    }
}

pub(crate) struct UpgradeLevel(pub ImprovementOrder);
impl PlayerQuery for UpgradeLevel {
    type Output = Option<i32>;
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let ImprovementOrder { unit_type, kind } = self.0;
        w.class(unit_type)?;
        let up = w.upgrade(*w.player_by_handle(p)?.objects.upgrades.get(unit_type.index())?)?;
        Some(up.levels[kind as usize])
    }
}

/// Table data is read after releasing the world. Only the linked class
/// determines upgrade eligibility.
pub(crate) struct Quote(pub ImprovementOrder);
impl PlayerQuery for Quote {
    type Output = Option<(Option<crate::ids::UpgradeDataHandle>, Improvement)>;
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let ImprovementOrder { unit_type, kind } = self.0;
        let class = w.class(unit_type)?;
        let up = w.upgrade(*w.player_by_handle(p)?.objects.upgrades.get(unit_type.index())?)?;
        let can = up
            .class_id()
            .and_then(|id| w.class(id))
            .is_some_and(|linked| super::improve::improve_can_upgrade_class(&linked.fields, kind));
        Some((
            class.links.improvements,
            Improvement {
                can_upgrade: can,
                cost: super::improve::cost(kind),
                total: up.total_cost,
                level: up.levels[kind as usize],
                ..Default::default()
            },
        ))
    }
}

impl Improvement {
    pub(crate) fn priced(
        mut self,
        kind: EEImprovementKind,
        table: Option<&ee_data::tables::EeDataUpgradeFields>,
        limit: i32,
    ) -> Self {
        self.points_max = limit;
        self.max_level = table.map_or(0, |t| t.max_level);
        if let Some(f) = table.map(|t| &t.factors[kind as usize]) {
            self.step = if kind == EEImprovementKind::kImprovementRepair { 0. } else { f.offset };
            self.factor = f.scale;
        }
        self
    }
}

/// The selected producer may have changed during the free-unit draw.
/// Copy both classes and the current complex link from its live generation.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Production {
    pub producer_class: UnitClassHandle,
    pub producer: Option<crate::ids::UnitHandle>,
    pub product_class: Option<UnitClassHandle>,
}
impl super::unit_queries::Target<'_> {
    pub(super) fn production(&self, made: usize) -> Option<Production> {
        let unit = self.unit()?;
        Some(Production {
            producer_class: self.world.class(unit.unit.unit_class?)?.as_handle(),
            producer: self.world.units().key_of_opt(unit.unit.complex_unit),
            product_class: self.world.unit_classes().handle_at(made),
        })
    }
}

pub(crate) struct UnitTechnology(pub crate::ids::UnitHandle);
impl PlayerQuery for UnitTechnology {
    type Output = Option<(Option<crate::ids::TechTreeId>, Option<TechnologyId>)>;
    fn read(self, w: &crate::World, _: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let unit = super::rec::unit_in(w, self.0)?;
        let owner = w.player_key(unit.rts.player?);
        Some((w.player_by_handle(owner)?.objects.technologies, w.class(unit.unit.unit_class?)?.fields.technology))
    }
}

pub(crate) struct UpgradeLink(pub usize);
impl PlayerQuery for UpgradeLink {
    type Output = (Option<StatsHandle>, Option<crate::ids::ClassId>);
    fn read(self, w: &crate::World, p: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let handle = w.player_by_handle(p).and_then(|p| p.objects.upgrades.get(self.0)).copied().flatten();
        let kind = w.upgrade(handle).and_then(|u| u.links.unit_class);
        (handle, kind)
    }
}

/// Resolve a unit, class and player together. The reload's explicit player
/// can be staged alongside a different player occupying its numbered slot.
/// `None` without a unit of a known class, `Some(None)` when its player has no such upgrade.
pub(super) fn class_upgrade_in(
    world: &crate::World,
    unit: UnitHandle,
    player: Option<PlayerHandle>,
) -> Option<Option<StatsHandle>> {
    let u = crate::units::rec::unit_in(world, unit)?;
    let class = u.unit.unit_class?;
    let ty = world.class(class)?.fields.unit_type.index();
    let owner = player.or_else(|| world.player_key(u.rts.player?));
    Some(world.player_by_handle(owner).and_then(|p| p.objects.upgrades.get(ty)).copied().flatten())
}

/// Health scales with the owning player's upgrade, including a staged
/// player whose world slot still contains the previous game.
pub(super) fn max_hit_points_in(world: &crate::World, unit: UnitHandle) -> Option<i32> {
    let handle = class_upgrade_in(world, unit, None)?;
    Some(world.upgrade(handle)?.fields.max_hit_points)
}

/// During reload use the owner supplied to Init, before it replaces the
/// previous player in the world's slot.
pub(super) fn assign_stats_in(world: &mut crate::World, unit: UnitHandle, owner: Option<PlayerHandle>) -> Option<()> {
    let upgrade = class_upgrade_in(world, unit, owner)?;
    crate::units::rec::unit_mut_in(world, unit)?.unit.stats = upgrade;
    Some(())
}

/// The class remains usable before its player upgrade is installed.
#[derive(Default)]
pub(crate) struct Launcher {
    pub unit_type: ClassId,
    pub pitch: f32,
    pub speed: Option<f32>,
}

pub(crate) fn launcher_in(world: &crate::World, unit: UnitHandle) -> Option<Launcher> {
    let u = crate::units::rec::unit_in(world, unit)?;
    let class = world.class(u.complex.launcher_class?)?;
    let kind = class.fields.unit_type;
    let owner = u.rts.player.and_then(|id| world.player_key(id));
    let speed = world
        .player_by_handle(owner)
        .and_then(|player| player.objects.upgrades.get(kind.index()))
        .and_then(|handle| world.upgrade(*handle))
        .map(|upgrade| upgrade.fields.launch_speed);
    Some(Launcher { unit_type: kind, pitch: class.fields.launch_pitch, speed })
}

#[cfg(test)]
#[path = "player_upgrades_tests.rs"]
mod tests;
