//! Units that change their owner or their class.

use super::*;
use crate::units::player_stats::Statistic;

/// `UMCeil`: the nearest integer, one higher when that is below `value`
pub(super) fn ceil(value: f32) -> i32 {
    let r = ee_base::math::um::lrintf(value);
    if (r as f32) < value {
        r.wrapping_add(1)
    } else {
        r
    }
}

#[derive(Clone, Copy)]
pub struct SavedMember {
    pub(super) player: Option<PlayerHandle>,
    pub(super) unit: Option<UnitHandle>,
}

/// Resolve the original roster once, then scan empty or unrelated slots in
/// the same borrow. A membership change can replace any of the later groups.
pub(super) fn transfer_groups(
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
    player_index: PlayerId,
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
                class = r.class_at(known::unit::B_SETTLEMENT);
            }
            class = transferred_class(r, &purchases, class);
            (r.health(unit).fraction(), r.placement(unit))
        },
        sim_world,
    );
    h.deselect(selection, sim_world);
    transfer_groups(h, unit, None, sim_world);
    let new_unit = make_unit_copy(h, unit, player_index, class.handle, sim_world);
    let (new, building) = h.edit_site(
        |r| {
            let new = r.placement(new_unit).complex;
            if r.unit_class(unit).handle != class.handle && class.kind == known::unit::B_SETTLEMENT {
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
                h.start_action(new, EEUnitActionID::kActionIdle, sim_world);
            }
            Some(class.handle)
        } else {
            let action = if class.has_role(Role::Airplane) {
                EEUnitActionID::kActionCircle
            } else {
                EEUnitActionID::kActionIdle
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
    if !purchases.has(known::civ_power::FLAMING_ARROWS) {
        let plain = match class.kind {
            known::unit::ARCH03_SIMPLE_BOWMAN_FLAMING => Some(known::unit::ARCH03_SIMPLE_BOWMAN),
            known::unit::ARCH05_COMPOSITE_BOW_FLAMING => Some(known::unit::ARCH05_COMPOSITE_BOW),
            known::unit::ARCH06_LONG_BOW_FLAMING => Some(known::unit::ARCH06_LONG_BOW),
            _ => None,
        };
        if let Some(t) = plain {
            class = r.class_at(t);
        }
    }
    if !purchases.has(known::civ_power::CRUSADERS) {
        let plain = match class.kind {
            known::unit::INF04_SHORT_SWORD_CRUSADER => Some(known::unit::INF04_SHORT_SWORD),
            known::unit::INF06_LONGSWORD_CRUSADER => Some(known::unit::INF06_LONGSWORD),
            known::unit::CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER => Some(known::unit::CAV04_BRONZE_SPEAR_CAVALRY),
            known::unit::CAV06_KNIGHT_CRUSADER => Some(known::unit::CAV06_KNIGHT),
            _ => None,
        };
        if let Some(t) = plain {
            class = r.class_at(t);
        }
    }
    if !purchases.has(known::civ_power::EMISSARIES) && class.kind == known::unit::EMISSARY {
        class = r.class_at(known::unit::PRIEST);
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
    if matches!(summary.kind, known::unit::B_SETTLEMENT | known::unit::B_TOWN_CENTER)
        && purchases.has(known::civ_power::ADAPTATION)
    {
        return false;
    }
    transferred_class(world, &purchases, summary).handle == Some(class.as_handle())
}

/// Removal can change ownership. Resolve its final owner and series only
/// after removal, and transfer the death count before crediting the loss.
pub(super) fn record_conversion(r: &mut impl SiteEdit, unit: Option<UnitHandle>, player: Option<PlayerHandle>) {
    r.raise_stat(player, Statistic::Conversions);
    if let Some(series) = r.lower_death_stat(unit) {
        r.raise_stat(player, series);
    }
    let class = r.unit_class(unit);
    if class.kind != known::unit::PATHPOINT {
        let building = matches!(
            class.category,
            Some(
                EEUnitCategory::kUnitCategoryBuilding
                    | EEUnitCategory::kUnitCategoryBuilding19
                    | EEUnitCategory::kUnitCategoryGate
                    | EEUnitCategory::kUnitCategoryMiningBuilding
                    | EEUnitCategory::kUnitCategoryFortress
            )
        );
        r.raise_stat(r.placement(unit).player, if building { Statistic::BuildingsLost } else { Statistic::UnitsLost });
    }
}

/// The replaced unit's damage effect on the new one (EEConvertUnit's `theFraction < param2`; EEReplaceUnit's
/// `param2 > theFraction`: the same test).
pub(super) fn damage_effect<H: UbHost + ?Sized>(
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
    pub(super) graphic: GraphicEffectId,
    pub(super) threshold: f32,
}

/// The old class determines the threshold and the replacement supplies
/// the effect. Check build status only after both graphics are present.
pub struct DamageTransfer {
    pub(super) unit: Option<UnitHandle>,
    pub(super) new: Option<UnitHandle>,
    pub(super) old: Option<UnitHandle>,
}

impl DamageTransfer {
    pub(super) fn sources(
        self,
        class: impl Fn(Option<UnitHandle>) -> ClassSummary,
        built: impl FnOnce(Option<UnitHandle>) -> bool,
    ) -> Option<(GraphicEffectId, GraphicEffectId)> {
        let Self { unit, new, old } = self;
        let source = class(unit).damage_effect?;
        let target = class(new).damage_effect?;
        (old.is_some() && built(old)).then_some((source, target))
    }
}

/// A civilization power takes precedence over all purchased upgrades.
pub(super) enum Adaptation {
    Power { power: CivPower, category: u32 },
    Upgrades(Vec<CivUpgrade>),
}

impl AdaptationSource {
    fn plan(self, recipient: &Purchases) -> Adaptation {
        let missing = (0..self.power_count as i32)
            .map(CivPower::of_row)
            .find(|&power| self.purchases.has(power) && !recipient.has(power));
        match missing {
            Some(power) => Adaptation::Power { power, category: self.category },
            None => Adaptation::Upgrades(self.purchases.upgrades),
        }
    }
}

pub(super) struct ConversionPlan {
    pub(super) input: UtilityInput,
    pub(super) player: Option<PlayerHandle>,
    pub(super) purchases: Purchases,
    pub(super) class: ClassSummary,
    settlement: bool,
    pub(super) adaptation: Option<Adaptation>,
}

pub struct Conversion {
    pub(super) note: OpenNote,
    pub(super) player: Option<PlayerHandle>,
    pub(super) purchases: Purchases,
    pub(super) class: ClassSummary,
    settlement: bool,
    acquisition: Option<Acquisition>,
}

impl ConversionPlan {
    pub(super) fn read(r: &impl SiteData, unit: Option<UnitHandle>, player_index: PlayerId) -> Self {
        let input = r.utility_input(unit);
        let (player, purchases, class) = r.conversion_source(unit, player_index);
        let adapt = matches!(class.kind, known::unit::B_SETTLEMENT | known::unit::B_TOWN_CENTER)
            && purchases.has(known::civ_power::ADAPTATION)
            && r.health(unit).built;
        let adaptation = if adapt { r.adaptation_source(unit).map(|source| source.plan(&purchases)) } else { None };
        Self {
            input,
            player,
            purchases,
            class,
            settlement: adapt && class.kind == known::unit::B_TOWN_CENTER,
            adaptation,
        }
    }

    pub(super) fn needs_draw(&self) -> bool {
        matches!(&self.adaptation,Some(Adaptation::Upgrades(upgrades)) if upgrades.len()>1)
    }

    pub(super) fn begin(
        self,
        player_index: PlayerId,
        conversion: bool,
        world: &mut crate::World,
        shuffle: impl FnOnce(&mut [CivUpgrade], &mut crate::World) -> bool,
    ) -> Conversion {
        let Self { input, player, purchases, class, settlement, adaptation } = self;
        let (note, source_id) = input.begin(UtilityOperation::ConvertUnit, world);
        note.i(source_id).i(player_index.raw().into()).b(conversion);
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
    player: PlayerId,
    class: Option<UnitClassHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let request = h.read_site(
        |r| Creation::copy(r, &Replacement { unit, player: RecordedPlayer::from(player), class }),
        sim_world,
    );
    create_copy(h, unit, request, sim_world)
}

impl Creation {
    pub(super) fn copy(r: &impl SiteData, &Replacement { unit, player, class }: &Replacement) -> Self {
        let class = if class.is_none() { r.unit_class(unit).handle } else { class };
        let source = r.placement(unit);
        Self { class, tile: source.tile, player, foundation: source.foundation }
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
    pub player: RecordedPlayer,
    pub class: Option<UnitClassHandle>,
}

/// `EEReplaceUnit(unit, player, class)` (pack/unpack): a new unit of `class` with the hit point share, the groups and
/// the effects; the new complex unit.
pub fn replace_unit<H: ConstructionHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player: PlayerId,
    class: Option<UnitClassHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    replace(h, Replacement { unit, player: RecordedPlayer::from(player), class }, true, sim_world)
}

pub(super) fn replace<H: ConstructionHost + ?Sized>(
    h: &mut H,
    request: Replacement,
    replace_children: bool,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let Replacement { unit, player, class } = request;
    let (input, kind, request) = h.read_site(
        |r| {
            let input = r.utility_input(unit);
            let kind = if class.is_none() { -2 } else { i64::from(r.class_summary(class).kind.raw()) };
            (input, kind, Creation::copy(r, &request))
        },
        sim_world,
    );
    let (note, source_id) = input.begin(UtilityOperation::ReplaceUnit, sim_world);
    note.i(source_id).i(player.number().into()).i(kind);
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
            if class.kind == known::unit::B_WALL_SPACE
                && !site.foundation
                && r.tech_available(site.player, known::tech::B_WALL_SPACE)
            {
                Some(false)
            } else if class.category == Some(EEUnitCategory::kUnitCategoryGate)
                && site.previous.is_none()
                && site.next.is_some()
                && r.tech_available(site.player, known::tech::B_GATE_SPACE)
                && class.kind != known::unit::B_GATE_PALISADES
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
