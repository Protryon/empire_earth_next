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

trait Combatant {
    type Panel;
    fn defense(&mut self, hit: Hit) -> (Defense, i32);
    fn forward(&mut self, previous: u64, hit: Hit);
    fn enemy_target(&self, attacker: u64) -> Option<Threat>;
    fn remember_attacker(&mut self, target: Threat) -> bool;
    fn calculate(&mut self, points: i32, damage: i32) -> crate::combat::EeCombatHitPointsOut;
    fn badly_hurt(&mut self);
    fn damage_taken(&mut self, player: u32, damage: i32);
    fn attack_event(&mut self, attacker: u64, credit: Option<(u32, i32)>);
    fn damage_effect(&mut self, points: i32);
    fn impact(&mut self, sparks: bool);
    fn store_points(&mut self, points: i32, reset_timers: bool);
    fn loss(&self, attacker: u32) -> Loss;
    fn record_loss(&mut self, handle: u64, series: i32);
    fn kill(&mut self);
    type Explosion;
    fn finish_kill(&mut self, points: i32) -> (u32, Self::Explosion);
    fn explode(&mut self, target: Self::Explosion);
    fn notify_damage(&mut self, complex: bool) -> Option<Self::Panel>;
    fn refresh_selection(&mut self, panel: Self::Panel);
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
    let tracers =
        complex && hit.attacker != 0 && h.enemy_target(hit.attacker).is_some_and(|target| h.remember_attacker(target));
    let result = h.calculate(points, damage);
    if result.badly_hurt != 0 {
        h.badly_hurt()
    }
    let points = result.hit_points;
    h.damage_taken(hit.player, damage);
    h.attack_event(hit.attacker, (hit.player > 0).then_some((hit.player, damage)));
    if points > 0 {
        h.damage_effect(points);
        h.impact(!tracers);
        h.store_points(points, complex);
    } else {
        let loss = h.loss(hit.player);
        if matches!(loss.category, 0 | RESOURCE) {
            h.store_points(0, false)
        } else {
            if complex && loss.owner != loss.first && loss.owner != hit.player {
                let buildings = matches!(loss.complex_category, 2 | 0x13 | GATE | 0x18);
                h.record_loss(loss.credited_player, if buildings { 2 } else { 3 });
            }
            h.kill();
            let (kind, target) = h.finish_kill(points);
            if kind == CP_ICBM && points == 0 {
                h.explode(target)
            }
        }
    }
    if let Some(panel) = h.notify_damage(complex) {
        h.refresh_selection(panel)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::{
        cu_fwd_view::{self as fwd, OwnedLiveUnit},
        cu_view::UnitEdit,
        eu_more, host_fwd, rec,
    };

    fn gate_effect(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, carrier: bool) {
        let (target, fx) = rec::with_unit_and_class_in(owner, unit, |w, u, cls| {
            let fx = cls.map_or(0, |c| c.links.mDamageEffect.raw() as u64);
            let target = u.unit.mComplexUnit.and_then(|id| w.units().get(id)).map_or(0, |head| {
                let tail = host_fwd::linked_tail_in(w, head);
                if carrier {
                    w.units().handle_of_opt(tail.complex.mPreviousPart)
                } else {
                    tail.as_handle()
                }
            });
            (target, fx)
        })
        .unwrap_or_default();
        host_fwd::emit_unit_effect(owner, target, fx, false);
    }

    fn react_if_idle(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
        const IDLE: u32 = 5000;
        const UNDER_ATTACK: i32 = 2018;
        let Some(complex) = rec::with_unit_and_class_in(owner, rec::UnitKey::ComplexOf(unit), |world, cx, class| {
            let action = crate::ids::ActionHandle::opt_u64(cx.complex.mCommand);
            if crate::units::script::action_kind_in(&world.scripts, action) != Some(IDLE) {
                return None;
            }
            (crate::units::script::class_action(world, class?, UNDER_ATTACK) != 0).then(|| cx.as_handle())
        })
        .flatten() else {
            return;
        };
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
        type Panel = std::sync::Arc<crate::world::game_hooks::SharedWorld>;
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
        fn enemy_target(&self, attacker: u64) -> Option<Threat> {
            rec::with_world_unit_in(self.owner, self.unit, |world, _, unit| threat(world, unit, attacker))?
        }
        fn remember_attacker(&mut self, threat: Threat) -> bool {
            let target = threat.attacker;
            eu_more::set_last_attacker(&mut eu_more::game::Game::for_owner(self.owner), threat.defender, target);
            react_if_idle(self.owner, self.unit);
            rec::with_unit_and_class_in(self.owner, target, |w, _, cls| {
                cls.and_then(|c| w.shared.graphic_effects.active_fields(c.links.mShotEffect.raw() as u64))
                    .is_some_and(|f| f.mKind as i64 == crate::game_ids::EEEffectKind::kEffect3DTracers as i64)
            })
            .unwrap_or(false)
        }
        fn calculate(&mut self, hit_points: i32, damage: i32) -> crate::combat::EeCombatHitPointsOut {
            use crate::units::cu_records::{Query, RecordQuery};
            let (max_hit_points, trace) = (crate::units::unit_queries::UnitQueries { unit: self.unit, class: 0 })
                .inspect_target_for(self.owner, |t| {
                    (
                        Query::MaxHitPoints.resolve(t.world, self.unit) as i32,
                        crate::combat::captured::FormulaTrace::for_session(&t.world.shared),
                    )
                });
            trace.hit_points(&crate::combat::EeCombatHitPointsIn { hit_points, damage, max_hit_points })
        }
        fn badly_hurt(&mut self) {
            use crate::units::ucx_transports::UnloadPassengers;
            if let Some(unload) = rec::with_unit_and_class_in(self.owner, self.unit, UnloadPassengers::read).flatten() {
                unload.run(&mut crate::units::uc_body::game::Game::for_owner(self.owner));
            }
        }
        fn damage_taken(&mut self, player: u32, damage: i32) {
            crate::units::player_kind::damage_taken(self.owner, self.unit, (player as i32, damage));
        }
        fn attack_event(&mut self, attacker: u64, credit: Option<(u32, i32)>) {
            let credit =
                credit.and_then(|(slot, damage)| Some((crate::ids::PlayerId::new(u8::try_from(slot).ok()?)?, damage)));
            crate::units::player_events::UnitAlert::Attack(attacker).post_with_credit(self.owner, self.unit, credit);
        }
        fn damage_effect(&mut self, points: i32) {
            let Some((effect, gate, input, trace)) = rec::with_unit_and_class_in(self.owner, self.unit, |w, u, c| {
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
                Some((
                    effect,
                    class.fields.mCategory == GATE,
                    input,
                    crate::combat::captured::FormulaTrace::for_session(&w.shared),
                ))
            })
            .flatten() else {
                return;
            };
            if trace.damage_effect(&input) == 0 {
                return;
            }
            if gate {
                gate_effect(self.owner, self.unit, false);
                gate_effect(self.owner, self.unit, true)
            } else {
                host_fwd::emit_unit_effect(self.owner, self.unit, effect, false);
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
        fn store_points(&mut self, points: i32, reset_timers: bool) {
            use crate::units::eu_more::{Game, UnitRecords};
            let edit = if reset_timers { UnitEdit::SurvivedHit(points) } else { UnitEdit::HitPoints(points) };
            Game::for_owner(self.owner).records(|w| edit.apply_in(w, self.unit));
        }
        fn loss(&self, attacker: u32) -> Loss {
            rec::with_unit_and_class_in(self.owner, self.unit, |w, u, c| {
                let cx = u.unit.mComplexUnit.and_then(|id| w.units().get(id));
                let credited_player = u8::try_from(attacker).ok().and_then(crate::ids::PlayerId::new);
                Loss {
                    credited_player: rec::player_handle_in(w, credited_player),
                    category: c.map_or(0, |c| c.fields.mCategory),
                    complex_category: cx.and_then(|cx| w.class(cx.unit.mUnitClass?)).map_or(0, |c| c.fields.mCategory),
                    owner: u.rts.mPlayer.and_then(|id| w.player(id)).map_or(0, |p| p.rts.mPlayerID),
                    first: crate::ids::PlayerId::new(0).and_then(|id| w.player(id)).map_or(0, |p| p.rts.mPlayerID),
                }
            })
            .unwrap_or_default()
        }
        fn record_loss(&mut self, handle: u64, series: i32) {
            if handle != 0 {
                crate::units::player_stats::series(handle, series).raise(self.owner, 1);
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
        type Explosion = crate::units::uu_cases::Attachment;
        fn finish_kill(&mut self, points: i32) -> (u32, Self::Explosion) {
            use crate::units::eu_more::{Game, UnitRecords};
            Game::for_owner(self.owner).records(|world| {
                UnitEdit::HitPoints(points).apply_in(world, self.unit);
                let kind = rec::unit_and_class_in(world, self.unit)
                    .and_then(|(_, class)| class)
                    .map_or(0, |class| class.fields.mUnitType);
                (kind, Self::Explosion::capture(world, self.unit))
            })
        }
        fn explode(&mut self, target: Self::Explosion) {
            target.emit(self.owner, crate::game_ids::EEGraphicEffectID::kGraphicEffectAircraftExplosion, false);
        }
        fn notify_damage(&mut self, complex: bool) -> Option<Self::Panel> {
            // Neither delivery mutates simulation state. Capture both from
            // the same post-explosion unit before posting the minimap ping.
            let (ping, panel) = self.owner.inspect(|world| {
                let panel =
                    if complex { crate::units::eu_body::selected_owner_in(world, self.unit, false) } else { None };
                let ping = damage_ping(world, self.unit);
                (ping, panel)
            });
            if let Some((point, session)) = ping {
                session.minimap.ping(point);
            }
            panel
        }
        fn refresh_selection(&mut self, panel: Self::Panel) {
            host_fwd::post_424(&panel);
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
