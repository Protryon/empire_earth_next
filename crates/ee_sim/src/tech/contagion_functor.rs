//! The contagion functors (`EEFireFunctor.cpp`, `EELeprosyFunctor.cpp`, `EEPlagueFunctor.cpp`,
//! `EEAreaEffectFunctor.cpp`, `EEAEExtraDamageFunctor.cpp`, `EEAEMindControlFunctor.cpp`; 0xac7b9..0xacb75 and
//! 0xb6bd1..0xb70cc) as one record, [`EeContagionFunctorFields`], keyed by the functor's kind (the
//! `EE_CALAMITY_FUNCTOR_*` the class's `Initialize` made, [`crate::calamity_class::functor_kind`]).
//!
//! - [`EeContagionFunctorFields::new`]: the numbers each kind's constructor stored, from its class's record (what `Initialize` passed);
//! - [`EeContagionFunctorFields::params`]: the getters the helper's update reads (`GetSpreadTime`, `GetChance`, `GetRadius`, `SkipsSpread`,
//!   `InfectsAlliesOnly`), each kind's override or the base's default;
//! - [`EeContagionFunctorFields::discrete_time`]: `Update`'s discrete update time;
//!   [`EeContagionFunctorFields::apply_damage`]: `Apply`'s damage by kind (the arithmetic
//!   is [`crate::contagion`]'s).
//!
//! The owning simulation applies unit flags, damage and orders, and issues
//! presentation requests after releasing the affected unit's records.

// the record keeps the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::tech::calamity_class::{
    EeCalamityClassFields, EE_CALAMITY_FUNCTOR_AREA, EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE, EE_CALAMITY_FUNCTOR_FIRE,
    EE_CALAMITY_FUNCTOR_LEPROSY, EE_CALAMITY_FUNCTOR_MIND_CONTROL, EE_CALAMITY_FUNCTOR_PLAGUE,
};
use crate::tech::contagion::{
    area_damage, leprosy_damage, tick_damage, EeContagionParams, EE_CONTAGION_ALLIES_ONLY,
    EE_CONTAGION_BLOCKED_BY_IMMUNITY, EE_CONTAGION_SKIPS_SPREAD,
};

/// A functor's numbers (the six classes' members, each under its C++ name; the plague's `mDamageTime` and the area
/// effects' `mUpdateTime` are `mSpreadTime`, the area effects' unit set `mValue` is `mUnitSet`, the extra damage's
/// flag `mFlag`). Its graphic links belong to [`ContagionFunctor`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeContagionFunctorFields {
    /// The functor's kind (`EE_CALAMITY_FUNCTOR_*`).
    pub mKind: u32,
    /// The spread radius (the fire's, the plague's).
    pub mRadius: f32,
    /// The spread chance (the fire's, the plague's).
    pub mChance: f32,
    /// The fire's burn: hundredths of the unit's maximum hit points burnt at once.
    pub mBurn: i32,
    /// The damage per discrete update (the area effects': the factor of the unit's attack stat).
    pub mDamage: i32,
    /// The discrete update time (the fire's and the leprosy's spread time, the plague's damage time, the area
    /// effects' update time).
    pub mSpreadTime: u32,
    /// The unit set it can infect.
    pub mUnitSet: u32,
    /// `TakeHit`'s mode: 2 when the class is blocked by immunity, else 3.
    pub mMode: i32,
    /// The calamity's discrete updates of this helper update (`Update`).
    pub mUpdates: u32,
    /// The extra damage's flag: the pulse cannon effect, else the battle cry.
    pub mFlag: bool,
}

/// What `Apply` does to a unit ([`EeContagionFunctorFields::apply_damage`]): whether it hits and the damage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeContagionFunctorHit {
    /// The unit takes a hit.
    pub hits: bool,
    /// Its damage.
    pub damage: i32,
}

impl EeContagionFunctorFields {
    /// The functor of `kind` for the class (`Initialize`'s `new`, its arguments from the class's record; `mode`: 2 when
    /// the class is blocked by immunity, else 3). The mind control and the extra damage pass no damage and no update
    /// time to their area effect base.
    pub fn new(class: &EeCalamityClassFields, kind: u32) -> Self {
        let mut f = EeContagionFunctorFields {
            mKind: kind,
            mUnitSet: class.mUnitSet,
            mMode: if class.mIsBlockedByImmunity { 2 } else { 3 },
            ..EeContagionFunctorFields::default()
        };
        match kind {
            EE_CALAMITY_FUNCTOR_AREA => {
                f.mDamage = class.mDamageFactor;
                f.mSpreadTime = class.mSpreadTime as u32;
            }
            EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE => f.mFlag = class.mFunctorFlag,
            EE_CALAMITY_FUNCTOR_FIRE => {
                f.mBurn = class.mBurn;
                f.mRadius = class.mRadius;
                f.mChance = class.mChance;
                f.mDamage = class.mDamage;
                f.mSpreadTime = class.mSpreadTime as u32;
            }
            EE_CALAMITY_FUNCTOR_LEPROSY => {
                f.mDamage = class.mDamage;
                f.mSpreadTime = class.mSpreadTime as u32;
            }
            EE_CALAMITY_FUNCTOR_PLAGUE => {
                f.mRadius = class.mRadius;
                f.mChance = class.mChance;
                f.mDamage = class.mDamage;
                f.mSpreadTime = class.mSpreadTime as u32;
            }
            _ => {}
        }
        f
    }

    /// What the helper's update reads of the functor: the fire's spread time, chance and radius; the plague's 1000 ms,
    /// chance and radius; 0 for the others (the base's defaults). The leprosy and the area effects skip the spread; the
    /// plague infects enemies too.
    pub fn params(&self, blocked_by_immunity: bool) -> EeContagionParams {
        let spreads = matches!(self.mKind, EE_CALAMITY_FUNCTOR_FIRE | EE_CALAMITY_FUNCTOR_PLAGUE);
        let skips = matches!(
            self.mKind,
            EE_CALAMITY_FUNCTOR_LEPROSY
                | EE_CALAMITY_FUNCTOR_AREA
                | EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE
                | EE_CALAMITY_FUNCTOR_MIND_CONTROL
        );
        EeContagionParams {
            spread_time: match self.mKind {
                EE_CALAMITY_FUNCTOR_FIRE => self.mSpreadTime as u32,
                EE_CALAMITY_FUNCTOR_PLAGUE => 1000,
                _ => 0,
            },
            chance: if spreads { self.mChance } else { 0.0 },
            radius: if spreads { self.mRadius } else { 0.0 },
            flags: (if skips { EE_CONTAGION_SKIPS_SPREAD } else { 0 })
                | (if self.mKind != EE_CALAMITY_FUNCTOR_PLAGUE { EE_CONTAGION_ALLIES_ONLY } else { 0 })
                | (if blocked_by_immunity { EE_CONTAGION_BLOCKED_BY_IMMUNITY } else { 0 }),
        }
    }

    /// `Update`'s discrete update time for the calamity (`mDiscreteUpdateTime = ...`): the stored time converted as its
    /// C++ member's type (the area effects' `long mUpdateTime`, the others' `unsigned long`).
    pub fn discrete_time(&self) -> f32 {
        match self.mKind {
            EE_CALAMITY_FUNCTOR_AREA | EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE | EE_CALAMITY_FUNCTOR_MIND_CONTROL => {
                self.mSpreadTime as i32 as f32
            }
            _ => self.mSpreadTime as f32,
        }
    }

    /// `Apply`'s hit on a unit with `hit_points` and attack stat `attack`, only after a discrete update: the fire's and
    /// the plague's tick (whatever it is), the leprosy's (never below 1 hit point left) and the area effect's (times the
    /// attack stat) when above 1; none for the mind control and the extra damage.
    pub fn apply_damage(&self, hit_points: i32, attack: f32) -> EeContagionFunctorHit {
        if self.mUpdates == 0 {
            return EeContagionFunctorHit::default();
        }
        let (damage, updates) = (self.mDamage as i32, self.mUpdates as u32);
        let damage = match self.mKind {
            EE_CALAMITY_FUNCTOR_FIRE | EE_CALAMITY_FUNCTOR_PLAGUE => {
                return EeContagionFunctorHit { hits: true, damage: tick_damage(damage, updates) }
            }
            EE_CALAMITY_FUNCTOR_LEPROSY => leprosy_damage(damage, updates, hit_points),
            EE_CALAMITY_FUNCTOR_AREA => area_damage(damage, updates, attack),
            _ => 0,
        };
        EeContagionFunctorHit { hits: damage != 0, damage }
    }
}

/// The class owns these three graphic links. Copy the values before calling into
/// combat or presentation so a nested infection cannot retain a class borrow.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContagionFunctor {
    pub fields: EeContagionFunctorFields,
    pub effects: [usize; 3],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Cast {
    pub caster: u64,
    pub player: u32,
    pub target: ee_base::math::types::Ge3DPoint,
}

impl ContagionFunctor {
    pub fn from_fields(class: &EeCalamityClassFields, fields: EeContagionFunctorFields) -> Self {
        let effects = match fields.mKind {
            EE_CALAMITY_FUNCTOR_FIRE => [class.mGraphicEffect2 as usize, 0, 0],
            EE_CALAMITY_FUNCTOR_MIND_CONTROL => [class.mGraphicEffect3 as usize, 0, 0],
            EE_CALAMITY_FUNCTOR_AREA => [0, class.mGraphicEffect2 as usize, class.mGraphicEffect3 as usize],
            _ => [0; 3],
        };
        Self { fields, effects }
    }

    pub fn can_infect_in(&self, world: &crate::World, unit: u64) -> bool {
        crate::units::UnitMembership { unit, index: self.fields.mUnitSet as usize }.resolve(world)
    }

    pub fn update(&mut self, elapsed: f32, calamity: &mut super::calamity_record::EeCalamityFields) {
        let period = self.fields.discrete_time();
        calamity.mDiscreteUpdateTime = period;
        let step = super::contagion::discrete_updates(calamity.mTimeElapsedSinceLastUpdate + elapsed, period);
        calamity.mTimeElapsedSinceLastUpdate = step.elapsed;
        self.fields.mUpdates = step.updates;
    }
}

use crate::ids::UnitId;
use crate::world::effects::{EffectPlace, EffectRequest};
use crate::World;

fn unit_effect(unit: u64, graphic: usize) -> EffectRequest<'static> {
    EffectRequest {
        graphic_effect: graphic as u64,
        place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
    }
}

#[derive(Clone, Copy)]
struct Victim {
    key: UnitId,
    complex: Option<UnitId>,
}

impl Victim {
    fn read(world: &World, unit: u64) -> Option<Self> {
        let key = world.units().id_of_handle(unit)?;
        Some(Self { key, complex: world.units().get(key)?.unit.mComplexUnit })
    }

    fn class(self, world: &World) -> Option<&crate::world::UnitClass> {
        world.class(world.units().get(self.key)?.unit.mUnitClass?)
    }
}

/// Follow-up actions run only after the infection's presentation request
/// has been delivered. Keep generational IDs across that boundary.
#[derive(Debug, PartialEq)]
enum AfterInfection {
    Done,
    Fire { damage: i32, ignite: Option<u64> },
    Plague,
    Morale,
    MindControl,
}

impl ContagionFunctor {
    fn infect_in(self, world: &mut World, victim: Victim, unit: u64, cast: Cast) -> AfterInfection {
        use ee_base::math::um::floor;
        use AfterInfection::*;
        let kind = self.fields.mKind;
        let show = |world: &mut World, graphic| {
            if graphic != 0 {
                world.emit_effect(unit_effect(unit, graphic));
            }
        };
        match kind {
            EE_CALAMITY_FUNCTOR_FIRE => {
                let max_hp = world
                    .units()
                    .get(victim.key)
                    .and_then(|u| world.upgrade(u.unit.mStats?.raw_u64()))
                    .map_or(0, |stats| stats.fields.mMaxHitPoints);
                let ignite = victim.complex.and_then(|id| world.units_mut().get_mut(id)).and_then(|cx| {
                    cx.complex.mIsDeletable = false;
                    (cx.complex.mFireEffect.mValue == 0).then(|| cx.as_handle())
                });
                Fire { damage: crate::tech::contagion::fire_burn(self.fields.mBurn, max_hp), ignite }
            }
            EE_CALAMITY_FUNCTOR_LEPROSY | EE_CALAMITY_FUNCTOR_PLAGUE => {
                if let Some(class) = victim.class(world) {
                    let links = &class.links;
                    let graphic =
                        if kind == EE_CALAMITY_FUNCTOR_LEPROSY { links.mLeprosyEffect } else { links.mPlagueEffect };
                    show(world, graphic.raw());
                }
                if kind == EE_CALAMITY_FUNCTOR_PLAGUE {
                    Plague
                } else {
                    Done
                }
            }
            EE_CALAMITY_FUNCTOR_AREA if self.effects[1] != 0 => {
                let mut at = cast.target;
                at.z = world
                    .map()
                    .and_then(|map| {
                        let tile = map.tile(i64::from(floor(at.x)), i64::from(floor(at.y)))?;
                        Some(if matches!(tile.terrain_type(), 1 | 10) { 0. } else { map.terrain.mesh_z(at.x, at.y) })
                    })
                    .unwrap_or(0.);
                world.emit_effect(EffectRequest {
                    graphic_effect: self.effects[1] as u64,
                    place: EffectPlace::UnitToPoint { unit, at, goal_index: 0 },
                });
                Done
            }
            EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE => {
                let Some(graphic) = self.morale_graphic(world, victim, unit, cast.caster) else { return Done };
                show(world, graphic);
                Morale
            }
            EE_CALAMITY_FUNCTOR_MIND_CONTROL => {
                show(world, self.effects[0]);
                MindControl
            }
            _ => Done,
        }
    }

    fn morale_graphic(self, world: &World, victim: Victim, unit: u64, caster: u64) -> Option<usize> {
        if caster != 0 {
            let player = |handle| {
                let slot = world.units().get_by_handle(handle)?.rts.mPlayer?;
                world.player_by_handle(world.player_handle(slot))
            };
            let caster = player(caster)?;
            let target = player(unit)?;
            if std::ptr::eq(caster, target) || *caster.saved.mEnemies.get(target.rts.mPlayerID as usize)? == 0 {
                return None;
            }
        }
        let links = &victim.class(world)?.links;
        Some(if self.fields.mFlag { links.mPulseCannonEffect } else { links.mBattleCryEffect }.raw())
    }
}

/// Unit commands cross back into combat and can run another helper.
#[derive(Debug, PartialEq)]
enum FollowUp {
    Hit(i32),
    Disable(u64),
}

impl Victim {
    fn carried(self, world: &World) -> bool {
        self.complex.and_then(|id| world.units().get(id)).is_some_and(|cx| {
            crate::units::cu_inline::outermost_carrier(world.units(), cx).as_handle() != cx.as_handle()
        })
    }

    /// Resume against the same generation after the graphic has been delivered.
    /// A pending fire may have boarded a carrier while the effect was created.
    fn finish_in(
        self,
        world: &mut World,
        after: AfterInfection,
        fire: Option<crate::world::effects::EffectHandle>,
    ) -> Option<FollowUp> {
        let complex = self.complex.and_then(|id| world.units_mut().get_mut(id));
        match after {
            AfterInfection::Done => {}
            AfterInfection::Fire { damage, .. } => {
                if let (Some(cx), Some(handle)) = (complex, fire) {
                    cx.complex.mFireEffect.mValue = handle.0;
                }
                return (!self.carried(world)).then_some(FollowUp::Hit(damage));
            }
            AfterInfection::Plague => complex?.complex.mIsDeletable = false,
            AfterInfection::Morale => {
                let cx = &mut complex?.complex;
                cx.mNegativeMorale = cx.mNegativeMorale.wrapping_add(1);
            }
            AfterInfection::MindControl => return Some(FollowUp::Disable(complex?.as_handle())),
        }
        None
    }
}

#[cfg(not(test))]
pub use live::clear_orders;

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::units::{cu_body, cu_life, cu_misc, cu_world, eu_hit, uck_kinds};
    use crate::world::effects::EffectHandle;
    use crate::world::game_hooks::GameWorld;
    use crate::world::outputs::ContagionEvent;

    pub fn clear_orders(owner: &dyn GameWorld, unit: u64) {
        let mut game = cu_body::game::Game::for_owner(owner);
        cu_world::clear_build_targets(&mut game, unit);
        let mut i = 0;
        while owner.inspect(|world| {
            world.units().get_by_handle(unit).is_some_and(|u| {
                u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && i < u.goal_queues().len()
            })
        }) {
            cu_misc::clear_goal_queue(&mut game, unit, i as i64);
            i += 1;
        }
        cu_life::clear_goals(&mut game, unit, 0);
        cu_misc::set_disabled(&mut game, unit, false, 0);
    }

    fn show(owner: &dyn GameWorld, unit: u64, graphic: usize) {
        if graphic != 0 {
            owner.emit_effect(unit_effect(unit, graphic));
        }
    }

    impl Victim {
        // Capture is an observable output. Deliver it before applying the
        // infection or cure, then re-resolve the victim's retained IDs.
        fn begin(owner: &dyn GameWorld, unit: u64, event: impl FnOnce(u32) -> ContagionEvent) -> Option<Self> {
            owner.update(|world| {
                let victim = Self::read(world, unit)?;
                let id = world.units().get(victim.key)?.rts.mUnitID;
                world.contagion_event(event(id));
                Some(victim)
            })
        }

        fn hit(self, owner: &dyn GameWorld, cast: Cast, damage: i32, fields: EeContagionFunctorFields) {
            let Some(unit) = owner.update(|world| {
                let unit = world.units().get(self.key)?;
                let (handle, id) = (unit.as_handle(), unit.rts.mUnitID);
                world.contagion_event(ContagionEvent::Damage { id, damage });
                Some(handle)
            }) else {
                return;
            };
            eu_hit::game::run_take_hit(
                owner,
                (unit, cast.caster),
                i64::from(damage),
                cast.player,
                i64::from(fields.mMode),
            );
        }
    }

    impl ContagionFunctor {
        fn finish_infection(self, owner: &dyn GameWorld, victim: Victim, cast: Cast, after: AfterInfection) {
            let fire = match after {
                AfterInfection::Done => return,
                AfterInfection::Fire { ignite: Some(cx), .. } => {
                    Some(owner.create_effect(unit_effect(cx, self.effects[0])).handle)
                }
                _ => None,
            };
            match owner.update(|world| victim.finish_in(world, after, fire)) {
                None => {}
                Some(FollowUp::Hit(damage)) => victim.hit(owner, cast, damage, self.fields),
                Some(FollowUp::Disable(cx)) => {
                    let mut game = cu_body::game::Game::for_owner(owner);
                    cu_misc::set_disabled(&mut game, cx, true, 0x1a);
                    cu_misc::halt(&mut game, cx);
                }
            }
        }

        pub fn infect(self, owner: &dyn GameWorld, unit: u64, cast: Cast) {
            let Some(victim) = Victim::begin(owner, unit, |id| ContagionEvent::Infect { id }) else { return };
            let after = owner.update(|world| self.infect_in(world, victim, unit, cast));
            self.finish_infection(owner, victim, cast, after);
        }

        /// Return the freed unit only for mind control. All other cures are
        /// complete once their flags and any fire cancellation have committed.
        fn cure_in(self, world: &mut World, victim: Victim) -> Option<(u64, bool)> {
            let kind = self.fields.mKind;
            match kind {
                EE_CALAMITY_FUNCTOR_FIRE | EE_CALAMITY_FUNCTOR_PLAGUE => {
                    let deletable = victim.class(world)?.fields.mIsDeletable;
                    let cx = world.units_mut().get_mut(victim.complex?)?;
                    cx.complex.mIsDeletable = deletable;
                    if kind == EE_CALAMITY_FUNCTOR_FIRE {
                        let handle = std::mem::take(&mut cx.complex.mFireEffect.mValue);
                        if handle != 0 {
                            world.finish_fire(EffectHandle(handle));
                        }
                    }
                }
                EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE => {
                    let cx = &mut world.units_mut().get_mut(victim.complex?)?.complex;
                    cx.mNegativeMorale = cx.mNegativeMorale.wrapping_sub(1);
                }
                EE_CALAMITY_FUNCTOR_MIND_CONTROL => {
                    let cx = world.units().get(victim.complex?)?;
                    return Some((cx.as_handle(), cx.unit.mHitPoints > 0));
                }
                _ => {}
            }
            None
        }

        pub fn cure(self, owner: &dyn GameWorld, unit: u64) {
            if matches!(self.fields.mKind, EE_CALAMITY_FUNCTOR_LEPROSY | EE_CALAMITY_FUNCTOR_AREA) {
                return;
            }
            let Some(victim) = Victim::begin(owner, unit, |id| ContagionEvent::Cure { id }) else { return };
            let Some((cx, alive)) = owner.update(|world| self.cure_in(world, victim)) else { return };
            let mut game = cu_body::game::Game::for_owner(owner);
            if alive {
                clear_orders(owner, cx);
                cu_body::start_action(&mut game, cx, 5000);
                if let Some(class) = owner.inspect(|w| victim.class(w).map(|k| k.as_handle())) {
                    uck_kinds::game::action_changed_in(owner, class, cx);
                }
            } else {
                cu_misc::set_disabled(&mut game, cx, false, 0);
            }
        }

        pub fn apply(self, owner: &dyn GameWorld, unit: u64, cast: Cast) {
            let kind = self.fields.mKind;
            let Some((victim, hit)) = owner.update(|world| {
                let victim = Victim::read(world, unit)?;
                if kind == EE_CALAMITY_FUNCTOR_FIRE {
                    if let Some(cx) = victim.complex.and_then(|id| world.units_mut().get_mut(id)) {
                        cx.complex.mIsDeletable = false;
                    }
                    if victim.carried(world) {
                        return None;
                    }
                }
                let row = world.units().get(victim.key)?;
                let attack = if kind == EE_CALAMITY_FUNCTOR_AREA {
                    row.unit.mStats.and_then(|id| world.upgrade(id.raw_u64())).map_or(0., |stats| stats.fields.mAttack)
                } else {
                    0.
                };
                Some((victim, self.fields.apply_damage(row.unit.mHitPoints, attack)))
            }) else {
                return;
            };
            if hit.hits {
                if kind == EE_CALAMITY_FUNCTOR_AREA {
                    show(owner, unit, self.effects[2]);
                }
                victim.hit(owner, cast, hit.damage, self.fields);
            }
            if kind == EE_CALAMITY_FUNCTOR_PLAGUE {
                self.finish_infection(owner, victim, cast, AfterInfection::Plague);
            }
        }
    }
}

#[cfg(test)]
#[path = "contagion_functor_tests.rs"]
mod tests;
