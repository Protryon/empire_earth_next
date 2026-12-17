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
const CP_ICBM: u32 = 0x2ee;

pub(super) fn event_origin(here: (i32, i32), source: Option<(i32, i32)>) -> (i32, i32) {
    source.filter(|&(x, y)| x >= 0 && y >= 0).unwrap_or(here)
}

impl Defense {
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
        if let Some(release) = super::cu_records::FinalRelease::take(world, previous) {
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

trait Combatant {
    fn defense(&mut self, hit: Hit) -> (Defense, i32);
    fn forward(&mut self, previous: u64, hit: Hit);
    fn remember_enemy(&mut self, attacker: u64) -> Option<u64>;
    fn apply_hit(&mut self, points: i32, damage: i32, source: Option<u64>) -> (i32, bool);
    fn attack_event(&mut self, hit: Hit, damage: i32, points: i32, complex: bool) -> Damage;
    fn impact(&mut self, sparks: bool);
    fn kill(&mut self);
    fn finish_damage(&mut self, damage: Damage, complex: bool);
}

fn take_hit(h: &mut impl Combatant, hit: Hit) {
    let (Defense { complex, previous, visual_only, points }, damage) = h.defense(hit);
    if previous != 0 {
        h.forward(previous, hit);
        return;
    }
    if points <= 0 {
        return;
    }
    if visual_only {
        h.impact(true);
        return;
    }
    let source = if complex && hit.attacker != 0 { h.remember_enemy(hit.attacker) } else { None };
    let (points, tracers) = h.apply_hit(points, damage, source);
    let outcome = h.attack_event(hit, damage, points, complex);
    match outcome {
        Damage::Survived(_) => h.impact(!tracers),
        Damage::Killed(_) => h.kill(),
        Damage::Depleted => {}
    }
    h.finish_damage(outcome, complex);
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::{
        cu_fwd_view::{self as fwd, OwnedLiveUnit},
        cu_view::UnitEdit,
        eu_more::UnitRecords,
        host_fwd, rec,
    };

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

        fn emit(self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
            host_fwd::emit_unit_effect(owner, self.target, self.effect, false);
            if self.gate {
                // The first effect may replace the tail or the gate's class.
                let (target, fx) = rec::with_unit_and_class_in(owner, unit, |w, u, cls| {
                    let fx = cls.map_or(0, |c| c.links.mDamageEffect.raw() as u64);
                    let target = u.unit.mComplexUnit.and_then(|id| w.units().get(id)).map_or(0, |head| {
                        let tail = host_fwd::linked_tail_in(w, head);
                        w.units().handle_of_opt(tail.complex.mPreviousPart)
                    });
                    (target, fx)
                })
                .unwrap_or_default();
                host_fwd::emit_unit_effect(owner, target, fx, false);
            }
        }
    }

    const UNDER_ATTACK: i32 = 2018;

    fn idle_defender(world: &crate::World, unit: u64) -> Option<u64> {
        const IDLE: u32 = 5000;
        let (_, cx) = rec::UnitKey::ComplexOf(unit).resolve(world)?;
        let action = crate::ids::ActionHandle::opt_u64(cx.complex.mCommand);
        if crate::units::script::action_kind_in(&world.scripts, action) != Some(IDLE) {
            return None;
        }
        let class = world.class(cx.unit.mUnitClass?)?;
        (crate::units::script::class_action(world, class, UNDER_ATTACK) != 0).then(|| cx.as_handle())
    }

    fn react(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, complex: u64) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(owner),
            complex,
            i64::from(UNDER_ATTACK),
        );
        // Starting an action can replace the complex unit or its class.
        let (complex, class) = rec::with_unit_and_class_in(owner, rec::UnitKey::ComplexOf(unit), |_, cx, class| {
            (cx.as_handle(), class.map_or(0, |c| c.as_handle()))
        })
        .unwrap_or_default();
        crate::units::uck_kinds::game::action_changed_in(owner, class, complex);
    }

    impl Combatant for OwnedLiveUnit<'_> {
        fn defense(&mut self, hit: Hit) -> (Defense, i32) {
            use std::ops::ControlFlow::{Break, Continue};
            let mut pass = crate::tech::area_records::ModifierPass::damage(hit.damage);
            let mut target = self.unit;
            let mut defense = Defense::default();
            let mut trace = None;
            let morale = loop {
                // Only the first read follows the hit part to its complex unit.
                // A graphic can change the list, so resume on the original
                // complex unit while keeping the hit's initial defenses.
                let step = rec::with_unit_and_class_in(self.owner, target, |world, u, _| {
                    let unit = if trace.is_none() {
                        let cx = u.unit.mComplexUnit.and_then(|id| world.units().get(id));
                        let cinematic =
                            crate::world::WorldView::from_world(world).is_some_and(|v| v.fields().get().mInCinematic);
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
                        target = unit.as_handle();
                        trace = Some(crate::combat::captured::FormulaTrace::for_session(&world.shared));
                        unit
                    } else {
                        u
                    };
                    if let Some(graphic) = pass.advance(world, unit) {
                        return Some(Continue(graphic));
                    }
                    // A graphic may have replaced the original target's complex link.
                    let (positive, negative) = rec::UnitKey::ComplexOf(self.unit)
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
                })
                .flatten();
                match step {
                    None => return (defense, hit.damage),
                    Some(Continue(graphic)) => graphic.show(self.owner),
                    Some(Break(morale)) => break morale,
                }
            };
            let damage = trace.expect("damage pass visited its target").morale(&morale);
            (defense, damage)
        }
        fn forward(&mut self, previous: u64, hit: Hit) {
            take_hit(&mut OwnedLiveUnit { owner: self.owner, unit: previous }, hit)
        }
        fn remember_enemy(&mut self, attacker: u64) -> Option<u64> {
            let mut records = crate::units::eu_more::Game::for_owner(self.owner);
            let (target, reaction) = records.records(|world| {
                let target = threat(world, rec::unit_in(world, self.unit)?, attacker)?;
                let reaction = match target.remember(world) {
                    Some(release) => Err(release),
                    None => Ok(idle_defender(world, self.unit)),
                };
                Some((target, reaction))
            })?;
            let idle = match reaction {
                Ok(idle) => idle,
                Err(release) => {
                    release.finish(self.owner);
                    records.records(|world| {
                        target.install(world);
                        idle_defender(world, self.unit)
                    })
                }
            };
            if let Some(defender) = idle {
                react(self.owner, self.unit, defender);
            }
            Some(target.attacker)
        }
        fn apply_hit(&mut self, hit_points: i32, damage: i32, source: Option<u64>) -> (i32, bool) {
            use crate::units::cu_records::{Query, RecordQuery};
            // Starting an action may change the attacker and the defender's stats.
            let (points, tracers, unload) = (crate::units::unit_queries::UnitQueries { unit: self.unit, class: 0 })
                .inspect_target_for(self.owner, |t| {
                    let w = t.world;
                    let tracers = source
                        .and_then(|unit| rec::unit_and_class_in(w, unit))
                        .and_then(|(_, class)| class)
                        .and_then(|c| w.shared.graphic_effects.active_fields(c.links.mShotEffect.raw() as u64))
                        .is_some_and(|f| f.mKind as i64 == crate::game_ids::EEEffectKind::kEffect3DTracers as i64);
                    let max_hit_points = Query::MaxHitPoints.resolve(w, self.unit) as i32;
                    let trace = crate::combat::captured::FormulaTrace::for_session(&w.shared);
                    let result =
                        trace.hit_points(&crate::combat::EeCombatHitPointsIn { hit_points, damage, max_hit_points });
                    let unload = if result.badly_hurt != 0 {
                        rec::unit_and_class_in(w, self.unit).and_then(|(unit, class)| {
                            crate::units::ucx_transports::UnloadPassengers::read(w, unit, class)
                        })
                    } else {
                        None
                    };
                    (result.hit_points, tracers, unload)
                });
            if let Some(unload) = unload {
                unload.run(&mut crate::units::uc_body::game::Game::for_owner(self.owner));
            }
            (points, tracers)
        }
        fn attack_event(&mut self, hit: Hit, damage: i32, points: i32, complex: bool) -> Damage {
            use crate::cp::player_game::{DamageResponse, DamageTaken};
            use crate::units::{
                eu_more::Game,
                player_events::{EventBatch, UnitAlert},
            };
            enum Work {
                React(DamageResponse),
                Alert(crate::units::player_events::EventBoundary),
                Finish(Damage, Option<DamageEffect>),
            }
            if self.unit == 0 {
                return if points > 0 { Damage::Survived(points) } else { Damage::Depleted };
            }
            let mut records = Game::for_owner(self.owner);
            let mut defender = None;
            let mut events = None;
            loop {
                let work = records.records(|world| {
                    if events.is_none() {
                        if defender.is_none() {
                            defender = DamageTaken::begin_in(world, self.unit, (hit.player, damage));
                        }
                        if let Some(response) = defender.as_mut().and_then(|d| d.advance_in(world)) {
                            return Work::React(response);
                        }
                        if let Some(id) =
                            u8::try_from(hit.player).ok().filter(|&id| id != 0).and_then(crate::ids::PlayerId::new)
                        {
                            crate::ai::units_bind::on_dealt_in(world, id, damage, self.unit);
                        }
                        events = Some(EventBatch::unit(world, self.unit, UnitAlert::Attack(hit.attacker)));
                    }
                    if let Some(boundary) = events.as_mut().and_then(|events| events.advance(world)) {
                        return Work::Alert(boundary);
                    }
                    // The last alert may have replaced the defender. Resolve against its current record.
                    if points > 0 {
                        Work::Finish(Damage::Survived(points), DamageEffect::read(world, self.unit, points))
                    } else {
                        Work::Finish(loss_in(world, self.unit, hit, points, complex), None)
                    }
                });
                match work {
                    Work::React(response) => {
                        defender.as_ref().expect("computer defender").deliver(self.owner, response)
                    }
                    Work::Alert(boundary) => boundary.deliver(self.owner),
                    Work::Finish(damage, effect) => {
                        if let Some(effect) = effect {
                            effect.emit(self.owner, self.unit);
                        }
                        return damage;
                    }
                }
            }
        }
        fn impact(&mut self, sparks: bool) {
            if let Some(effect) = rec::with_unit_and_class_in(self.owner, self.unit, |_, _, c| {
                let c = c?;
                let effect = if sparks && !c.links.mImpactSparksEffect.is_null() {
                    c.links.mImpactSparksEffect
                } else {
                    c.links.mImpactBloodEffect
                };
                (!effect.is_null()).then_some(effect)
            })
            .flatten()
            {
                host_fwd::emit_unit_effect(self.owner, self.unit, effect.raw() as u64, false);
            }
        }
        fn kill(&mut self) {
            if fwd::mark_dying_for(self.owner, self.unit) {
                crate::units::cu_body::kill(
                    &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                    self.unit,
                    true,
                    false,
                    false,
                );
            } else {
                crate::units::eu_body::game::kill_in(self.owner, self.unit, true, false, false)
            }
        }
        fn finish_damage(&mut self, damage: Damage, complex: bool) {
            use crate::units::eu_more::Game;
            use std::ops::ControlFlow::{Break, Continue};
            let pending = Game::for_owner(self.owner).records(|world| {
                let edit = if damage.resets_timers(complex) {
                    UnitEdit::SurvivedHit(damage.points())
                } else {
                    UnitEdit::HitPoints(damage.points())
                };
                edit.apply_in(world, self.unit);
                if matches!(damage, Damage::Killed(0)) {
                    let kind = rec::unit_and_class_in(world, self.unit)
                        .and_then(|(_, class)| class)
                        .map_or(0, |class| class.fields.mUnitType);
                    if damage.explodes(kind) {
                        return Break(crate::units::uu_cases::Attachment::capture(world, self.unit));
                    }
                }
                Continue(DamageNotice::read(world, self.unit, complex))
            });
            let notice = match pending {
                Continue(notice) => notice,
                Break(target) => {
                    target.emit(self.owner, crate::game_ids::EEGraphicEffectID::kGraphicEffectAircraftExplosion, false);
                    // The effect may retire or move the unit. Only this path needs another read.
                    (crate::units::unit_queries::UnitQueries { unit: self.unit, class: 0 })
                        .inspect_target_for(self.owner, |t| DamageNotice::read(t.world, self.unit, complex))
                }
            };
            notice.deliver();
        }
    }

    type Session = std::sync::Arc<crate::world::game_hooks::SharedWorld>;
    struct DamageNotice {
        ping: Option<([f32; 2], Session)>,
        panel: Option<Session>,
    }
    impl DamageNotice {
        fn read(world: &crate::World, unit: u64, complex: bool) -> Self {
            let panel = if complex { crate::units::eu_body::selected_owner_in(world, unit, false) } else { None };
            Self { panel, ping: damage_ping(world, unit) }
        }
        fn deliver(self) {
            if let Some((point, session)) = self.ping {
                session.minimap.ping(point);
            }
            if let Some(panel) = self.panel {
                host_fwd::post_424(&panel);
            }
        }
    }
    fn damage_ping(
        world: &crate::World,
        unit: u64,
    ) -> Option<([f32; 2], std::sync::Arc<crate::world::game_hooks::SharedWorld>)> {
        use crate::units::cu_records::RecordQuery;
        let local = crate::units::cu_view::LocalOwnership.resolve(world, unit);
        if local.viewer != Some(local.owner) {
            return None;
        }
        let source = rec::unit_and_class_in(world, unit);
        if source.and_then(|(_, class)| class).is_some_and(|c| c.fields.mCategory == RESOURCE) {
            return None;
        }
        let point = source.map_or([0.; 2], |(unit, _)| [unit.rts.mTileX as f32, unit.rts.mTileY as f32]);
        Some((point, world.shared.clone()))
    }
    pub fn run_take_hit(
        owner: &dyn crate::world::game_hooks::GameWorld,
        (unit, attacker): (u64, u64),
        damage: i64,
        player: u32,
        mode: i64,
    ) {
        take_hit(&mut OwnedLiveUnit { owner, unit }, Hit { attacker, damage: damage as i32, player, mode });
    }
}

#[cfg(test)]
#[path = "eu_hit_tests.rs"]
mod tests;
