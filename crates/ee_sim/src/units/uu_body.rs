//! Unit conversion, replacement, movement, combat searches and production.
//! Queries return owned values so changes to units and scripted callbacks
//! can run without retaining an arena borrow.

use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::upgrade_media::Request as MediaRequest;
use crate::units::uu_note::{Note, OpenNote};
use crate::world::outputs::Acquired;
use crate::world::unit_class_fields::{GraphicEffectHandle, GraphicObjectHandle};

// ---- the original's constants
const UNIT_TYPE_SETTLEMENT: i64 = ee_data::known::unit::B_SETTLEMENT as i64;
const UNIT_TYPE_TOWN_CENTER: i64 = ee_data::known::unit::B_TOWN_CENTER as i64;
const UNIT_TYPE_ARCH03_SIMPLE_BOWMAN_FLAMING: i64 = ee_data::known::unit::ARCH03_SIMPLE_BOWMAN_FLAMING as i64;
const UNIT_TYPE_ARCH05_COMPOSITE_BOW_FLAMING: i64 = ee_data::known::unit::ARCH05_COMPOSITE_BOW_FLAMING as i64;
const UNIT_TYPE_ARCH06_LONG_BOW_FLAMING: i64 = ee_data::known::unit::ARCH06_LONG_BOW_FLAMING as i64;
const UNIT_TYPE_ARCH03_SIMPLE_BOWMAN: i64 = ee_data::known::unit::ARCH03_SIMPLE_BOWMAN as i64;
const UNIT_TYPE_ARCH05_COMPOSITE_BOW: i64 = ee_data::known::unit::ARCH05_COMPOSITE_BOW as i64;
const UNIT_TYPE_ARCH06_LONG_BOW: i64 = ee_data::known::unit::ARCH06_LONG_BOW as i64;
const UNIT_TYPE_INF04_SHORT_SWORD_CRUSADER: i64 = ee_data::known::unit::INF04_SHORT_SWORD_CRUSADER as i64;
const UNIT_TYPE_INF06_LONG_SWORD_CRUSADER: i64 = ee_data::known::unit::INF06_LONGSWORD_CRUSADER as i64;
const UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER: i64 =
    ee_data::known::unit::CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER as i64;
const UNIT_TYPE_CAV06_KNIGHT_CRUSADER: i64 = ee_data::known::unit::CAV06_KNIGHT_CRUSADER as i64;
const UNIT_TYPE_INF04_SHORT_SWORD: i64 = ee_data::known::unit::INF04_SHORT_SWORD as i64;
const UNIT_TYPE_INF06_LONG_SWORD: i64 = ee_data::known::unit::INF06_LONGSWORD as i64;
const UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY: i64 = ee_data::known::unit::CAV04_BRONZE_SPEAR_CAVALRY as i64;
const UNIT_TYPE_CAV06_KNIGHT: i64 = ee_data::known::unit::CAV06_KNIGHT as i64;
const UNIT_TYPE_EMISSARY: i64 = ee_data::known::unit::EMISSARY as i64;
const UNIT_TYPE_PRIEST: i64 = ee_data::known::unit::PRIEST as i64;
const UNIT_TYPE_PATH_POINT: i64 = ee_data::known::unit::PATHPOINT as i64;
const UNIT_TYPE_WALL_SPACE: i64 = ee_data::known::unit::B_WALL_SPACE as i64;
const UNIT_TYPE_GATE_PALISADES: i64 = ee_data::known::unit::B_GATE_PALISADES as i64;
const UNIT_TYPE_ROBOTIC_FARM: i64 = ee_data::known::unit::B_ROBOTIC_FARM as i64;
const UNIT_TYPE_SPACE_FALLOW_FARM: i64 = ee_data::known::unit::SPACE_FALLOW_FARM as i64;
const UNIT_TYPE_AIRPORT: i64 = ee_data::known::unit::B_AIRPORT as i64;
const UNIT_TYPE_FOUNDATION6X6: i64 = ee_data::known::unit::FOUNDATION_6X6 as i64;
const UNIT_TYPE_FOUNDATION_AIRPORT: i64 = ee_data::known::unit::FOUNDATION_AIRPORT as i64;
const UNIT_TYPE_FARM: i64 = ee_data::known::unit::B_FARM as i64;
const UNIT_TYPE_GRANARY: i64 = ee_data::known::unit::B_GRANARY as i64;
const UNIT_TYPE_GRANARY_IMPROVED: i64 = ee_data::known::unit::B_GRANARY_IMPROVED as i64;
const CIV_POWER_FLAMING_ARROWS: i64 = 0x26;
const CIV_POWER_CRUSADERS: i64 = 0x29;
const CIV_POWER_EMISSARIES: i64 = 0x2b;
const CIV_POWER_ADAPTATION: i64 = 0x39;
const CATEGORY_GATE: i64 = 0x19;
const CATEGORY_AIRPLANE: i64 = 3;
const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
const CATEGORY_BUILDING: i64 = 2;
const CATEGORY_BUILDING19: i64 = 0x13;
const CATEGORY_MINING_BUILDING: i64 = 0x18;
const CATEGORY_FORTRESS: i64 = 0x1d;
const CATEGORY_BUILDING_PRIEST: i64 = 0x1e;
const ACTION_IDLE: i64 = 5000;
const ACTION_CIRCLE: i64 = 1008;
const ACTION_CHECK_RANGE: i64 = 2013;
const ACTION_MOVE_TO_RESOURCE: i64 = 8008;
const ACTION_MOVE_TO_REPAIR_SITE: i64 = 8017;

const MOVEMENT_AIR: i64 = 1;
const TECH_WALL_SPACE: i64 = ee_data::known::tech::B_WALL_SPACE as i64;
const TECH_GATE_SPACE: i64 = ee_data::known::tech::B_GATE_SPACE as i64;
/// `kTechNone` (PlayEffect's none)
/// the anti-air ammunition (`mAmmoType` 0x3c): its searches walk the unit list
const AMMO_ANTI_AIR: i64 = 0x3c;
/// the foundation upgrades of the sizes 1, 2 and 3-4 (`mUnitClassUpgrades[0x136 / 0x132 / 0x133]`)
const FOUNDATION_1: i64 = ee_data::known::unit::FOUNDATION_1X1 as i64;
const FOUNDATION_2: i64 = ee_data::known::unit::FOUNDATION_2X2 as i64;
const FOUNDATION_3: i64 = ee_data::known::unit::FOUNDATION_3X3 as i64;

pub(super) fn influence_rect(
    [bottom, left, right, top]: [i32; 4],
    size: i32,
) -> Option<crate::cp::influence::EeCpRect> {
    (size > 0).then(|| crate::cp::influence::EeCpRect {
        left: left / size,
        top: top / size,
        right: right / size,
        bottom: bottom / size,
    })
}

fn split_upgrade(upgrade: u32) -> (u32, u32) {
    (upgrade >> 16, upgrade & 0xffff)
}

#[derive(Debug, PartialEq)]
pub(super) enum WallState {
    GateCommand(i32),
    Animation(i32),
}

/// Read the old unit's state only after its successor has been initialized.
pub(super) fn wall_state(
    w: &crate::World,
    u: &crate::world::Unit,
    class: &crate::world::UnitClass,
) -> Option<WallState> {
    let old = u.unit.mComplexUnit.and_then(|id| w.units().get(id));
    if i64::from(class.fields.mCategory) == CATEGORY_GATE {
        let command = old.and_then(|u| u.complex.mCommand);
        let action = crate::units::script::action_kind_in(&w.scripts, crate::ids::ActionHandle::opt_u64(command));
        Some(WallState::GateCommand(action.unwrap_or(0) as i32))
    } else if class.fields.mIsWall {
        Some(WallState::Animation(old.map_or(0, |u| u.complex.mAnimation as i32)))
    } else {
        None
    }
}

impl super::step::UnitStep<'_> {
    /// Clear the converted building's queue before examining the original
    /// wall. Animation and action callbacks run after releasing this world.
    fn conversion_state(self, old: Option<UnitHandle>, class: Option<UnitClassHandle>) -> Option<WallState> {
        if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
            unit.complex.mBuildQueue.clear();
        }
        let source = self.world.units().get_by_handle(old)?;
        wall_state(self.world, source, self.world.unit_classes().by_handle(class)?)
    }
}

/// A snapshot of the source civilization and the power table.
pub struct AdaptationSource {
    purchases: Purchases,
    power_count: u32,
    category: u32,
}

/// Resolve the purchased upgrades and their powers together in the owning world.
#[derive(Default, Clone)]
pub struct Purchases {
    powers: Vec<i32>,
    upgrades: Vec<u32>,
    points: u32,
}
impl Purchases {
    fn copy_from(world: &crate::World, civ: &crate::units::player_civ::EeGameCivFields) -> Self {
        use crate::tech::civ::{level_powers, LEVEL_MASK};
        let upgrades = civ.mPurchasedUpgrades.as_slice().to_vec();
        let powers =
            upgrades.iter().flat_map(|upgrade| level_powers(&world.data.rules, upgrade & LEVEL_MASK)).collect();
        Self { upgrades, powers, points: civ.mAvailablePoints }
    }

    fn has(&self, power: i64) -> bool {
        self.powers.contains(&(power as i32))
    }
}

/// The player comes from the published roster. Resolve that exact handle
/// even when a staged game still shares the old game's numbered slots.
struct ConversionSource(Option<UnitHandle>);
impl crate::units::player::PlayerQuery for ConversionSource {
    type Output = (Option<PlayerHandle>, Option<Purchases>, ClassSummary);
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let purchases = world.player_by_handle(player).map(|p| Purchases::copy_from(world, &p.civilization));
        let class = crate::units::rec::unit_in(world, self.0)
            .and_then(|u| world.class(u.unit.mUnitClass?))
            .map(ClassSummary::read)
            .unwrap_or_default();
        (player, purchases, class)
    }
}

/// Copy the producing classes in tree order before any queue callbacks.
struct Producers(Option<UnitClassHandle>);
impl crate::units::player::PlayerQuery for Producers {
    type Output = (i32, Vec<u32>);
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = world.unit_classes().by_handle(self.0);
        let technology = class.map_or(0, |class| world.technology_of(world.player_by_handle(player), class));
        let classes = crate::tech::nodes::PlayerTechnology(technology)
            .read(world, player)
            .and_then(|node| world.tech().node_data(node))
            .map(|d| d.unit_classes().to_vec())
            .unwrap_or_default();
        (technology, classes)
    }
}

/// A power takes priority over a shuffled ordinary upgrade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Acquisition {
    Power { power: u32, category: u32 },
    Upgrade(u32),
}

/// Restore the recipient's budget after a grant, using the original source
/// handle to resolve the sender again in case the grant changed its owner.
pub struct AdaptationGrant {
    source: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    points: u32,
}

impl AdaptationGrant {
    fn prepare(
        &self,
        world: &mut crate::World,
        kind: Acquisition,
    ) -> (Option<crate::tech::civ_session::PreparedUpgrade>, Acquired) {
        use crate::tech::civ;
        let rules = &world.data.rules;
        let (upgrade, acquired) = match kind {
            Acquisition::Power { power, category } => {
                (civ::make_upgrade(category, civ::power_level(rules, power)), Acquired::Power(power))
            }
            Acquisition::Upgrade(upgrade) => {
                let (category, level) = split_upgrade(upgrade);
                let name = world.tech().civ_tables().upgrade_info(category, level).map_or(Acquired::Unknown, |info| {
                    Acquired::Upgrade {
                        value: info.level.mValue,
                        category: info.name_id,
                        attribute: civ::level_name_id(rules, level),
                        power: civ::is_power_level(rules, level),
                    }
                });
                (upgrade, name)
            }
        };
        (
            self.player
                .and_then(|player| crate::tech::civ_session::PreparedUpgrade::adaptation(world, player, upgrade)),
            acquired,
        )
    }

    /// An accepted upgrade runs effects before settlement. A refusal can
    /// settle immediately unless earlier outputs can change the sender.
    fn advance(
        &self,
        world: &mut crate::World,
        kind: Acquisition,
        resumed: Option<(Acquired, bool)>,
    ) -> Option<(Acquired, Option<crate::tech::civ_session::PreparedUpgrade>)> {
        let (acquired, purchased) = match resumed {
            Some(result) => result,
            None => {
                let (ready, acquired) = self.prepare(world, kind);
                if ready.is_some() || world.has_outputs() {
                    return Some((acquired, ready));
                }
                (acquired, false)
            }
        };
        self.restore(world, purchased);
        let viewer =
            crate::world::WorldView::from_world(world).and_then(|v| v.current_player()).map_or(0, |p| p.handle());
        let step = crate::units::step::UnitStep::for_tick(world, self.source);
        if let Some((colour, name)) = self.sender(&step, PlayerHandle::from_u64(viewer)) {
            step.world.announce_adaptation(colour, name, acquired);
        }
        None
    }

    fn restore(&self, world: &mut crate::World, purchased: bool) {
        if let Some(recipient) = world.player_by_handle_mut(self.player) {
            if purchased {
                recipient.civilization.mUnchanged = false;
            }
            recipient.civilization.mAvailablePoints = self.points;
        }
    }

    fn sender(
        &self,
        step: &crate::units::step::UnitStep<'_>,
        viewer: Option<PlayerHandle>,
    ) -> Option<([f32; 3], Vec<u8>)> {
        if viewer != self.player {
            return None;
        }
        let owner = step.world.units().get(step.key?)?.rts.mPlayer?;
        let player = step.world.player_by_handle(step.world.player_handle(owner))?;
        let c = player.objects.mColor;
        Some(([c.red, c.green, c.blue], player.names.mName.bytes_vec()))
    }
}

/// Construction and ownership changes may submit local input or grant an
/// upgrade. Hosts for queries and same-player transfers lack that capability.
pub trait ConstructionHost: UbHost {
    fn create(&mut self, request: Creation, sim_world: &mut crate::World) -> Option<UnitHandle>;
    fn begin_conversion(
        &mut self,
        unit: Option<UnitHandle>,
        player_index: i64,
        conversion: bool,
        sim_world: &mut crate::World,
    ) -> Conversion;
    fn grant_adaptation(&mut self, grant: AdaptationGrant, kind: Acquisition, sim_world: &mut crate::World);
    fn copy_from(&mut self, new: Option<UnitHandle>, source: Option<UnitHandle>, sim_world: &mut crate::World);
    fn rebuild(&mut self, complex: Option<UnitHandle>, sim_world: &mut crate::World);
    fn replace_children(&mut self, unit: Option<UnitHandle>, new: Option<UnitHandle>, sim_world: &mut crate::World);
}

/// An owned search area lets the target walk re-enter the world after the
/// unit profile and influence map have both been released.
#[derive(Debug, PartialEq)]
pub enum TargetSearch {
    AlongList([i32; 2]),
    Regions { tile: [i32; 2], area: [i32; 4], scale: f32 },
}

/// Inputs read together before walking influence or unit lists.
#[derive(Default, Clone, Copy)]
pub struct TargetProfile {
    tile: [i32; 2],
    player_id: u32,
    range: f32,
    sight: f32,
    attacks: bool,
    anti_air: bool,
}

impl TargetProfile {
    fn read(w: &crate::World, u: &crate::world::Unit, class: Option<&crate::world::UnitClass>) -> Self {
        let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
        let player = crate::units::rec::player_handle_in(w, u.rts.mPlayer);
        Self {
            tile: [u.rts.mTileX, u.rts.mTileY],
            player_id: w.player_by_handle(player).map_or(0, |p| p.raw_id()),
            range: stats.map_or(0., |s| s.fields.mRange),
            // Unlike the subsequent search walk, a missing upgrade gives no sight bonus here.
            sight: stats.map_or(0., |s| s.fields.mLineOfSight + u.complex.mSight),
            attacks: stats.is_some_and(|s| s.fields.mAttack != 0.)
                || class.is_some_and(|c| i64::from(c.fields.mCategory) == CATEGORY_BUILDING_PRIEST),
            anti_air: class.is_some_and(|c| i64::from(c.fields.mAmmoType) == AMMO_ANTI_AIR),
        }
    }
    /// Only regional searches demand an influence table. As in the game,
    /// any other player's influence warrants a walk. Candidate checks below
    /// decide which of those units are enemies.
    fn search_in(self, world: &mut crate::World, tile: Option<[i32; 2]>, scale: f32) -> Option<TargetSearch> {
        self.search(tile, scale, |player, area| {
            let table = if world.standalone_match() {
                crate::cp::influence::EeCpInfluence::ensure_installed(world)
                    .and_then(|()| world.map()?.standalone_influence.as_deref())
            } else {
                world.live_influence.as_ref()
            };
            table.is_some_and(|table| {
                influence_rect(area, table.region_size()).is_some_and(|rect| table.sum_others_value(player, rect) > 0)
            })
        })
    }

    fn search(
        self,
        tile: Option<[i32; 2]>,
        scale: f32,
        influence: impl FnOnce(u32, [i32; 4]) -> bool,
    ) -> Option<TargetSearch> {
        if tile.is_none() && self.anti_air {
            return Some(TargetSearch::AlongList(self.tile));
        }
        if !self.attacks {
            return None;
        }
        let [x, y] = tile.unwrap_or(self.tile);
        let range = self.range * scale;
        let radius = ceil(if range > self.sight { range } else { self.sight });
        let area = [y.wrapping_add(radius), x.wrapping_sub(radius), x.wrapping_add(radius), y.wrapping_sub(radius)];
        (self.anti_air || influence(self.player_id, area)).then_some(TargetSearch::Regions {
            tile: [x, y],
            area,
            scale,
        })
    }
}

/// Immutable class properties used together by unit creation, conversion and combat.
/// Only owned values cross the subsequent world edits.
#[derive(Clone, Copy, Default)]
pub struct ClassSummary {
    pub(super) handle: Option<UnitClassHandle>,
    pub(super) kind: i64,
    category: i64,
    /// its own (`World::technology_of` has a player's)
    #[cfg(test)]
    pub(super) technology: i32,
    pub(super) wall: bool,
    tower: bool,
    damage_effect: GraphicEffectHandle,
}

impl ClassSummary {
    pub(super) fn read(class: &crate::world::UnitClass) -> Self {
        let f = &class.fields;
        Self {
            handle: Some(class.as_handle()),
            kind: i64::from(f.mUnitType),
            category: i64::from(f.mCategory),
            #[cfg(test)]
            technology: f.mTechnology,
            wall: f.mIsWall,
            tower: f.mIsTower,
            damage_effect: class.links.mDamageEffect,
        }
    }

    pub(crate) fn in_world(w: &crate::World, key: impl Into<crate::units::rec::ClassRef>) -> Self {
        key.into().resolve(w).map(Self::read).unwrap_or_default()
    }

    pub(super) fn slot(unit_type: i64) -> Option<crate::units::rec::ClassRef> {
        Some(crate::units::rec::ClassRef::Slot(crate::ids::ClassId::new(u16::try_from(unit_type).ok()?)))
    }

    fn land_building(self) -> bool {
        self.handle.is_some() && crate::units::cls_dispatch::is_land_building(self.category as usize)
    }
}

#[derive(Clone, Copy)]
pub struct Cast {
    target: [f32; 3],
    origin: [f32; 3],
    range: u32,
}

pub enum TargetSite {
    Single([i32; 2]),
    Linked(Option<UnitHandle>),
}

impl TargetSite {
    fn read(world: &crate::World, handle: Option<UnitHandle>) -> Self {
        let units = world.units();
        let Some(unit) = units.get_by_handle(handle) else { return Self::Single([0; 2]) };
        if units.handle_of_opt(unit.complex.mPreviousPart) == 0 && units.handle_of_opt(unit.complex.mNextPart) == 0 {
            return Self::Single([unit.rts.mTileX, unit.rts.mTileY]);
        }
        let head = crate::units::cu_inline::outermost_carrier(units, unit);
        Self::Linked(head.complex.mNextPart.and_then(|id| units.key_of(id)))
    }

    /// The end of a chain is only known after every targetability callback.
    /// A gate uses the nearer end, preferring the first on equal distances.
    fn center(
        self,
        target: Option<UnitHandle>,
        gate_ends: impl FnOnce(Option<UnitHandle>) -> Option<[(Option<UnitHandle>, f32); 2]>,
        tile_of: impl FnOnce(Option<UnitHandle>) -> [i32; 2],
    ) -> (Option<UnitHandle>, [i32; 2], u8) {
        match self {
            Self::Single(tile) => (target, tile, 2),
            Self::Linked(link) => {
                let selected = match gate_ends(link) {
                    Some([(first, a), (second, b)]) => {
                        if b < a {
                            second
                        } else {
                            first
                        }
                    }
                    None => link,
                };
                (selected, tile_of(selected), 1)
            }
        }
    }

    fn search(
        self,
        world: &crate::World,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
    ) -> (Option<UnitHandle>, [i32; 2], u8, Option<GoalId>) {
        let units = world.units();
        let (selected, tile, radius) = self.center(
            target,
            |link| {
                let class = world.class(units.get_by_handle(target)?.unit.mUnitClass?)?;
                if i64::from(class.fields.mCategory) != CATEGORY_GATE {
                    return None;
                }
                Some(
                    units
                        .get_by_handle(link)
                        .map(|u| super::uu_cases::gate_candidates(world, u, unit))
                        .unwrap_or_default(),
                )
            },
            |selected| units.get_by_handle(selected).map_or([0; 2], |u| [u.rts.mTileX, u.rts.mTileY]),
        );
        let goal = units.get_by_handle(unit).and_then(|u| u.complex.mActiveGoal);
        (selected, tile, radius, goal)
    }
}

/// Related placement and linkage values read before a callback can change the arena.
#[derive(Clone, Copy, Default)]
pub struct Placement {
    tile: [i32; 2],
    placed: bool,
    foundation: bool,
    pub(super) next: Option<UnitHandle>,
    pub(super) previous: Option<UnitHandle>,
    complex: Option<UnitHandle>,
    player: Option<PlayerHandle>,
}
impl Placement {
    pub(super) fn read(w: &crate::World, unit: Option<UnitHandle>) -> Self {
        let Some(u) = w.units().get_by_handle(unit) else { return Self::default() };
        Self {
            tile: [u.rts.mTileX, u.rts.mTileY],
            placed: u.rts.mTileNode.is_some(),
            foundation: u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT
                && u.complex.mIsFoundation,
            next: u.complex.mNextPart.and_then(|id| w.units().key_of(id)),
            previous: u.complex.mPreviousPart.and_then(|id| w.units().key_of(id)),
            complex: u.unit.mComplexUnit.and_then(|id| w.units().key_of(id)),
            player: PlayerHandle::from_u64(crate::units::rec::player_handle_in(w, u.rts.mPlayer)),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Health {
    current: i32,
    maximum: i32,
    built: bool,
}
impl Health {
    pub(super) fn read(w: &crate::World, handle: Option<UnitHandle>) -> Self {
        let Some(unit) = w.units().get_by_handle(handle) else { return Self::default() };
        Self {
            current: unit.unit.mHitPoints,
            maximum: w
                .upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats))
                .map_or(0, |stats| stats.fields.mMaxHitPoints),
            built: unit
                .unit
                .mComplexUnit
                .and_then(|id| w.units().get(id))
                .is_some_and(|complex| complex.complex.mIsBuilt),
        }
    }
    pub(super) fn fraction(self) -> f32 {
        self.current as f32 / self.maximum as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Creation {
    class: Option<UnitClassHandle>,
    tile: [i32; 2],
    player: i32,
    foundation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    Converted,
    Replaced,
}

/// The source identity, captured before a utility can mutate its inputs.
pub struct UtilityInput {
    id: i64,
}

/// Stable UUTL capture tags for the unit lifecycle operations.
#[repr(u32)]
enum UtilityOperation {
    PriestDestination = 64,
    UpdateUnitTile = 81,
    ReplaceUnit = 85,
    ConvertUnit = 86,
}

impl UtilityInput {
    fn begin(self, operation: UtilityOperation, world: &crate::World) -> (Note<'_>, i64) {
        (Note::begin(world, operation as u32), self.id)
    }
}

/// Values captured together from a newly converted or replaced unit.
pub struct UtilityResult {
    id: i64,
    kind: i64,
    hp: i32,
}

/// Unit facts for one creation or replacement decision. Only values can
/// leave this borrow, so a copy or payment callback always gets fresh inputs.
pub trait SiteData {
    type SavedGroup;
    fn membership(&self, slot: usize, member: SavedMember) -> Option<Self::SavedGroup>;
    fn live_unit(&self, id: u32) -> Option<UnitHandle>;
    fn calamity_cast(&self, unit: Option<UnitHandle>) -> Option<Cast>;
    fn target_site(&self, unit: Option<UnitHandle>) -> TargetSite;
    fn part_left_out(&self, unit: Option<UnitHandle>) -> bool;
    fn tech_available(&self, player: Option<PlayerHandle>, technology: i64) -> bool;
    fn attack_goal(&self, unit: Option<UnitHandle>) -> Option<GoalId>;
    fn attack_target(&self, goal: Option<GoalId>) -> Option<UnitHandle>;
    fn conversion_source(
        &self,
        unit: Option<UnitHandle>,
        index: i64,
    ) -> (Option<PlayerHandle>, Purchases, ClassSummary);
    fn purchases(&self, player: Option<PlayerHandle>) -> Purchases;
    fn adaptation_source(&self, unit: Option<UnitHandle>) -> Option<AdaptationSource>;
    fn utility_input(&self, unit: Option<UnitHandle>) -> UtilityInput;
    fn class_summary(&self, handle: Option<UnitClassHandle>) -> ClassSummary;
    fn visibility(&self, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> u32;

    fn health(&self, unit: Option<UnitHandle>) -> Health;
    fn placement(&self, unit: Option<UnitHandle>) -> Placement;
    fn player_id(&self, player: Option<PlayerHandle>) -> u32;
    fn unit_class(&self, unit: Option<UnitHandle>) -> ClassSummary;
    fn class_at(&self, unit_type: i64) -> ClassSummary;
}

impl SiteData for crate::World {
    type SavedGroup = crate::ids::GroupId;
    fn membership(&self, slot: usize, member: SavedMember) -> Option<Self::SavedGroup> {
        use super::group_obj::{contains, GroupRecords};
        let group = self.saved_group_at(PlayerHandle::opt_u64(member.player), slot as i64)?;
        contains(self, group, UnitHandle::opt_u64(member.unit)).then_some(group)
    }

    fn live_unit(&self, id: u32) -> Option<UnitHandle> {
        UnitHandle::from_u64(super::ffi::UnitLookup::Live.resolve_in(self, id) as u64)
    }
    fn calamity_cast(&self, unit: Option<UnitHandle>) -> Option<Cast> {
        let goal = super::unit_queries::UnitQueries { unit, class: None }.resolve(self).current_goal();
        let (target, technology) = match goal.record.map(|record| &record.state) {
            Some(crate::world::GoalKind::Calamity(cast))
                if goal.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalCastCalamity) =>
            {
                (cast.goal_location_in(self), cast.technology())
            }
            _ => ([0.; 3], 0),
        };
        let caster = super::tech_cases::Caster::read_in(self, UnitHandle::opt_u64(unit), technology)?;
        Some(Cast { target, origin: caster.origin, range: caster.class.map_or(0, |row| row.range as u32) })
    }
    fn part_left_out(&self, unit: Option<UnitHandle>) -> bool {
        let class = super::rec::unit_class_handle_in(self, unit);
        super::uck_dispatch::part_left_out_in(self, class, UnitHandle::opt_u64(unit))
    }
    fn target_site(&self, unit: Option<UnitHandle>) -> TargetSite {
        TargetSite::read(self, unit)
    }
    fn tech_available(&self, player: Option<PlayerHandle>, technology: i64) -> bool {
        crate::units::tech_cases::technology_available(self, PlayerHandle::opt_u64(player), technology as i32)
    }
    fn attack_goal(&self, unit: Option<UnitHandle>) -> Option<GoalId> {
        let goal = self.units().get_by_handle(unit)?.complex.mActiveGoal?;
        let kind = crate::units::goal_obj::goal_kind_at_in(self, goal);
        (kind == crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8).then_some(goal)
    }
    fn attack_target(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        let Some(crate::world::goal::GoalKind::AttackUnit(attack)) = self.goals().kind_state(goal) else { return None };
        UnitHandle::from_u64(crate::units::rec::complex_handle_in(self, UnitHandle::opt_u64(attack.target)))
    }
    fn conversion_source(
        &self,
        unit: Option<UnitHandle>,
        index: i64,
    ) -> (Option<PlayerHandle>, Purchases, ClassSummary) {
        use crate::units::player::PlayerQuery;
        let target = super::rec::order_player(self, index as usize).map_or(0, |p| p.handle());
        let (player, purchases, class) = ConversionSource(unit).read(self, PlayerHandle::from_u64(target));
        (player, purchases.unwrap_or_default(), class)
    }
    fn purchases(&self, player: Option<PlayerHandle>) -> Purchases {
        crate::units::player::with_player_in(self, player, |p| Purchases::copy_from(self, &p.civilization))
            .unwrap_or_default()
    }
    fn adaptation_source(&self, unit: Option<UnitHandle>) -> Option<AdaptationSource> {
        let owner = self.units().get_by_handle(unit)?.rts.mPlayer?;
        let player = self.player(owner)?;
        let tables = &self.tech().civ;
        Some(AdaptationSource {
            purchases: Purchases::copy_from(self, &player.civilization),
            power_count: tables.powers.len() as u32,
            category: tables.powers_category,
        })
    }
    fn utility_input(&self, unit: Option<UnitHandle>) -> UtilityInput {
        UtilityInput { id: crate::units::uu_note::unit_id_in(self, unit) }
    }
    fn class_summary(&self, handle: Option<UnitClassHandle>) -> ClassSummary {
        ClassSummary::in_world(self, handle)
    }
    fn visibility(&self, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> u32 {
        use crate::units::player::PlayerQuery;
        crate::units::uu_cases::Visibility(unit).query_in(self, player)
    }

    fn health(&self, unit: Option<UnitHandle>) -> Health {
        Health::read(self, unit)
    }
    fn placement(&self, unit: Option<UnitHandle>) -> Placement {
        Placement::read(self, unit)
    }
    fn player_id(&self, player: Option<PlayerHandle>) -> u32 {
        self.player_by_handle(player).map_or(0, crate::world::Player::raw_id)
    }
    fn unit_class(&self, unit: Option<UnitHandle>) -> ClassSummary {
        crate::units::rec::unit_in(self, unit)
            .and_then(|u| self.class(u.unit.mUnitClass?))
            .map(ClassSummary::read)
            .unwrap_or_default()
    }
    fn class_at(&self, unit_type: i64) -> ClassSummary {
        ClassSummary::slot(unit_type).map(|slot| ClassSummary::in_world(self, slot)).unwrap_or_default()
    }
}

/// Edits that do not call out to placement, selection or unit release.
pub trait SiteEdit: SiteData {
    type Refresh;
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, value: i32) -> Option<Self::Refresh>;
    fn raise_stat(&mut self, player: Option<PlayerHandle>, series: i32);
    fn lower_death_stat(&mut self, unit: Option<UnitHandle>) -> Option<i32>;
    fn replant(&mut self, unit: Option<UnitHandle>);
    fn clear_garrison(&mut self, unit: Option<UnitHandle>);
}

impl SiteEdit for crate::World {
    type Refresh = crate::world::ui_posts::IconRefresh;
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, value: i32) -> Option<Self::Refresh> {
        super::eu_body::set_points_in(self, UnitHandle::opt_u64(unit), i64::from(value))
    }
    fn raise_stat(&mut self, player: Option<PlayerHandle>, series: i32) {
        crate::units::player_stats::series(player, series).raise_in(self, 1);
    }
    fn lower_death_stat(&mut self, unit: Option<UnitHandle>) -> Option<i32> {
        let series = crate::units::player_rest::death_series(self, UnitHandle::opt_u64(unit));
        if series == 0 {
            return None;
        }
        crate::units::player_stats::series(self.placement(unit).player, series).lower_in(self, 1);
        Some(series)
    }
    fn replant(&mut self, unit: Option<UnitHandle>) {
        let unit_id = crate::units::rec::unit_in(self, unit).expect("live farm").rts.mUnitID;
        self.request_replant(unit_id);
    }
    fn clear_garrison(&mut self, unit: Option<UnitHandle>) {
        use crate::units::cu_records::{Change, Field};
        crate::units::step::UnitStep::for_tick(self, unit).change(Change::Field(Field::ClearGarrison));
    }
}

pub trait UbHost {
    type Site: SiteEdit;
    fn edit_site<R>(&mut self, edit: impl FnOnce(&mut Self::Site) -> R, sim_world: &mut crate::World) -> R;
    fn read_site<R>(&self, read: impl FnOnce(&Self::Site) -> R, sim_world: &crate::World) -> R;

    fn utility_result(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> UtilityResult;
    fn refresh_health(&mut self, refresh: <Self::Site as SiteEdit>::Refresh, sim_world: &mut crate::World);
    fn deselect(&mut self, source: Placement, sim_world: &mut crate::World);
    fn update_group(
        &mut self,
        group: <Self::Site as SiteData>::SavedGroup,
        unit: Option<UnitHandle>,
        replacement: Option<Option<UnitHandle>>,
        sim_world: &mut crate::World,
    );
    fn class_media(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: i32,
        request: MediaRequest,
        sim_world: &mut crate::World,
    );
    /// Resolve the source generation and previous part in the same edit that retains the swap.
    fn swap_queues(
        &mut self,
        unit: Option<UnitHandle>,
        new: Option<UnitHandle>,
        building: Option<Option<UnitClassHandle>>,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, bool);
    /// Return whether the current class needs an action notification after the reset.
    fn reset_production(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn remove(&mut self, unit: Option<UnitHandle>, reason: Removal, sim_world: &mut crate::World);
    fn drop_unsuited_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn energy_wall(&mut self, unit: Option<UnitHandle>, gate: bool, sim_world: &mut crate::World);
    fn add_unseen(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);

    fn start_action(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World);
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn restart_action(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World);
    fn assign_farm(
        &mut self,
        worker: Option<UnitHandle>,
        farm: Option<UnitHandle>,
        repair_owner: Option<Option<PlayerHandle>>,
        sim_world: &mut crate::World,
    );
    fn replace_goal_target(
        &mut self,
        goal: Option<GoalId>,
        targets: [Option<UnitHandle>; 2],
        sim_world: &mut crate::World,
    );
    fn reset_path(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn ignore_target(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World);
    type Nearby;
    fn prepare_nearby(
        records: &Self::Site,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        site: TargetSite,
    ) -> Self::Nearby;
    fn search_near_old(&mut self, unit: Option<UnitHandle>, search: Self::Nearby, sim_world: &mut crate::World);
    fn ignores_part(
        &mut self,
        unit: Option<UnitHandle>,
        part: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
    fn production_classes(
        &self,
        player: Option<PlayerHandle>,
        class: Option<UnitClassHandle>,
        sim_world: &crate::World,
    ) -> (i32, Vec<u32>);
    fn append_units(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: u32,
        units: &mut Vec<u64>,
        sim_world: &crate::World,
    ) -> bool;
    fn replace_research(&mut self, unit: Option<UnitHandle>, change: [i32; 2], sim_world: &mut crate::World);
    fn unload_last(
        &mut self,
        container: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>>;
    fn damage_pair(&self, transfer: DamageTransfer, sim_world: &crate::World) -> Option<DamageEffect>;
    fn create_damage_effect(
        &mut self,
        unit: Option<UnitHandle>,
        effect: GraphicEffectHandle,
        sim_world: &mut crate::World,
    );
}

/// `UMCeil`: the nearest integer, one higher when that is below `value`
fn ceil(value: f32) -> i32 {
    let r = ee_base::math::um::lrintf(value);
    if (r as f32) < value {
        r.wrapping_add(1)
    } else {
        r
    }
}

#[derive(Clone, Copy)]
pub struct SavedMember {
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
}

/// Resolve the original roster once, then scan empty or unrelated slots in
/// the same borrow. A membership change can replace any of the later groups.
fn transfer_groups(
    h: &mut (impl UbHost + ?Sized),
    source: Option<UnitHandle>,
    replacement: Option<Option<UnitHandle>>,
    sim_world: &mut crate::World,
) {
    let mut slots = 0..crate::units::player_objects::EE_UNITS_PLAYER_HOT_KEY_GROUPS;
    let mut roster = None;
    while !slots.is_empty() {
        let member = h.read_site(
            |site| {
                let member = match roster {
                    Some(pair) => pair,
                    None => {
                        let old = site.placement(source);
                        if replacement.is_some_and(|new| site.placement(new).player != old.player) {
                            return None;
                        }
                        let pair = SavedMember {
                            player: old.player,
                            unit: if replacement.is_some() { source } else { old.complex },
                        };
                        roster = Some(pair);
                        pair
                    }
                };
                slots.find_map(|slot| site.membership(slot, member).map(|group| (group, member.unit)))
            },
            sim_world,
        );
        let Some((group, unit)) = member else { break };
        h.update_group(group, unit, replacement, sim_world);
    }
}

/// `EEConvertUnit(unit, player, conversion)`: the unit converted to the player (the adaptation's grant, the class
/// the new owner may have, the new unit's state and the statistics); the new complex unit.
pub fn convert_unit<H: ConstructionHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player_index: i64,
    conversion: bool,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let Conversion { note, player, mut purchases, mut class, settlement, acquisition } =
        h.begin_conversion(unit, player_index, conversion, sim_world);
    let mut old = None;
    if let Some(kind) = acquisition {
        h.grant_adaptation(AdaptationGrant { source: unit, player, points: purchases.points }, kind, sim_world);
    }
    // Grants may change the recipient's powers and the source's owner.
    let (fraction, selection) = h.read_site(
        |r| {
            if acquisition.is_some() {
                purchases = r.purchases(player);
            }
            if settlement {
                class = r.class_at(UNIT_TYPE_SETTLEMENT);
            }
            class = transferred_class(r, &purchases, class);
            (r.health(unit).fraction(), r.placement(unit))
        },
        sim_world,
    );
    h.deselect(selection, sim_world);
    transfer_groups(h, unit, None, sim_world);
    // The original Rust media bridge read a class under the unit's handle, which
    // names none. Preserve its slot-zero fallback and the load/copy/unload ordering.
    let media_type = h.read_site(|r| r.class_summary(None).kind as i32, sim_world);
    h.class_media(player, media_type, MediaRequest::Load(0x7f), sim_world);
    let new_unit = make_unit_copy(h, unit, player_index, class.handle, sim_world);
    h.class_media(player, media_type, MediaRequest::Unload, sim_world);
    let (new, building) = h.edit_site(
        |r| {
            let new = r.placement(new_unit).complex;
            if r.unit_class(unit).handle != class.handle && class.kind == UNIT_TYPE_SETTLEMENT {
                r.clear_garrison(new);
            }
            let building =
                (new.is_some()).then(|| r.unit_class(new)).filter(|c| c.land_building() && r.health(new).built);
            (new, building)
        },
        sim_world,
    );
    if new.is_some() {
        let converted_building = if let Some(new_class) = building {
            if !new_class.wall || new_class.tower {
                h.start_action(new, ACTION_IDLE, sim_world);
            }
            Some(class.handle)
        } else {
            let category = class.category;
            let action = if category == CATEGORY_AIRPLANE || category == CATEGORY_PLANET_SPACESHIP {
                ACTION_CIRCLE
            } else {
                ACTION_IDLE
            };
            h.start_action(new, action, sim_world);
            None
        };
        let (source, first_part) = h.swap_queues(unit, new, converted_building, sim_world);
        old = source;
        if first_part {
            h.replace_children(unit, new, sim_world);
        }
        if h.reset_production(new, sim_world) {
            h.action_changed(class.handle, new, sim_world);
        }
    }
    h.remove(unit, Removal::Converted, sim_world);
    if conversion {
        h.edit_site(|r| record_conversion(r, unit, player), sim_world);
    }
    damage_effect(h, unit, new, old, fraction, sim_world);
    if note.on() {
        let result = h.utility_result(new, sim_world);
        note.resume(sim_world).i(result.id).i(result.kind);
    }
    sim_world.unit_converts(unit, new);
    new
}

fn transferred_class(r: &impl SiteData, purchases: &Purchases, mut class: ClassSummary) -> ClassSummary {
    if !purchases.has(CIV_POWER_FLAMING_ARROWS) {
        let plain = match class.kind {
            UNIT_TYPE_ARCH03_SIMPLE_BOWMAN_FLAMING => Some(UNIT_TYPE_ARCH03_SIMPLE_BOWMAN),
            UNIT_TYPE_ARCH05_COMPOSITE_BOW_FLAMING => Some(UNIT_TYPE_ARCH05_COMPOSITE_BOW),
            UNIT_TYPE_ARCH06_LONG_BOW_FLAMING => Some(UNIT_TYPE_ARCH06_LONG_BOW),
            _ => None,
        };
        if let Some(t) = plain {
            class = r.class_at(t);
        }
    }
    if !purchases.has(CIV_POWER_CRUSADERS) {
        let plain = match class.kind {
            UNIT_TYPE_INF04_SHORT_SWORD_CRUSADER => Some(UNIT_TYPE_INF04_SHORT_SWORD),
            UNIT_TYPE_INF06_LONG_SWORD_CRUSADER => Some(UNIT_TYPE_INF06_LONG_SWORD),
            UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER => Some(UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY),
            UNIT_TYPE_CAV06_KNIGHT_CRUSADER => Some(UNIT_TYPE_CAV06_KNIGHT),
            _ => None,
        };
        if let Some(t) = plain {
            class = r.class_at(t);
        }
    }
    if !purchases.has(CIV_POWER_EMISSARIES) && class.kind == UNIT_TYPE_EMISSARY {
        class = r.class_at(UNIT_TYPE_PRIEST);
    }

    class
}

#[cfg(not(test))]
pub(crate) fn keeps_conversion_class(
    world: &crate::World,
    player: &crate::world::Player,
    class: &crate::world::UnitClass,
) -> bool {
    let purchases = Purchases::copy_from(world, &player.civilization);
    let summary = ClassSummary::read(class);
    // Adaptation can grant powers before the normal class substitution
    // and can turn a captured town center into a settlement.
    if matches!(summary.kind, UNIT_TYPE_SETTLEMENT | UNIT_TYPE_TOWN_CENTER) && purchases.has(CIV_POWER_ADAPTATION) {
        return false;
    }
    transferred_class(world, &purchases, summary).handle == Some(class.as_handle())
}

/// Removal can change ownership. Resolve its final owner and series only
/// after removal, and transfer the death count before crediting the loss.
fn record_conversion(r: &mut impl SiteEdit, unit: Option<UnitHandle>, player: Option<PlayerHandle>) {
    r.raise_stat(player, 5);
    if let Some(series) = r.lower_death_stat(unit) {
        r.raise_stat(player, series);
    }
    let class = r.unit_class(unit);
    if class.kind != UNIT_TYPE_PATH_POINT {
        let building = matches!(
            class.category,
            CATEGORY_BUILDING | CATEGORY_BUILDING19 | CATEGORY_GATE | CATEGORY_MINING_BUILDING | CATEGORY_FORTRESS
        );
        r.raise_stat(r.placement(unit).player, if building { 1 } else { 4 });
    }
}

/// The replaced unit's damage effect on the new one (EEConvertUnit's `theFraction < mParam2`; EEReplaceUnit's
/// `mParam2 > theFraction`: the same test).
fn damage_effect<H: UbHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    new: Option<UnitHandle>,
    old: Option<UnitHandle>,
    fraction: f32,
    sim_world: &mut crate::World,
) {
    if let Some(effect) = h.damage_pair(DamageTransfer { unit, new, old }, sim_world) {
        if fraction < effect.threshold {
            h.create_damage_effect(new, effect.graphic, sim_world);
        }
    }
}

/// Resolve the replacement graphic and threshold before emitting an effect,
/// so neither the class nor the unit arena is borrowed during delivery.
pub struct DamageEffect {
    graphic: GraphicEffectHandle,
    threshold: f32,
}

/// The old class determines the threshold and the replacement supplies
/// the effect. Check build status only after both graphics are present.
pub struct DamageTransfer {
    unit: Option<UnitHandle>,
    new: Option<UnitHandle>,
    old: Option<UnitHandle>,
}
impl DamageTransfer {
    fn sources(
        self,
        class: impl Fn(Option<UnitHandle>) -> ClassSummary,
        built: impl FnOnce(Option<UnitHandle>) -> bool,
    ) -> Option<(GraphicEffectHandle, GraphicEffectHandle)> {
        let Self { unit, new, old } = self;
        let source = class(unit).damage_effect;
        if source.is_null() {
            return None;
        }
        let target = class(new).damage_effect;
        (!target.is_null() && old.is_some() && built(old)).then_some((source, target))
    }
}

/// A civilization power takes precedence over all purchased upgrades.
enum Adaptation {
    Power { power: u32, category: u32 },
    Upgrades(Vec<u32>),
}

impl AdaptationSource {
    fn plan(self, recipient: &Purchases) -> Adaptation {
        let first = crate::tech::civ::POWER_FIRST as u32;
        let missing = (first..first.wrapping_add(self.power_count))
            .find(|&p| self.purchases.has(i64::from(p)) && !recipient.has(i64::from(p)));
        match missing {
            Some(power) => Adaptation::Power { power, category: self.category },
            None => Adaptation::Upgrades(self.purchases.upgrades),
        }
    }
}

struct ConversionPlan {
    input: UtilityInput,
    player: Option<PlayerHandle>,
    purchases: Purchases,
    class: ClassSummary,
    settlement: bool,
    adaptation: Option<Adaptation>,
}

pub struct Conversion {
    note: OpenNote,
    player: Option<PlayerHandle>,
    purchases: Purchases,
    class: ClassSummary,
    settlement: bool,
    acquisition: Option<Acquisition>,
}

impl ConversionPlan {
    fn read(r: &impl SiteData, unit: Option<UnitHandle>, player_index: i64) -> Self {
        let input = r.utility_input(unit);
        let (player, purchases, class) = r.conversion_source(unit, player_index);
        let adapt = matches!(class.kind, UNIT_TYPE_SETTLEMENT | UNIT_TYPE_TOWN_CENTER)
            && purchases.has(CIV_POWER_ADAPTATION)
            && r.health(unit).built;
        let adaptation = if adapt { r.adaptation_source(unit).map(|source| source.plan(&purchases)) } else { None };
        Self { input, player, purchases, class, settlement: adapt && class.kind == UNIT_TYPE_TOWN_CENTER, adaptation }
    }

    fn needs_draw(&self) -> bool {
        matches!(&self.adaptation,Some(Adaptation::Upgrades(upgrades)) if upgrades.len()>1)
    }

    fn begin(
        self,
        player_index: i64,
        conversion: bool,
        world: &mut crate::World,
        shuffle: impl FnOnce(&mut [u32], &mut crate::World) -> bool,
    ) -> Conversion {
        let Self { input, player, purchases, class, settlement, adaptation } = self;
        let (note, source_id) = input.begin(UtilityOperation::ConvertUnit, world);
        note.i(source_id).i(player_index).b(conversion);
        let note = note.pause();
        let acquisition = adaptation.and_then(|choice| match choice {
            Adaptation::Power { power, category } => Some(Acquisition::Power { power, category }),
            Adaptation::Upgrades(mut upgrades) => {
                // Shuffle before excluding upgrades already owned by the recipient.
                if !shuffle(&mut upgrades, world) {
                    return None;
                }
                upgrades.into_iter().find(|v| !purchases.upgrades.contains(v)).map(Acquisition::Upgrade)
            }
        });
        Conversion { note, player, purchases, class, settlement, acquisition }
    }
}

/// `EEMakeUnitCopy(unit, player, class)`: a copy of the unit (or a unit of `class`) for the player on its tile, in
/// its state (a built land building set built again); the new `EEUnit*`.
pub fn make_unit_copy<H: ConstructionHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player: i64,
    class: Option<UnitClassHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let request = h.read_site(|r| Creation::copy(r, &Replacement { unit, player, class }), sim_world);
    create_copy(h, unit, request, sim_world)
}

impl Creation {
    fn copy(r: &impl SiteData, &Replacement { unit, player, class }: &Replacement) -> Self {
        let class = if class.is_none() { r.unit_class(unit).handle } else { class };
        let source = r.placement(unit);
        Self { class, tile: source.tile, player: player as i32, foundation: source.foundation }
    }
}

fn create_copy(
    h: &mut (impl ConstructionHost + ?Sized),
    unit: Option<UnitHandle>,
    request: Creation,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let new = h.create(request, sim_world);
    h.copy_from(new, unit, sim_world);
    if let Some(complex) = h.read_site(
        |r| {
            let copy = r.placement(new);
            (copy.placed && r.unit_class(new).land_building() && r.health(copy.complex).built).then_some(copy.complex)
        },
        sim_world,
    ) {
        h.rebuild(complex, sim_world);
    }
    new
}

/// Parameters used to build the successor before releasing the original unit.
pub struct Replacement {
    pub unit: Option<UnitHandle>,
    pub player: i64,
    pub class: Option<UnitClassHandle>,
}

/// `EEReplaceUnit(unit, player, class)` (pack/unpack): a new unit of `class` with the hit point share, the groups and
/// the effects; the new complex unit.
pub fn replace_unit<H: ConstructionHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player: i64,
    class: Option<UnitClassHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    replace(h, Replacement { unit, player, class }, true, sim_world)
}

fn replace<H: ConstructionHost + ?Sized>(
    h: &mut H,
    request: Replacement,
    replace_children: bool,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let Replacement { unit, player, class } = request;
    let (input, kind, request) = h.read_site(
        |r| {
            let input = r.utility_input(unit);
            let kind = if class.is_none() { -2 } else { r.class_summary(class).kind };
            (input, kind, Creation::copy(r, &request))
        },
        sim_world,
    );
    let (note, source_id) = input.begin(UtilityOperation::ReplaceUnit, sim_world);
    note.i(source_id).i(player).i(kind);
    let note = note.pause();
    let new_unit = create_copy(h, unit, request, sim_world);
    let (new, fraction, refresh) = h.edit_site(
        |r| {
            let new = r.placement(new_unit).complex;
            let fraction = r.health(unit).fraction();
            let scaled = ee_base::math::um::lrintf(r.health(new).maximum as f32 * fraction);
            (new, fraction, r.set_hit_points(new, scaled.max(1)))
        },
        sim_world,
    );
    if let Some(refresh) = refresh {
        h.refresh_health(refresh, sim_world);
    }
    let (old, first_part) = h.swap_queues(unit, new, None, sim_world);
    if replace_children && first_part {
        h.replace_children(unit, new, sim_world);
    }
    transfer_groups(h, old, Some(new), sim_world);
    h.remove(unit, Removal::Replaced, sim_world);
    h.drop_unsuited_goals(new, sim_world);
    damage_effect(h, unit, new, old, fraction, sim_world);
    let energy = h.read_site(
        |r| {
            let class = r.unit_class(new);
            let site = r.placement(new);
            if class.kind == UNIT_TYPE_WALL_SPACE && !site.foundation && r.tech_available(site.player, TECH_WALL_SPACE)
            {
                Some(false)
            } else if class.category == CATEGORY_GATE
                && site.previous.is_none()
                && site.next.is_some()
                && r.tech_available(site.player, TECH_GATE_SPACE)
                && class.kind != UNIT_TYPE_GATE_PALISADES
            {
                Some(true)
            } else {
                None
            }
        },
        sim_world,
    );
    if let Some(gate) = energy {
        space_energy_wall(h, new, gate, sim_world);
    }
    if note.on() {
        let result = h.utility_result(new, sim_world);
        note.resume(sim_world).i(result.id).i(i64::from(result.hp));
    }
    new
}

/// `EECreateSpaceWallEnergyWall` / `EECreateSpaceGateEnergyWall(unit)`: the energy wall effect, kept as the unit's
/// fire effect.
pub fn space_energy_wall<H: UbHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    gate: bool,
    sim_world: &mut crate::World,
) {
    h.energy_wall(unit, gate, sim_world);
}

enum FoundationEvent<R> {
    Refresh(R),
    AddUnseen,
    Ready(i64),
}

/// Initialize the site and airport parts together, resuming from the last
/// part after each notification. A callback may replace the next link.
fn initialize_site(
    h: &mut (impl ConstructionHost + ?Sized),
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    airport: bool,
    sim_world: &mut crate::World,
) -> i64 {
    let mut first = true;
    let mut visibility = true;
    let mut part = unit;
    loop {
        let event = h.edit_site(
            |site| {
                if std::mem::take(&mut first) {
                    if let Some(post) = site.set_hit_points(unit, 1) {
                        return FoundationEvent::Refresh(post);
                    }
                }
                if std::mem::take(&mut visibility) && site.visibility(unit, player) == 1 {
                    return FoundationEvent::AddUnseen;
                }
                if airport {
                    loop {
                        part = site.placement(part).next;
                        if part.is_none() {
                            break;
                        }
                        if let Some(post) = site.set_hit_points(part, 1) {
                            return FoundationEvent::Refresh(post);
                        }
                    }
                }
                FoundationEvent::Ready(site.unit_class(unit).kind)
            },
            sim_world,
        );
        match event {
            FoundationEvent::Refresh(post) => h.refresh_health(post, sim_world),
            FoundationEvent::AddUnseen => h.add_unseen(unit, sim_world),
            FoundationEvent::Ready(kind) => return kind,
        }
    }
}

/// `EEMakeBuilding(player, type, x, y)`: a paid building site (one hit point) of the type for the player at the
/// tile; the new `EEUnit*`.
#[allow(clippy::too_many_arguments)]
pub fn make_building<H: ConstructionHost + ?Sized>(
    h: &mut H,
    player: PlayerHandle,
    unit_type: i64,
    x: i64,
    y: i64,
    pay: impl FnOnce(&mut H, PlayerHandle, Option<UnitClassHandle>, &mut crate::World),
    place_pending: impl FnOnce(&mut H, PlayerHandle, Option<u64>, &mut crate::World),
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let request = h.read_site(
        |r| Creation {
            class: r.class_at(unit_type).handle,
            tile: [x as i32, y as i32],
            player: r.player_id(Some(player)) as i32,
            foundation: true,
        },
        sim_world,
    );
    let class = request.class;
    let unit = h.create(request, sim_world);
    let t = initialize_site(h, unit, Some(player), unit_type == UNIT_TYPE_AIRPORT, sim_world);
    let paid_site = (t != UNIT_TYPE_FARM && t != UNIT_TYPE_ROBOTIC_FARM).then(|| {
        pay(h, player, class, sim_world);
        unit
    });
    place_pending(h, player, paid_site.map(UnitHandle::opt_u64), sim_world);
    h.edit_site(
        |r| {
            if matches!(r.unit_class(unit).kind, UNIT_TYPE_GRANARY_IMPROVED | UNIT_TYPE_GRANARY) {
                r.replant(unit);
            }
        },
        sim_world,
    );
    unit
}

/// `EEReplaceQueuedTechnology(player, class, new)`: every living unit of the player whose class makes the class's
/// technology replaces it in its queue.
pub fn replace_queued_technology<H: UbHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    class: Option<UnitClassHandle>,
    new_technology: i64,
    sim_world: &mut crate::World,
) {
    let (id, producers) = h.production_classes(player, class, sim_world);
    // Each successful search visits the entire accumulated list. Keep it
    // local so nested production callbacks cannot clobber this walk.
    let mut units = Vec::new();
    for unit_type in producers {
        if h.append_units(player, unit_type, &mut units, sim_world) {
            for &unit in &units {
                h.replace_research(UnitHandle::from_u64(unit), [id, new_technology as i32], sim_world);
            }
        }
    }
}

/// `EEWorkFarm(target, unit)`: the unit gathers from a built, whole farm, else builds or repairs it.
pub fn work_farm<H: UbHost + ?Sized>(h: &mut H, farm: u32, worker: u32, sim_world: &mut crate::World) {
    let (target, unit, repair_owner) = h.read_site(
        |r| {
            let (target, unit) = (r.live_unit(farm), r.live_unit(worker));
            let health = r.health(target);
            let owner = (!health.built || health.current != health.maximum).then(|| r.placement(target).player);
            (target, unit, owner)
        },
        sim_world,
    );
    h.assign_farm(unit, target, repair_owner, sim_world);
    h.restart_action(
        unit,
        if repair_owner.is_none() { ACTION_MOVE_TO_RESOURCE } else { ACTION_MOVE_TO_REPAIR_SITE },
        sim_world,
    );
}

/// `EERetargetAttack(unit, goal, target)`: the unit's attack goal moves on to the target and the attack restarts.
pub fn retarget_attack<H: UbHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let old = h.read_site(|r| r.attack_target(goal), sim_world);
    restart_attack(h, unit, goal, [old, target], sim_world);
}

fn restart_attack<H: UbHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    [old, target]: [Option<UnitHandle>; 2],
    sim_world: &mut crate::World,
) {
    if old != target {
        h.replace_goal_target(goal, [old, target], sim_world);
    }
    h.reset_path(unit, sim_world);
    h.restart_action(unit, ACTION_CHECK_RANGE, sim_world);
}

/// `EEFindNewTargetNearOld(unit, target)`: another piece of a linked target (wall, gate), else the nearest living
/// enemy near it.
pub fn find_new_target_near_old<H: UbHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.ignore_target(unit, target, sim_world);
    let mut previous = None;
    loop {
        use std::ops::ControlFlow::{Break, Continue};
        // Excluded pieces require no callback. Resolve the entire skip and
        // the final search rectangle under one borrow. A targetability
        // check can change the chain, so resume from the live successor.
        let next = h.read_site(
            |r| {
                let mut site = match previous {
                    None => r.target_site(target),
                    Some(link) => TargetSite::Linked(r.placement(link).next),
                };
                while let TargetSite::Linked(link) = site {
                    let next = r.placement(link).next;
                    if next.is_none() {
                        break;
                    }
                    if !r.part_left_out(link) {
                        return Continue(link);
                    }
                    site = TargetSite::Linked(next);
                }
                Break(H::prepare_nearby(r, unit, target, site))
            },
            sim_world,
        );
        let link = match next {
            Continue(link) => link,
            Break(search) => {
                h.search_near_old(unit, search, sim_world);
                return;
            }
        };
        if !h.ignores_part(unit, link, sim_world) {
            let (goal, old) = h.read_site(
                |r| {
                    let goal = r.attack_goal(unit);
                    (goal, r.attack_target(goal))
                },
                sim_world,
            );
            restart_attack(h, unit, goal, [old, link], sim_world);
            return;
        }
        previous = Some(link);
    }
}

/// `EEGetHelicopterPriestDestination(unit, out)`: where the unit casts its calamity from, 90% of the calamity's range
/// from the target along the line to the unit (the point at `out` untouched without the technology).
pub fn helicopter_priest_destination<H: UbHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) {
    let (input, cast) = h.read_site(|r| (r.utility_input(unit), r.calamity_cast(unit)), sim_world);
    let (note, source_id) = input.begin(UtilityOperation::PriestDestination, sim_world);
    note.i(source_id);
    if note.on() {
        note.p(*out);
    }
    if let Some(Cast { target, origin, range }) = cast {
        let mut direction =
            ee_base::math::types::GeVector::new(origin[0] - target[0], origin[1] - target[1], origin[2] - target[2]);
        direction.normalize();
        let scale = range as f32 * 0.9;
        *out = [target[0] + direction.x * scale, target[1] + direction.y * scale, target[2] + direction.z * scale];
    }
    if note.on() {
        note.p(*out);
    }
}

/// An ordinary transform updates contacts before committing its model.
/// A snapped move writes the model first and may need movement callbacks.
enum TileMove {
    Transform,
    Snap(super::eu_body::MoveOrigin),
    Snapped,
}

struct TileUpdate {
    note: OpenNote,
    tile: [i32; 2],
}

impl TileUpdate {
    fn prepare(step: &mut super::step::UnitStep<'_>, matrix: &[[f32; 4]; 4]) -> (Self, TileMove) {
        use crate::units::rec::MapSource;
        let world = &mut *step.world;
        let unit = step.handle;
        let point = [matrix[0][3], matrix[1][3], matrix[2][3]];
        let tile = [ee_base::math::um::floor(point[0]), ee_base::math::um::floor(point[1])];
        let input = UtilityInput { id: crate::units::uu_note::noted_unit(world, unit) };
        let on_map = world.map().is_some_and(|m| m.tile(tile[0].into(), tile[1].into()).is_some());
        let (note, source_id) = input.begin(UtilityOperation::UpdateUnitTile, world);
        note.m(matrix).i(source_id);
        let note = note.pause();
        if on_map {
            return (Self { note, tile }, TileMove::Transform);
        }
        let map = MapSource::Order.select(world).expect("terrain map");
        let (_, x, y) = crate::terrain::ground::closest_tile_in(map, point);
        let _ = super::uc_body::UnitEdit::Transform(*matrix).apply_in(world, unit);
        let origin = super::eu_body::begin_move(world, unit, (x.into(), y.into()), true);
        (Self { note, tile: [x, y] }, origin.map_or(TileMove::Snapped, TileMove::Snap))
    }

    /// A move can change the unit's class and replace the waypoint list.
    fn flight_waypoint(world: &crate::World, unit: Option<UnitHandle>) -> Option<(Option<UnitClassHandle>, [f32; 3])> {
        let u = super::rec::unit_in(world, unit)?;
        let c = world.class(u.unit.mUnitClass?)?;
        if i64::from(c.fields.mDomains) & MOVEMENT_AIR == 0 {
            return None;
        }
        Some((Some(c.as_handle()), u.waypoints.as_deref()?.path_start()?.0))
    }

    fn capture_result(self, world: &crate::World, unit: Option<UnitHandle>) {
        if self.note.on() {
            let matrix = super::rec::unit_in(world, unit).map(|u| u.physical_model.location.m).unwrap_or_default();
            self.record_pose(&matrix, world);
        }
    }
    fn record_pose(self, matrix: &[[f32; 4]; 4], world: &crate::World) {
        self.note.resume(world).i(self.tile[0].into()).i(self.tile[1].into()).m(matrix);
    }
}

/// Check candidate commands and goals after the tile capture and random draw.
pub trait WaitingWorkers {
    fn waiting_resource(&mut self, unit: Option<UnitHandle>) -> Option<(Option<UnitHandle>, Option<UnitHandle>)>;
}

impl WaitingWorkers for super::uu_cases::View<'_> {
    fn waiting_resource(&mut self, unit: Option<UnitHandle>) -> Option<(Option<UnitHandle>, Option<UnitHandle>)> {
        use crate::units::{gather, goal_obj, script};
        let w = self.0;
        let u = w.units().get_by_handle(unit)?;
        let complex = w.units().get(u.unit.mComplexUnit?)?;
        const WAIT_FOR_OPEN_POSITION: u32 = 4026;
        if script::command_kind(w, complex.complex.mCommand) != WAIT_FOR_OPEN_POSITION {
            return None;
        }
        let goal = complex.complex.mGoalState?;
        if goal_obj::goal_kind_at_in(w, goal) != crate::unit_ids::EEUnitGoalKind::kGoalGather as u8 {
            return None;
        }
        Some((complex.key(), UnitHandle::from_u64(gather::resource_of_in(w, goal))))
    }
}

/// `EEGetWaitingGatherer(unit)`: a unit around the given one (searched in a random rotation) whose gather goal
/// waits to work on it.
pub fn waiting_gatherer<H: WaitingWorkers + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    mut units: Vec<u64>,
    random: f32,
) -> Option<UnitHandle> {
    crate::combat::search::permute(&mut units, ee_base::math::um::lrintf(random));
    units
        .into_iter()
        .find_map(|candidate| {
            let (complex, resource) = h.waiting_resource(UnitHandle::from_u64(candidate))?;
            (resource == unit).then_some(complex)
        })
        .unwrap_or(None)
}

/// Adjust the upgrade first. The ratio uses its unrounded value, even when
/// the stored maximum is rounded and clamped to one hit point.
pub(super) fn raise_max_hp(base: i32, max: &mut i32, factor: f32) -> Option<f32> {
    if base <= 0 {
        return None;
    }
    let bonus = base as f32 * factor;
    let ratio = (bonus + *max as f32) / *max as f32;
    // Research adds whole points. Loading may apply it before a civilization
    // bonus bought earlier. Rounding the combined total would let the parity
    // of those points change a half-point bonus on replay.
    *max = max.saturating_add(ee_base::math::um::lrintf(bonus)).max(1);
    Some(ratio)
}

pub(super) struct WonderHealth {
    pub set: i32,
    pub next: usize,
}

impl super::player::PlayerQuery for &mut WonderHealth {
    type Output = Option<(u64, i64, f32)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        use super::player::WonderFactors;
        use super::player_upgrades::{UpgradeAt, UpgradeLink};
        use super::player_views::InSet;
        while let Some(kind) = UpgradeAt(self.next).read(world, player) {
            let slot = self.next;
            self.next += 1;
            if let Some(ty) = kind.filter(|&ty| InSet(self.set, ty).read(world, player)) {
                let (factor, bonus) = WonderFactors(ty).read(world, player);
                let (up, kind) = UpgradeLink(slot).read(world, player);
                return Some((up, kind.map_or(0, |id| i64::from(id.raw())), (factor + 1.) * bonus));
            }
        }
        None
    }
}

/// Read the next applicable upgrade only after the previous roster walk
/// and any selected-unit notifications it generated have finished.
enum HealthBatch {
    Initial {
        player: Option<PlayerHandle>,
        next: usize,
    },
    #[cfg(not(test))]
    Wonder {
        player: Option<PlayerHandle>,
        scan: WonderHealth,
        add: bool,
    },
    Finished,
}

impl HealthBatch {
    fn advance(&mut self, world: &mut crate::World) -> Option<HealthUpgrade> {
        loop {
            let (player, upgrade, unit_type, factor) = match self {
                Self::Initial { player, next } => {
                    let item = super::player_upgrades::next_upgrade(world, *player, *next)?;
                    *next = item.index + 1;
                    (*player, item.upgrade, i64::from(item.unit_type as i32), item.factor)
                }
                #[cfg(not(test))]
                Self::Wonder { player, scan, add } => {
                    use super::player::PlayerQuery;
                    let (upgrade, unit_type, amount) = scan.read(world, *player)?;
                    (*player, upgrade, unit_type, if *add { amount } else { -amount })
                }
                Self::Finished => return None,
            };
            if let Some(post) = HealthUpgrade::begin(world, upgrade, unit_type, factor, player) {
                return Some(post);
            }
        }
    }

    fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut post: Option<HealthUpgrade>,
        sim_world: &mut crate::World,
    ) {
        use super::eu_more::{Game, UnitRecords};
        let mut records = Game::for_owner(owner);
        loop {
            let pending = post.map(|post| {
                post.ui.deliver(sim_world);
                post.walk
            });
            post = records.records(
                |world| pending.and_then(|walk| walk.advance(world)).or_else(|| self.advance(world)),
                sim_world,
            );
            if post.is_none() {
                return;
            }
        }
    }
}

pub fn initialize_hit_points(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) {
    HealthBatch::Initial { player, next: 0 }.run(owner, None, sim_world)
}

#[cfg(not(test))]
impl WonderHealth {
    pub(super) fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: Option<PlayerHandle>,
        add: bool,
        sim_world: &mut crate::World,
    ) {
        HealthBatch::Wonder { player, scan: self, add }.run(owner, None, sim_world)
    }
}

/// The cursor records the last live handle or next pending index. Resolve
/// the next entry only after an intervening UI post has completed.
struct HealthWalk {
    player: PlayerHandle,
    unit_type: u32,
    ratio: f32,
    previous: Option<UnitHandle>,
    pending: Option<usize>,
}

pub(crate) struct HealthUpgrade {
    walk: HealthWalk,
    ui: crate::world::ui_posts::IconRefresh,
}

impl HealthUpgrade {
    pub(crate) fn begin(
        world: &mut crate::World,
        upgrade: u64,
        unit_type: i64,
        factor: f32,
        player: Option<PlayerHandle>,
    ) -> Option<Self> {
        let ratio = world.upgrade_max_hp(upgrade, factor)?;
        let player = player?;
        HealthWalk { player, unit_type: unit_type as u32, ratio, previous: None, pending: None }.advance(world)
    }

    pub(crate) fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        HealthBatch::Finished.run(owner, Some(self), sim_world);
    }
}

impl HealthWalk {
    fn next(&mut self, w: &crate::World) -> Option<Option<UnitHandle>> {
        use crate::units::player_units::{next_unit_in, pending_unit};
        if self.pending.is_none() {
            if let Some(unit) =
                next_unit_in(w, self.player, UnitHandle::opt_u64(self.previous)).filter(|&unit| unit != 0)
            {
                self.previous = UnitHandle::from_u64(unit);
                return Some(UnitHandle::from_u64(unit));
            }
        }
        let index = self.pending.get_or_insert(0);
        let unit = pending_unit(w, self.player, *index)?;
        *index += 1;
        Some(UnitHandle::from_u64(unit))
    }

    fn linked_unit(w: &crate::World, unit: Option<UnitHandle>) -> Option<&crate::world::Unit> {
        w.units().get(w.units().get_by_handle(unit)?.unit.mComplexUnit?)
    }

    fn advance(mut self, w: &mut crate::World) -> Option<HealthUpgrade> {
        while let Some(unit) = self.next(w) {
            let Some(complex) = Self::linked_unit(w, unit) else { continue };
            let kind = complex.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, |c| c.fields.mUnitType);
            let foundation = complex.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT
                && complex.complex.mIsFoundation;
            let hp = complex.unit.mHitPoints;
            if kind != self.unit_type || hp <= 0 || foundation {
                continue;
            }
            let handle = complex.as_handle();
            let scaled = ee_base::math::um::lrintf(hp as f32 * self.ratio).max(1);
            if let Some(ui) = crate::units::eu_body::set_points_in(w, handle, i64::from(scaled)) {
                return Some(HealthUpgrade { walk: self, ui });
            }
        }
        None
    }
}

/// Mark the live roster only. No host callbacks run during this walk, so the
/// same arena supplies the next link, complex part and effect table.
pub(crate) fn mark_generated(world: &mut crate::World, player: Option<PlayerHandle>) {
    let Some(owner) = world.player_by_handle(player) else { return };
    let first = owner.objects.mFirstUnit.raw() as u64;
    let (areas, units) = world.effects_and_units();
    let mut current = units.get_by_handle(first);
    while let Some(unit) = current {
        if let Some(part) = unit.unit.mComplexUnit.and_then(|id| units.get(id)) {
            for &effect in part.complex.mAreaEffects.items() {
                areas.mark_dirty(effect);
            }
        }
        current = unit.rts.mNext.and_then(|id| units.get(id));
    }
}

/// `EEMovePassengers(unit, container, conversion)`: the container's cargo into the unit (converted to its owner for
/// a conversion).
fn move_passengers<H: UbHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    container: Option<UnitHandle>,
    mut transfer: impl FnMut(&mut H, Option<UnitHandle>, Option<PlayerHandle>, &mut crate::World),
    sim_world: &mut crate::World,
) {
    // Transferring may change the cargo list, so pop one at a time.
    while let Some(cargo) = h.unload_last(container, sim_world) {
        transfer(h, cargo, player, sim_world);
    }
}

/// Resolve a foundation in the same world as the source unit. Farm graphics
/// come from the class table even when no owner has been assigned yet.
pub fn foundation_graphic(
    world: &crate::World,
    owner: Option<crate::ids::PlayerId>,
    class: Option<&crate::world::UnitClass>,
) -> GraphicObjectHandle {
    let kind = class.map_or(0, |c| i64::from(c.fields.mUnitType));
    if kind == UNIT_TYPE_ROBOTIC_FARM {
        return world
            .class(crate::ids::ClassId::new(UNIT_TYPE_SPACE_FALLOW_FARM as u16))
            .map_or(GraphicObjectHandle::NONE, |c| c.links.mModel);
    }
    let upgrade = if kind == UNIT_TYPE_AIRPORT {
        UNIT_TYPE_FOUNDATION_AIRPORT
    } else {
        match class.map_or(0, |c| c.fields.mTileSize) {
            1 => FOUNDATION_1,
            2 => FOUNDATION_2,
            3 | 4 => FOUNDATION_3,
            _ => UNIT_TYPE_FOUNDATION6X6,
        }
    };
    owner
        .and_then(|id| world.player_by_handle(world.player_handle(id)))
        .and_then(|p| world.upgrade(*p.objects.upgrades.get(upgrade as usize)?))
        .map_or(GraphicObjectHandle::NONE, |u| u.links.mModel)
}

/// Model attachment and sound follow the complex link, but use the source
/// unit's class and player even when the linked foundation is another unit.
pub(crate) fn linked_graphic(
    world: &crate::World,
    unit: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
) -> GraphicObjectHandle {
    if unit.unit.mComplexUnit.and_then(|id| world.units().get(id)).is_some_and(|u| u.complex.mIsFoundation) {
        foundation_graphic(world, unit.rts.mPlayer, class)
    } else {
        world
            .upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats))
            .map_or(GraphicObjectHandle::NONE, |u| u.links.mModel)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    pub(crate) use crate::units::eu_more::Game;
    use crate::units::{
        eu_more::{OwnedGame, UnitRecords},
        step::UnitStep,
    };
    use crate::world::game_hooks::GameWorld;

    /// Place an order's foundation and submit any automatic replant before
    /// the caller resolves its network ID and assigns nearby farmers.
    pub(in crate::units) fn place(
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        unit_type: i32,
        [x, y]: [i32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        make_building(
            &mut Game::for_owner(owner),
            player,
            unit_type.into(),
            x.into(),
            y.into(),
            |_, player, class, sim_world| crate::units::host_fwd::pay_class(owner, player, class, sim_world),
            |_, player, paid_site, sim_world| {
                let cursor = crate::units::player_units::PendingCursor::construction(paid_site);
                crate::units::player_roster::pending_units(owner, player, cursor, sim_world);
                crate::units::placement::flush_in(owner, sim_world);
            },
            sim_world,
        )
    }

    /// The grant has to finish before the class copy, including for passengers.
    pub fn convert(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        player_index: i64,
        conversion: bool,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        convert_unit(&mut Game::for_owner(owner), unit, player_index, conversion, sim_world)
    }

    pub(crate) fn priest_destination(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) {
        helicopter_priest_destination(&mut Game::for_owner(owner), unit, out, sim_world);
    }

    pub fn update_tile(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        matrix: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> [i32; 2] {
        use crate::units::step::UnitStep;
        // A snap onto the current tile needs no movement callback. Otherwise
        // resume after the move with fresh class and waypoint links. Keep the
        // utility note alive through all callbacks and drop it outside the borrow.
        let mut pending = None;
        loop {
            let next = owner.update_in(sim_world, |world| {
                let mut step = UnitStep::for_tick(world, unit);
                let (update, movement) = match pending.take() {
                    Some(update) => (update, TileMove::Snapped),
                    None => TileUpdate::prepare(&mut step, matrix),
                };
                if matches!(movement, TileMove::Snapped) {
                    if let Some((class, point)) = TileUpdate::flight_waypoint(step.world, unit) {
                        let height =
                            crate::units::ucn_noted::height_at_in(step.world, class, UnitHandle::opt_u64(unit), point);
                        crate::units::eu_more::record::UnitEdit::Height(height).apply_in(step.world, unit);
                    }
                    let tile = update.tile;
                    update.capture_result(step.world, unit);
                    return Err(tile);
                }
                Ok((update, movement))
            });
            let (update, movement) = match next {
                Ok(next) => next,
                Err(tile) => return tile,
            };
            match movement {
                TileMove::Transform => {
                    let final_pose = crate::units::u12a_small::place_transform(
                        &mut crate::units::cu_body::game::Game::for_owner(owner),
                        UnitHandle::opt_u64(unit),
                        matrix,
                        true,
                        sim_world,
                    );
                    let tile = update.tile;
                    update.record_pose(&final_pose, sim_world);
                    return tile;
                }
                TileMove::Snap(origin) => {
                    let [x, y] = update.tile;
                    crate::units::eu_body::game::finish_move(
                        owner,
                        UnitHandle::opt_u64(unit),
                        origin,
                        (x.into(), y.into()),
                        sim_world,
                    );
                    pending = Some(update);
                }
                TileMove::Snapped => unreachable!("a snapped move has returned"),
            }
        }
    }

    impl ConstructionHost for OwnedGame<'_> {
        fn create(&mut self, request: Creation, sim_world: &mut crate::World) -> Option<UnitHandle> {
            UnitHandle::from_u64(crate::units::uck_dispatch::game::create_unit(
                self.owner,
                request.class,
                0,
                request.tile,
                request.player,
                request.foundation,
                sim_world,
            ) as u64)
        }

        fn begin_conversion(
            &mut self,
            unit: Option<UnitHandle>,
            player_index: i64,
            conversion: bool,
            sim_world: &mut crate::World,
        ) -> Conversion {
            let (plan, shuffle) = self.read_site(
                |world| {
                    let plan = ConversionPlan::read(world, unit, player_index);
                    let shuffle = plan.needs_draw().then(|| world.gameplay_shuffle());
                    (plan, shuffle)
                },
                sim_world,
            );
            plan.begin(player_index, conversion, sim_world, |upgrades, sim_world| {
                shuffle.is_none_or(|order| order.apply(self.owner, upgrades, sim_world))
            })
        }
        fn grant_adaptation(&mut self, grant: AdaptationGrant, kind: Acquisition, sim_world: &mut crate::World) {
            let mut resumed = None;
            while let Some((acquired, ready)) =
                self.edit_site(|world| grant.advance(world, kind, resumed.take()), sim_world)
            {
                // Even a missing level counts as purchased once charged.
                let purchased = ready.is_some();
                if let Some(ready) = ready {
                    ready.apply_effects(self.owner, sim_world);
                }
                resumed = Some((acquired, purchased));
            }
        }

        fn copy_from(&mut self, unit: Option<UnitHandle>, source: Option<UnitHandle>, sim_world: &mut crate::World) {
            let owner = self.owner;
            crate::units::unit_calls::game::copy_from(
                owner,
                UnitHandle::opt_u64(unit),
                UnitHandle::opt_u64(source),
                |other, owners, sim_world| {
                    let conversion = owners.conversion;
                    // Only the command scope is shared with nested conversions.
                    let mut child = Game::for_owner(owner);
                    move_passengers(
                        &mut child,
                        owners.player,
                        UnitHandle::from_u64(other),
                        |h, mut cargo, player, sim_world| {
                            if conversion {
                                let id = i64::from(h.read_site(|r| r.player_id(player), sim_world));
                                cargo = convert_unit(h, cargo, id, true, sim_world);
                            }
                            board(owner, unit, cargo, conversion, sim_world);
                        },
                        sim_world,
                    );
                },
                sim_world,
            );
        }

        fn rebuild(&mut self, complex: Option<UnitHandle>, sim_world: &mut crate::World) {
            use crate::units::cu_body::game::{clear_built, complete_building};
            clear_built(self.owner, complex, sim_world);
            complete_building(self.owner, complex, false, true, sim_world);
        }

        fn replace_children(
            &mut self,
            unit: Option<UnitHandle>,
            new: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            use crate::units::kinds::{class_kinds_of, EE_CLASS_KIND_GATE};
            let class = self.read_site(|r| r.unit_class(unit), sim_world);
            if class_kinds_of(class.category as u32) & EE_CLASS_KIND_GATE != 0 {
                let gate = crate::units::unit_queries::UnitQueries { unit, class: class.handle };
                crate::units::ucb_gate::game::on_replaced(
                    self.owner,
                    gate,
                    UnitHandle::opt_u64(new),
                    |request, sim_world| UnitHandle::opt_u64(replace(self, request, false, sim_world)),
                    sim_world,
                );
            }
        }
    }

    fn board(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        conversion: bool,
        sim_world: &mut crate::World,
    ) {
        crate::units::cu_cargo::load_cargo(
            &mut crate::units::cu_body::game::Game::for_owner(owner),
            unit,
            cargo,
            false,
            conversion,
            sim_world,
        );
    }

    impl UbHost for OwnedGame<'_> {
        type Site = crate::World;
        fn edit_site<R>(&mut self, edit: impl FnOnce(&mut Self::Site) -> R, sim_world: &mut crate::World) -> R {
            self.records(edit, sim_world)
        }
        fn read_site<R>(&self, read: impl FnOnce(&Self::Site) -> R, sim_world: &crate::World) -> R {
            crate::units::uu_cases::read_records_in(self.owner, |view| read(view.0), sim_world)
        }

        fn utility_result(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> UtilityResult {
            self.read_site(
                |w| {
                    let record = crate::units::rec::unit_in(w, unit);
                    UtilityResult {
                        id: record.map_or(-2, |u| i64::from(u.rts.mUnitID)),
                        kind: record
                            .and_then(|u| w.class(u.unit.mUnitClass?))
                            .map_or(-2, |c| i64::from(c.fields.mUnitType)),
                        hp: record.map_or(0, |u| u.unit.mHitPoints),
                    }
                },
                sim_world,
            )
        }

        fn refresh_health(&mut self, refresh: crate::world::ui_posts::IconRefresh, sim_world: &mut crate::World) {
            refresh.deliver(sim_world);
        }
        fn deselect(&mut self, source: Placement, sim_world: &mut crate::World) {
            let Some(player) = source.player else { return };
            crate::units::selection::deselect_unit(
                &mut crate::units::group_host::GameGroups::for_owner(self.owner),
                player,
                source.complex,
                sim_world,
            );
        }

        fn update_group(
            &mut self,
            group: crate::ids::GroupId,
            unit: Option<UnitHandle>,
            replacement: Option<Option<UnitHandle>>,
            sim_world: &mut crate::World,
        ) {
            use crate::units::{group_host::GameGroups, group_obj};
            let mut groups = GameGroups::for_owner(self.owner);
            let Some(unit) = replacement.unwrap_or(unit) else { return };
            match replacement {
                Some(_) => group_obj::add(&mut groups, group, unit, sim_world),
                None => group_obj::remove_unit(&mut groups, group, unit, sim_world),
            }
        }

        fn class_media(
            &mut self,
            player: Option<PlayerHandle>,
            unit_type: i32,
            request: MediaRequest,
            sim_world: &mut crate::World,
        ) {
            crate::units::host_fwd::player_class_media(
                self.owner,
                PlayerHandle::opt_u64(player),
                unit_type,
                request,
                sim_world,
            );
        }

        fn swap_queues(
            &mut self,
            unit: Option<UnitHandle>,
            new: Option<UnitHandle>,
            building: Option<Option<UnitClassHandle>>,
            sim_world: &mut crate::World,
        ) -> (Option<UnitHandle>, bool) {
            use crate::units::cu_body;
            use std::ops::ControlFlow::{Break, Continue};
            let mut building = building;
            loop {
                let pending = self.records(
                    |world| {
                        if let Some(class) = building.take() {
                            let state = UnitStep::for_tick(world, new).conversion_state(unit, class);
                            if state.is_some() || world.has_outputs() {
                                return Continue(state);
                            }
                        }
                        let old = Placement::read(world, unit).complex;
                        let first_part = Placement::read(world, old).previous.is_none();
                        let pair = crate::world::outputs::UnitSwap {
                            old: world.units().id_of_handle(old).expect("original unit"),
                            new: world.units().id_of_handle(new).expect("replacement unit"),
                        };
                        assert!(world.queue_unit_swap(pair));
                        Break((old, first_part))
                    },
                    sim_world,
                );
                let state = match pending {
                    Break(result) => return result,
                    Continue(Some(state)) => state,
                    Continue(None) => continue,
                };
                let mut host = cu_body::game::Game::for_owner(self.owner);
                match state {
                    WallState::Animation(index) => {
                        cu_body::set_animation(&mut host, new, i64::from(index), -1, false, sim_world)
                    }
                    WallState::GateCommand(action) => {
                        cu_body::start_action(&mut host, new, i64::from(action), sim_world)
                    }
                }
            }
        }

        fn reset_production(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
            use crate::units::{cu_body, cu_small, cu_world, tech_cases::ResearchChange};
            let mut host = cu_body::game::Game::for_owner(self.owner);
            cu_small::clear_all_goal_queues(&mut host, unit, sim_world);
            cu_world::clear_production(&mut host, unit, sim_world);
            ResearchChange::finish_production(self.owner, UnitHandle::opt_u64(unit), sim_world)
        }

        fn drop_unsuited_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::goals::drop_unsuited_goals(
                UnitHandle::opt_u64(unit),
                0,
                &mut crate::units::goals::ScopedGoals(self.owner),
                sim_world,
            );
        }
        fn remove(&mut self, unit: Option<UnitHandle>, reason: Removal, sim_world: &mut crate::World) {
            crate::units::unit_calls::game::kill_for(
                self.owner,
                UnitHandle::opt_u64(unit),
                false,
                reason == Removal::Replaced,
                reason == Removal::Converted,
                sim_world,
            );
        }

        fn energy_wall(&mut self, unit: Option<UnitHandle>, gate: bool, sim_world: &mut crate::World) {
            crate::units::uu_cases::UnitGraphic::EnergyWall { gate }.create(self.owner, unit, sim_world);
        }

        fn add_unseen(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            use crate::units::dm_body;
            dm_body::add_for_unseen_unit(
                &mut dm_body::game::Game::for_owner(self.owner),
                UnitHandle::opt_u64(unit),
                sim_world,
            );
        }

        fn start_action(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World) {
            crate::units::uai_fwd_view::start_action(self.owner, UnitHandle::opt_u64(unit), action, sim_world);
        }
        fn action_changed(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::uck_kinds::game::action_for_owner(self.owner, class, UnitHandle::opt_u64(unit), sim_world)
        }
        fn restart_action(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World) {
            self.start_action(unit, action, sim_world);
            // Starting the action may change the unit's class. Resolve the
            // class and its notification dispatch from one fresh snapshot.
            crate::units::uck_kinds::game::current_action(self.owner, UnitHandle::opt_u64(unit), false, sim_world);
        }
        fn assign_farm(
            &mut self,
            worker: Option<UnitHandle>,
            farm: Option<UnitHandle>,
            repair_owner: Option<Option<PlayerHandle>>,
            sim_world: &mut crate::World,
        ) {
            use crate::units::{goal_calls, goals};
            let goal = if let Some(player) = repair_owner {
                goal_calls::build_in(
                    self.owner,
                    false,
                    PlayerHandle::opt_u64(player),
                    UnitHandle::opt_u64(farm),
                    sim_world,
                )
            } else {
                goal_calls::gather_in(self.owner, false, UnitHandle::opt_u64(farm), 0, sim_world)
            };
            goals::unit_set_goal_in(
                self.owner,
                worker,
                goals::QueueEntry { index: 0, goal: Some(goal) },
                false,
                sim_world,
            );
        }
        fn replace_goal_target(
            &mut self,
            goal: Option<GoalId>,
            [old, new]: [Option<UnitHandle>; 2],
            sim_world: &mut crate::World,
        ) {
            crate::units::goal_calls::goal_call3_in(
                self.owner,
                crate::units::rust_goal::GoalAction::ReplaceUnit,
                goal,
                (UnitHandle::opt_u64(old), UnitHandle::opt_u64(new)),
                [0, 0, 0],
                sim_world,
            );
        }
        fn reset_path(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            use crate::units::cu_world::PendingLink;
            let mut resume = None;
            while let Some((link, last)) =
                self.records(|world| PendingLink::reset_attack_path(world, unit, resume.take()), sim_world)
            {
                last.finish(self.owner, sim_world);
                resume = Some(link);
            }
        }
        fn ignore_target(
            &mut self,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::cu_small::ignore_target(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                target,
                sim_world,
            );
        }
        type Nearby =
            (crate::units::uu_search::game::ScreenedSearch, crate::units::uu_search::TargetScreen, Option<GoalId>);

        fn prepare_nearby(
            world: &Self::Site,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            site: TargetSite,
        ) -> Self::Nearby {
            use crate::units::uu_search::{game::ScreenedSearch, TargetScreen};
            let (target, [x, y], radius, goal) = site.search(world, unit, target);
            let search = ScreenedSearch::around(world, (x, y), i32::from(radius));
            (search, TargetScreen::NearOld { target, range: 25.0 }, goal)
        }
        fn search_near_old(
            &mut self,
            unit: Option<UnitHandle>,
            (search, screen, goal): Self::Nearby,
            sim_world: &mut crate::World,
        ) {
            search.run(self.owner, screen, goal, unit, true, sim_world);
        }
        fn ignores_part(
            &mut self,
            unit: Option<UnitHandle>,
            part: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> bool {
            use crate::units::{cu_body, cu_small};
            cu_small::is_target_ignored(&mut cu_body::game::Game::for_owner(self.owner), unit, part, false, sim_world)
        }
        fn production_classes(
            &self,
            player: Option<PlayerHandle>,
            class: Option<UnitClassHandle>,
            sim_world: &crate::World,
        ) -> (i32, Vec<u32>) {
            use crate::units::player::PlayerQuery;
            self.read_site(|w| Producers(class).query_in(w, player), sim_world)
        }

        fn append_units(
            &mut self,
            player: Option<PlayerHandle>,
            unit_type: u32,
            units: &mut Vec<u64>,
            sim_world: &crate::World,
        ) -> bool {
            crate::units::uu_ffi::units_of_player(
                self.owner,
                unit_type as i32,
                crate::units::uu_ffi::PlayerSource::Handle(player),
                units,
                sim_world,
            ) > 0
        }

        fn replace_research(&mut self, unit: Option<UnitHandle>, [old, new]: [i32; 2], sim_world: &mut crate::World) {
            use crate::units::rec::UnitKey;
            if let Some(complex) = self.read_site(
                |w| {
                    UnitKey::ComplexOf(UnitHandle::opt_u64(unit))
                        .resolve(w)
                        .and_then(|(_, u)| (u.unit.mHitPoints > 0).then(|| u.as_handle()))
                },
                sim_world,
            ) {
                crate::units::cu_cargo::replace_research(
                    &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                    UnitHandle::from_u64(complex),
                    i64::from(old),
                    i64::from(new),
                    sim_world,
                );
            }
        }

        fn unload_last(
            &mut self,
            container: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> Option<Option<UnitHandle>> {
            let count = self.read_site(
                |w| crate::units::rec::unit_in(w, container).map(|u| u.complex.mCargo.len() as u32),
                sim_world,
            )?;
            unload_last(self.owner, container, count, sim_world)
        }

        fn damage_pair(&self, transfer: DamageTransfer, sim_world: &crate::World) -> Option<DamageEffect> {
            let (source, target, effects) = self.read_site(
                |world| {
                    let class = |key| {
                        world
                            .units()
                            .get_by_handle(key)
                            .and_then(|u| u.unit.mUnitClass)
                            .and_then(|id| world.class(id))
                            .map(ClassSummary::read)
                            .unwrap_or_default()
                    };
                    let (source, target) = transfer.sources(class, |key| Health::read(world, key).built)?;
                    Some((source, target, world.shared.graphic_effects.clone()))
                },
                sim_world,
            )?;
            let threshold = effects.active_fields(source.raw() as u64).map_or(0., |f| f.mParam2);
            Some(DamageEffect { graphic: target, threshold })
        }
        fn create_damage_effect(
            &mut self,
            unit: Option<UnitHandle>,
            effect: GraphicEffectHandle,
            sim_world: &mut crate::World,
        ) {
            crate::units::host_fwd::emit_unit_effect(
                self.owner,
                UnitHandle::opt_u64(unit),
                effect.raw() as u64,
                false,
                sim_world,
            );
        }
    }

    #[derive(Clone, Copy)]
    pub(in crate::units) enum Search {
        Near([i32; 2], f32),
        Nearby,
        Explore,
    }

    impl Search {
        pub(in crate::units) fn prepare(
            self,
            step: crate::units::step::UnitStep<'_>,
        ) -> Option<crate::units::uu_search::game::PreparedSearch> {
            let world = step.world;
            let (tile, scale) = match self {
                Self::Explore if world.units().len() <= 1 => return None,
                Self::Explore | Self::Nearby => (None, 1.),
                Self::Near(tile, scale) => (Some(tile), scale),
            };
            let key = step.key?;
            let u = world.units().get(key)?;
            let class = u.unit.mUnitClass.and_then(|id| world.class(id));
            let profile = TargetProfile::read(world, u, class);
            let plan = profile.search_in(world, tile, scale)?;
            let u = world.units().get(key)?;
            let class = u.unit.mUnitClass.and_then(|id| world.class(id));
            Some(crate::units::uu_search::game::PreparedSearch::read(world, u, class, plan))
        }
    }

    /// Resolve the launch point, continent and destination in gameplay order. The
    /// location goal may re-enter the simulation before we sample flight parameters.
    pub(crate) fn can_ballistic_hit(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        use crate::units::{uu_fill, uu_line};
        let mut line = uu_line::game::Game::for_owner(owner);
        let (_, tag) = uu_fill::approach_attach_point(&mut line, unit, sim_world);
        ballistic_from(&mut line, unit, target, tag, sim_world)
    }

    pub(crate) fn ballistic_from(
        line: &mut crate::units::eu_more::OwnedGame<'_>,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        tag: [f32; 3],
        sim_world: &mut crate::World,
    ) -> bool {
        use crate::units::{cu_body, cu_world, rec, uu_fill, uu_line};
        let owner = line.owner;
        if cu_world::is_on_other_continent_than(&mut cu_body::game::Game::for_owner(owner), unit, target, sim_world) {
            return false;
        }
        use uu_line::LfHost;
        let (_, drop, (arc, capture)) = crate::combat::cg_context::with_stored_query_for(owner, unit, None, |h| {
            crate::combat::leaves::DropPlan::aim(
                h,
                unit,
                target,
                |world| {
                    let stats =
                        rec::unit_in(world, unit).map_or(0, |u| crate::ids::StatsHandle::opt_u64(u.unit.mStats));
                    (uu_fill::ArcParameters::read(world, unit, stats), line.active_capture(world))
                },
                sim_world,
            )
        });
        // The live pitch recorder writes bytes only. No gameplay callback
        // intervenes between sampling the arc and using its wall flags.
        uu_fill::resolve_ballistic(line, arc.input(tag, drop), capture).0
            && (arc.clears_walls || !uu_line::line_blocked_for(owner, unit, target, sim_world))
    }

    pub(crate) fn can_priest_convert(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        use crate::units::{rec, ucp_people};
        target.is_some()
            && rec::with_unit_and_class_in(
                owner,
                unit,
                |_, _, class| class.is_some_and(|c| c.fields.is_priest()),
                sim_world,
            )
            .unwrap_or(false)
            && ucp_people::game::conversion(owner, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target), sim_world).0
    }

    /// Pack or unpack a building. Its child replacements must use the same
    /// command stream as the parent.
    pub fn replace_for_owner(
        owner: &dyn crate::world::game_hooks::GameWorld,
        request: Replacement,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        replace(&mut Game::for_owner(owner), request, true, sim_world)
    }

    fn unload_last(
        owner: &dyn GameWorld,
        container: Option<UnitHandle>,
        count: u32,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        const OFF_MAP: [[f32; 4]; 4] =
            [[1.0, 0.0, 0.0, -10000.0], [0.0, 1.0, 0.0, -10000.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let index = count.checked_sub(1)?;
        Some(crate::units::cu_body::game::unload_cargo_at_matrix(
            owner,
            container,
            i64::from(index),
            &OFF_MAP,
            sim_world,
        ))
    }

    pub(crate) fn transfer_passengers(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        container: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        move_passengers(
            &mut Game::for_owner(owner),
            None,
            container,
            |_, cargo, _, sim_world| board(owner, unit, cargo, false, sim_world),
            sim_world,
        );
    }
}

#[cfg(test)]
#[path = "uu_body_tests.rs"]
mod tests;
