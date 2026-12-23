//! EEUnit::TakeHit. Record borrows end before actions, AI notifications or
//! effects can re-enter combat. Each hit owns its captured formula result.

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Hit {
    attacker: u64,
    damage: i32,
    player: u32,
    mode: i64,
}

#[derive(Default, Clone, Copy)]
struct Defense {
    complex: bool,
    previous: u64,
    visual_only: bool,
    points: i32,
}

#[derive(Default, Clone, Copy)]
struct Loss {
    category: u32,
    complex_category: u32,
    owner: u32,
    first: u32,
    credited_player: u64,
}

impl Loss {
    fn depleted(self) -> bool {
        matches!(self.category, 0 | RESOURCE)
    }

    fn outcome(self, points: i32) -> Damage {
        if self.depleted() {
            Damage::Depleted
        } else {
            Damage::Killed(points)
        }
    }

    fn credit(self, attacker: u32, complex: bool) -> Option<(u64, i32)> {
        if self.depleted() || !complex || self.owner == self.first || self.owner == attacker {
            return None;
        }
        let building = matches!(self.complex_category, 2 | 0x13 | GATE | 0x18);
        Some((self.credited_player, if building { 2 } else { 3 }))
    }
}

const RESOURCE: u32 = 1;
const GATE: u32 = 0x19;
const CP_ICBM: u32 = ee_data::known::unit::CP_ICBM as u32;

pub(super) fn event_origin(here: (i32, i32), source: Option<(i32, i32)>) -> (i32, i32) {
    source.filter(|&(x, y)| x >= 0 && y >= 0).unwrap_or(here)
}

enum Entry {
    Visual,
    Enemy,
    Health,
}

impl Defense {
    fn entry(self, hit: Hit) -> Entry {
        if self.visual_only {
            Entry::Visual
        } else if self.complex && hit.attacker != 0 {
            Entry::Enemy
        } else {
            Entry::Health
        }
    }

    fn uses_modifiers(&self, hit: Hit) -> bool {
        self.complex && self.previous == 0 && self.points > 0 && !self.visual_only && hit.mode != 2
    }
}

/// Both handles belong to the same targetability decision. A projectile
/// remembers its owner, otherwise the attacker's complex unit is used.
struct Threat {
    defender: u64,
    attacker: u64,
}

impl Threat {
    /// Leave the old attacker linked until its last-dereference callback returns.
    fn remember(&self, world: &mut crate::World) -> Option<super::cu_records::FinalRelease> {
        let previous = super::rec::unit_in(world, self.defender).and_then(|u| u.complex.mLastAttacker);
        let previous = world.units().handle_of_opt(previous);
        if previous == self.attacker {
            return None;
        }
        if let Some(release) = super::cu_records::FinalRelease::take(world, crate::ids::UnitHandle::from_u64(previous))
        {
            return Some(release);
        }
        self.install(world);
        None
    }

    fn install(&self, world: &mut crate::World) {
        super::eu_more::record::UnitEdit::LastAttacker(self.attacker).apply_in(world, self.defender);
        let _ = super::step::UnitStep::for_tick(world, self.attacker).retain();
    }
}

fn threat(world: &crate::World, unit: &crate::world::Unit, attacker: u64) -> Option<Threat> {
    use super::rec;
    let other = rec::unit_in(world, attacker)?;
    other.rts.mTileNode?;
    let mine = world.player(unit.rts.mPlayer?)?;
    let theirs = world.player(other.rts.mPlayer?)?;
    if std::ptr::eq(mine, theirs) || mine.saved.mEnemies[theirs.raw_id() as usize] == 0 {
        return None;
    }
    let complex = world.units().get(other.unit.mComplexUnit?);
    let owner = world.units().handle_of_opt(complex.and_then(|cx| cx.complex.mOwner));
    let candidate = if owner == 0 { other } else { rec::unit_in(world, owner)? };
    let class = crate::world::ClassView::from_world(world, candidate.unit.mUnitClass?)?;
    let input = super::uh_body::targetable_input(world, unit.as_handle(), class);
    if !crate::combat::leaves::targetable(&input) {
        return None;
    }
    Some(Threat {
        defender: world.units().handle_of_opt(unit.unit.mComplexUnit),
        attacker: if owner == 0 { complex?.as_handle() } else { owner },
    })
}

#[derive(Clone, Copy)]
enum Damage {
    Survived(i32),
    Depleted,
    Killed(i32),
}

impl Damage {
    fn points(self) -> i32 {
        match self {
            Self::Survived(points) | Self::Killed(points) => points,
            Self::Depleted => 0,
        }
    }

    fn resets_timers(self, complex: bool) -> bool {
        matches!(self, Self::Survived(_)) && complex
    }

    fn explodes(self, kind: u32) -> bool {
        matches!(self, Self::Killed(0)) && kind == CP_ICBM
    }
}

/// Impact graphics are selected after damage notifications. A gate's
/// second effect follows the current tail after delivery of its first.
enum Impact {
    Surface { sparks: bool },
    GateTail,
}

impl Impact {
    fn read(self, world: &crate::World, unit: u64) -> Option<(u64, u64)> {
        let row = super::rec::unit_and_class_in(world, unit);
        match self {
            Self::Surface { sparks } => {
                let class = row?.1?;
                let effect = if sparks && !class.links.mImpactSparksEffect.is_null() {
                    class.links.mImpactSparksEffect
                } else {
                    class.links.mImpactBloodEffect
                };
                (!effect.is_null()).then_some((unit, effect.raw() as u64))
            }
            Self::GateTail => {
                let fx = row.and_then(|(_, c)| c).map_or(0, |c| c.links.mDamageEffect.raw() as u64);
                let target = row.and_then(|(u, _)| world.units().get(u.unit.mComplexUnit?)).map_or(0, |head| {
                    let tail = super::uu_cases::linked_tail_in(world, head);
                    world.units().handle_of_opt(tail.complex.mPreviousPart)
                });
                Some((target, fx))
            }
        }
    }
}

/// Damage after morale and modifiers, with the defender's original health
/// and the resolved attacker used to check for tracers.
struct HealthChange {
    hit_points: i32,
    damage: i32,
    source: Option<u64>,
}

enum Reaction {
    Surface(bool),
    Kill,
    None,
}

impl Damage {
    fn reaction(self, tracers: bool) -> Reaction {
        match self {
            Self::Survived(_) => Reaction::Surface(!tracers),
            Self::Killed(_) => Reaction::Kill,
            Self::Depleted => Reaction::None,
        }
    }
}

trait Combatant {
    fn defense(&mut self, hit: Hit, sim_world: &mut crate::World) -> (Defense, i32);
    fn forward(&mut self, previous: u64, hit: Hit, sim_world: &mut crate::World);
    fn respond(&mut self, hit: Hit, defense: Defense, damage: i32, sim_world: &mut crate::World);
}

fn take_hit(h: &mut impl Combatant, hit: Hit, sim_world: &mut crate::World) {
    let (defense, damage) = h.defense(hit, sim_world);
    if defense.previous != 0 {
        h.forward(defense.previous, hit, sim_world);
    } else if defense.points > 0 {
        h.respond(hit, defense, damage, sim_world);
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::{cu_fwd_view::OwnedLiveUnit, cu_view::UnitEdit, host_fwd, rec};
    use ee_data::mod_events::{ScriptValue, SimEvent};

    // Capture at health settlement, before report can suspend or re-enter. Use
    // the actual HP delta so a finishing blow never counts overkill.
    fn trace_hit(world: &crate::World, unit: u64, hit: Hit, before: i32, after: i32) {
        use crate::world::{PlayerView, UnitView, WorldView};
        if hit.player == 0 || before <= after || hit.attacker == 0 {
            return;
        }
        let Some(id) = u8::try_from(hit.player).ok().and_then(crate::ids::PlayerId::new) else { return };
        let Some(player) = PlayerView::from_world(world, id) else { return };
        if !crate::ai::personality::trace_on(player.player().ai_session()) {
            return;
        }
        let Some(source) = UnitView::from_world_handle(world, hit.attacker) else { return };
        // Projectiles have their own IDs. Credit the launcher in the army roster.
        let source = source
            .complex_unit_in(world)
            .and_then(|cx| cx.owner_id())
            .and_then(|id| UnitView::from_world_id(world, id))
            .unwrap_or(source);
        let Some(target) = UnitView::from_world_handle(world, unit) else { return };
        let Some(enemy) = target.player_in(world) else { return };
        if enemy.id() == 0 || player.enemy(enemy.id() as usize) == 0 {
            return;
        }
        let (x, y) = target.tile_xy();
        let now = WorldView::from_world(world).map_or(0, |w| w.game_time() as u32);
        let text = format!(
            "source={} victim={} owner={} x={x} y={y} hp={}",
            source.id(),
            target.id(),
            enemy.id(),
            before - after.max(0)
        );
        crate::ai::trace_line::TraceSample::from_player(world, now, Some(player)).write(
            Some("combat"),
            b"hit",
            text.as_bytes(),
        );
    }

    fn loss_in(w: &mut crate::World, unit: u64, hit: Hit, points: i32, complex: bool) -> Damage {
        let attacker = hit.player;
        let Some(u) = w.units().get_by_handle(unit) else { return Damage::Depleted };
        let c = u.unit.mUnitClass.and_then(|id| w.class(id));
        let cx = u.unit.mComplexUnit.and_then(|id| w.units().get(id));
        let credited_player = u8::try_from(attacker).ok().and_then(crate::ids::PlayerId::new);
        let loss = Loss {
            credited_player: rec::player_handle_in(w, credited_player),
            category: c.map_or(0, |c| c.fields.mCategory),
            complex_category: cx.and_then(|cx| w.class(cx.unit.mUnitClass?)).map_or(0, |c| c.fields.mCategory),
            owner: u.rts.mPlayer.and_then(|id| w.player(id)).map_or(0, |p| p.rts.mPlayerID),
            first: crate::ids::PlayerId::new(0).and_then(|id| w.player(id)).map_or(0, |p| p.rts.mPlayerID),
        };
        if let Some((handle, index)) = loss.credit(attacker, complex) {
            crate::units::player_stats::series(handle, index).raise_in(w, 1);
        }
        loss.outcome(points)
    }

    struct DamageEffect {
        effect: u64,
        target: u64,
        gate: bool,
    }

    impl DamageEffect {
        fn read(w: &crate::World, unit: u64, points: i32) -> Option<Self> {
            if unit == 0 {
                return None;
            }
            let (u, c) = rec::unit_and_class_in(w, unit)?;
            let class = c?;
            let effect = class.links.mDamageEffect.raw() as u64;
            if effect == 0
                || u.rts.mTileNode.is_some()
                    && !u.unit.mComplexUnit.and_then(|id| w.units().get(id)).is_some_and(|cx| cx.complex.mIsBuilt)
            {
                return None;
            }
            let stats = crate::ids::StatsHandle::opt_u64(u.unit.mStats);
            let input = crate::combat::EeCombatDamageEffectIn {
                old_hit_points: u.unit.mHitPoints,
                hit_points: points,
                max_hit_points: w.upgrade(stats).map_or(0, |s| s.fields.mMaxHitPoints),
                threshold: w.shared.graphic_effects.active_fields(effect).unwrap_or_default().mParam2,
            };
            let trace = crate::combat::captured::FormulaTrace::for_session(&w.shared);
            if trace.damage_effect(&input) == 0 {
                return None;
            }
            let gate = class.fields.mCategory == GATE;
            let target = if gate {
                u.unit
                    .mComplexUnit
                    .and_then(|id| w.units().get(id))
                    .map_or(0, |head| host_fwd::linked_tail_in(w, head).as_handle())
            } else {
                unit
            };
            Some(Self { effect, target, gate })
        }
    }

    impl Impact {
        fn emit(self, world: &mut crate::World, unit: u64) {
            if let Some((target, effect)) = self.read(world, unit) {
                world.emit_effect(host_fwd::unit_request(target, effect, false));
            }
        }
    }

    fn idle_defender(world: &crate::World, unit: u64) -> Option<crate::units::cu_body::CommandChange> {
        use crate::unit_ids::EEUnitActionID;
        let (_, cx) = rec::UnitKey::ComplexOf(unit).resolve(world)?;
        let action = crate::ids::ActionHandle::opt_u64(cx.complex.mCommand);
        if crate::units::script::action_kind_in(&world.scripts, action) != Some(EEUnitActionID::kActionIdle as u32) {
            return None;
        }
        let class = world.class(cx.unit.mUnitClass?)?;
        (crate::units::script::class_action(world, class, EEUnitActionID::kActionUnderAttack as i32) != 0).then(|| {
            crate::units::cu_body::CommandChange::Defend {
                unit: cx.key(),
                part: crate::ids::UnitHandle::from_u64(unit),
            }
        })
    }

    fn health_after_hit(
        w: &crate::World,
        unit: u64,
        change: HealthChange,
    ) -> (i32, bool, Option<crate::units::ucx_transports::UnloadPassengers>) {
        use crate::units::cu_records::{Query, RecordQuery};
        let HealthChange { hit_points, damage, source } = change;
        let tracers = source
            .and_then(|unit| rec::unit_and_class_in(w, unit))
            .and_then(|(_, class)| class)
            .and_then(|c| w.shared.graphic_effects.active_fields(c.links.mShotEffect.raw() as u64))
            .is_some_and(|f| f.mKind as i64 == crate::game_ids::EEEffectKind::kEffect3DTracers as i64);
        let max_hit_points = Query::MaxHitPoints.resolve(w, crate::ids::UnitHandle::from_u64(unit)) as i32;
        let trace = crate::combat::captured::FormulaTrace::for_session(&w.shared);
        let result = trace.hit_points(&crate::combat::EeCombatHitPointsIn { hit_points, damage, max_hit_points });
        let unload = if result.badly_hurt != 0 {
            rec::unit_and_class_in(w, unit)
                .and_then(|(unit, class)| crate::units::ucx_transports::UnloadPassengers::read(w, unit, class))
        } else {
            None
        };
        (result.hit_points, tracers, unload)
    }

    impl Combatant for OwnedLiveUnit<'_> {
        fn defense(&mut self, hit: Hit, sim_world: &mut crate::World) -> (Defense, i32) {
            use std::ops::ControlFlow::{Break, Continue};
            let mut pass = crate::tech::area_records::ModifierPass::damage(hit.damage);
            let mut target = self.unit;
            let mut defense = Defense::default();
            let mut trace = None;
            let morale = loop {
                // Only the first read follows the hit part to its complex unit.
                // A graphic can change the list, so resume on the original
                // complex unit while keeping the hit's initial defenses.
                let step = rec::with_unit_and_class_in(
                    self.owner,
                    target,
                    |world, u, _| {
                        let unit = if trace.is_none() {
                            let cx = u.unit.mComplexUnit.and_then(|id| world.units().get(id));
                            let cinematic = world.in_cinematic();
                            let disabled = cx.is_some_and(|x| {
                                x.complex.mIsDisabled && !matches!(x.complex.mDisabledReason, 0x1a | 0x1c)
                            });
                            defense = Defense {
                                complex: cx.is_some(),
                                previous: world.units().handle_of_opt(cx.and_then(|x| x.complex.mPreviousPart)),
                                visual_only: cinematic || disabled,
                                points: u.unit.mHitPoints,
                            };
                            if !defense.uses_modifiers(hit) {
                                return None;
                            }
                            let unit = cx?;
                            target = unit.key();
                            trace = Some(crate::combat::captured::FormulaTrace::for_session(&world.shared));
                            unit
                        } else {
                            u
                        };
                        if let Some(graphic) = pass.advance(world, unit) {
                            return Some(Continue(graphic));
                        }
                        // A graphic may have replaced the original target's complex link.
                        let (positive, negative) = rec::UnitKey::ComplexOf(crate::ids::UnitHandle::opt_u64(self.unit))
                            .resolve(world)
                            .map(|(_, current)| (current.complex.mPositiveMorale, current.complex.mNegativeMorale))
                            .unwrap_or_default();
                        let rules = &world.data.rules.combat;
                        Some(Break(crate::combat::EeCombatMoraleIn {
                            value: pass.value,
                            positive,
                            negative,
                            positive_share: rules.positive_morale,
                            negative_share: rules.negative_morale,
                        }))
                    },
                    sim_world,
                )
                .flatten();
                match step {
                    None => return (defense, hit.damage),
                    Some(Continue(graphic)) => graphic.show(self.owner, sim_world),
                    Some(Break(morale)) => break morale,
                }
            };
            let damage = trace.expect("damage pass visited its target").morale(&morale);
            (defense, damage)
        }
        fn forward(&mut self, previous: u64, hit: Hit, sim_world: &mut crate::World) {
            take_hit(
                &mut OwnedLiveUnit { owner: self.owner, unit: crate::ids::UnitHandle::from_u64(previous) },
                hit,
                sim_world,
            )
        }
        fn respond(&mut self, hit: Hit, defense: Defense, damage: i32, sim_world: &mut crate::World) {
            let mut pass = HitPass::new(hit, defense, damage);
            loop {
                let unit = crate::ids::UnitHandle::opt_u64(self.unit);
                match self.owner.update_in(sim_world, |world| pass.advance(world, unit)) {
                    Work::Release(last) => last.finish(self.owner, sim_world),
                    Work::Defend(action) => action.run(self.owner, sim_world),
                    Work::React(response) => {
                        pass.defender.as_ref().expect("computer defender").deliver(self.owner, response, sim_world)
                    }
                    Work::Alert(boundary) => boundary.deliver(self.owner, sim_world),
                    Work::Unload(unload) => {
                        unload.run(&mut crate::units::uc_body::game::Game::for_owner(self.owner), sim_world)
                    }
                    Work::Kill => self.dispatch_death(true, sim_world),
                    Work::Publish => {}
                    Work::Done(notice) => {
                        if let Some(notice) = notice {
                            notice.deliver(sim_world);
                        }
                        return;
                    }
                }
            }
        }
    }

    use crate::cp::player_game::{DamageResponse, DamageTaken};
    use crate::units::player_events::{EventBatch, EventBoundary, UnitAlert};
    enum Work {
        Release(crate::units::cu_records::FinalRelease),
        Defend(crate::units::cu_body::CommandChange),
        React(DamageResponse),
        Alert(EventBoundary),
        Unload(crate::units::ucx_transports::UnloadPassengers),
        Kill,
        Publish,
        Done(Option<DamageNotice>),
    }

    enum Phase {
        Enemy,
        Install(Threat),
        Health,
        Report,
        GateTail,
        Surface(bool),
        Write(Damage),
        Notice,
    }

    /// Holds values and cursors only. Every callback may replace the unit.
    /// Advance the phase before yielding, even when outputs stay buffered.
    struct HitPass {
        hit: Hit,
        defense: Defense,
        damage: i32,
        source: Option<u64>,
        phase: Phase,
        points: i32,
        tracers: bool,
        defender: Option<DamageTaken>,
        events: Option<EventBatch>,
    }

    impl HitPass {
        fn new(hit: Hit, defense: Defense, damage: i32) -> Self {
            let phase = match defense.entry(hit) {
                Entry::Visual => Phase::Surface(true),
                Entry::Enemy => Phase::Enemy,
                Entry::Health => Phase::Health,
            };
            Self { hit, defense, damage, source: None, phase, points: 0, tracers: false, defender: None, events: None }
        }

        fn advance(&mut self, world: &mut crate::World, unit: u64) -> Work {
            let complex = self.defense.complex;
            loop {
                match &self.phase {
                    Phase::Enemy => {
                        self.phase = Phase::Health;
                        if let Some(target) =
                            rec::unit_in(world, unit).and_then(|u| threat(world, u, self.hit.attacker))
                        {
                            self.source = Some(target.attacker);
                            if let Some(last) = target.remember(world) {
                                self.phase = Phase::Install(target);
                                return Work::Release(last);
                            }
                            if let Some(action) = idle_defender(world, unit) {
                                return Work::Defend(action);
                            }
                        }
                    }
                    Phase::Install(target) => {
                        target.install(world);
                        self.phase = Phase::Health;
                        if let Some(action) = idle_defender(world, unit) {
                            return Work::Defend(action);
                        }
                    }
                    Phase::Health => {
                        let change =
                            HealthChange { hit_points: self.defense.points, damage: self.damage, source: self.source };
                        let unload;
                        (self.points, self.tracers, unload) = health_after_hit(world, unit, change);
                        trace_hit(world, unit, self.hit, self.defense.points, self.points);
                        self.phase = Phase::Report;
                        if let Some(unload) = unload {
                            return Work::Unload(unload);
                        }
                        continue;
                    }
                    Phase::Report => {
                        if unit != 0 {
                            if let Some(work) = self.report(world, unit) {
                                return work;
                            }
                        }
                        let outcome = if self.points > 0 {
                            Damage::Survived(self.points)
                        } else if unit == 0 {
                            Damage::Depleted
                        } else {
                            loss_in(world, unit, self.hit, self.points, complex)
                        };
                        self.phase = Phase::Write(outcome);
                        match outcome.reaction(self.tracers) {
                            Reaction::Surface(sparks) => {
                                self.phase = Phase::Surface(sparks);
                                if let Some(effect) = DamageEffect::read(world, unit, self.points) {
                                    world.emit_effect(host_fwd::unit_request(effect.target, effect.effect, false));
                                    if effect.gate {
                                        self.phase = Phase::GateTail;
                                    }
                                }
                            }
                            Reaction::Kill => return Work::Kill,
                            Reaction::None => {}
                        }
                    }
                    Phase::GateTail => {
                        Impact::GateTail.emit(world, unit);
                        self.phase = Phase::Surface(!self.tracers);
                    }
                    Phase::Surface(sparks) => {
                        Impact::Surface { sparks: *sparks }.emit(world, unit);
                        if self.defense.visual_only {
                            return Work::Done(None);
                        }
                        self.phase = Phase::Write(Damage::Survived(self.points));
                    }
                    Phase::Write(damage) => {
                        let edit = if damage.resets_timers(complex) {
                            UnitEdit::SurvivedHit(damage.points())
                        } else {
                            UnitEdit::HitPoints(damage.points())
                        };
                        edit.apply_in(world, unit);
                        if matches!(damage, Damage::Killed(0)) {
                            let kind = rec::unit_and_class_in(world, unit)
                                .and_then(|(_, c)| c)
                                .map_or(0, |c| c.fields.mUnitType);
                            if damage.explodes(kind) {
                                let effect = world
                                    .shared
                                    .graphic_effects
                                    .get(crate::game_ids::EEGraphicEffectID::kGraphicEffectAircraftExplosion as u32);
                                world.emit_effect(host_fwd::unit_request(unit, effect as u64, false));
                                self.phase = Phase::Notice;
                                return Work::Publish;
                            }
                        }
                        self.phase = Phase::Notice;
                        continue;
                    }
                    Phase::Notice => return Work::Done(Some(DamageNotice::read(world, unit, complex))),
                }
                if world.has_outputs() {
                    return Work::Publish;
                }
            }
        }

        fn report(&mut self, world: &mut crate::World, unit: u64) -> Option<Work> {
            if self.events.is_none() {
                if self.defender.is_none() {
                    self.defender = crate::ids::UnitHandle::from_u64(unit)
                        .and_then(|unit| DamageTaken::begin_in(world, unit, (self.hit.player, self.damage)));
                }
                if let Some(response) = self.defender.as_mut().and_then(|d| d.advance_in(world)) {
                    return Some(Work::React(response));
                }
                if let Some(id) =
                    u8::try_from(self.hit.player).ok().filter(|&id| id != 0).and_then(crate::ids::PlayerId::new)
                {
                    if let Some(victim) = crate::ids::UnitHandle::from_u64(unit) {
                        crate::ai::units_bind::on_dealt_in(world, id, self.damage, victim);
                    }
                }
                if world.hears(SimEvent::UnitDamaged) {
                    let attacker = world.script_unit(self.hit.attacker);
                    let damage = ScriptValue::Whole(self.damage.into());
                    world.announce_unit(SimEvent::UnitDamaged, unit, &[attacker, damage]);
                }
                self.events = Some(EventBatch::unit(world, unit, UnitAlert::Attack(self.hit.attacker)));
            }
            self.events.as_mut()?.advance(world).map(Work::Alert)
        }
    }

    struct DamageNotice {
        ping: Option<[f32; 2]>,
        panel: Option<crate::world::ui_posts::IconRefresh>,
    }
    impl DamageNotice {
        fn read(world: &crate::World, unit: u64, complex: bool) -> Self {
            let panel = if complex { crate::units::eu_body::selected_refresh_in(world, unit, false) } else { None };
            Self { panel, ping: damage_ping(world, unit) }
        }
        fn deliver(self, sim_world: &mut crate::World) {
            if let Some(point) = self.ping {
                sim_world.minimap.push(crate::app::minimap::Change::Battle(point));
            }
            if let Some(panel) = self.panel {
                panel.deliver(sim_world);
            }
        }
    }
    fn damage_ping(world: &crate::World, unit: u64) -> Option<[f32; 2]> {
        use crate::units::cu_records::RecordQuery;
        let local = crate::units::cu_view::LocalOwnership.resolve(world, crate::ids::UnitHandle::from_u64(unit));
        if local.viewer.is_none() || local.viewer != local.owner {
            return None;
        }
        let source = rec::unit_and_class_in(world, unit);
        if source.and_then(|(_, class)| class).is_some_and(|c| c.fields.mCategory == RESOURCE) {
            return None;
        }
        Some(source.map_or([0.; 2], |(unit, _)| [unit.rts.mTileX as f32, unit.rts.mTileY as f32]))
    }
    pub fn run_take_hit(
        owner: &dyn crate::world::game_hooks::GameWorld,
        (unit, attacker): (u64, u64),
        damage: i64,
        player: u32,
        mode: i64,
        sim_world: &mut crate::World,
    ) {
        take_hit(
            &mut OwnedLiveUnit { owner, unit: crate::ids::UnitHandle::from_u64(unit) },
            Hit { attacker, damage: damage as i32, player, mode },
            sim_world,
        );
    }
}

#[cfg(test)]
#[path = "eu_hit_tests.rs"]
mod tests;
