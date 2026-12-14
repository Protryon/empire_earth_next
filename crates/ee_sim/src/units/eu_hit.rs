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
}

const RESOURCE: u32 = 1;
const GATE: u32 = 0x19;
const CP_ICBM: u32 = 0x2ee;

fn event_origin(here: (i32, i32), source: Option<(i32, i32)>) -> (i32, i32) {
    source.filter(|&(x, y)| x >= 0 && y >= 0).unwrap_or(here)
}

trait Combatant {
    fn defense(&self) -> Defense;
    fn forward(&mut self, previous: u64, hit: Hit);
    fn adjust_damage(&mut self, damage: i32) -> i32;
    fn enemy_target(&self, attacker: u64) -> Option<u64>;
    fn remember_attacker(&mut self, target: u64) -> bool;
    fn calculate(&mut self, points: i32, damage: i32) -> crate::combat::EeCombatHitPointsOut;
    fn badly_hurt(&mut self);
    fn damage_taken(&mut self, player: u32, damage: i32);
    fn dealt(&mut self, player: u32, damage: i32);
    fn attack_event(&mut self, attacker: u64);
    fn damage_effect(&mut self, points: i32);
    fn impact(&mut self, sparks: bool);
    fn store_points(&mut self, points: i32);
    fn update_timers(&mut self, points: i32);
    fn loss(&self) -> Loss;
    fn record_loss(&mut self, player: u32, series: i32);
    fn kill(&mut self);
    fn kind(&self) -> u32;
    fn explode(&mut self);
    fn current(&self) -> bool;
    fn resource(&self) -> bool;
    fn selected(&self) -> bool;
    fn ping(&mut self);
    fn refresh_selection(&mut self);
}

fn take_hit(h: &mut impl Combatant, hit: Hit) {
    let Defense { complex, previous, visual_only, points } = h.defense();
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
    let damage = if complex && hit.mode != 2 { h.adjust_damage(hit.damage) } else { hit.damage };
    let tracers =
        complex && hit.attacker != 0 && h.enemy_target(hit.attacker).is_some_and(|target| h.remember_attacker(target));
    let result = h.calculate(points, damage);
    if result.badly_hurt != 0 {
        h.badly_hurt()
    }
    let points = result.hit_points;
    h.damage_taken(hit.player, damage);
    if hit.player > 0 {
        h.dealt(hit.player, damage)
    }
    h.attack_event(hit.attacker);
    if points > 0 {
        h.damage_effect(points);
        h.impact(!tracers);
        h.store_points(points);
        if complex {
            h.update_timers(points)
        }
    } else {
        let loss = h.loss();
        if matches!(loss.category, 0 | RESOURCE) {
            h.store_points(0)
        } else {
            if complex && loss.owner != loss.first && loss.owner != hit.player {
                let buildings = matches!(loss.complex_category, 2 | 0x13 | GATE | 0x18);
                h.record_loss(hit.player, if buildings { 2 } else { 3 });
            }
            h.kill();
            h.store_points(points);
            if h.kind() == CP_ICBM && points == 0 {
                h.explode()
            }
        }
    }
    if h.current() && !h.resource() {
        h.ping()
    }
    if complex && h.current() && h.selected() {
        h.refresh_selection()
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::{
        cu_fwd_view::{self as fwd, p, LiveUnit},
        cu_view::UnitEdit,
        eu_more, host_fwd, rec,
    };
    use std::ffi::c_void;

    fn gate_effect(unit: u64, carrier: bool) {
        let (target, fx) = rec::with_unit_and_class(unit, |w, u, cls| {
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
        host_fwd::create_unit_effect(target, fx, None, false);
    }

    fn react_if_idle(unit: u64) {
        const IDLE: u32 = 5000;
        const UNDER_ATTACK: i32 = 2018;
        let script = rec::with_unit_and_class(unit, |w, u, _| {
            let cx = w.units().get(u.unit.mComplexUnit?)?;
            let action = crate::ids::ActionHandle::opt_u64(cx.complex.mCommand);
            if crate::units::script::action_kind_in(&w.scripts, action) != Some(IDLE) {
                return None;
            }
            Some(w.class(cx.unit.mUnitClass?)?.links.mAIScript.raw() as u64)
        })
        .flatten();
        if !script.is_some_and(|s| crate::units::script::ee_units_script_find(s, UNDER_ATTACK) != 0) {
            return;
        }
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::default(),
            rec::complex_handle(unit),
            i64::from(UNDER_ATTACK),
        );
        let complex = rec::complex_handle(unit);
        crate::units::uck_kinds::game::ee_units_uck_call(
            crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED,
            p(rec::unit_class_handle(complex)),
            p(complex),
            0,
            0,
            0,
            0.0,
        );
    }

    impl Combatant for LiveUnit {
        fn defense(&self) -> Defense {
            rec::with_unit_and_class(self.0, |w, u, _| {
                let cx = u.unit.mComplexUnit.and_then(|id| w.units().get(id));
                let cinematic = crate::world::WorldView::from_world(w).is_some_and(|v| v.fields().get().mInCinematic);
                let disabled =
                    cx.is_some_and(|x| x.complex.mIsDisabled && !matches!(x.complex.mDisabledReason, 0x1a | 0x1c));
                Defense {
                    complex: cx.is_some(),
                    previous: w.units().handle_of_opt(cx.and_then(|x| x.complex.mPreviousPart)),
                    visual_only: cinematic || disabled,
                    points: u.unit.mHitPoints,
                }
            })
            .unwrap_or_default()
        }
        fn forward(&mut self, previous: u64, hit: Hit) {
            take_hit(&mut LiveUnit(previous), hit)
        }
        fn adjust_damage(&mut self, damage: i32) -> i32 {
            let value = crate::world::game_hooks::area_records()
                .apply_modifiers(rec::complex_handle(self.0), crate::tech::area_records::Modifier::Damage(damage));
            let (positive, negative) =
                rec::with_complex_unit(self.0, |u| (u.complex.mPositiveMorale, u.complex.mNegativeMorale))
                    .unwrap_or_default();
            let rules = &crate::tech::civ::rules().combat;
            crate::combat::captured::ee_combat_morale_captured(&crate::combat::EeCombatMoraleIn {
                value,
                positive,
                negative,
                positive_share: rules.positive_morale,
                negative_share: rules.negative_morale,
            })
        }
        fn enemy_target(&self, attacker: u64) -> Option<u64> {
            let owner = rec::with_unit_and_class(self.0, |w, u, _| {
                let other = rec::unit_in(w, attacker)?;
                other.rts.mTileNode?;
                let mine = w.player(u.rts.mPlayer?)?;
                let theirs = w.player(other.rts.mPlayer?)?;
                if std::ptr::eq(mine, theirs) || mine.saved.mEnemies[theirs.raw_id() as usize] == 0 {
                    return None;
                }
                Some(w.units().handle_of_opt(
                    other.unit.mComplexUnit.and_then(|id| w.units().get(id)).and_then(|cx| cx.complex.mOwner),
                ))
            })??;
            let candidate = if owner == 0 { attacker } else { owner };
            if crate::units::uu_ffi::ee_units_uu_targetable(self.0, rec::unit_class_handle(candidate), 0) == 0 {
                return None;
            }
            let target = if owner == 0 { rec::complex_handle(attacker) } else { owner };
            (target != 0).then_some(target)
        }
        fn remember_attacker(&mut self, target: u64) -> bool {
            eu_more::set_last_attacker(&mut eu_more::game::Game, rec::complex_handle(self.0), target);
            react_if_idle(self.0);
            rec::with_unit_and_class(target, |w, _, cls| {
                cls.and_then(|c| w.shared.graphic_effects.active_fields(c.links.mShotEffect.raw() as u64))
                    .is_some_and(|f| f.mKind as i64 == crate::game_ids::EEEffectKind::kEffect3DTracers as i64)
            })
            .unwrap_or(false)
        }
        fn calculate(&mut self, hit_points: i32, damage: i32) -> crate::combat::EeCombatHitPointsOut {
            let max_hit_points = rec::with_unit_stats(self.0, |s| s.mMaxHitPoints).unwrap_or_default();
            crate::combat::captured::ee_combat_hit_points_captured(&crate::combat::EeCombatHitPointsIn {
                hit_points,
                damage,
                max_hit_points,
            })
        }
        fn badly_hurt(&mut self) {
            use crate::units::kinds::{class_kinds_of, EE_CLASS_KIND_LAND_TRANSPORT};
            if rec::with_unit_class(self.0, |_, c| {
                class_kinds_of(c.fields.mCategory) & EE_CLASS_KIND_LAND_TRANSPORT != 0
            })
            .unwrap_or(false)
            {
                crate::units::ucx_transports::badly_hurt(&mut crate::units::uc_body::game::Game::default(), self.0);
            }
        }
        fn damage_taken(&mut self, player: u32, damage: i32) {
            crate::units::player_kind::damage_taken(fwd::owner(self.0), player as i32, damage, self.0);
        }
        fn dealt(&mut self, player: u32, damage: i32) {
            let Some(pid) = u8::try_from(player).ok().and_then(crate::ids::PlayerId::new) else { return };
            let computer = crate::world::game_hooks::with_world(|w| {
                let count = crate::world::WorldView::from_world(w)?.rts().get().mNumPlayers;
                if player >= count {
                    return None;
                }
                let p = w.player(pid)?;
                p.computer()?.objects.mUnitsState?;
                Some(p.objects.mComputerPlayer.raw() as u64)
            });
            if let Some(id) = computer.filter(|&id| id != 0 && self.0 != 0) {
                crate::ai::units_bind::ee_ai_units_on_dealt(id, damage, self.0);
            }
        }
        fn attack_event(&mut self, attacker: u64) {
            let Some((player, (x, y), from)) = rec::with_world_unit(self.0, |w, u| {
                let here = (u.rts.mTileX, u.rts.mTileY);
                let other = rec::unit_in(w, attacker);
                let owner = other
                    .filter(|o| o.rts.mTileNode.is_some())
                    .and_then(|o| w.units().get(o.unit.mComplexUnit?))
                    .and_then(|cx| w.units().get(cx.complex.mOwner?));
                let source = owner.and_then(|o| w.units().get(o.complex.mContainer?)).or(owner).or(other);
                let from = event_origin(here, source.map(|o| (o.rts.mTileX, o.rts.mTileY)));
                (u.rts.mPlayer, here, from)
            }) else {
                return;
            };
            if i64::from(x) != crate::units::eu_body::OFF_MAP {
                host_fwd::add_event(rec::player_handle(player), x, y, from, 1, -1);
            }
        }
        fn damage_effect(&mut self, points: i32) {
            let Some((effect, gate, input)) = rec::with_unit_and_class(self.0, |w, u, c| {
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
                Some((effect, class.fields.mCategory == GATE, input))
            })
            .flatten() else {
                return;
            };
            if crate::combat::captured::ee_combat_damage_effect_captured(&input) == 0 {
                return;
            }
            if gate {
                gate_effect(self.0, false);
                gate_effect(self.0, true)
            } else {
                fwd::unit_effect(self.0, effect, false)
            }
        }
        fn impact(&mut self, sparks: bool) {
            let effect = rec::with_unit_class(self.0, |_, c| {
                if sparks && !c.links.mImpactSparksEffect.is_null() {
                    c.links.mImpactSparksEffect.raw() as u64
                } else {
                    c.links.mImpactBloodEffect.raw() as u64
                }
            })
            .unwrap_or_default();
            if effect != 0 {
                fwd::unit_effect(self.0, effect, false)
            }
        }
        fn store_points(&mut self, points: i32) {
            UnitEdit::HitPoints(points).apply(self.0)
        }
        fn update_timers(&mut self, points: i32) {
            let (search, flight) = rec::with_unit_and_class(self.0, |w, u, _| {
                let cx = w.units().get(u.unit.mComplexUnit?)?;
                let airborne = w.class(cx.unit.mUnitClass?).is_some_and(|c| matches!(c.fields.mCategory, 3 | 0x22));
                Some((
                    cx.complex.mTargetSearchTimer != 0,
                    airborne && cx.complex.mAmmunition > 0 && points == 1 && cx.complex.mFlightTime != 0,
                ))
            })
            .flatten()
            .unwrap_or_default();
            if search {
                UnitEdit::ClearTargetSearchTimer.apply(self.0)
            }
            if flight {
                UnitEdit::ClearFlightTime.apply(self.0)
            }
        }
        fn loss(&self) -> Loss {
            rec::with_unit_and_class(self.0, |w, u, c| {
                let cx = u.unit.mComplexUnit.and_then(|id| w.units().get(id));
                Loss {
                    category: c.map_or(0, |c| c.fields.mCategory),
                    complex_category: cx.and_then(|cx| w.class(cx.unit.mUnitClass?)).map_or(0, |c| c.fields.mCategory),
                    owner: u.rts.mPlayer.and_then(|id| w.player(id)).map_or(0, |p| p.rts.mPlayerID),
                    first: crate::ids::PlayerId::new(0).and_then(|id| w.player(id)).map_or(0, |p| p.rts.mPlayerID),
                }
            })
            .unwrap_or_default()
        }
        fn record_loss(&mut self, player: u32, series: i32) {
            let Some(pid) = u8::try_from(player).ok().and_then(crate::ids::PlayerId::new) else { return };
            let handle = crate::world::game_hooks::with_world(|w| w.player_handle(pid));
            if handle != 0 {
                crate::units::player_stats::player_record(handle, 1, i64::from(series), 1);
            }
        }
        fn kill(&mut self) {
            if fwd::mark_dying_is_complex(self.0) {
                crate::units::cu_body::kill(
                    &mut crate::units::cu_body::game::Game::default(),
                    self.0,
                    true,
                    false,
                    false,
                );
            } else {
                crate::units::eu_body::game::kill(self.0, true, false, false)
            }
        }
        fn kind(&self) -> u32 {
            rec::with_unit_class(self.0, |_, c| c.fields.mUnitType).unwrap_or_default()
        }
        fn explode(&mut self) {
            fwd::unit_effect(self.0, host_fwd::graphic_effect(207), false)
        }
        fn current(&self) -> bool {
            LiveUnit::current(self)
        }
        fn selected(&self) -> bool {
            LiveUnit::selected(self)
        }
        fn resource(&self) -> bool {
            rec::with_unit_class(self.0, |_, c| c.fields.mCategory == RESOURCE).unwrap_or(false)
        }
        fn ping(&mut self) {
            let pt = rec::with_unit(self.0, |u| [u.rts.mTileX as f32, u.rts.mTileY as f32]).unwrap_or_default();
            crate::world::game_hooks::shared().minimap.ping(pt);
        }
        fn refresh_selection(&mut self) {
            host_fwd::post_424();
        }
    }
    pub(crate) fn run_take_hit((unit, attacker): (u64, u64), damage: i64, player: u32, mode: i64) {
        take_hit(&mut LiveUnit(unit), Hit { attacker, damage: damage as i32, player, mode });
    }
    pub fn ee_units_eu_take_hit(unit: *mut c_void, attacker: *mut c_void, damage: i64, player: u32, mode: i64) {
        run_take_hit((unit as usize as u64, attacker as usize as u64), damage, player, mode);
    }
}

#[cfg(test)]
#[path = "eu_hit_tests.rs"]
mod tests;
