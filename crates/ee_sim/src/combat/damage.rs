//! Applies direct and area hits, including target reactions, kill counts and hunting yields.
//! Combat records and effects are produced in the order of the original simulation.
//! Determinism (RUST_PLAN 2.1): the food share is `long x float` rounded by `lrintf` (ApplyHit) or the x86 ceiling
//! (the splash), as the original; the formulas are lib.rs's; no random draw.

#[cfg(not(test))]
use crate::combat::reads::{QueryHost, Stored};
use crate::combat::walks::{AreaRead, AreaScan, EeCombatAreaIn};
#[cfg(not(test))]
use crate::combat::world::EeCombatWorldHost;
use crate::combat::world::WorldHost;
use crate::combat::{ceil, damage, hit_factor, EeCombatDamageIn, DAMAGE_DIRECT, DAMAGE_SPLASH, DAMAGE_TRAMPLE};
use ee_base::math::um::lrintf;

const TYPE_VOLCANO_PROJECTILE: u32 = 0x16f;
const CATEGORY_LAND: u32 = 5;
const CATEGORY_LAND_CITIZEN: u32 = 6;
const RESOURCE_FOOD: u32 = 2;

/// One hit's damage arguments (`ComputeDamage`'s after the units).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatDamageCall {
    /// `DAMAGE_DIRECT`, `DAMAGE_SPLASH` or `DAMAGE_TRAMPLE`
    pub form: i32,
    pub attack: f32,
    /// the attack's ammunition kind (the to-hit table's column) and weapon (the armour's index)
    pub ammo: i32,
    pub weapon: i32,
    /// splash on the own player's units
    pub friendly_factor: f32,
    /// out: the damage when the call answers true
    pub amount: i32,
}

/// Damage inputs and the optional formula records are sampled together.
/// The hit callbacks run after the records have been written.
#[derive(Default)]
pub(super) struct DamageSample {
    input: EeCombatDamageIn,
    factor: Option<super::EeCombatAttackFactorIn>,
    elevation: Option<super::EeCombatElevationIn>,
    before: i32,
    player: u32,
}

impl DamageSample {
    fn read(world: &crate::World, class: u64, pair: [u64; 2], call: &EeCombatDamageCall) -> Self {
        use super::store::{player_of_in, stats_of_in, unit_of_in, EE_COMBAT_STORED_COMPLEX_SELF};
        let [unit, target] = pair;
        let source = unit_of_in(world, unit).unwrap_or_default();
        let victim = unit_of_in(world, target).unwrap_or_default();
        let data = &world.data;
        let rules = &data.rules.combat;
        let target_id = player_of_in(world, victim.player).map_or(0, |p| p.id);
        let enemy = player_of_in(world, source.player)
            .is_some_and(|p| p.enemies.get(target_id as usize).is_some_and(|&v| v != 0));
        let armor = stats_of_in(world, victim.stats)
            .and_then(|s| s.armor.get(call.weapon as usize).copied())
            .map_or(0., f32::from_bits);
        let mut input = EeCombatDamageIn {
            form: call.form,
            attack: call.attack,
            armor,
            elevation: 1.,
            same_player: i32::from(source.player == victim.player),
            allied: i32::from(!enemy),
            herd: i32::from(source.herd != 0),
            friendly_factor: call.friendly_factor,
            minimum_damage: rules.minimum_damage,
            fanatic_factor: data.rule_float(&rules.fanatic_factor),
            elevation_step: rules.elevation_step,
            ally_factor: rules.ally_factor,
            herd_ally_factor: rules.herd_ally_factor,
            trample_damage: rules.trample_damage,
            trample_threshold: rules.trample_threshold,
            ..Default::default()
        };
        let mut factor = None;
        if call.form != DAMAGE_DIRECT || call.attack > 0. {
            let mut column = 0;
            if let Some((input, weapon)) = world
                .units()
                .get_by_handle(target)
                .and_then(|row| super::captured::attack_factor_in(world, unit, row, Some(call.ammo)))
            {
                factor = Some(input);
                column = weapon;
            }
            input.attack_factor = factor.as_ref().map_or(0., super::attack_factor);
            input.weapon_factor = data.hit_factors[column as usize][call.weapon as usize];
        }
        let mut elevation = None;
        if call.form != DAMAGE_TRAMPLE && hit_factor(&input) > 0. {
            // Stored queries treat a linked part as its own complex target.
            let complex = if victim.complex == EE_COMBAT_STORED_COMPLEX_SELF { target } else { 0 };
            let site = crate::units::uc_rest::ElevationSite::read(world, class.into(), unit, complex);
            let e = site.input(complex != 0, rules, |row| data.entry(row as u32).mFloatValue);
            input.elevation = super::elevation(&e);
            elevation = Some(e);
            if call.form == DAMAGE_DIRECT {
                let owner = world
                    .units()
                    .get_by_handle(unit)
                    .and_then(|u| u.complex.mOwner)
                    .and_then(|id| world.units().handle_of(id));
                let fanatic = owner.and_then(|o| unit_of_in(world, o)).unwrap_or(source);
                input.fanatic = i32::from(fanatic.cloak_timer != 0);
            }
        }
        let player =
            world.units().get_by_handle(unit).and_then(|u| world.player(u.rts.mPlayer?)).map_or(0, |p| p.rts.mPlayerID);
        Self { input, factor, elevation, before: victim.hit_points, player }
    }

    fn record(&self, trace: &super::captured::FormulaTrace) {
        if let Some(factor) = &self.factor {
            trace.record(b"CBAF", factor, &self.input.attack_factor);
        }
        if let Some(elevation) = &self.elevation {
            trace.record(b"CBEL", elevation, &self.input.elevation);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    source: u64,
    target: u64,
    player: u32,
    before: i32,
    amount: i32,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum HitKind {
    Direct,
    Obstacle,
    CapitalSpecial,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HitResult {
    Complete,
    Friendly,
    Idle,
}

#[derive(Debug)]
pub(super) enum Skip {
    Friendly,
    Immune,
}

pub(super) struct Strike {
    hit: Hit,
    react: bool,
    hunt: Option<Hunt>,
}

/// Splash victims settle individually. The final event always records the
/// original pair, even on a miss or an immune target.
pub(super) enum Delivery {
    Splash { hit: Hit, hunt: Hunt },
    Final { unit: u64, target: u64, kind: HitKind, strike: Option<Strike> },
}
impl Delivery {
    fn parts(self) -> (u64, u64, Option<Strike>, Option<HitKind>) {
        match self {
            Self::Splash { hit, hunt } => {
                (hit.source, hit.target, Some(Strike { hit, react: false, hunt: Some(hunt) }), None)
            }
            Self::Final { unit, target, kind, strike } => (unit, target, strike, Some(kind)),
        }
    }
}

pub(super) trait DamageHost: WorldHost {
    fn sample_damage(&mut self, unit: u64, target: u64, call: &EeCombatDamageCall) -> DamageSample;
    fn record_factors(&self, sample: &DamageSample);
    fn begin_hit(&mut self, unit: u64, target: u64, kind: HitKind) -> Result<HitPlan, Skip>;
    fn next_splash(
        &mut self,
        unit: u64,
        plan: &mut HitPlan,
        scan: &mut AreaScan,
        call: &EeCombatDamageCall,
    ) -> Option<(u64, Option<DamageSample>)>;
    fn deliver(&mut self, delivery: Delivery) -> HitResult;
}

#[cfg(not(test))]
impl<H: WorldHost> DamageHost for Stored<'_, H> {
    fn sample_damage(&mut self, unit: u64, target: u64, call: &EeCombatDamageCall) -> DamageSample {
        let class = self.combat_class();
        self.read_records(|w| DamageSample::read(w, class, [unit, target], call))
    }
    fn record_factors(&self, sample: &DamageSample) {
        if let Some(trace) = &self.trace {
            sample.record(trace);
        }
    }
    fn begin_hit(&mut self, unit: u64, target: u64, kind: HitKind) -> Result<HitPlan, Skip> {
        let class = self.combat_class();
        let plan = self.read_records(|w| {
            if kind == HitKind::Obstacle && super::reads::friendly_blocker(w, unit, target) {
                return Err(None);
            }
            let complex = super::reads::stored_complex(w, target).unwrap_or(0);
            let source = super::store::unit_of_in(w, unit).unwrap_or_default();
            if let Some(effect) = immunity(w, source.unit_type, complex) {
                return Err(Some((complex, effect)));
            }
            let mut plan = HitPlan {
                target,
                complex,
                class: hit_class(w, class, unit),
                tile: [source.tile_x, source.tile_y],
                direct: None,
            };
            if plan.class.radius == 0. {
                plan.prepare_direct(|call| DamageSample::read(w, class, [unit, target], call));
            }
            Ok(plan)
        });
        match plan {
            Ok(plan) => Ok(plan),
            Err(None) => Err(Skip::Friendly),
            Err(Some((victim, effect))) => {
                show_immunity(self.action_session(), victim, effect);
                Err(Skip::Immune)
            }
        }
    }
    fn next_splash(
        &mut self,
        unit: u64,
        plan: &mut HitPlan,
        scan: &mut AreaScan,
        call: &EeCombatDamageCall,
    ) -> Option<(u64, Option<DamageSample>)> {
        let class = self.combat_class();
        let recording = self.trace.as_ref().and_then(|trace| trace.recording());
        let mut area = None;
        let result = self.read_records(|world| {
            let Some(victim) = scan.next(&AreaMap { world, unit }) else {
                area = recording.map(|owner| {
                    let snapshot = super::world_views::AreaSnapshot::read(world, unit, plan.target, &scan.victims);
                    (owner, snapshot)
                });
                // A splash can change direct armor, ownership and health.
                // Read them only when the final victim has been delivered.
                let target = plan.target;
                plan.prepare_direct(|call| DamageSample::read(world, class, [unit, target], call));
                return None;
            };
            let source = super::store::unit_of_in(world, unit).and_then(|u| u.unit_type);
            let result = match immunity(world, source, victim) {
                Some(graphic) => Err(graphic),
                None => Ok(DamageSample::read(world, class, [unit, victim], call)),
            };
            Some((victim, result))
        });
        let Some((victim, result)) = result else {
            if let Some((owner, snapshot)) = area {
                snapshot.commit(owner, plan.tile, plan.class.radius, plan.class.friendly_factor > 0.);
            }
            return None;
        };
        let sample = match result {
            Ok(sample) => Some(sample),
            Err(effect) => {
                show_immunity(self.action_session(), victim, effect);
                None
            }
        };
        Some((victim, sample))
    }
    fn deliver(&mut self, delivery: Delivery) -> HitResult {
        use super::capture_units::game::ActionSample;
        let (unit, target, strike, finish) = delivery.parts();
        let owner = self.action_session();
        let roll = strike.as_ref().and_then(|strike| {
            let hit = strike.hit;
            crate::units::eu_hit::game::run_take_hit(
                owner,
                (hit.target, hit.source),
                i64::from(hit.amount),
                hit.player,
                1,
            );
            if strike.react {
                crate::units::cls_status::DamageRoll::draw(owner, hit.target)
            } else {
                None
            }
        });
        // Both damage and draws can reenter. Settle only after both, then
        // capture the updated experience and food before another callback.
        let (sample, idle) = crate::units::step::UnitStep::for_owner(owner, unit, |step| {
            if let Some(roll) = roll {
                roll.apply_in(step.world);
            }
            if let Some(strike) = strike {
                strike.hit.settle_in(step.world, step.key, strike.hunt);
            }
            let Some(kind) = finish else { return (None, false) };
            let sample = ActionSample::read(step.world, unit, target);
            let idle = kind == HitKind::CapitalSpecial && !super::retaliation::can_attack_in(step.world, unit, target);
            (sample, idle)
        });
        if let Some(sample) = sample {
            sample.commit(super::world_views::XA_APPLY_HIT, 0);
        }
        if idle {
            HitResult::Idle
        } else {
            HitResult::Complete
        }
    }
}

fn resolve<H: DamageHost>(h: &mut H, unit: u64, target: u64, call: &EeCombatDamageCall) -> Option<Hit> {
    let sample = h.sample_damage(unit, target, call);
    resolve_sample(h, unit, target, sample)
}

fn resolve_sample(h: &mut impl DamageHost, unit: u64, target: u64, sample: DamageSample) -> Option<Hit> {
    h.record_factors(&sample);
    let DamageSample { input, before, player, .. } = sample;
    let out = damage(&input);
    h.capture_damage(unit, target, &input, &out);
    (out.hit != 0).then_some(Hit { source: unit, target, player, before, amount: out.amount })
}

fn compute_damage<H: DamageHost>(h: &mut H, unit: u64, target: u64, call: &EeCombatDamageCall) -> Option<i32> {
    resolve(h, unit, target, call).map(|h| h.amount)
}

/// The weapon and splash properties sampled before applying a hit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitClass {
    attack: f32,
    radius: f32,
    ammo: i32,
    weapon: i32,
    category: u32,
    friendly_factor: f32,
    splash_category: u32,
    dead_food_share: f32,
    shot_effect: bool,
}

/// The special weapon changes direct damage only. Splash remains the launcher's.
fn hit_sources(class: u64, launcher: u64, special: Option<u64>) -> (u64, u64) {
    let splash = if launcher == 0 { class } else { launcher };
    (special.unwrap_or(splash), splash)
}

#[cfg(not(test))]
pub(super) fn hit_class(w: &crate::World, class: u64, unit: u64) -> HitClass {
    use crate::world::view::{ClassView, UnitView};
    let source = UnitView::from_world_handle(w, unit);
    let launcher = source
        .as_ref()
        .and_then(|u| u.launcher_class_id())
        .and_then(|id| w.unit_classes().handle_at(id.index()))
        .unwrap_or(0);
    let special = source
        .as_ref()
        .is_some_and(|u| u.class_in(w).is_some_and(|c| c.category() == 0x1f) && u.complex_fields().mIsSpecialAttack);
    let (hit, splash) = hit_sources(class, launcher, special.then(|| w.unit_classes().handle_at(777).unwrap_or(0)));
    let mut result = HitClass {
        dead_food_share: w.data.rules.combat.dead_food_share,
        shot_effect: w.unit_classes().by_handle(class).is_some_and(|c| !c.links.mShotEffect.is_null()),
        ..Default::default()
    };
    if let Some(s) = ClassView::from_world_handle(w, splash) {
        result.friendly_factor = s.unit_class().fields.mFriendlyDamageFactor;
        result.splash_category = s.category() as u32;
    }
    if let Some(k) = ClassView::from_world_handle(w, hit) {
        let fields = &k.unit_class().fields;
        let upgrade = source
            .as_ref()
            .and_then(|u| u.player_in(w))
            .and_then(|p| p.player().objects.upgrades.get(fields.mUnitType as usize).copied())
            .unwrap_or(0);
        (result.attack, result.radius) = if upgrade == 0 {
            (fields.mAttack as f32, fields.mAreaEffect)
        } else {
            w.upgrade(upgrade).map_or((0., 0.), |s| (s.fields.mAttack, s.fields.mAreaEffect))
        };
        result.ammo = fields.mAmmoType;
        result.weapon = fields.mWeapon;
        result.category = k.category() as u32;
    }
    result
}

pub(super) struct HitPlan {
    target: u64,
    complex: u64,
    tile: [i32; 2],
    class: HitClass,
    direct: Option<DamageSample>,
}

impl HitPlan {
    fn prepare_direct(&mut self, sample: impl FnOnce(&EeCombatDamageCall) -> DamageSample) {
        if self.target != 0 {
            self.direct = Some(sample(&EeCombatDamageCall {
                form: DAMAGE_DIRECT,
                attack: self.class.attack,
                ammo: self.class.ammo,
                weapon: self.class.weapon,
                friendly_factor: 0.,
                amount: 0,
            }));
        }
    }
}

/// Immunity applies even when the matching template has no graphic.
#[cfg(not(test))]
fn immunity(world: &crate::World, kind: Option<u32>, victim: u64) -> Option<usize> {
    if kind != Some(TYPE_VOLCANO_PROJECTILE) {
        return None;
    }
    let unit = crate::units::rec::unit_in(world, victim)?;
    crate::units::cu_world::immunity_graphic_in(world, unit)
}

#[cfg(not(test))]
fn show_immunity(owner: &dyn crate::world::game_hooks::GameWorld, victim: u64, effect: usize) {
    if effect != 0 {
        crate::units::host_fwd::emit_unit_effect(owner, victim, effect as u64, false);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Hunt {
    victim: u64,
    category: u32,
    share: f32,
    splash: bool,
}
impl Hunt {
    fn remaining(self, before: i32, hp: i32, category: u32, resource: u32, amount: i32) -> Option<i32> {
        if self.category == CATEGORY_LAND_CITIZEN
            || self.victim == 0
            || before == 0
            || hp != 0
            || category != CATEGORY_LAND
            || resource != RESOURCE_FOOD
        {
            return None;
        }
        let food = amount as f32 * self.share;
        let remaining = if self.splash { ceil(food) } else { lrintf(food) };
        (amount != remaining).then_some(remaining)
    }
}
impl Hit {
    /// Both combat and the damage reaction may change health or ownership.
    /// Resolve the direct target and the hunted complex unit independently.
    fn settle_in(self, world: &mut crate::World, source: Option<crate::ids::UnitId>, hunt: Option<Hunt>) {
        use super::store::unit_of_in;
        if unit_of_in(world, self.target).is_none_or(|u| u.hit_points <= 0) {
            if let Some(u) = source.and_then(|key| world.units_mut().get_mut(key)) {
                u.complex.mExperience = u.complex.mExperience.wrapping_add(1);
            }
        }
        let Some(hunt) = hunt else { return };
        let Some(victim) = unit_of_in(world, hunt.victim) else { return };
        let resource = super::query_views::class_value(world, hunt.victim, false, |u, _| u.resource_type() as u32)
            .unwrap_or_default();
        if let Some(food) =
            hunt.remaining(self.before, victim.hit_points, victim.category, resource, victim.resource_amount)
        {
            if let Some(u) = world.units_mut().get_by_handle_mut(hunt.victim) {
                u.unit.mResourceAmount = food;
            }
        }
    }
}

pub(super) fn tile_occupants(world: &crate::World, x: i32, y: i32) -> Vec<u64> {
    world.map().and_then(|map| map.tile(x.into(), y.into())).map(crate::world::Tile::unit_snapshot).unwrap_or_default()
}

struct AreaMap<'w> {
    world: &'w crate::World,
    unit: u64,
}

impl AreaRead for AreaMap<'_> {
    fn occupants(&self, x: i32, y: i32) -> Vec<u64> {
        tile_occupants(self.world, x, y)
    }
    fn parent(&self, handle: u64) -> u64 {
        crate::world::UnitView::from_world_handle(self.world, handle)
            .map_or(0, |u| u.complex_unit_handle_in(self.world))
    }
    fn distance(&self, other: u64) -> f32 {
        super::query_views::distance_squared_in(self.world, self.unit, other)
    }
    fn targetable(&self, other: u64) -> bool {
        super::reads::targetable_in(self.world, self.unit, other)
    }
    fn same_player(&self, other: u64) -> bool {
        let [first, second] = super::reads::owners(self.world, [other, self.unit]);
        first == second
    }
}

/// A hit can replace links, change ownership or change future tile lists.
/// Resume the walk against current records after each delivery.
fn area_damage(h: &mut impl DamageHost, unit: u64, plan: &mut HitPlan) {
    let c = plan.class;
    let mut scan = AreaScan::new(EeCombatAreaIn {
        tile_x: plan.tile[0],
        tile_y: plan.tile[1],
        radius: c.radius,
        friendly_factor: c.friendly_factor,
        target: plan.complex,
    });
    let call = EeCombatDamageCall {
        form: DAMAGE_SPLASH,
        attack: c.attack,
        ammo: c.ammo,
        weapon: c.weapon,
        friendly_factor: c.friendly_factor,
        amount: 0,
    };
    while let Some((victim, sample)) = h.next_splash(unit, plan, &mut scan, &call) {
        let Some(sample) = sample else { continue };
        let Some(hit) = resolve_sample(h, unit, victim, sample) else { continue };
        h.deliver(Delivery::Splash {
            hit,
            hunt: Hunt { victim, category: c.splash_category, share: c.dead_food_share, splash: true },
        });
    }
}

/// `EEUnitClass::ApplyHit(unit, target)` (the class: the host's): the volcano projectile only plays the target's
/// effect; else the splash (an area effect), then the direct damage, the target's reaction (`UnitDamaged`, unless
/// the class has a shot effect), the kill count and a hunted animal's food.
pub(super) fn apply_hit(h: &mut impl DamageHost, unit: u64, target: u64, kind: HitKind) -> HitResult {
    let strike = match h.begin_hit(unit, target, kind) {
        Err(Skip::Friendly) => return HitResult::Friendly,
        Err(Skip::Immune) => None,
        Ok(plan) => direct_strike(h, unit, plan),
    };
    h.deliver(Delivery::Final { unit, target, kind, strike })
}

fn direct_strike(h: &mut impl DamageHost, unit: u64, mut plan: HitPlan) -> Option<Strike> {
    if plan.class.radius != 0. {
        area_damage(h, unit, &mut plan);
    }
    let HitPlan { target, class, complex, direct, .. } = plan;
    let hit = resolve_sample(h, unit, target, direct?)?;
    Some(Strike {
        hit,
        react: complex != 0 && !class.shot_effect,
        hunt: (hit.amount > 0).then_some(Hunt {
            victim: complex,
            category: class.category,
            share: class.dead_food_share,
            splash: false,
        }),
    })
}

// ---- the C ABI

/// `ComputeDamage` of `unit` on `target` over `host` (the trample's): true with `call.amount` set when it does damage.
#[cfg(not(test))]
pub fn ee_combat_compute_damage(
    call: &mut EeCombatDamageCall,
    unit: u64,
    target: u64,
    host: &EeCombatWorldHost,
) -> bool {
    let mut world = *host;
    match compute_damage(&mut Stored::new(&mut world), unit, target, call) {
        Some(amount) => {
            call.amount = amount;
            true
        }
        None => false,
    }
}

#[cfg(test)]
#[path = "damage_tests.rs"]
mod tests;
