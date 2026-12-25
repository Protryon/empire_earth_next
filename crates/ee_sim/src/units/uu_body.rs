//! Unit conversion, replacement, movement, combat searches and production.
//! Queries return owned values so changes to units and scripted callbacks
//! can run without retaining an arena borrow.

mod conversion;
mod health;
mod site;

use crate::ids::TechnologyId;
use crate::ids::{
    CivPower, CivUpgrade, ClassId, GoalId, GraphicObjectHandle, PlayerHandle, PlayerId, UnitClassHandle, UnitHandle,
};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::uu_note::{Note, OpenNote};
use crate::world::graphic_effects::GraphicEffectId;
use crate::world::outputs::Acquired;
use ee_data::known;
use ee_data::unit_roles::{Role, Roles};

#[cfg(test)]
use conversion::damage_effect;
#[cfg(not(test))]
pub(crate) use conversion::keeps_conversion_class;
use conversion::{ceil, replace, ConversionPlan};
pub use conversion::{
    convert_unit, make_unit_copy, replace_unit, Conversion, DamageEffect, DamageTransfer, Replacement, SavedMember,
};
#[cfg(test)]
use conversion::{record_conversion, transfer_groups};
pub use health::initialize_hit_points;
pub(crate) use health::HealthUpgrade;
#[cfg(test)]
use health::HealthWalk;
pub(super) use health::{raise_max_hp, WonderHealth};
pub use site::{SiteData, SiteEdit};

/// `kTechNone` (PlayEffect's none)
/// the anti-air ammunition (`ammo_type` 0x3c): its searches walk the unit list
const AMMO_ANTI_AIR: i64 = 0x3c;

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

#[derive(Debug, PartialEq)]
pub(super) enum WallState {
    GateCommand(EEUnitActionID),
    Animation(i32),
}

/// Read the old unit's state only after its successor has been initialized.
pub(super) fn wall_state(
    w: &crate::World,
    u: &crate::world::Unit,
    class: &crate::world::UnitClass,
) -> Option<WallState> {
    let old = u.unit.complex_unit.and_then(|id| w.units().get(id));
    if class.fields.category == EEUnitCategory::kUnitCategoryGate {
        let command = old.and_then(|u| u.complex.command);
        let action = crate::units::script::action_kind_in(&w.scripts, command);
        Some(WallState::GateCommand(action.unwrap_or_default()))
    } else if class.fields.is_wall {
        Some(WallState::Animation(old.map_or(0, |u| u.complex.animation as i32)))
    } else {
        None
    }
}

impl super::step::UnitStep<'_> {
    /// Clear the converted building's queue before examining the original
    /// wall. Animation and action callbacks run after releasing this world.
    fn conversion_state(self, old: Option<UnitHandle>, class: Option<UnitClassHandle>) -> Option<WallState> {
        if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
            unit.complex.build_queue.clear();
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
    powers: Vec<CivPower>,
    upgrades: Vec<CivUpgrade>,
    points: u32,
}
impl Purchases {
    fn copy_from(world: &crate::World, civ: &crate::units::player_civ::EeGameCivFields) -> Self {
        use crate::tech::civ::level_powers;
        let upgrades = civ.purchased_upgrades.as_slice().to_vec();
        let powers = upgrades.iter().flat_map(|upgrade| level_powers(&world.data.rules, upgrade.level())).collect();
        Self { upgrades, powers, points: civ.available_points }
    }

    fn has(&self, power: CivPower) -> bool {
        self.powers.contains(&power)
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
            .and_then(|u| world.class(u.unit.unit_class?))
            .map(ClassSummary::read)
            .unwrap_or_default();
        (player, purchases, class)
    }
}

/// Copy the producing classes in tree order before any queue callbacks.
struct Producers(Option<UnitClassHandle>);
impl crate::units::player::PlayerQuery for Producers {
    /// The class's technology and the classes that research it; `None` when nothing makes the class.
    type Output = Option<(TechnologyId, Vec<ClassId>)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        // Without a class, the first epoch's.
        let technology = match world.unit_classes().by_handle(self.0) {
            Some(class) => world.technology_of(world.player_by_handle(player), class)?,
            None => TechnologyId::default(),
        };
        let classes = crate::tech::nodes::PlayerTechnology(technology)
            .read(world, player)
            .and_then(|node| world.tech().node_data(node))
            .map(|d| d.unit_classes().to_vec())
            .unwrap_or_default();
        Some((technology, classes))
    }
}

/// A power takes priority over a shuffled ordinary upgrade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Acquisition {
    Power { power: CivPower, category: u32 },
    Upgrade(CivUpgrade),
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
                (CivUpgrade::new(category, civ::power_level(rules, power)), Acquired::Power(power))
            }
            Acquisition::Upgrade(upgrade) => {
                let (category, level) = (upgrade.category(), upgrade.level());
                let name = world.tech().civ_tables().upgrade_info(category, level).map_or(Acquired::Unknown, |info| {
                    Acquired::Upgrade {
                        value: info.level.value,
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
        let viewer = crate::world::WorldView::from_world(world).and_then(|v| v.current_player()).map(|p| p.key());
        let step = crate::units::step::UnitStep::for_tick(world, self.source);
        if let Some((colour, name)) = self.sender(&step, viewer) {
            step.world.announce_adaptation(colour, name, acquired);
        }
        None
    }

    fn restore(&self, world: &mut crate::World, purchased: bool) {
        if let Some(recipient) = world.player_by_handle_mut(self.player) {
            if purchased {
                recipient.civilization.unchanged = false;
            }
            recipient.civilization.available_points = self.points;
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
        let owner = step.world.units().get(step.key?)?.rts.player?;
        let player = step.world.player_by_handle(step.world.player_key(owner))?;
        let c = player.objects.color;
        Some(([c.red, c.green, c.blue], player.names.name.bytes_vec()))
    }
}

/// Construction and ownership changes may submit local input or grant an
/// upgrade. Hosts for queries and same-player transfers lack that capability.
pub trait ConstructionHost: UbHost {
    fn create(&mut self, request: Creation, sim_world: &mut crate::World) -> Option<UnitHandle>;
    fn begin_conversion(
        &mut self,
        unit: Option<UnitHandle>,
        player_index: PlayerId,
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
        let stats = w.upgrade(u.unit.stats);
        let player = crate::units::rec::player_key_in(w, u.rts.player);
        Self {
            tile: u.rts.tile_or_far(),
            player_id: w.player_by_handle(player).map_or(0, |p| p.raw_id()),
            range: stats.map_or(0., |s| s.fields.range),
            // Unlike the subsequent search walk, a missing upgrade gives no sight bonus here.
            sight: stats.map_or(0., |s| s.fields.line_of_sight + u.complex.sight),
            attacks: stats.is_some_and(|s| s.fields.attack != 0.)
                || class.is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryBuildingPriest),
            anti_air: class.is_some_and(|c| i64::from(c.fields.ammo_type) == AMMO_ANTI_AIR),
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
    pub(super) kind: ClassId,
    category: Option<EEUnitCategory>,
    /// its own (`World::technology_of` has a player's)
    #[cfg(test)]
    pub(super) technology: Option<TechnologyId>,
    pub(super) wall: bool,
    tower: bool,
    damage_effect: Option<GraphicEffectId>,
    set_roles: Option<Roles>,
}

impl ClassSummary {
    pub(super) fn has_role(&self, role: Role) -> bool {
        role.is_of(self.set_roles, self.kind, Some(self.category.unwrap_or_default()))
    }

    pub(super) fn read(class: &crate::world::UnitClass) -> Self {
        let f = &class.fields;
        Self {
            handle: Some(class.as_handle()),
            kind: f.unit_type,
            category: Some(f.category),
            #[cfg(test)]
            technology: f.technology,
            wall: f.is_wall,
            tower: f.is_tower,
            damage_effect: class.links.damage_effect,
            set_roles: f.set_roles,
        }
    }

    pub(crate) fn in_world(w: &crate::World, key: impl Into<crate::units::rec::ClassRef>) -> Self {
        key.into().resolve(w).map(Self::read).unwrap_or_default()
    }

    fn land_building(self) -> bool {
        self.handle.is_some() && self.category.is_some_and(crate::units::cls_dispatch::is_land_building)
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
        if units.key_of_opt(unit.complex.previous_part).is_none() && units.key_of_opt(unit.complex.next_part).is_none()
        {
            return Self::Single(unit.rts.tile_or_far());
        }
        let head = crate::units::cu_inline::outermost_carrier(units, unit);
        Self::Linked(head.complex.next_part.and_then(|id| units.key_of(id)))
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
                let class = world.class(units.get_by_handle(target)?.unit.unit_class?)?;
                if class.fields.category != EEUnitCategory::kUnitCategoryGate {
                    return None;
                }
                Some(
                    units
                        .get_by_handle(link)
                        .map(|u| super::uu_cases::gate_candidates(world, u, unit))
                        .unwrap_or_default(),
                )
            },
            |selected| units.get_by_handle(selected).map_or([0; 2], |u| u.rts.tile_or_far()),
        );
        let goal = units.get_by_handle(unit).and_then(|u| u.complex.active_goal);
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
            tile: u.rts.tile_or_far(),
            placed: u.rts.tile_node.is_some(),
            foundation: u.rts.object_kind.is_complex() && u.complex.is_foundation,
            next: u.complex.next_part.and_then(|id| w.units().key_of(id)),
            previous: u.complex.previous_part.and_then(|id| w.units().key_of(id)),
            complex: u.unit.complex_unit.and_then(|id| w.units().key_of(id)),
            player: crate::units::rec::player_key_in(w, u.rts.player),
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
            current: unit.unit.hit_points,
            maximum: w.upgrade(unit.unit.stats).map_or(0, |stats| stats.fields.max_hit_points),
            built: unit
                .unit
                .complex_unit
                .and_then(|id| w.units().get(id))
                .is_some_and(|complex| complex.complex.is_built),
        }
    }
    pub(super) fn fraction(self) -> f32 {
        self.current as f32 / self.maximum as f32
    }
}

/// Replacement records keep the original owner number for the utility trace.
/// Only a numbered seat can take part in a world lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnOwner {
    Player(PlayerId),
    Unresolved(u32),
}

impl From<PlayerId> for SpawnOwner {
    fn from(player: PlayerId) -> Self {
        Self::Player(player)
    }
}

impl SpawnOwner {
    pub fn from_record(number: u32) -> Self {
        PlayerId::from_index(number as usize).map_or(Self::Unresolved(number), Self::Player)
    }

    pub fn number(self) -> u32 {
        match self {
            Self::Player(id) => id.raw().into(),
            Self::Unresolved(number) => number,
        }
    }

    pub fn slot(self) -> Option<PlayerId> {
        match self {
            Self::Player(id) => Some(id),
            Self::Unresolved(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Creation {
    class: Option<UnitClassHandle>,
    tile: [i32; 2],
    player: SpawnOwner,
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
    /// the unit type's number, -2 without a class
    kind: i64,
    hp: i32,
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

    fn start_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World);
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn restart_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World);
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
    ) -> Option<(TechnologyId, Vec<ClassId>)>;
    fn append_units(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        units: &mut Vec<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool;
    fn replace_research(
        &mut self,
        unit: Option<UnitHandle>,
        old: TechnologyId,
        new: Option<TechnologyId>,
        sim_world: &mut crate::World,
    );
    fn unload_last(
        &mut self,
        container: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>>;
    fn damage_pair(&self, transfer: DamageTransfer, sim_world: &crate::World) -> Option<DamageEffect>;
    fn create_damage_effect(&mut self, unit: Option<UnitHandle>, effect: GraphicEffectId, sim_world: &mut crate::World);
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
    Ready(bool),
}

/// Initialize the site and airport parts together, resuming from the last
/// part after each notification. A callback may replace the next link.
fn initialize_site(
    h: &mut (impl ConstructionHost + ?Sized),
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    airport: bool,
    sim_world: &mut crate::World,
) -> bool {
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
                FoundationEvent::Ready(site.unit_class(unit).has_role(Role::Farm))
            },
            sim_world,
        );
        match event {
            FoundationEvent::Refresh(post) => h.refresh_health(post, sim_world),
            FoundationEvent::AddUnseen => h.add_unseen(unit, sim_world),
            FoundationEvent::Ready(farm) => return farm,
        }
    }
}

/// `EEMakeBuilding(player, type, x, y)`: a paid building site (one hit point) of the type for the player at the
/// tile; the new `EEUnit*`.
#[allow(clippy::too_many_arguments)]
pub fn make_building<H: ConstructionHost + ?Sized>(
    h: &mut H,
    player: PlayerHandle,
    unit_type: ClassId,
    x: i64,
    y: i64,
    pay: impl FnOnce(&mut H, PlayerHandle, Option<UnitClassHandle>, &mut crate::World),
    place_pending: impl FnOnce(&mut H, PlayerHandle, Option<UnitHandle>, &mut crate::World),
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let request = h.read_site(
        |r| Creation {
            class: r.class_at(unit_type).handle,
            tile: [x as i32, y as i32],
            player: SpawnOwner::Player(r.player_id(Some(player))),
            foundation: true,
        },
        sim_world,
    );
    let class = request.class;
    let unit = h.create(request, sim_world);
    let farm = initialize_site(h, unit, Some(player), unit_type == known::unit::B_AIRPORT, sim_world);
    let paid_site = (!farm).then(|| {
        pay(h, player, class, sim_world);
        unit
    });
    place_pending(h, player, paid_site.flatten(), sim_world);
    h.edit_site(
        |r| {
            if matches!(r.unit_class(unit).kind, known::unit::B_GRANARY_IMPROVED | known::unit::B_GRANARY) {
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
    new_technology: Option<TechnologyId>,
    sim_world: &mut crate::World,
) {
    let Some((id, producers)) = h.production_classes(player, class, sim_world) else { return };
    // Each successful search visits the entire accumulated list. Keep it
    // local so nested production callbacks cannot clobber this walk.
    let mut units = Vec::new();
    for unit_type in producers {
        if h.append_units(player, unit_type, &mut units, sim_world) {
            for &unit in &units {
                h.replace_research(Some(unit), id, new_technology, sim_world);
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
        if repair_owner.is_none() {
            EEUnitActionID::kActionMoveToResource
        } else {
            EEUnitActionID::kActionMoveToRepairSite
        },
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
    h.restart_action(unit, EEUnitActionID::kActionCheckRange, sim_world);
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
        let origin = super::eu_body::begin_move(world, unit, Some((x.into(), y.into())), true);
        (Self { note, tile: [x, y] }, origin.map_or(TileMove::Snapped, TileMove::Snap))
    }

    /// A move can change the unit's class and replace the waypoint list.
    fn flight_waypoint(world: &crate::World, unit: Option<UnitHandle>) -> Option<(Option<UnitClassHandle>, [f32; 3])> {
        let u = super::rec::unit_in(world, unit)?;
        let c = world.class(u.unit.unit_class?)?;
        if !c.fields.domains.has(Domains::AIR) {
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
        let complex = w.units().get(u.unit.complex_unit?)?;
        if script::command_kind(w, complex.complex.command) != EEUnitActionID::kActionWaitForOpenPosition {
            return None;
        }
        let goal = complex.complex.goal_state?;
        if goal_obj::goal_kind_at_in(w, goal) != Some(EEUnitGoalKind::kGoalGather) {
            return None;
        }
        Some((complex.key(), gather::resource_of_in(w, goal)))
    }
}

/// `EEGetWaitingGatherer(unit)`: a unit around the given one (searched in a random rotation) whose gather goal
/// waits to work on it.
pub fn waiting_gatherer<H: WaitingWorkers + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    mut units: Vec<UnitHandle>,
    random: f32,
) -> Option<UnitHandle> {
    crate::combat::search::permute(&mut units, ee_base::math::um::lrintf(random));
    units
        .into_iter()
        .find_map(|candidate| {
            let (complex, resource) = h.waiting_resource(Some(candidate))?;
            (resource == unit).then_some(complex)
        })
        .unwrap_or(None)
}

/// Mark the live roster only. No host callbacks run during this walk, so the
/// same arena supplies the next link, complex part and effect table.
pub(crate) fn mark_generated(world: &mut crate::World, player: Option<PlayerHandle>) {
    let Some(owner) = world.player_by_handle(player) else { return };
    let first = owner.objects.first_unit;
    let (areas, units) = world.effects_and_units();
    let mut current = units.get_by_handle(first);
    while let Some(unit) = current {
        if let Some(part) = unit.unit.complex_unit.and_then(|id| units.get(id)) {
            for &effect in part.complex.area_effects.items() {
                areas.mark_dirty(effect);
            }
        }
        current = unit.rts.next.and_then(|id| units.get(id));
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
) -> Option<GraphicObjectHandle> {
    let kind = class.map(|c| c.fields.unit_type).unwrap_or_default();
    if kind == known::unit::B_ROBOTIC_FARM {
        return world.class(known::unit::SPACE_FALLOW_FARM)?.links.model;
    }
    let upgrade = if kind == known::unit::B_AIRPORT {
        known::unit::FOUNDATION_AIRPORT
    } else {
        match class.map_or(0, |c| c.fields.tile_size) {
            1 => known::unit::FOUNDATION_1X1,
            2 => known::unit::FOUNDATION_2X2,
            3 | 4 => known::unit::FOUNDATION_3X3,
            _ => known::unit::FOUNDATION_6X6,
        }
    };
    let player = world.player_by_handle(world.player_key(owner?))?;
    world.upgrade(*player.objects.upgrades.get(upgrade.index())?)?.links.model
}

/// `EEUnit::GetModel`: a complex foundation's is its player's foundation graphic, any other unit's its upgrade's model.
///
/// # Panics
/// When the unit or its upgrade is gone.
pub fn unit_graphic(world: &crate::World, unit: Option<UnitHandle>) -> Option<GraphicObjectHandle> {
    let unit = unit.and_then(|unit| world.units().get_by_handle(unit)).expect("live unit");
    if unit.rts.object_kind.is_complex() && unit.complex.is_foundation {
        return foundation_graphic(world, unit.rts.player, unit.unit.unit_class.and_then(|id| world.class(id)));
    }
    world.upgrade(unit.unit.stats).expect("live class upgrade").links.model
}

/// Model attachment and sound follow the complex link, but use the source
/// unit's class and player even when the linked foundation is another unit.
pub(crate) fn linked_graphic(
    world: &crate::World,
    unit: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
) -> Option<GraphicObjectHandle> {
    if unit.unit.complex_unit.and_then(|id| world.units().get(id)).is_some_and(|u| u.complex.is_foundation) {
        foundation_graphic(world, unit.rts.player, class)
    } else {
        world.upgrade(unit.unit.stats)?.links.model
    }
}

#[cfg(not(test))]
pub mod game;

#[cfg(test)]
#[path = "uu_body_tests.rs"]
mod tests;
