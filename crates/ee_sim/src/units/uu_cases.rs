//! Unit utility record queries and edits. Other operations fall through to the callback hosts.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![cfg_attr(test, allow(dead_code))] // the hooks are the game hosts' (not(test))
// an arm's constant that is not in scope would bind everything: refuse it
#![deny(non_snake_case, unreachable_patterns)]

use crate::units::rec::{player_handle_in, unit_in, unit_mut_in};
use crate::World;

/// Decode host opcodes before taking a world borrow. Unknown operations fall through to the
/// other hosts without entering the arena. Linked records are resolved within the same read.
#[derive(Clone, Copy)]
enum Field {
    ChainFirst,
    SightEnabled,
    SightReady,
    WorldUnit(u32, Option<u32>),
    PowerSet(i32, usize),
    SamePlayer(u64),
    EnemyOf(u64),
    Player,
    Complex,
    HasComplex,
    Class,
    ClassAt(i64),
    WeightAt(i64),
    ModelAt(i64),
    DamageEffect,
    TileNeighbor { next: bool },
    HitPoints,
    Disabled,
    Launcher,
    Goal,
    Id,
    SignedId,
    MinRange,
    Melee,
    ShootsHigh,
    FiresOverWalls,
    X,
    Y,
    SkipsCheck,
    Weapon,
    Built,
    MaxHp,
    LaunchSpeed,
    TurretAngle(usize),
    ProjectileAcceleration,
    HealThreshold,
    Purchased(Option<usize>),
    SetCount,
    SetContains(usize),
    UpgradeOverWalls,
    FiringHigh,
    Animation,
    WonderSet,
    ClassType,
    ComplexBuilt,
    HitFraction,
    Wall,
    Tower,
    Category,
    GateSidePart,
    PreviousPart,
    ProductionTime,
    NextPart,
    Paid,
    Technology,
    CollisionState,
    Domains,
    Height,
    TileSize,
    AmmoType,
    ClassShootsHigh,
    LastResource,
    UnitType,
    Deletable,
    Resource,
    Capacity,
    CargoRoom,
    PlainWall,
    UnitCategory,
    ComplexCommand,
    ComplexAnimation,
    ComplexHp,
    ComplexMaxHp,
    Scale,
}

fn read_field(field: Field, a: u64) -> i64 {
    crate::world::game_hooks::with_world(|w| field.read_in(w, a))
}

pub(super) fn change_chain(unit: u64, change: super::placement::Change) {
    edit_field(Edit::Chain(change), unit);
}
pub(crate) fn chain_first() -> u64 {
    read_field(Field::ChainFirst, 0) as u64
}

/// Whether visibility updates are permitted during the current phase.
pub fn sight_updates_enabled() -> bool {
    read_field(Field::SightEnabled, 0) != 0
}

/// Suspend updates during load or editing without changing player visibility.
pub fn set_sight_updates(enabled: bool) {
    edit_field(Edit::SightEnabled(enabled), 0);
}

/// Resolve the unit, owner, sight radius and switch in a single world read.
pub(super) fn sight_ready(unit: u64) -> i64 {
    read_field(Field::SightReady, unit)
}

pub(super) fn gate_side_part(unit: u64) -> i64 {
    read_field(Field::GateSidePart, unit)
}

pub(super) fn class_type(class: u64) -> i32 {
    read_field(Field::ClassType, class) as i32
}

/// The same class tech drives both the production check and payment.
pub(super) fn class_technology(class: u64) -> i32 {
    read_field(Field::Technology, class) as i32
}

/// Resolve the civilization power and its linked unit set before releasing the world.
pub(super) fn power_set(power: i32, missing: usize) -> i64 {
    read_field(Field::PowerSet(power, missing), 0)
}

/// Resolve the RTS id via its owning player's hash bucket. During reload the
/// header may point at a staged player, so use the actual slot in mPlayers.
pub(crate) fn world_unit_in(w: &World, id: u32) -> u64 {
    let Some(view) = crate::world::WorldView::from_world(w) else { return 0 };
    let index = (id >> 24) as usize;
    if index as u64 >= view.num_players() {
        return 0;
    }
    let Some(player) = view.player(index) else { return 0 };
    let bucket = player.player().buckets[id as usize & 0x7f];
    crate::units::player_units::find_bucket_unit(w.units(), bucket, id) as u64
}

pub(crate) fn world_unit(id: u32, mask: Option<u32>) -> u64 {
    if !crate::world::game_hooks::is_installed() {
        return 0;
    }
    read_field(Field::WorldUnit(id, mask), 0) as u64
}

impl Field {
    fn read_in(self, w: &World, a: u64) -> i64 {
        use Field::*;
        let unit = || unit_in(w, a);
        let player = |h| player_handle_in(w, unit_in(w, h).and_then(|u| u.rts.mPlayer)) as usize;
        let complex = || unit().map_or(0, |u| w.units().handle_of_opt(u.unit.mComplexUnit));
        let class = || w.class(unit()?.unit.mUnitClass?);
        let by_handle = |h| w.unit_classes().by_handle(h);
        let table = |index: i64| usize::try_from(index).ok().and_then(|i| w.unit_classes().handle_at(i));
        let stats = |h| w.upgrade(crate::ids::StatsHandle::opt_u64(unit_in(w, h)?.unit.mStats));
        match self {
            ChainFirst => super::placement::first_in(w.units()) as i64,
            SightEnabled => i64::from(w.sight_updates_enabled),
            SightReady => i64::from(
                w.sight_updates_enabled
                    && crate::world::UnitView::from_world_handle(w, a).is_some_and(|u| {
                        u.player_in(w).is_some_and(|p| p.save_vis_map())
                            && crate::units::unit_geom::line_of_sight(&u) > 0.0
                    }),
            ),
            WorldUnit(id, mask) => {
                let handle = world_unit_in(w, id);
                if let Some(bit) = mask {
                    if !w
                        .units()
                        .get_by_handle(handle)
                        .is_some_and(|u| crate::units::kinds::object_kinds_of(u.rts.mObjectKind.mValue) & bit != 0)
                    {
                        return 0;
                    }
                }
                handle as i64
            }
            PowerSet(power, missing) => {
                let index = w.civ_tables.power(power).map_or(missing, |r| r.mUnitSet as u32 as usize);
                crate::app::unit_sets::set_handle_in(w, index) as i64
            }
            EnemyOf(other) => {
                let Some(us) = w.player_by_handle(player(a) as u64) else { return 0 };
                let Some(them) = w.player_by_handle(player(other) as u64) else { return 0 };
                i64::from(us.saved.mEnemies.get(them.rts.mPlayerID as usize).is_some_and(|&flag| flag != 0))
            }
            SamePlayer(other) => i64::from(player(a) == player(other)),
            Player => player(a) as i64,
            Complex => complex() as i64,
            HasComplex => i64::from(unit().is_some_and(|u| u.unit.mComplexUnit.is_some())),
            Class => class().map_or(0, |c| c.as_handle() as usize as i64),
            ClassAt(i) => table(i).unwrap_or(0) as usize as i64,
            WeightAt(i) => table(i).and_then(by_handle).map_or(0, |c| c.fields.mWeight as i64),
            ModelAt(i) => table(i).and_then(by_handle).map_or(0, |c| c.links.mModel.raw() as i64),
            DamageEffect => i64::from(by_handle(a).is_some_and(|c| !c.links.mDamageEffect.is_null())),
            TileNeighbor { next } => {
                let links = unit()
                    .and_then(|u| crate::ids::UnitId::from_raw(crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode)))
                    .and_then(|id| w.units().get(id)?.tile_node);
                links.map_or(0, |links| if next { links.next as u64 as i64 } else { links.prev as u64 as i64 })
            }
            HitPoints => unit().map_or(0, |u| u.unit.mHitPoints as i64),
            Disabled => i64::from(unit().is_some_and(|u| u.complex.mIsDisabled)),
            Launcher => i64::from(unit().is_some_and(|u| u.complex.mLauncherClass.is_some())),
            Goal => unit().and_then(|u| u.complex.mGoalState).map_or(0, crate::ids::GoalId::to_raw) as i64,
            Id => unit().map_or(0, |u| u.rts.mUnitID as i64),
            SignedId if a == 0 => -2,
            SignedId => unit().map_or(0, |u| u.rts.mUnitID as i32 as i64),
            MinRange => class().map_or(0, |c| c.fields.mMinRange.to_bits() as i64),
            Melee => i64::from(class().is_some_and(|c| c.fields.mIsMelee)),
            ShootsHigh => i64::from(class().is_some_and(|c| c.fields.mShootsHigh)),
            FiresOverWalls => stats(a).map_or(0, |s| i64::from(s.fields.mCanFireOverWalls)),
            X => unit().map_or(0, |u| u.rts.mTileX as i64),
            Y => unit().map_or(0, |u| u.rts.mTileY as i64),
            SkipsCheck => i64::from(class().is_some_and(|c| c.fields.mSkipsLineOfFireCheck)),
            Weapon => unit().map_or(0, |u| u.complex.mWeaponTagPoint as i64),
            Built => i64::from(unit().is_some_and(|u| u.complex.mIsBuilt)),
            MaxHp => stats(a).map_or(0, |s| s.fields.mMaxHitPoints as i64),
            TurretAngle(index) => unit().map_or(0, |u| u.complex.mTurretAngles[index].to_bits() as i64),
            ProjectileAcceleration => w
                .upgrade(a)
                .and_then(|s| w.class(s.class_id()?))
                .and_then(|c| w.class(c.links.mProjectileClass?))
                .map_or(0, |projectile| projectile.fields.mAcceleration.to_bits() as i64),
            Purchased(index) => {
                let Some((_, player)) =
                    w.players().find(|(_, pl)| std::ptr::from_ref(&pl.civilization) as usize as u64 == a)
                else {
                    return 0;
                };
                let bought = &player.civilization.mPurchasedUpgrades;
                match index {
                    None => bought.mCount as i64,
                    Some(i) => bought.as_slice().get(i).copied().map_or(0, i64::from),
                }
            }
            HealThreshold => class().map_or(0, |c| c.fields.mHealThreshold.to_bits() as i64),
            SetCount => crate::app::unit_sets::count_in(w) as i64,
            SetContains(index) => {
                let ty = class().map_or(0, |c| c.fields.mUnitType);
                i64::from(crate::app::unit_sets::contains_in(w, index, ty))
            }
            LaunchSpeed => w.upgrade(a).map_or(0, |s| s.fields.mLaunchSpeed.to_bits() as i64),
            UpgradeOverWalls => w.upgrade(a).map_or(0, |s| i64::from(s.fields.mCanFireOverWalls)),
            FiringHigh => i64::from(unit().is_some_and(|u| u.complex.mIsFiringHigh)),
            Animation => unit().map_or(0, |u| u.complex.mAnimation as i64),
            WonderSet => stats(a).map_or(0, |s| s.fields.mWonderUnitSet as i64),
            ClassType => by_handle(a).map_or(0, |c| c.fields.mUnitType as i64),
            ComplexBuilt => i64::from(unit_in(w, complex()).is_some_and(|u| u.complex.mIsBuilt)),
            HitFraction => {
                let hp = unit().map_or(0, |u| u.unit.mHitPoints);
                let max = stats(a).map_or(0, |s| s.fields.mMaxHitPoints);
                (hp as f32 / max as f32).to_bits() as i64
            }
            Wall => i64::from(by_handle(a).is_some_and(|c| c.fields.mIsWall)),
            Tower => i64::from(by_handle(a).is_some_and(|c| c.fields.mIsTower)),
            Category => by_handle(a).map_or(0, |c| c.fields.mCategory as i64),
            GateSidePart => i64::from(unit().is_some_and(|u| {
                u.complex.mPreviousPart.is_some()
                    && u.complex
                        .mNextPart
                        .is_none_or(|id| w.units().get(id).is_some_and(|next| next.complex.mNextPart.is_none()))
            })),
            PreviousPart => unit().map_or(0, |u| w.units().handle_of_opt(u.complex.mPreviousPart) as i64),
            ProductionTime => unit().map_or(0, |u| u.complex.mProductionTime as i64),
            NextPart => unit().map_or(0, |u| w.units().handle_of_opt(u.complex.mNextPart) as i64),
            Paid => i64::from(unit().is_some_and(|u| u.complex.mIsPaidFor)),
            Technology => by_handle(a).map_or(0, |c| c.fields.mTechnology as i64),
            CollisionState => unit().map_or(0, |u| u.complex.mCollisionState as i64),
            Domains => by_handle(a).map_or(0, |c| c.fields.mDomains as i64),
            Height => unit().map_or(0, |u| u.complex.mHeight.to_bits() as i64),
            TileSize => by_handle(a).map_or(0, |c| c.fields.mTileSize as i64),
            AmmoType => by_handle(a).map_or(0, |c| c.fields.mAmmoType as i64),
            ClassShootsHigh => i64::from(by_handle(a).is_some_and(|c| c.fields.mShootsHigh)),
            LastResource => unit().map_or(0, |u| w.units().handle_of_opt(u.complex.mLastResource) as i64),
            UnitType => class().map_or(0, |c| c.fields.mUnitType as i64),
            Deletable => i64::from(class().is_some_and(|c| c.fields.mIsDeletable)),
            Resource => unit().map_or(0, |u| u.unit.mResourceAmount as i64),
            Capacity => class().map_or(0, |c| c.fields.mTransportCapacity as i64),
            CargoRoom => unit().map_or(0, |u| u.complex.mCargoRoom as i64),
            PlainWall => i64::from(class().is_some_and(|c| c.fields.mIsWall && !c.fields.mIsTower)),
            UnitCategory => class().map_or(0, |c| c.fields.mCategory as i64),
            ComplexCommand => unit_in(w, complex())
                .and_then(|u| {
                    crate::units::script::action_kind_in(
                        &w.scripts,
                        crate::ids::ActionHandle::opt_u64(u.complex.mCommand),
                    )
                })
                .map_or(0, |kind| kind as i32 as i64),
            ComplexAnimation => unit_in(w, complex()).map_or(0, |u| u.complex.mAnimation as i32 as i64),
            ComplexHp => unit_in(w, complex()).map_or(0, |u| u.unit.mHitPoints as i64),
            ComplexMaxHp => stats(complex()).map_or(0, |s| s.fields.mMaxHitPoints as i64),
            Scale => stats(a).map_or(0, |s| s.fields.mScale.to_bits() as i64),
        }
    }
}

enum Edit {
    Chain(super::placement::Change),
    SightEnabled(bool),
    ClearProduction,
    Paid,
    ClearCount,
    ClearState,
    Height(f32),
    MaxHp(i32),
    ClearResource,
    ClearGarrison,
}

fn edit_field(edit: Edit, a: u64) -> i64 {
    crate::world::game_hooks::with_world_mut(|w| edit.apply_in(w, a));
    0
}

impl Edit {
    fn body(op: i32, c: i64) -> Option<Self> {
        use crate::units::uu_body::{
            EE_UNITS_UB_CLEAR_COLLISION_COUNT, EE_UNITS_UB_CLEAR_COLLISION_STATE, EE_UNITS_UB_CLEAR_GARRISON,
            EE_UNITS_UB_CLEAR_PRODUCTION_TIME, EE_UNITS_UB_SET_HEIGHT, EE_UNITS_UB_SET_PAID_FOR,
            EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS,
        };
        Some(match op {
            EE_UNITS_UB_CLEAR_GARRISON => Edit::ClearGarrison,
            EE_UNITS_UB_CLEAR_PRODUCTION_TIME => Edit::ClearProduction,
            EE_UNITS_UB_SET_PAID_FOR => Edit::Paid,
            EE_UNITS_UB_CLEAR_COLLISION_COUNT => Edit::ClearCount,
            EE_UNITS_UB_CLEAR_COLLISION_STATE => Edit::ClearState,
            EE_UNITS_UB_SET_HEIGHT => Edit::Height(f32::from_bits(c as u32)),
            EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS => Edit::MaxHp(c as i32),
            _ => return None,
        })
    }

    fn apply_in(self, w: &mut World, a: u64) {
        if let Self::Chain(change) = self {
            return change.apply_in(w, a);
        }
        if let Self::SightEnabled(enabled) = self {
            w.sight_updates_enabled = enabled;
            return;
        }
        if let Self::MaxHp(value) = self {
            if let Some(s) = w.upgrade_mut(a) {
                s.fields.mMaxHitPoints = value;
            }
            return;
        }
        let Some(u) = unit_mut_in(w, a) else {
            return;
        };
        match self {
            Self::ClearProduction => u.complex.mProductionTime = 0,
            Self::Paid => u.complex.mIsPaidFor = true,
            Self::ClearCount => u.complex.mCollisionResolutionCount = 0.0,
            Self::ClearState => u.complex.mCollisionState = 0,
            Self::Height(value) => u.complex.mHeight = value,
            Self::ClearGarrison => crate::units::u12a_small::clear_garrison(&mut u.complex),
            Self::ClearResource => u.unit.mResourceAmount = 0,
            Self::Chain(_) | Self::MaxHp(_) | Self::SightEnabled(_) => unreachable!(),
        }
    }
}

/// `ee_units_sr_host`'s record cases (`unit` the searching complex unit, `a` the other object).
pub(crate) fn sr(op: i32, unit: u64, a: u64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_search::{
        EE_UNITS_SR_CLASS, EE_UNITS_SR_COMPLEX, EE_UNITS_SR_DISABLED, EE_UNITS_SR_GOAL_STATE, EE_UNITS_SR_HIT_POINTS,
        EE_UNITS_SR_LAUNCHER, EE_UNITS_SR_MELEE, EE_UNITS_SR_MIN_RANGE, EE_UNITS_SR_OVER_WALLS,
        EE_UNITS_SR_SAME_PLAYER, EE_UNITS_SR_SHOOTS_HIGH, EE_UNITS_SR_TILE_X, EE_UNITS_SR_TILE_Y, EE_UNITS_SR_UNIT_ID,
    };
    let field = match op {
        crate::units::uu_search::EE_UNITS_SR_LIST_NEXT => Field::TileNeighbor { next: true },
        crate::units::uu_search::EE_UNITS_SR_LIST_PREV => Field::TileNeighbor { next: false },
        EE_UNITS_SR_SAME_PLAYER => Field::SamePlayer(unit),
        EE_UNITS_SR_HIT_POINTS => Field::HitPoints,
        EE_UNITS_SR_DISABLED => Field::Disabled,
        EE_UNITS_SR_CLASS => Field::Class,
        EE_UNITS_SR_LAUNCHER => Field::Launcher,
        EE_UNITS_SR_GOAL_STATE => Field::Goal,
        EE_UNITS_SR_COMPLEX => Field::Complex,
        EE_UNITS_SR_UNIT_ID => Field::Id,
        EE_UNITS_SR_MIN_RANGE => Field::MinRange,
        EE_UNITS_SR_MELEE => Field::Melee,
        EE_UNITS_SR_SHOOTS_HIGH => Field::ShootsHigh,
        EE_UNITS_SR_OVER_WALLS => Field::FiresOverWalls,
        EE_UNITS_SR_TILE_X => Field::X,
        EE_UNITS_SR_TILE_Y => Field::Y,
        _ => return None,
    };
    let object = match field {
        Field::MinRange | Field::Melee | Field::ShootsHigh | Field::FiresOverWalls | Field::X | Field::Y => unit,
        _ => a,
    };
    let value = read_field(field, object);
    if matches!(field, Field::MinRange) {
        f[0] = f32::from_bits(value as u32);
        return Some(0);
    }
    Some(value)
}

/// `ee_units_lf_host`'s record cases.
pub(crate) fn lf(op: i32, a: u64, index: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_fill::{
        EE_UNITS_LF_ANIMATION, EE_UNITS_LF_FIRING_HIGH, EE_UNITS_LF_HEAL_THRESHOLD, EE_UNITS_LF_LAUNCH_SPEED,
        EE_UNITS_LF_PLAYER, EE_UNITS_LF_PROJECTILE_ACCELERATION, EE_UNITS_LF_SET_CONTAINS, EE_UNITS_LF_SET_COUNT,
        EE_UNITS_LF_SHOOTS_HIGH, EE_UNITS_LF_STATS_OVER_WALLS, EE_UNITS_LF_WONDER_SET,
    };
    use crate::units::uu_line::{
        EE_UNITS_LF_BUILT, EE_UNITS_LF_COMPLEX, EE_UNITS_LF_HIT_POINTS, EE_UNITS_LF_MAX_HIT_POINTS, EE_UNITS_LF_MELEE,
        EE_UNITS_LF_SKIPS_CHECK, EE_UNITS_LF_STATS_SCALE, EE_UNITS_LF_TILE_X, EE_UNITS_LF_TILE_Y,
        EE_UNITS_LF_TURRET_ANGLE, EE_UNITS_LF_UNIT_ID, EE_UNITS_LF_WEAPON_INDEX,
    };
    let field = match op {
        EE_UNITS_LF_PROJECTILE_ACCELERATION => Field::ProjectileAcceleration,
        EE_UNITS_LF_HEAL_THRESHOLD => Field::HealThreshold,
        EE_UNITS_LF_SET_COUNT => Field::SetCount,
        EE_UNITS_LF_SET_CONTAINS => Field::SetContains(index as u32 as usize),
        EE_UNITS_LF_STATS_SCALE => Field::Scale,
        EE_UNITS_LF_TURRET_ANGLE => Field::TurretAngle(index as usize),
        EE_UNITS_LF_TILE_X => Field::X,
        EE_UNITS_LF_TILE_Y => Field::Y,
        EE_UNITS_LF_SKIPS_CHECK => Field::SkipsCheck,
        EE_UNITS_LF_HIT_POINTS => Field::HitPoints,
        EE_UNITS_LF_MELEE => Field::Melee,
        EE_UNITS_LF_UNIT_ID => Field::Id,
        EE_UNITS_LF_COMPLEX => Field::Complex,
        EE_UNITS_LF_WEAPON_INDEX => Field::Weapon,
        EE_UNITS_LF_BUILT => Field::Built,
        EE_UNITS_LF_MAX_HIT_POINTS => Field::MaxHp,
        EE_UNITS_LF_LAUNCH_SPEED => Field::LaunchSpeed,
        EE_UNITS_LF_SHOOTS_HIGH => Field::ShootsHigh,
        EE_UNITS_LF_STATS_OVER_WALLS => Field::UpgradeOverWalls,
        EE_UNITS_LF_FIRING_HIGH => Field::FiringHigh,
        EE_UNITS_LF_ANIMATION => Field::Animation,
        EE_UNITS_LF_WONDER_SET => Field::WonderSet,
        EE_UNITS_LF_PLAYER => Field::Player,
        _ => return None,
    };
    let value = read_field(field, a);
    if matches!(
        field,
        Field::LaunchSpeed
            | Field::Scale
            | Field::TurretAngle(_)
            | Field::ProjectileAcceleration
            | Field::HealThreshold
    ) {
        f[0] = f32::from_bits(value as u32);
        return Some(0);
    }
    Some(value)
}

/// Unit-body record reads and edits.
pub(crate) fn ub(op: i32, a: u64, c: i64) -> Option<i64> {
    use crate::units::uu_body::{
        EE_UNITS_UB_AMMO_TYPE, EE_UNITS_UB_CATEGORY, EE_UNITS_UB_CLASS_OF_TYPE, EE_UNITS_UB_CLASS_TECHNOLOGY,
        EE_UNITS_UB_CLASS_TYPE, EE_UNITS_UB_COLLISION_STATE, EE_UNITS_UB_COMPLEX_OF, EE_UNITS_UB_DOMAINS,
        EE_UNITS_UB_FIRES_OVER_WALLS, EE_UNITS_UB_GOAL_STATE, EE_UNITS_UB_HEIGHT, EE_UNITS_UB_HIT_FRACTION,
        EE_UNITS_UB_HIT_POINTS, EE_UNITS_UB_IS_BUILT, EE_UNITS_UB_IS_PAID_FOR, EE_UNITS_UB_IS_TOWER,
        EE_UNITS_UB_IS_WALL, EE_UNITS_UB_MAX_HIT_POINTS, EE_UNITS_UB_NEXT_PART, EE_UNITS_UB_PLAYER_OF,
        EE_UNITS_UB_PREVIOUS_PART, EE_UNITS_UB_PRODUCTION_TIME, EE_UNITS_UB_PURCHASED_AT, EE_UNITS_UB_PURCHASED_COUNT,
        EE_UNITS_UB_SHOOTS_HIGH, EE_UNITS_UB_SHUTDOWN, EE_UNITS_UB_TILE_SIZE, EE_UNITS_UB_TILE_X, EE_UNITS_UB_TILE_Y,
        EE_UNITS_UB_UNIT_CLASS,
    };
    if let Some(edit) = Edit::body(op, c) {
        return Some(edit_field(edit, a));
    }
    let field = match op {
        crate::units::uu_body::EE_UNITS_UB_TABLE_MODEL => Field::ModelAt(c),
        crate::units::uu_body::EE_UNITS_UB_HAS_DAMAGE_EFFECT => Field::DamageEffect,
        EE_UNITS_UB_PURCHASED_COUNT => Field::Purchased(None),
        EE_UNITS_UB_PURCHASED_AT => Field::Purchased(Some(c as usize)),
        EE_UNITS_UB_UNIT_CLASS => Field::Class,
        EE_UNITS_UB_CLASS_TYPE => Field::ClassType,
        EE_UNITS_UB_IS_BUILT => Field::ComplexBuilt,
        EE_UNITS_UB_HIT_FRACTION => Field::HitFraction,
        EE_UNITS_UB_COMPLEX_OF => Field::Complex,
        EE_UNITS_UB_IS_WALL => Field::Wall,
        EE_UNITS_UB_IS_TOWER => Field::Tower,
        EE_UNITS_UB_CATEGORY => Field::Category,
        EE_UNITS_UB_PREVIOUS_PART => Field::PreviousPart,
        EE_UNITS_UB_PRODUCTION_TIME => Field::ProductionTime,
        EE_UNITS_UB_TILE_X => Field::X,
        EE_UNITS_UB_TILE_Y => Field::Y,
        EE_UNITS_UB_MAX_HIT_POINTS => Field::MaxHp,
        EE_UNITS_UB_PLAYER_OF => Field::Player,
        EE_UNITS_UB_NEXT_PART => Field::NextPart,
        EE_UNITS_UB_HIT_POINTS => Field::HitPoints,
        EE_UNITS_UB_IS_PAID_FOR => Field::Paid,
        EE_UNITS_UB_CLASS_TECHNOLOGY => Field::Technology,
        EE_UNITS_UB_COLLISION_STATE => Field::CollisionState,
        EE_UNITS_UB_DOMAINS => Field::Domains,
        EE_UNITS_UB_HEIGHT => Field::Height,
        EE_UNITS_UB_GOAL_STATE => Field::Goal,
        EE_UNITS_UB_TILE_SIZE => Field::TileSize,
        EE_UNITS_UB_AMMO_TYPE => Field::AmmoType,
        EE_UNITS_UB_SHOOTS_HIGH => Field::ClassShootsHigh,
        EE_UNITS_UB_FIRES_OVER_WALLS => Field::FiresOverWalls,
        EE_UNITS_UB_CLASS_OF_TYPE => Field::ClassAt(c),
        EE_UNITS_UB_SHUTDOWN => return Some(i64::from(ee_base::util::system::ee_util_shutdown_in_progress())),
        _ => return None,
    };
    Some(read_field(field, a))
}

/// `ee_units_uu_host_world`'s record cases (the C++ switch's numbers).
pub(crate) fn world(which: i32, a: u64, x: i32) -> Option<u64> {
    if matches!(which, 31 | 56) {
        let edit = if which == 31 { Edit::ClearResource } else { Edit::Paid };
        return Some(edit_field(edit, a) as u64);
    }
    let field = match which {
        crate::units::uu_world_ops::UW_WORLD_UNIT => Field::WorldUnit(x as u32, None),
        41 => Field::WeightAt(i64::from(x)),
        12 => Field::LastResource,
        20 => Field::SignedId,
        28 => Field::UnitType,
        29 => Field::Deletable,
        30 => Field::Resource,
        37 => Field::Complex,
        38 => Field::Player,
        39 => Field::Capacity,
        40 => Field::CargoRoom,
        49 => Field::PlainWall,
        51 => Field::MaxHp,
        55 => Field::Paid,
        57 => Field::UnitCategory,
        58 => Field::ComplexBuilt,
        _ => return None,
    };
    Some(read_field(field, a) as u64)
}

pub(crate) fn world_f(which: i32, a: u64) -> Option<f32> {
    let field = match which {
        6 => Field::Scale,
        7 => Field::ComplexHp,
        8 => Field::ComplexMaxHp,
        _ => return None,
    };
    let value = read_field(field, a);
    Some(if matches!(field, Field::Scale) { f32::from_bits(value as u32) } else { value as f32 })
}

pub(crate) fn spot(which: i32, unit: u64) -> Option<i32> {
    let field = match which {
        4 => Field::HitPoints,
        5 => Field::HasComplex,
        _ => return None,
    };
    Some(read_field(field, unit) as i32)
}

/// The hosts' cases that only called back into a Rust export (a Rust -> C++ -> Rust round trip): the export is
/// called here. Each arm is its C++ statement.
/// cbindgen:ignore
#[cfg(not(test))]
pub(crate) mod calls {
    use std::os::raw::c_void;

    use crate::units::cu_small::game::ee_units_cu_small;
    use crate::units::dm_body::game::ee_units_dm_body;
    use crate::units::uu_body::game::ee_units_ub_body;
    use crate::units::uu_search::game::ee_units_sr_search_along_list;

    fn p(handle: u64) -> *mut c_void {
        std::ptr::with_exposed_provenance_mut(handle as usize)
    }

    fn ptr_mut<T>(addr: u64) -> *mut T {
        std::ptr::with_exposed_provenance_mut(addr as usize)
    }

    /// `ee_units_sr_host`'s.
    pub(crate) fn sr(op: i32, unit: u64, a: u64, _c: i64) -> Option<i64> {
        use crate::units::cu_small::EE_UNITS_CU_S_DO_IGNORE_TARGET;
        use crate::units::uu_body::EE_UNITS_UB_DO_CAN_PRIEST_CONVERT;
        use crate::units::uu_search::{EE_UNITS_SR_CAN_PRIEST_CONVERT, EE_UNITS_SR_IGNORE};
        Some(match op {
            EE_UNITS_SR_CAN_PRIEST_CONVERT => {
                i64::from(ee_units_ub_body(EE_UNITS_UB_DO_CAN_PRIEST_CONVERT, unit, a, 0, 0, 0) != 0)
            }
            EE_UNITS_SR_IGNORE => {
                ee_units_cu_small(EE_UNITS_CU_S_DO_IGNORE_TARGET, p(unit), p(a), 0);
                0
            }
            _ => return None,
        })
    }

    /// Unit-body queries.
    pub(crate) fn ub(op: i32, a: u64, b: u64, c: i64, d: i64, e: i64) -> Option<i64> {
        use crate::units::cu_small::{EE_UNITS_CU_S_DO_CLEAR_ALL_GOAL_QUEUES, EE_UNITS_CU_S_DO_IGNORE_TARGET};
        use crate::units::dm_body::EE_UNITS_DM_DO_ADD_FOR_UNSEEN;
        use crate::units::uu_body::{
            EE_UNITS_UB_ADD_FOR_UNSEEN, EE_UNITS_UB_CLEAR_ALL_GOAL_QUEUES, EE_UNITS_UB_CLEAR_BLOCKING,
            EE_UNITS_UB_CLEAR_BUILD_TARGETS, EE_UNITS_UB_DROP_PATH, EE_UNITS_UB_DROP_UNSUITED_GOALS,
            EE_UNITS_UB_IGNORE_TARGET, EE_UNITS_UB_NUM_POWERS, EE_UNITS_UB_OUTERMOST_CARRIER, EE_UNITS_UB_PLAY_EFFECT,
            EE_UNITS_UB_REPLACE_RESEARCH, EE_UNITS_UB_SEARCH_ALONG_LIST, EE_UNITS_UB_SET_ANIMATION_OF,
            EE_UNITS_UB_START_COMMAND_OF,
        };
        Some(match op {
            EE_UNITS_UB_START_COMMAND_OF | EE_UNITS_UB_SET_ANIMATION_OF => {
                let start = op == EE_UNITS_UB_START_COMMAND_OF;
                let field = if start { super::Field::ComplexCommand } else { super::Field::ComplexAnimation };
                let value = super::read_field(field, b);
                let mut host = crate::units::cu_body::game::Game::default();
                if start {
                    crate::units::cu_body::start_action(&mut host, a, value);
                } else {
                    crate::units::cu_body::set_animation(&mut host, a, value, -1, false);
                }
                0
            }
            EE_UNITS_UB_CLEAR_ALL_GOAL_QUEUES => {
                ee_units_cu_small(EE_UNITS_CU_S_DO_CLEAR_ALL_GOAL_QUEUES, p(a), std::ptr::null_mut(), 0);
                0
            }
            EE_UNITS_UB_CLEAR_BUILD_TARGETS => {
                crate::units::cu_world::clear_build_targets(&mut crate::units::cu_body::game::Game::default(), a);
                0
            }
            EE_UNITS_UB_PLAY_EFFECT => {
                crate::units::cu_misc::play_effect(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    c as i32 as i64,
                );
                0
            }
            EE_UNITS_UB_DROP_UNSUITED_GOALS => {
                crate::units::goals::ee_units_unit_drop_unsuited_goals(a, 0);
                0
            }
            EE_UNITS_UB_ADD_FOR_UNSEEN => {
                ee_units_dm_body(EE_UNITS_DM_DO_ADD_FOR_UNSEEN, p(a), 0, 0, 0);
                0
            }
            EE_UNITS_UB_REPLACE_RESEARCH => {
                crate::units::cu_cargo::replace_research(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    c as i32 as i64,
                    d as i32 as i64,
                );
                0
            }
            EE_UNITS_UB_CLEAR_BLOCKING => {
                crate::units::cu_world::set_blocking_unit(&mut crate::units::cu_body::game::Game::default(), a, 0);
                0
            }
            EE_UNITS_UB_DROP_PATH => {
                crate::units::waypoints::ee_units_waypoints_drop(a);
                0
            }
            EE_UNITS_UB_IGNORE_TARGET => {
                ee_units_cu_small(EE_UNITS_CU_S_DO_IGNORE_TARGET, p(a), p(b), 0);
                0
            }
            EE_UNITS_UB_OUTERMOST_CARRIER => {
                crate::units::cu_inline::ee_units_cu_outermost_carrier(ptr_mut(a)) as usize as i64
            }
            EE_UNITS_UB_SEARCH_ALONG_LIST => {
                ee_units_sr_search_along_list(a, c as i32 as i32, d as i32 as i32, f32::from_bits(e as u32)) as i64
            }
            EE_UNITS_UB_NUM_POWERS => crate::tech::civ::ee_tech_civ_power_count() as i64,
            _ => return None,
        })
    }

    /// `ee_units_uu_host_world`'s.
    pub(crate) fn world(which: i32, a: u64, b: u64) -> Option<u64> {
        use crate::units::dm_body::EE_UNITS_DM_DO_ADD_FOR_UNSEEN;
        // SAFETY: the objects are live ones the C++ gave
        {
            match which {
                21 => {
                    crate::units::cu_cargo::add_build_target(
                        &mut crate::units::cu_body::game::Game::default(),
                        a,
                        b as usize as u64,
                    );
                    0
                }
                22 => {
                    crate::units::cu_life::clear_goals(&mut crate::units::cu_body::game::Game::default(), a, 0);
                    0
                }
                47 => ee_units_dm_body(EE_UNITS_DM_DO_ADD_FOR_UNSEEN, p(a), 0, 0, 0),
                _ => return None,
            };
        }
        Some(0)
    }

    /// `ee_units_uu_host_world_f`'s.
    pub(crate) fn world_f(which: i32, a: u64, b: u64, f: f32) -> Option<f32> {
        (which == 1).then(|| if crate::combat::cg_query::cgq_in_gather_reach(f, a, b) { 1.0 } else { 0.0 })
    }
}

/// The hosts' cases that read the world, the physics or a player through the world views (ee_sim world view.rs).
/// cbindgen:ignore
#[cfg(not(test))]
pub(crate) mod views {

    use super::{read_field, Field};
    use crate::units::rec::unit_view;
    use crate::units::uu_host::{player_read, read};
    use crate::world::WorldView;

    /// `gPhysics->mNumTicksDone` (0 before the physics exists): the UUTL record's tick.
    pub(crate) fn ticks() -> u32 {
        read(|t| WorldView::global(t).and_then(|w| crate::units::rec::physics_saved(&w)).map_or(0, |p| p.mNumTicksDone))
    }

    /// `ee_units_sr_host`'s.
    pub(crate) fn sr(op: i32, unit: u64, a: u64) -> Option<i64> {
        use crate::units::uu_search::{EE_UNITS_SR_ENEMY, EE_UNITS_SR_TICK_RANDOM};
        Some(match op {
            EE_UNITS_SR_ENEMY => read_field(Field::EnemyOf(a), unit),
            EE_UNITS_SR_TICK_RANDOM => {
                let p = read(|t| crate::units::rec::physics_saved(&WorldView::global(t)?))?;
                i64::from(p.mTickRandom)
            }
            _ => return None,
        })
    }

    /// Unit-body queries.
    pub(crate) fn ub(op: i32, a: u64, c: i64, area: [i32; 4]) -> Option<i64> {
        use crate::units::uu_body::{
            EE_UNITS_UB_COMMAND, EE_UNITS_UB_CURRENT_PLAYER, EE_UNITS_UB_FIRST_UNIT, EE_UNITS_UB_GOAL_KIND,
            EE_UNITS_UB_LOADING_SAVED_GAME, EE_UNITS_UB_NUM_PLAYERS, EE_UNITS_UB_PLAYER_AT, EE_UNITS_UB_PLAYER_ID,
            EE_UNITS_UB_SUM_OTHERS_INFLUENCE, EE_UNITS_UB_TILE_NODE,
        };
        let a = a as usize;
        read(|t| {
            Some(match op {
                EE_UNITS_UB_PLAYER_AT
                | EE_UNITS_UB_SUM_OTHERS_INFLUENCE
                | EE_UNITS_UB_CURRENT_PLAYER
                | EE_UNITS_UB_NUM_PLAYERS
                | EE_UNITS_UB_LOADING_SAVED_GAME => {
                    let world = WorldView::global(t)?;
                    match op {
                        EE_UNITS_UB_SUM_OTHERS_INFLUENCE => {
                            let Some((table, size)) = world.influence_table() else { return Some(0) };
                            crate::units::uu_body::influence_rect(area, size)
                                .map_or(0, |rect| i64::from(table.sum_others_value(c as u32, rect)))
                        }
                        EE_UNITS_UB_PLAYER_AT => world.player(c as usize).map_or(0, |p| p.handle() as i64),
                        EE_UNITS_UB_CURRENT_PLAYER => world.current_player().map_or(0, |p| p.handle() as i64),
                        EE_UNITS_UB_NUM_PLAYERS => world.num_players() as i64,
                        _ => i64::from(world.loading_saved_game()),
                    }
                }
                EE_UNITS_UB_PLAYER_ID => player_read(a as u64, |p| Some(i64::from(p.id())))?,
                EE_UNITS_UB_FIRST_UNIT => player_read(a as u64, |p| Some(p.player().objects.mFirstUnit.raw() as i64))?,
                EE_UNITS_UB_TILE_NODE => crate::units::rec::with_unit(a as u64, |u| {
                    crate::ids::TileNodeHandle::opt_raw(u.rts.mTileNode) as i64
                })?,
                EE_UNITS_UB_GOAL_KIND => i64::from(crate::units::goal_obj::goal_kind_at(a as usize)),
                EE_UNITS_UB_COMMAND => i64::from(unit_view(t, a as u64)?.command_type()),
                _ => return None,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, PlayerId, StatsHandle};
    use crate::world::{player::Player, unit::Unit, unit_class::UnitClass, unit_class_upgrade::UnitClassUpgrade};

    #[test]
    fn sight_requires_the_owner_radius_and_this_world_enabled() {
        let mut w = World::new();
        let id = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mSaveVisMap = true;
        w.set_player(id, player);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mPlayer = Some(id);
        unit.complex.mSight = 3.0;
        let (uid, handle) = w.units_mut().insert(unit, true);
        assert_eq!(Field::SightReady.read_in(&w, handle), 1);
        Edit::SightEnabled(false).apply_in(&mut w, 0);
        assert_eq!(Field::SightReady.read_in(&w, handle), 0);
        assert_eq!(Field::SightEnabled.read_in(&World::new(), 0), 1);
        Edit::SightEnabled(true).apply_in(&mut w, 0);
        w.player_mut(id).unwrap().rts.mSaveVisMap = false;
        assert_eq!(Field::SightReady.read_in(&w, handle), 0);
        w.player_mut(id).unwrap().rts.mSaveVisMap = true;
        w.units_mut().get_mut(uid).unwrap().complex.mSight = 0.0;
        assert_eq!(Field::SightReady.read_in(&w, handle), 0);
    }

    #[test]
    fn linked_records_and_edits_stay_in_the_supplied_world() {
        use crate::units::uu_body::{EE_UNITS_UB_SET_HEIGHT, EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS};
        let mut w = World::new();
        let class = ClassId::new(4);
        let mut c = UnitClass::new();
        c.fields.mMinRange = 12.5;
        c.fields.mIsWall = true;
        c.fields.mIsTower = false;
        w.unit_classes_mut().insert(class, c);
        let stats = w.register_upgrade(UnitClassUpgrade::new(Some(class)));
        let (first, a) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let (second, b) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let u = w.units_mut().get_mut(first).unwrap();
        u.unit.mUnitClass = Some(class);
        u.unit.mComplexUnit = Some(second);
        u.complex.mNextPart = Some(second);
        u.rts.mUnitID = u32::MAX;
        let v = w.units_mut().get_mut(second).unwrap();
        v.unit.mHitPoints = 15;
        v.unit.mStats = StatsHandle::from_u64(stats);
        v.complex.mPreviousPart = Some(first);
        v.complex.mIsBuilt = true;
        v.complex.mAnimation = 7;
        v.complex.mGarrisonCount = 2;
        v.complex.mGarrisonPopulation = 5;
        Edit::body(EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS, 60).unwrap().apply_in(&mut w, stats);
        Edit::body(EE_UNITS_UB_SET_HEIGHT, i64::from((-3.25_f32).to_bits())).unwrap().apply_in(&mut w, a);
        Edit::Paid.apply_in(&mut w, b);
        Edit::body(crate::units::uu_body::EE_UNITS_UB_CLEAR_GARRISON, 0).unwrap().apply_in(&mut w, b);
        let garrison = &w.units().get(second).unwrap().complex;
        assert_eq!((garrison.mGarrisonCount, garrison.mGarrisonPopulation), (0, 0));
        assert_eq!(Field::ModelAt(-1).read_in(&w, a), 0);
        assert_eq!(Field::Height.read_in(&w, a), i64::from((-3.25_f32).to_bits()));
        assert_eq!(Field::Paid.read_in(&w, b), 1);
        assert_eq!(Field::ClassAt(4).read_in(&w, 0), Field::Class.read_in(&w, a));
        assert_eq!(Field::MinRange.read_in(&w, a), i64::from(12.5_f32.to_bits()));
        assert_eq!(Field::PlainWall.read_in(&w, a), 1);
        assert_eq!(Field::Id.read_in(&w, a), i64::from(u32::MAX));
        assert_eq!(Field::SignedId.read_in(&w, a), -1);
        assert_eq!(Field::SignedId.read_in(&w, 0), -2);
        assert_eq!(Field::GateSidePart.read_in(&w, a), 0);
        assert_eq!(Field::GateSidePart.read_in(&w, b), 1);
        assert_eq!(Field::NextPart.read_in(&w, a), b as i64);
        assert_eq!(Field::PreviousPart.read_in(&w, b), a as i64);
        assert_eq!(Field::ComplexBuilt.read_in(&w, a), 1);
        assert_eq!(Field::ComplexHp.read_in(&w, a), 15);
        assert_eq!(Field::ComplexAnimation.read_in(&w, a), 7);
        assert_eq!(Field::ComplexCommand.read_in(&w, a), 0);
        assert_eq!(Field::ComplexMaxHp.read_in(&w, a), 60);
        assert_eq!(Field::HitFraction.read_in(&w, b), i64::from(0.25_f32.to_bits()));
        w.units_mut().remove(second);
        Edit::Paid.apply_in(&mut w, b);
        assert_eq!(Field::HasComplex.read_in(&w, a), 1);
        assert_eq!(Field::Complex.read_in(&w, a), 0);
        assert_eq!(Field::ComplexMaxHp.read_in(&w, a), 0);
        assert_eq!(Field::ComplexAnimation.read_in(&w, a), 0);
        assert_eq!(Field::Paid.read_in(&w, b), 0);
        assert_eq!(Field::ClassAt(-1).read_in(&w, 0), 0);
    }

    #[test]
    fn search_follows_tile_node_links_in_both_directions() {
        let mut w = World::new();
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let next = Field::TileNeighbor { next: true };
        let prev = Field::TileNeighbor { next: false };
        assert_eq!(next.read_in(&w, unit), 0);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
        u.tile_node = Some(crate::world::unit::RtsUnitLink { next: 0x100, prev: 0x200 });
        assert_eq!(next.read_in(&w, unit), 0x100);
        assert_eq!(prev.read_in(&w, unit), 0x200);
        w.units_mut().remove(id);
        assert_eq!(prev.read_in(&w, unit), 0);
    }

    #[test]
    fn enemy_uses_the_observers_flags_and_the_others_player_id() {
        let mut w = World::new();
        let mut make = |id: u8| {
            let pid = PlayerId::new(id).unwrap();
            let mut p = Box::new(Player::new());
            p.rts.mPlayerID = u32::from(id);
            p.saved.mEnemies[2] = 1;
            w.set_player(pid, p);
            let mut u = Box::new(Unit::new(true));
            u.rts.mPlayer = Some(pid);
            w.units_mut().insert(u, true).1
        };
        let a = make(1);
        let b = make(2);
        assert_eq!(Field::EnemyOf(b).read_in(&w, a), 1);
        assert_eq!(Field::EnemyOf(a).read_in(&w, b), 0);
        assert_eq!(Field::EnemyOf(0).read_in(&w, a), 0);
        assert_eq!(Field::SamePlayer(a).read_in(&w, b), 0);
        assert_eq!(Field::SamePlayer(a).read_in(&w, a), 1);
    }
}
