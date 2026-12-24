//! Applies direct and area hits, including target reactions, kill counts and hunting yields.
//! Combat records and effects are produced in the order of the original simulation.
//! Determinism (RUST_PLAN 2.1): the food share is `long x float` rounded by `lrintf` (ApplyHit) or the x86 ceiling
//! (the splash). A moving space unit samples its reaction after damage delivery.

#[cfg(not(test))]
use crate::combat::reads::Stored;
use crate::combat::walks::{AreaRead, AreaScan, EeCombatAreaIn};
use crate::combat::world::WorldHost;
use crate::combat::{ceil, damage, hit_factor, EeCombatDamageIn};
use crate::game_ids::{EEDamageForm, EEResourceType};
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use ee_base::math::um::lrintf;
#[cfg(not(test))]
use ee_data::mod_events::{ScriptValue, SimEvent};

const TYPE_VOLCANO_PROJECTILE: u32 = ee_data::known::unit::VOLCANO_PROJECTILE as u32;

/// One hit's damage arguments (`ComputeDamage`'s after the units).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatDamageCall {
    pub form: EEDamageForm,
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
    out: super::EeCombatDamageOut,
    factor: Option<super::EeCombatAttackFactorIn>,
    elevation: Option<super::EeCombatElevationIn>,
    before: i32,
    player: u32,
}

impl DamageSample {
    /// A miss can settle in the current edit. Keep the same decision for
    /// capture and delivery after the arena has been released.
    fn evaluate(input: EeCombatDamageIn, before: i32, player: u32) -> Self {
        Self { input, out: damage(&input), before, player, ..Default::default() }
    }

    fn read(
        world: &crate::World,
        class: Option<UnitClassHandle>,
        pair: [Option<UnitHandle>; 2],
        call: &EeCombatDamageCall,
    ) -> Self {
        use super::store::{player_of_in, stats_of_in, unit_of_in, StoredComplex};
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
        if call.form != EEDamageForm::kDamageDirect || call.attack > 0. {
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
        if call.form != EEDamageForm::kDamageTrample && hit_factor(&input) > 0. {
            // Stored queries treat a linked part as its own complex target.
            let complex = target.filter(|_| victim.complex == StoredComplex::Itself);
            let site = crate::units::uc_rest::ElevationSite::read(world, class.into(), unit, complex);
            let e = site.input(complex.is_some(), rules, |row| data.entry(row as u32).float_value);
            input.elevation = super::elevation(&e);
            elevation = Some(e);
            if call.form == EEDamageForm::kDamageDirect {
                let owner = world
                    .units()
                    .get_by_handle(unit)
                    .and_then(|u| u.complex.mOwner)
                    .and_then(|id| world.units().key_of(id));
                let fanatic = unit_of_in(world, owner).unwrap_or(source);
                input.fanatic = i32::from(fanatic.cloak_timer != 0);
            }
        }
        let player =
            world.units().get_by_handle(unit).and_then(|u| world.player(u.rts.mPlayer?)).map_or(0, |p| p.rts.mPlayerID);
        Self { factor, elevation, ..Self::evaluate(input, victim.hit_points, player) }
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
    source: Option<UnitHandle>,
    target: Option<UnitHandle>,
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

#[derive(Debug, PartialEq, Eq)]
pub(super) enum HitStep {
    Done(HitResult),
    Splash(UnitHandle),
    Direct,
}

pub(super) enum HitPhase {
    Scan(Option<Strike>),
    Finish(Option<Strike>),
}

pub(super) struct Strike {
    hit: Hit,
    react: bool,
    hunt: Option<Hunt>,
}

impl Strike {
    /// The trace observer can replace the victim or kill the attacker.
    /// Apply a drawn roll only to its original key, then read live health.
    fn settle(
        &self,
        world: &mut crate::World,
        source: Option<crate::ids::UnitId>,
        roll: Option<crate::units::cls_status::DamageRoll>,
    ) -> Result<bool, crate::units::cls_status::Recoil> {
        if let Some(roll) = roll {
            if !roll.apply_in(world) {
                return Ok(false);
            }
        } else if self.react {
            if let Some(recoil) = world
                .units()
                .get_by_handle(self.hit.target)
                .and_then(|victim| crate::units::cls_status::Recoil::prepare(world, victim))
            {
                recoil.try_apply(world)?;
            }
        }
        self.hit.settle_in(world, source, self.hunt);
        Ok(true)
    }
}

pub(super) trait DamageHost: WorldHost {
    #[cfg(test)]
    fn sample_damage(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        call: &EeCombatDamageCall,
        sim_world: &crate::World,
    ) -> DamageSample;
    fn record_factors(&self, sample: &DamageSample);
    fn advance_hit(&mut self, plan: &mut HitPlan, phase: HitPhase, sim_world: &mut crate::World) -> HitStep;
}

#[cfg(not(test))]
impl<H: WorldHost> DamageHost for Stored<'_, H> {
    fn record_factors(&self, sample: &DamageSample) {
        if let Some(trace) = &self.trace {
            sample.record(trace);
        }
    }
    fn advance_hit(&mut self, plan: &mut HitPlan, phase: HitPhase, sim_world: &mut crate::World) -> HitStep {
        let class = self.combat_class();
        let owner = self.host.action_session();
        let (unit, target) = (plan.unit, plan.target);
        let (scan, strike) = match phase {
            HitPhase::Scan(previous) => (true, previous),
            HitPhase::Finish(direct) => (false, direct),
        };
        let mut strike = strike;
        if let Some(strike) = &mut strike {
            strike.hit.ask_mods(sim_world);
            strike.hit.deliver(owner, sim_world);
        }

        let mut roll = None;
        let mut sample = HitCapture::default();
        let next = loop {
            let result = owner.update_in(sim_world, |world| {
                sample.advance(world, plan, &mut self.trace, class, (scan, strike.as_ref()), roll.take())
            });
            match result {
                Ok(next) => break next,
                Err(recoil) => {
                    let Some(drawn) = recoil.finish(owner, sim_world) else {
                        return HitStep::Done(HitResult::Complete);
                    };
                    roll = Some(drawn);
                }
            }
        };
        if let Some((recording, snapshot)) = sample.area {
            snapshot.commit(recording, plan.tile, plan.class.radius, plan.class.friendly_factor > 0.);
        }
        // An ineffective direct hit still records its formula after the area
        // capture and before the final action. It cannot trigger TakeHit.
        if let HitStep::Done(_) = next {
            if let Some(sample) = plan.sample.take() {
                let hit = resolve_sample(self, unit, target, sample);
                debug_assert!(hit.is_none());
            }
        }
        if let Some(sample) = sample.action {
            sample.commit(super::cg_query::ActionRecord::ApplyHit, 0);
        }
        next
    }
}

#[cfg(not(test))]
#[derive(Default)]
struct HitCapture {
    area: Option<(std::sync::Arc<crate::app::capture::Recording>, super::world_views::AreaSnapshot)>,
    action: Option<super::capture_units::game::ActionSample>,
}

#[cfg(not(test))]
impl HitCapture {
    fn advance(
        &mut self,
        world: &mut crate::World,
        plan: &mut HitPlan,
        trace: &mut Option<super::captured::FormulaTrace>,
        class: Option<UnitClassHandle>,
        phase: (bool, Option<&Strike>),
        roll: Option<crate::units::cls_status::DamageRoll>,
    ) -> Result<HitStep, crate::units::cls_status::Recoil> {
        let (unit, target) = (plan.unit, plan.target);
        let (scan, strike) = phase;
        // An observed recoil resumes settlement without delivering the hit again.
        if let Some(strike) = strike {
            let key = world.units().id_of_handle(unit);
            if !strike.settle(world, key, roll)? {
                return Ok(HitStep::Done(HitResult::Complete));
            }
        }
        if scan {
            let trace = trace.get_or_insert_with(|| super::captured::FormulaTrace::for_session(&world.shared));
            let next = plan.scan_in(world, class);
            if next != HitStep::Direct {
                return Ok(next);
            }
            if let Some(scan) = &plan.scan {
                self.area = trace.recording().map(|recording| {
                    let snapshot = super::world_views::AreaSnapshot::read(world, unit, target, &scan.victims);
                    (recording, snapshot)
                });
            }
            if world.has_outputs() || plan.needs_delivery() {
                return Ok(HitStep::Direct);
            }
        }
        self.action = super::capture_units::game::ActionSample::read(world, unit, target);
        let idle = plan.kind == HitKind::CapitalSpecial && !super::retaliation::can_attack_in(world, unit, target);
        Ok(HitStep::Done(if idle { HitResult::Idle } else { HitResult::Complete }))
    }
}

impl HitPlan {
    fn needs_delivery(&self) -> bool {
        self.sample.as_ref().is_some_and(|s| s.out.hit != 0)
    }

    #[cfg(not(test))]
    fn scan_in(&mut self, world: &mut crate::World, class: Option<UnitClassHandle>) -> HitStep {
        let (unit, target) = (self.unit, self.target);
        let source = super::store::unit_of_in(world, unit).unwrap_or_default();
        if self.scan.is_none() {
            if self.kind == HitKind::Obstacle && super::reads::friendly_blocker(world, unit, target) {
                return HitStep::Done(HitResult::Friendly);
            }
            let complex = super::reads::stored_complex(world, target).flatten();
            if let Some(effect) = immunity(world, source.unit_type, complex) {
                show_immunity(world, complex, effect);
                return HitStep::Direct;
            }
            self.start(complex, hit_class(world, class, unit), [source.tile_x, source.tile_y]);
        }
        if let Some(scan) = &mut self.scan {
            if let Some(victim) = scan.next(&AreaMap { world, unit }) {
                if let Some(effect) = immunity(world, source.unit_type, Some(victim)) {
                    show_immunity(world, Some(victim), effect);
                } else {
                    self.sample = Some(DamageSample::read(world, class, [unit, Some(victim)], &self.splash_call()));
                }
                return HitStep::Splash(victim);
            }
        }
        // The final victim can change direct armor, ownership and health.
        self.prepare_direct(|call| DamageSample::read(world, class, [unit, target], call));
        HitStep::Direct
    }
}

#[cfg(test)]
fn resolve<H: DamageHost>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    call: &EeCombatDamageCall,
    sim_world: &crate::World,
) -> Option<Hit> {
    let sample = h.sample_damage(unit, target, call, sim_world);
    resolve_sample(h, unit, target, sample)
}

fn resolve_sample(
    h: &mut impl DamageHost,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sample: DamageSample,
) -> Option<Hit> {
    h.record_factors(&sample);
    let DamageSample { input, out, before, player, .. } = sample;
    h.capture_damage(unit, target, &input, &out);
    (out.hit != 0).then_some(Hit { source: unit, target, player, before, amount: out.amount })
}

#[cfg(test)]
fn compute_damage<H: DamageHost>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    call: &EeCombatDamageCall,
    sim_world: &crate::World,
) -> Option<i32> {
    resolve(h, unit, target, call, sim_world).map(|h| h.amount)
}

/// The weapon and splash properties sampled before applying a hit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitClass {
    attack: f32,
    radius: f32,
    ammo: i32,
    weapon: i32,
    category: Option<EEUnitCategory>,
    friendly_factor: f32,
    splash_category: Option<EEUnitCategory>,
    dead_food_share: f32,
    shot_effect: bool,
}

/// The special weapon changes direct damage only. Splash remains the launcher's.
fn hit_sources(
    class: Option<UnitClassHandle>,
    launcher: Option<UnitClassHandle>,
    special: Option<Option<UnitClassHandle>>,
) -> (Option<UnitClassHandle>, Option<UnitClassHandle>) {
    let splash = launcher.or(class);
    (special.unwrap_or(splash), splash)
}

#[cfg(not(test))]
pub(super) fn hit_class(w: &crate::World, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> HitClass {
    use crate::world::view::{ClassView, UnitView};
    let source = UnitView::from_world_handle(w, unit);
    let launcher =
        source.as_ref().and_then(|u| u.launcher_class_id()).and_then(|id| w.unit_classes().handle_at(id.index()));
    let special = source.as_ref().is_some_and(|u| {
        u.class_in(w).is_some_and(|c| c.category() == EEUnitCategory::kUnitCategorySpaceship)
            && u.complex_fields().mIsSpecialAttack
    });
    let (hit, splash) = hit_sources(
        class,
        launcher,
        special.then(|| w.unit_classes().handle_at(ee_data::known::unit::CAPITAL_SHIP_SPECIAL_WEAPON as _)),
    );
    let mut result = HitClass {
        dead_food_share: w.data.rules.combat.dead_food_share,
        shot_effect: w.unit_classes().by_handle(class).is_some_and(|c| c.links.mShotEffect.is_some()),
        ..Default::default()
    };
    if let Some(s) = ClassView::from_world_handle(w, splash) {
        result.friendly_factor = s.unit_class().fields.mFriendlyDamageFactor;
        result.splash_category = Some(s.category());
    }
    if let Some(k) = ClassView::from_world_handle(w, hit) {
        let fields = &k.unit_class().fields;
        let upgrade = source
            .as_ref()
            .and_then(|u| u.player_in(w))
            .and_then(|p| *p.player().objects.upgrades.get(fields.mUnitType as usize)?);
        (result.attack, result.radius) = match upgrade {
            None => (fields.mAttack as f32, fields.mAreaEffect),
            Some(upgrade) => w.upgrade(upgrade).map_or((0., 0.), |s| (s.fields.mAttack, s.fields.mAreaEffect)),
        };
        result.ammo = fields.mAmmoType;
        result.weapon = fields.mWeapon;
        result.category = Some(k.category());
    }
    result
}

/// Only stable weapon properties and the area cursor survive a hit callback.
/// Each step prepares at most one victim's damage.
pub(super) struct HitPlan {
    unit: Option<UnitHandle>,
    kind: HitKind,
    scan: Option<AreaScan>,
    target: Option<UnitHandle>,
    complex: Option<UnitHandle>,
    tile: [i32; 2],
    class: HitClass,
    sample: Option<DamageSample>,
}

impl HitPlan {
    fn new(unit: Option<UnitHandle>, target: Option<UnitHandle>, kind: HitKind) -> Self {
        Self { unit, target, kind, complex: None, tile: [0; 2], class: HitClass::default(), scan: None, sample: None }
    }
    fn start(&mut self, complex: Option<UnitHandle>, class: HitClass, tile: [i32; 2]) {
        self.class = class;
        self.complex = complex;
        self.tile = tile;
        self.scan = (class.radius != 0.).then(|| {
            AreaScan::new(EeCombatAreaIn {
                tile_x: tile[0],
                tile_y: tile[1],
                radius: class.radius,
                friendly_factor: class.friendly_factor,
                target: complex,
            })
        });
    }

    fn splash_call(&self) -> EeCombatDamageCall {
        let c = self.class;
        EeCombatDamageCall {
            form: EEDamageForm::kDamageSplash,
            attack: c.attack,
            ammo: c.ammo,
            weapon: c.weapon,
            friendly_factor: c.friendly_factor,
            amount: 0,
        }
    }

    fn prepare_direct(&mut self, sample: impl FnOnce(&EeCombatDamageCall) -> DamageSample) {
        if self.target.is_some() {
            self.sample = Some(sample(&EeCombatDamageCall {
                form: EEDamageForm::kDamageDirect,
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
fn immunity(
    world: &crate::World,
    kind: Option<u32>,
    victim: Option<UnitHandle>,
) -> Option<Option<crate::world::graphic_effects::GraphicEffectId>> {
    if kind != Some(TYPE_VOLCANO_PROJECTILE) {
        return None;
    }
    let unit = crate::units::rec::unit_in(world, victim)?;
    crate::units::cu_world::immunity_graphic_in(world, unit)
}

#[cfg(not(test))]
fn show_immunity(
    world: &mut crate::World,
    victim: Option<UnitHandle>,
    effect: Option<crate::world::graphic_effects::GraphicEffectId>,
) {
    if effect.is_some() {
        world.emit_effect(crate::units::host_fwd::unit_request(victim, effect, false));
    }
}

#[derive(Clone, Copy)]
pub(super) struct Hunt {
    victim: Option<UnitHandle>,
    category: Option<EEUnitCategory>,
    share: f32,
    splash: bool,
}
impl Hunt {
    fn remaining(
        self,
        before: i32,
        hp: i32,
        category: Option<EEUnitCategory>,
        resource: u32,
        amount: i32,
    ) -> Option<i32> {
        if self.category == Some(EEUnitCategory::kUnitCategoryLandCitizen)
            || self.victim.is_none()
            || before == 0
            || hp != 0
            || category != Some(EEUnitCategory::kUnitCategoryLand)
            || resource != EEResourceType::kResourceFood as u32
        {
            return None;
        }
        let food = amount as f32 * self.share;
        let remaining = if self.splash { ceil(food) } else { lrintf(food) };
        (amount != remaining).then_some(remaining)
    }
}
impl Hit {
    /// A mod may change the damage, once the rules have settled it.
    #[cfg(not(test))]
    fn ask_mods(&mut self, world: &mut crate::World) {
        if world.hears(SimEvent::DamageDealt) {
            let units = [self.source, self.target].map(|unit| world.script_unit(unit));
            let amount = ScriptValue::Whole(self.amount.into());
            if let ScriptValue::Whole(amount) = world.ask_mods(SimEvent::DamageDealt, &units, amount) {
                self.amount = amount as i32;
            }
        }
    }

    #[cfg(not(test))]
    fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let Some(target) = self.target else { return };
        crate::units::eu_hit::game::run_take_hit(
            owner,
            (target, self.source),
            i64::from(self.amount),
            self.player,
            1,
            sim_world,
        );
    }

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

/// The units on a tile, in the tile's order.
pub(super) fn tile_occupants(world: &crate::World, x: i32, y: i32) -> Vec<UnitHandle> {
    let tile = world.map().and_then(|map| map.tile(x.into(), y.into()));
    tile.map_or(Vec::new(), |tile| tile.unit_snapshot())
}

struct AreaMap<'w> {
    world: &'w crate::World,
    unit: Option<UnitHandle>,
}

impl AreaRead for AreaMap<'_> {
    fn occupants(&self, x: i32, y: i32) -> Vec<UnitHandle> {
        tile_occupants(self.world, x, y)
    }
    fn parent(&self, handle: UnitHandle) -> Option<UnitHandle> {
        crate::world::UnitView::from_world_handle(self.world, handle).and_then(|u| u.complex_key_in(self.world))
    }
    fn distance(&self, other: UnitHandle) -> f32 {
        super::query_views::distance_squared_in(self.world, self.unit, Some(other))
    }
    fn targetable(&self, other: UnitHandle) -> bool {
        super::reads::targetable_in(self.world, self.unit, Some(other))
    }
    fn same_player(&self, other: UnitHandle) -> bool {
        let [first, second] = super::reads::owners(self.world, [Some(other), self.unit]);
        first == second
    }
}

/// `EEUnitClass::ApplyHit(unit, target)` (the class: the host's): the volcano projectile only plays the target's
/// effect; else the splash (an area effect), then the direct damage, the target's reaction (`UnitDamaged`, unless
/// the class has a shot effect), the kill count and a hunted animal's food.
pub(super) fn apply_hit(
    h: &mut impl DamageHost,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    kind: HitKind,
    sim_world: &mut crate::World,
) -> HitResult {
    let mut plan = HitPlan::new(unit, target, kind);
    let mut phase = HitPhase::Scan(None);
    loop {
        let (victim, splash) = match h.advance_hit(&mut plan, phase, sim_world) {
            HitStep::Done(result) => return result,
            HitStep::Direct => (target, false),
            HitStep::Splash(victim) => (Some(victim), true),
        };
        let hit = plan.sample.take().and_then(|sample| resolve_sample(h, unit, victim, sample));
        let strike = hit.map(|hit| Strike {
            hit,
            react: !splash && plan.complex.is_some() && !plan.class.shot_effect,
            hunt: (splash || hit.amount > 0).then_some(Hunt {
                victim: if splash { victim } else { plan.complex },
                category: if splash { plan.class.splash_category } else { plan.class.category },
                share: plan.class.dead_food_share,
                splash,
            }),
        });
        phase = if splash { HitPhase::Scan(strike) } else { HitPhase::Finish(strike) };
    }
}

/// Trample uses the mover's attack and ammunition, with no elevation or splash.
pub(crate) fn trample_in(
    world: &crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    class: Option<&crate::world::UnitClass>,
    attack: f32,
) -> Option<i32> {
    let call = EeCombatDamageCall {
        form: EEDamageForm::kDamageTrample,
        attack,
        ammo: class.map_or(0, |c| c.fields.mAmmoType),
        weapon: class.map_or(0, |c| c.fields.mWeapon),
        ..Default::default()
    };
    let sample = DamageSample::read(world, class.map(crate::world::UnitClass::as_handle), [unit, target], &call);
    let trace = super::captured::FormulaTrace::for_session(&world.shared);
    sample.record(&trace);
    trace.record(b"CBDM", &sample.input, &sample.out);
    (sample.out.hit != 0).then_some(sample.out.amount)
}

#[cfg(test)]
#[path = "damage_tests.rs"]
mod tests;
