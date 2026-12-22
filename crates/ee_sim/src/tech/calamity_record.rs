//! One active calamity's numbers and their saved form (`src/Empire Earth/Calamities/EECalamity.cpp`).
//!
//! [`EeCalamityFields`] is the record `EECalamity` derives from: its plain members with their C++ names and types.
//! The simulation owns construction and release order. CalamityFile streams the links. Scalar fields keep
//! their original widths, and the first file error terminates either direction of transfer.

// the record keeps the C++ member names; c_long/c_ulong are 32 bits on Windows: the casts are needed elsewhere
#![allow(non_snake_case, clippy::unnecessary_cast)]

#[path = "calamity_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::{CalamityCheckpoint, CalamityCheckpointError, SavedCalamity, SavedContagion};

/// An active calamity's plain members (`EECalamity` derives from it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityFields {
    /// 1.0 after `Reset`.
    pub mEpicenterFactor: f32,
    pub mFloatPlaceHolder1: f32,
    pub mFloatPlaceHolder2: f32,
    pub mHeight: f32,
    pub mTimeAlive: f32,
    pub mDiscreteUpdateTime: f32,
    pub mTimeElapsedSinceLastUpdate: f32,
    /// The area effect classes keep their contagion helper id here.
    pub mIntPlaceHolder1: i32,
    pub mIntPlaceHolder2: i32,
    pub mTargetUnitID: u32,
    /// The caster unit's id.
    pub mOriginatingUnitID: u32,
    pub mPlayerNumber: u32,
    pub mBoolPlaceHolder1: bool,
    pub mBoolPlaceHolder2: bool,
    pub mInitialized: bool,
    pub mHasTargetLocation: bool,
    pub mHasTargetUnit: bool,
}

/// An active calamity's session-local handles and effect handle (`EECalamity`'s second record base, after
/// [`EeCalamityFields`]): the units it holds a reference to, its class, its sound nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeCalamityLinks {
    /// referenced (`GetTargetUnit`)
    pub mTargetUnit: Option<UnitHandle>,
    /// referenced (EEEffectManager::CreateEffect's unit)
    pub mCasterUnit: Option<UnitHandle>,
    pub mClass: Option<CalamityClassHandle>,
    /// `SetSound`/`StopSound`
    pub mSound: usize,
    pub mSecondarySound: usize,
    /// the effect manager's handle (`kNoEffectHandle` when reset)
    pub mEffectHandle: crate::world::unit_fields::EeUnitsEffectHandle,
    /// saved first, no key (provisional name)
    pub mRectangle: ee_base::math::types::GeRectangle,
    pub mTargetLocation: ee_base::math::types::Ge3DPoint,
    /// saved after the target location (provisional name)
    pub mShakeLocation: ee_base::math::types::Ge3DPoint,
}

/// The tile a calamity remembers (`U2DPoint<unsigned long>`; Load reads a long into a temporary, Save writes a
/// (long) copy).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityTile {
    pub mX: u32,
    pub mY: u32,
}

/// An active calamity's last members (`EECalamity`'s third record base; game core round 25, were a `std::vector` and
/// a `U2DPoint`): the effect generations (six entries from its construction; a load appends what it reads, as
/// `FSLoadVector` did) and the remembered tile. See [`CalamityHead::empty`].
#[derive(Debug, Clone)]
pub struct EeCalamityTail {
    pub mEffectGeneration: Vec<i32>,
    pub mTilePlaceHolder1: EeCalamityTile,
}

use crate::ids::{CalamityClassHandle, CastHandle, PlayerHandle, UnitHandle};
use crate::world::heads::CalamityHead;

impl CalamityHead {
    /// Before repair a saved calamity owns only its records, with no live
    /// references to units, sounds or loaded class media.
    pub fn empty() -> Self {
        let mut fields = EeCalamityFields::default();
        reset(&mut fields);
        Self {
            fields,
            links: EeCalamityLinks {
                mTargetUnit: None,
                mCasterUnit: None,
                mClass: None,
                mSound: 0,
                mSecondarySound: 0,
                mEffectHandle: Default::default(),
                mRectangle: Default::default(),
                mTargetLocation: Default::default(),
                mShakeLocation: Default::default(),
            },
            tail: EeCalamityTail { mEffectGeneration: vec![0; 6], mTilePlaceHolder1: EeCalamityTile::default() },
        }
    }
}

use super::calamity_class as cc;
use super::calamity_class::{ClassKey, ClassSnapshot};
use ee_base::math::types::Ge3DPoint;
use std::sync::Arc;

/// Sound and class media can be released by the game. Releasing a unit can
/// run its final class action, so read the next link only after it returns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Destruction {
    #[default]
    Sounds,
    Media,
    Target,
    Caster,
    Finish,
    Done,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Release {
    StopSounds,
    Media { class: Option<CalamityClassHandle>, caster: Option<UnitHandle> },
    Unit(UnitHandle),
    ReleaseSounds,
}

impl Release {
    fn present(self, owner: &dyn GameWorld, handle: CastHandle, sim_world: &mut crate::World) {
        match self {
            Self::Unit(_) => unreachable!("unit holders are released in the borrowed edit"),
            Self::Media { class, caster } => {
                let class = sim_world.calamity_classes.class(ClassKey::Handle(class)).expect("live calamity class");
                class.unload_assets(owner, caster, sim_world);
            }
            Self::StopSounds => OrderMedia::StopSounds { handle }.emit(owner, sim_world),
            Self::ReleaseSounds => OrderMedia::ReleaseSounds { handle }.emit(owner, sim_world),
        }
    }
}

impl Destruction {
    pub fn advance(&mut self, fields: &EeCalamityFields, links: &mut EeCalamityLinks) -> Option<Release> {
        loop {
            match *self {
                Self::Sounds => {
                    *self = Self::Media;
                    return Some(Release::StopSounds);
                }
                Self::Media => {
                    *self = Self::Target;
                    // A loaded copy with a caster ID but no live caster did
                    // not acquire any class assets.
                    if fields.mOriginatingUnitID == u32::MAX || links.mCasterUnit.is_some() {
                        return Some(Release::Media { class: links.mClass, caster: links.mCasterUnit });
                    }
                }
                Self::Target => {
                    *self = Self::Caster;
                    links.mClass = None;
                    if let Some(unit) = links.mTargetUnit {
                        return Some(Release::Unit(unit));
                    }
                }
                Self::Caster => {
                    *self = Self::Finish;
                    links.mTargetUnit = None;
                    if let Some(unit) = links.mCasterUnit {
                        return Some(Release::Unit(unit));
                    }
                }
                Self::Finish => {
                    *self = Self::Done;
                    links.mCasterUnit = None;
                    return Some(Release::ReleaseSounds);
                }
                Self::Done => return None,
            }
        }
    }
}

pub fn media_player(world: &crate::World, caster: Option<UnitHandle>) -> Option<PlayerHandle> {
    let player = match caster {
        None => crate::ids::PlayerId::new(0),
        Some(caster) => world.units().get_by_handle(caster).and_then(|unit| unit.rts.mPlayer),
    };
    player.and_then(|id| world.player_key(id))
}

/// Database and unit IDs as received from a goal or scenario command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CastTarget {
    Global,
    Location(i32, i32),
    Unit(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastOrder {
    pub class: u32,
    pub caster: u32,
    pub player: u32,
    pub target: CastTarget,
}

/// Unit generations are resolved by the consumer in the emitting world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Destination {
    Global,
    Location(Ge3DPoint),
    Unit(crate::ids::UnitId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedCast {
    pub caster: Option<crate::ids::UnitId>,
    pub player: u32,
    pub target: Destination,
}

/// Target checks and admission must resolve the same player bucket. An
/// installed map alone can also be a staged load, before header publication.
pub(crate) fn cast_unit(world: &crate::World, id: u32) -> Option<UnitHandle> {
    let unit = if crate::units::rec::standalone_orders(world) {
        crate::units::uu_cases::scenario_unit_in(world, id)
    } else {
        crate::units::uu_cases::world_unit_in(world, id)
    };
    UnitHandle::from_u64(unit)
}

impl CastOrder {
    fn resolve(self, world: &crate::World, class: ClassSnapshot) -> Option<ResolvedCast> {
        if class.handle.is_none() {
            return None;
        }
        let target = match (self.target, cc::target_kind(class.kind)) {
            (CastTarget::Global, cc::EE_CALAMITY_TARGET_GLOBAL) => Destination::Global,
            (CastTarget::Location(x, y), cc::EE_CALAMITY_TARGET_LOCATION) => {
                let z = world.map()?.tile(x as u32 as i64, y as u32 as i64)?.height();
                Destination::Location(Ge3DPoint::new(x as f32 + 0.5, y as f32 + 0.5, z))
            }
            (CastTarget::Unit(id), cc::EE_CALAMITY_TARGET_UNIT) => {
                let unit = cast_unit(world, id);
                Destination::Unit(world.units().id_of_handle(unit)?)
            }
            _ => return None,
        };
        let caster = world.units().id_of_handle(cast_unit(world, self.caster));
        // Scenario and projectile casts can omit the caster, except for global casts.
        if caster.is_none() && (self.caster != u32::MAX || matches!(target, Destination::Global)) {
            return None;
        }
        Some(ResolvedCast { caster, player: self.player, target })
    }

    /// The result describes creation, even when the subsequent Start fails.
    /// Rejected orders still produce CALC unless the database is unloaded.
    pub fn issue(self, world: &mut crate::World) -> CastAdmission {
        let Some(classes) = world.calamity_classes.0.clone() else {
            return CastAdmission { accepted: false, pending: None };
        };
        let cast = classes.get(self.class as usize).copied().flatten().and_then(|class| self.resolve(world, class));
        let start = CalamityStart { order: self, classes, cast };
        let db = world.shared.environment.calamities.clone();
        use super::calamity_update::kind;
        // Special orders have no startup assets, helpers or effects. Their
        // first gameplay action occurs on Update. The observer only writes
        // CALT/CALS/CALK/CALC, after the caller finishes paying for the cast.
        if let Some((row, _, _)) = start.request(&world.calamity_classes) {
            let class = start.classes[row as usize].unwrap();
            if matches!(class.kind, kind::SPECIAL_ATTACK | kind::SPECIAL_LOCATION) {
                debug_assert!(class.assets().next().is_none());
                let prepared = start.begin(world).expect("resolved special order").bind_target(world);
                let active = prepared.activate_quiet(&mut world.active_casts, start.order.player);
                if db.recording.active() {
                    world.observe_calamity(CastObservation { start, active: Some(active) });
                }
            } else {
                assert!(class.is_simulation_order(), "unsupported calamity class {}", class.kind);
                return CastAdmission { accepted: true, pending: Some(start) };
            }
        } else if db.recording.active() {
            world.observe_calamity(CastObservation { start, active: None });
        }
        CastAdmission { accepted: cast.is_some(), pending: None }
    }
}

use crate::world::game_hooks::GameWorld;

/// Finish immediately after the issuing borrow ends. Payment, effects
/// and visibility changes can all need the world again.
#[must_use]
#[derive(Debug, PartialEq)]
pub struct CastAdmission {
    accepted: bool,
    pending: Option<CalamityStart>,
}

impl CastAdmission {
    pub fn accepted(&self) -> bool {
        self.accepted
    }

    pub fn finish(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> bool {
        let Some(start) = self.pending else { return self.accepted };
        owner.flush_before_transaction(sim_world);
        use super::calamity_update::kind;
        let Some((shared, bound)) = CastBinding::New(&start).acquire(owner, sim_world) else { return false };
        let db = &shared.environment.calamities;
        let BoundCast::Prepared(mut prepared) = bound else {
            start.finish(sim_world);
            return true;
        };
        let class = prepared.class;
        let handle = prepared.handle;
        // Sight callbacks run during binding. Preserve the capture decision
        // made before invoking them, as for the other launch callbacks.
        let capture = match &prepared.launch {
            Some(CastLaunch::Sight(_, capture)) => *capture,
            _ => db.recording.active(),
        };
        if prepared.launch.is_none() {
            sim_world.active_casts.head_mut(handle).fields.mPlayerNumber = start.order.player;
            if capture {
                OrderObservation::Begin { handle }.emit(owner, sim_world);
            }
        }
        let snapshot = sim_world.active_casts.head(handle).links;
        let links = &snapshot;
        let started = match (class.kind, prepared.launch.take()) {
            (_, Some(CastLaunch::Quake(from))) => {
                let mut step = DisasterStep::read(owner, class, handle, sim_world.active_casts.head(handle), capture);
                let started = super::calamity_quake::start(&mut step, from, sim_world);
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (kind, None) if DISASTERS.contains(&kind) => {
                let mut step = DisasterStep::read(owner, class, handle, sim_world.active_casts.head(handle), capture);
                let started = match kind {
                    kind::EARTHQUAKE => super::calamity_quake::start(&mut step, None, sim_world),
                    kind::HURRICANE => super::calamity_hurricane::start(&mut step, sim_world),
                    kind::METEOR_STORM => super::calamity_disaster::start_meteor(&mut step),
                    _ => unreachable!("disaster launch prepared during binding"),
                };
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (_, Some(CastLaunch::Volcano(height))) => {
                OrderMedia::StartSound { handle }.emit(owner, sim_world);
                sim_world.active_casts.head_mut(handle).fields.mHeight = height;
                true
            }
            (_, Some(CastLaunch::Infection(launch))) => {
                let mut step = UnitSpell::read(owner, *class, handle, sim_world.active_casts.head(handle), capture);
                let started = super::calamity_disease::finish_start(&mut step, launch, sim_world);
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (_, Some(CastLaunch::Teleport(launch))) => {
                if let Some(launch) = launch {
                    launch.finish(owner, sim_world);
                    OrderMedia::StartSound { handle }.emit(owner, sim_world);
                    true
                } else {
                    false
                }
            }
            (_, Some(CastLaunch::Warp(launch))) => {
                let mut step = UnitSpell::read(owner, *class, handle, sim_world.active_casts.head(handle), capture);
                let started = super::calamity_warp::start(&mut step, launch, sim_world);
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (kind::DROP_OBJECT, None) => {
                let at = links.launch_drop(owner, class.effects[0], capture, sim_world);
                if class.sounds[0] != 0 {
                    OrderMedia::StartAt { handle, at }.emit(owner, sim_world);
                }
                true
            }
            (_, Some(CastLaunch::Cloak(cloak))) => {
                let caster = links.mCasterUnit;
                if let Some((at, area)) = cloak.and_then(|cloak| cloak.install(owner, sim_world)) {
                    // The sound and any capitol casts must see the installed position.
                    sim_world.active_casts.head_mut(handle).links.mTargetLocation = at;
                    OrderMedia::StartSound { handle }.emit(owner, sim_world);
                    let activation =
                        CastBinding::Cloak { caster, area, class, wave: super::cloak_group::Propagation::Start };
                    let Some((_, BoundCast::Cloaked)) = activation.acquire(owner, sim_world) else {
                        unreachable!("cloak activation")
                    };
                    true
                } else {
                    false
                }
            }
            (_, Some(CastLaunch::Bomb(launch))) => {
                if let Some(launch) = launch {
                    OrderMedia::StartAt { handle, at: launch.at }.emit(owner, sim_world);
                    true
                } else {
                    false
                }
            }
            (_, Some(CastLaunch::Morale(effect))) => {
                sim_world.active_casts.head_mut(handle).links.mEffectHandle.mValue = effect;
                if class.sounds[0] != 0 {
                    OrderMedia::StartSound { handle }.emit(owner, sim_world);
                }
                true
            }
            (_, Some(CastLaunch::Sight(None, _))) => true,
            (_, Some(CastLaunch::Conscript(order))) => {
                let result = order.execute(owner, sim_world);
                debug_assert_eq!(result, 1);
                true
            }
            _ => unreachable!("pending calamity class"),
        };
        if capture {
            OrderObservation::Started { handle, started }.emit(owner, sim_world);
        }
        db.record_start(prepared.class, &sim_world.active_casts.head(handle).fields, started);
        if !started {
            // Start can fail after admission and payment. There
            // is no active slot and no Stop, but the cast still owns links.
            db.release(owner, ReleaseScope::Pending { handle }, sim_world);
            start.finish(sim_world);
            return true;
        }
        let Some((_, BoundCast::Active(handle, slot))) = CastBinding::Started(prepared).acquire(owner, sim_world)
        else {
            unreachable!("successful start always registers its cast");
        };
        if capture {
            OrderObservation::Saved { handle, slot }.emit(owner, sim_world);
        }
        start.finish(sim_world);
        true
    }
}

impl EeCalamityLinks {
    /// Destruction can reenter a cast. Observe the old link before
    /// destroying its effect and let callers clear it after delivery.
    pub(super) fn retire_effect(&mut self, owner: &dyn GameWorld, capture: bool, sim_world: &mut crate::World) {
        super::calamity_orders::EffectEnd::Visual(self.mEffectHandle.mValue)
            .retire(None)
            .finish(owner, capture, sim_world);
        self.mEffectHandle.mValue = 0;
    }

    /// Only a launch sets the sound position. This effect is fire-and-forget,
    /// so linked effects must receive their handles before the parent.
    fn launch_drop(
        &self,
        owner: &dyn GameWorld,
        graphic_effect: u64,
        capture: bool,
        sim_world: &mut crate::World,
    ) -> Ge3DPoint {
        use crate::world::{
            effects::{EffectPlace, EffectRequest},
            outputs::MediaRequest,
        };
        let Some(caster) = self.mCasterUnit.filter(|_| graphic_effect != 0) else { return Ge3DPoint::default() };
        let at = self.mTargetLocation;
        let place = EffectPlace::UnitToPoint { unit: caster.raw_u64(), at, goal_index: 0 };
        if capture {
            OrderObservation::StartPoint(at).emit(owner, sim_world);
        }
        MediaRequest::effect(EffectRequest { graphic_effect, place }).submit(owner, sim_world);
        at
    }
}

/// Restore acquires the same references as a cast, but skips on-demand
/// warnings and leaves effect preloading to the save loader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AssetPhase {
    Cast,
    Restore,
}

impl ClassSnapshot {
    /// Follow the original class order. Upgrade loads can change later
    /// player slots, so finish each request before resolving the next.
    fn load_assets(
        &self,
        owner: &dyn GameWorld,
        shared: &crate::world::game_hooks::SharedWorld,
        player: Option<PlayerHandle>,
        phase: AssetPhase,
        sim_world: &mut crate::World,
    ) {
        let player = PlayerHandle::opt_u64(player);
        use crate::units::upgrade_media::{Request, UpgradeRequest, EE_UNITS_UPGRADE_MEDIA_LOAD};
        use cc::ClassAsset;
        for asset in self.assets() {
            match asset {
                ClassAsset::Effect(effect) => shared.graphic_effects.load(
                    owner,
                    &shared.graphics,
                    effect as usize,
                    true,
                    phase == AssetPhase::Cast,
                    sim_world,
                ),
                ClassAsset::Sound(sound) => shared.sounds.load_media(owner, sound as usize, true, sim_world),
                ClassAsset::Unit(index) => {
                    let request = match phase {
                        AssetPhase::Cast => UpgradeRequest::cast_unit(player, index),
                        AssetPhase::Restore => {
                            UpgradeRequest::slot(player, index as u32 as usize, EE_UNITS_UPGRADE_MEDIA_LOAD)
                        }
                    };
                    request.submit(owner, sim_world);
                }
                ClassAsset::Buttons(index) => {
                    UpgradeRequest::slot(player, index as u32 as usize, Request::LoadButtons).submit(owner, sim_world);
                }
            }
        }
    }

    /// The caster can change owners between the cast and destruction.
    pub fn unload_assets(&self, owner: &dyn GameWorld, caster: Option<UnitHandle>, sim_world: &mut crate::World) {
        use crate::geom::graphic_store::GraphicRequest;
        use crate::units::upgrade_media::{Request, UpgradeRequest};
        use crate::world::outputs::MediaRequest;
        use cc::ClassAsset;

        let mut assets = self.assets().peekable();
        if assets.peek().is_none() {
            return;
        }
        // A Lua callback can also release a cast. Pin only its media
        // catalogs across delivery, even when the VM outlives the tick.
        use crate::world::game_hooks::Access;
        let catalogs = |s: &crate::world::game_hooks::SharedWorld| {
            (s.graphic_effects.clone(), s.graphics.clone(), s.sounds.clone())
        };
        let (effects, graphics, sounds) = match owner.access(std::panic::Location::caller()) {
            Access::Standalone(store) => catalogs(&store.shared()),
            Access::Connected(host) => catalogs(host.session()),
            Access::ScriptCommand(command) => catalogs(command.resources()),
            Access::StandaloneVm(weak) => catalogs(&weak.upgrade().expect("closed Lua session").shared()),
            #[cfg(any(test, feature = "test-world"))]
            Access::Fixture => owner.inspect(|world| catalogs(&world.shared)),
        };
        let needs_player = self.assets().any(|asset| matches!(asset, ClassAsset::Unit(_)));
        let mut player = None;
        // A missing row cannot call back. Sample the player only when the
        // first delivery is committed, before control returns to the game.
        let mut deliver = |request: MediaRequest, player: &mut Option<Option<PlayerHandle>>| {
            let caster = (needs_player && player.is_none()).then_some(caster);
            if let Some(selected) = request.submit_with_caster(owner, caster, sim_world) {
                *player = Some(selected);
            }
        };
        while let Some(asset) = assets.next() {
            match asset {
                ClassAsset::Effect(effect) => {
                    for row in effects.media_rows(&graphics, effect as usize, false) {
                        deliver(MediaRequest::graphic(GraphicRequest { row, load: false }), &mut player);
                    }
                }
                ClassAsset::Sound(sound) => {
                    if sounds.record(sound as usize).is_some() {
                        deliver(MediaRequest::sound(sound as usize, false), &mut player);
                    }
                }
                ClassAsset::Unit(index) => {
                    // The only remaining asset can be this unit's buttons.
                    let buttons = match assets.next() {
                        None => false,
                        Some(ClassAsset::Buttons(slot)) if slot == index && assets.next().is_none() => true,
                        _ => unreachable!("unexpected media after a calamity unit"),
                    };
                    let index = index as u32 as usize;
                    if let Some(player) = player {
                        UpgradeRequest::slot(PlayerHandle::opt_u64(player), index, Request::Unload)
                            .submit(owner, sim_world);
                        if buttons {
                            UpgradeRequest::slot(PlayerHandle::opt_u64(player), index, Request::UnloadButtons)
                                .submit(owner, sim_world);
                        }
                    } else {
                        UpgradeRequest::unload_cast(caster, index, buttons).submit(owner, sim_world);
                    }
                    return;
                }
                ClassAsset::Buttons(_) => unreachable!("calamity buttons always follow a unit"),
            }
        }
    }
}

/// Presentation requests for a live cast. Presentation can own its audio
/// nodes but never decides whether a cast is active or a buff is applied.
#[derive(Debug, PartialEq)]
pub enum OrderMedia {
    StartSound {
        handle: CastHandle,
    },
    PlayAtTarget {
        handle: CastHandle,
    },
    QuakeSound {
        handle: CastHandle,
        volume: f32,
    },
    /// Shake contains the sampled angle and the amplitude before camera attenuation.
    QuakeCamera {
        handle: CastHandle,
        volume: f32,
        minimum: f32,
        falloff: f32,
        shake: Option<[f32; 2]>,
    },
    StartAt {
        handle: CastHandle,
        at: Ge3DPoint,
    },
    UpdateSound {
        handle: CastHandle,
        secondary: bool,
    },
    StartSecondary {
        handle: CastHandle,
    },
    UpdateSecondary {
        handle: CastHandle,
    },
    PlaySecondary {
        handle: CastHandle,
    },
    StopPrimary {
        handle: CastHandle,
    },
    StopSounds {
        handle: CastHandle,
    },
    ReleaseSounds {
        handle: CastHandle,
    },
    WarpSound {
        handle: CastHandle,
        departing: bool,
    },
    UpdateWarpSounds {
        handle: CastHandle,
    },
}

/// Synchronous capture points. A handle is valid only for the duration of
/// delivery, so these observations must never enter a standalone output queue.
#[derive(Debug, PartialEq)]
pub enum OrderObservation {
    Begin { handle: CastHandle },
    Started { handle: CastHandle, started: bool },
    Saved { handle: CastHandle, slot: u32 },
    Updating { handle: CastHandle, elapsed: f32 },
    SpecialAttack(u32),
    SpecialLocation,
    Morale,
    StartPoint(Ge3DPoint),
    TeleportHold,
    TeleportJump,
    BombMark,
    BombDisable,
    ApplyEffect,
    PlacedEffect { effect: u32, at: Ge3DPoint },
    CreateHelper(i32),
    HelperUpdate { id: i32, present: bool },
    ContagionBegin { helper: super::contagion_store::ContagionSnapshot, elapsed: f32 },
    ContagionEnd(super::contagion_store::ContagionSnapshot),
    DestroyEffect(u32),
    LaunchMeteor,
    RandomGenerate(f32),
    RandomRange(f32),
    CreateVolcano(i32),
    CreateStorm(bool),
    Strike(u32),
    UnitsNear(u32),
    Immune(u32),
    TakeHit { unit: u32, damage: i32, player: u32, mode: i32 },
    Cracks,
    WarpTint,
    WarpDepart,
    WarpReturn,
    WarpBlink,
    Updated { handle: CastHandle, result: i32 },
    Aged { handle: CastHandle, slot: u32, before: f32 },
    Stopping { handle: CastHandle },
    Stopped { handle: CastHandle },
}

impl super::calamity_orders::OrderPhase {
    fn prepare_for(self, world: &crate::World, links: &EeCalamityLinks) -> super::calamity_orders::PreparedOrder {
        let at = links.mTargetLocation;
        let actors = [links.mCasterUnit, links.mTargetUnit];
        self.prepare(world, actors, [at.x, at.y, at.z])
    }
}

/// An already committed special order or a rejected cast. The observer
/// cannot register or remove a cast.
#[derive(Debug, PartialEq)]
pub struct CastObservation {
    start: CalamityStart,
    active: Option<(CastHandle, u32)>,
}

impl CastObservation {
    pub fn active(&self, world: &crate::World) -> Option<(CastHandle, u32)> {
        let (_, class, _) = self.start.request(&world.calamity_classes)?;
        let (handle, slot) = self.active?;
        let (current, _, _, links) = world.active_casts.order(slot as usize)?;
        (current == handle && links.mClass == class).then_some((handle, slot))
    }
    pub fn record_start(&self, world: &crate::World, fields: &EeCalamityFields) {
        if let Some((row, _, _)) = self.start.request(&world.calamity_classes) {
            world.shared.environment.calamities.record_start(
                self.start.classes[row as usize].as_ref().unwrap(),
                fields,
                true,
            );
        }
    }
    pub fn finish(self, world: &crate::World) {
        self.start.finish(world);
    }
}

type Classes = Vec<Option<ClassSnapshot>>;

/// The loaded class rows. They belong to the world: a load or a teardown replaces
/// them between ticks, and never while a cast still holds its rows.
#[derive(Debug, Clone, Default)]
pub struct CalamityClasses(pub(super) Option<Arc<Classes>>);

impl CalamityClasses {
    pub fn loaded(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn rows(&self) -> &[Option<ClassSnapshot>] {
        self.0.as_deref().map(Vec::as_slice).unwrap_or_default()
    }

    /// The rows are the ones an order was issued with, not equal ones of another load.
    fn lends(&self, classes: &Arc<Classes>) -> bool {
        self.0.as_ref().is_some_and(|rows| Arc::ptr_eq(rows, classes))
    }

    fn replace(&mut self, rows: Option<Arc<Classes>>) -> u32 {
        if let Some(previous) = &self.0 {
            assert_eq!(Arc::strong_count(previous), 1, "cannot unload during a cast");
        }
        std::mem::replace(&mut self.0, rows).map_or(0, |old| old.len() as u32)
    }

    pub fn unload(&mut self) -> u32 {
        self.replace(None)
    }

    pub fn replace_classes(&mut self, rows: Vec<Option<ClassSnapshot>>) {
        self.replace(Some(Arc::new(rows)));
    }

    pub fn class_count(&self) -> u32 {
        self.rows().len() as u32
    }

    pub fn class(&self, key: ClassKey) -> Option<ClassSnapshot> {
        match key {
            ClassKey::Index(i) => *self.rows().get(i as usize)?,
            ClassKey::Handle(h) => self.rows().iter().flatten().copied().find(|row| h.is_some() && h == row.handle),
        }
    }

    pub fn class_index(&self, handle: Option<CalamityClassHandle>) -> Option<usize> {
        self.rows().iter().position(|row| row.as_ref().and_then(|c| c.handle) == handle)
    }

    /// Before 0.30 the save cannot reconnect these contagions. Keep an
    /// empty file slot so helpers still resolve later records by index,
    /// and reject the record before acquiring unit references or media.
    pub fn stage_restore(&self, record: CalamityHead, version: (u32, u32)) -> Option<CalamityHead> {
        use super::calamity_update::kind::{FIRE, LEPROSY, PLAGUE};
        let class = self.class(ClassKey::Handle(record.links.mClass))?;
        (version >= (0, 30) || !matches!(class.kind, PLAGUE | LEPROSY | FIRE)).then_some(record)
    }
}

/// A lease on numeric descriptors prevents unloading the corresponding game
/// resources before Start returns. It carries no callbacks or resource owners.
#[derive(Debug)]
struct CalamityStart {
    order: CastOrder,
    classes: Arc<Classes>,
    cast: Option<ResolvedCast>,
}

impl PartialEq for CalamityStart {
    fn eq(&self, other: &Self) -> bool {
        self.order == other.order && self.cast == other.cast && Arc::ptr_eq(&self.classes, &other.classes)
    }
}

impl CalamityStart {
    /// A different session can have identical class numbers and unit generations.
    pub fn request(&self, classes: &CalamityClasses) -> Option<(u32, Option<CalamityClassHandle>, ResolvedCast)> {
        let cast = self.cast?;
        if !classes.lends(&self.classes) {
            return None;
        }
        let class = self.classes.get(self.order.class as usize)?.as_ref()?;
        Some((self.order.class, class.handle, cast))
    }

    /// CALT and CALS must be written before this order's CALC.
    pub fn finish(self, world: &crate::World) {
        let recording = &world.shared.environment.calamities.recording;
        if recording.active() && world.calamity_classes.lends(&self.classes) {
            super::capture_rec::calamity(recording, self.order, self.cast.is_some());
        }
    }
}

enum BoundCast<'a> {
    Cloaked,
    Prepared(PreparedCast<'a>),
    Active(CastHandle, u32),
}

/// Fresh and restored casts both acquire the caster before the target.
/// Media requests, initial infection and capture observations can reenter.
/// Complete as much of the cast as possible before each such boundary.
enum CastBinding<'a> {
    Started(PreparedCast<'a>),
    Cloak {
        caster: Option<UnitHandle>,
        area: crate::ids::AreaEffectHandle,
        class: &'a ClassSnapshot,
        wave: super::cloak_group::Propagation,
    },
    New(&'a CalamityStart),
    Saved {
        class: &'a ClassSnapshot,
        head: Box<CalamityHead>,
    },
}

enum TargetBinding<'a> {
    New(&'a CalamityStart, Destination),
    Saved,
}

#[must_use]
struct CastMedia<'a> {
    target: TargetBinding<'a>,
    class: &'a ClassSnapshot,
    /// Whose assets to load; the outer level is `None` when nothing is to be loaded.
    player: Option<Option<PlayerHandle>>,
    head: Box<CalamityHead>,
}

/// Prepared after target retention and Begin, never during save repair.
enum CastLaunch {
    Quake(Option<Ge3DPoint>),
    Warp(super::calamity_warp::Launch),
    Cloak(Option<super::calamity_cloak::Cloak>),
    Volcano(f32),
    Infection(super::calamity_disease_fx::Launch),
    Bomb(Option<super::calamity_bomb_fx::Launch>),
    Teleport(Option<super::calamity_teleport::Launch>),
    Morale(u32),
    Sight(Option<super::calamity_orders::SightChange>, bool),
    Conscript(super::calamity_orders::PreparedOrder),
}

impl CastLaunch {
    /// The observer sees the frozen launch point before the effect manager
    /// checks the live units and assigns the next effect handle.
    fn observation(&self) -> Option<Ge3DPoint> {
        match self {
            Self::Bomb(Some(bomb)) => bomb.observation(),
            Self::Infection(super::calamity_disease_fx::Launch::Area(area)) => area.observation(),
            _ => None,
        }
    }

    fn after_point(&mut self, world: &mut crate::World) {
        match self {
            Self::Bomb(Some(bomb)) => bomb.after_point(world),
            Self::Infection(super::calamity_disease_fx::Launch::Area(area)) => area.after_point(world),
            _ => unreachable!("only a pending point resumes launch"),
        }
    }
}

#[must_use]
struct PreparedCast<'a> {
    class: &'a ClassSnapshot,
    /// Its record in the world, staged until the cast is activated or released.
    handle: CastHandle,
    create_helper: bool,
    launch: Option<CastLaunch>,
    missing_link: bool,
}

impl<'a> CastBinding<'a> {
    fn begin_saved(world: &mut crate::World, class: &'a ClassSnapshot, mut head: Box<CalamityHead>) -> CastMedia<'a> {
        let caster_id = head.fields.mOriginatingUnitID;
        let caster = RepairedCasts::retain_saved(world, caster_id);
        head.links.mCasterUnit = caster;
        let player = if caster.is_some() {
            Some(media_player(world, caster))
        } else if caster_id == u32::MAX {
            // Published Gaia may precede installation of the saved players.
            Some(
                crate::world::WorldView::from_world(world)
                    .map_or_else(|| media_player(world, None), |view| view.player(0).map(|player| player.key())),
            )
        } else {
            None
        };
        CastMedia { target: TargetBinding::Saved, class, player, head }
    }

    fn acquire(
        self,
        owner: &dyn GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<(Arc<crate::world::game_hooks::SharedWorld>, BoundCast<'a>)> {
        use std::ops::ControlFlow::{Break, Continue};

        use super::{calamity_infection as infection, calamity_update::kind, contagion_store::ActiveHelper};
        enum Bind<'a> {
            Caster(CastBinding<'a>),
            Target(CastMedia<'a>),
            Infected(PreparedCast<'a>, ActiveHelper),
            Launch(PreparedCast<'a>),
            AfterPoint(PreparedCast<'a>),
            Sight(PreparedCast<'a>, Arc<crate::world::game_hooks::SharedWorld>),
            Beam(PreparedCast<'a>, super::calamity_disease_fx::Beam, Arc<crate::world::game_hooks::SharedWorld>),
        }
        let player = match &self {
            Self::New(start) => Some(start.order.player),
            Self::Saved { .. } | Self::Started(_) | Self::Cloak { .. } => None,
        };
        let mut phase = Bind::Caster(self);
        loop {
            let mut cloak_event = None;
            let (shared, assets, next) = (|world: &mut crate::World| {
                let shared = world.shared.clone();
                let capture = shared.environment.calamities.recording.active();
                let mut assets = None;
                let mut ready = match phase {
                    Bind::Caster(binding) => {
                        let media = match binding {
                            Self::New(start) => start.begin(world)?,
                            Self::Saved { class, head } => Self::begin_saved(world, class, head),
                            Self::Cloak { caster, area, class, mut wave } => {
                                cloak_event = super::calamity_cloak::activate(world, &mut wave, caster, area, class);
                                if cloak_event.is_some() {
                                    let resume = Self::Cloak { caster, area, class, wave };
                                    return Some((shared, None, Continue(Bind::Caster(resume))));
                                }
                                return Some((shared, None, Break(BoundCast::Cloaked)));
                            }
                            Self::Started(cast) => {
                                let (handle, slot) = world.active_casts.activate(cast.handle, cast.class);
                                return Some((shared, None, Break(BoundCast::Active(handle, slot))));
                            }
                        };
                        assets = media.player.filter(|_| media.class.assets().next().is_some()).map(|player| {
                            let phase = match media.target {
                                TargetBinding::New(..) => AssetPhase::Cast,
                                TargetBinding::Saved => AssetPhase::Restore,
                            };
                            (media.class, player, phase)
                        });
                        let live_target = match media.target {
                            TargetBinding::New(_, destination) => matches!(destination, Destination::Unit(_)),
                            TargetBinding::Saved => media.head.fields.mHasTargetUnit,
                        };
                        if assets.is_some() && live_target {
                            return Some((shared, assets, Continue(Bind::Target(media))));
                        }
                        media.bind_target(world)
                    }
                    Bind::Target(media) => media.bind_target(world),
                    Bind::Infected(cast, active) => {
                        let id = active.finish(&mut world.contagions);
                        world.active_casts.head_mut(cast.handle).fields.mIntPlaceHolder1 = id;
                        cast
                    }
                    Bind::Beam(cast, beam, origin) => {
                        beam.emit(world);
                        return Some((origin, None, Break(BoundCast::Prepared(cast))));
                    }
                    Bind::Sight(mut cast, origin) => {
                        let Some(CastLaunch::Sight(Some(change), _)) = &mut cast.launch else {
                            unreachable!("sight resume")
                        };
                        change.apply_in(world);
                        return Some((origin, None, Break(BoundCast::Prepared(cast))));
                    }
                    Bind::AfterPoint(mut cast) => {
                        cast.launch.as_mut().expect("point launch").after_point(world);
                        return Some((shared, None, Break(BoundCast::Prepared(cast))));
                    }
                    Bind::Launch(mut cast) => {
                        cast.prepare_launch(world, owner, capture);
                        return Some((shared, None, Break(BoundCast::Prepared(cast))));
                    }
                };
                // Repair never replays Reset or Start. Live fire and plague
                // infect the held target before assigning the casting player.
                let Some(player) = player else { return Some((shared, assets, Break(BoundCast::Prepared(ready)))) };
                // With no assets or capture these launches have no work
                // between target retention and registration. In particular
                // they never reserve a visual or issue a sound.
                if matches!(ready.class.kind, kind::MORALE | kind::DROP_OBJECT)
                    && !capture
                    && ready.class.assets().next().is_none()
                    && !world.has_outputs()
                {
                    let (handle, slot) = ready.activate_quiet(&mut world.active_casts, player);
                    return Some((shared, None, Break(BoundCast::Active(handle, slot))));
                }
                // A location-only quake has no origin to resolve. Finish it
                // after media delivery, including Begin, without reopening the arena.
                if ready.class.kind == kind::EARTHQUAKE
                    && world.active_casts.head(ready.handle).links.mCasterUnit.is_none()
                {
                    return Some((shared, assets, Break(BoundCast::Prepared(ready))));
                }
                if INFECTIONS.contains(&ready.class.kind)
                    || matches!(
                        ready.class.kind,
                        kind::LOGIC_BOMB
                            | kind::MORALE
                            | kind::CONSCRIPTION
                            | kind::TELEPORT
                            | kind::VOLCANO
                            | kind::CLOAKING
                            | kind::LINE_OF_SIGHT
                            | kind::EARTHQUAKE
                            | kind::TIME_WARP
                    )
                {
                    if ready.create_helper {
                        ready.create_helper = false;
                        let step = ready.infection_step(world, owner, capture);
                        let (id, active) = infection::create_in(world, &step);
                        if let Some(active) = active {
                            return Some((shared, assets, Continue(Bind::Infected(ready, active))));
                        }
                        world.active_casts.head_mut(ready.handle).fields.mIntPlaceHolder1 = id;
                    }
                    world.active_casts.head_mut(ready.handle).fields.mPlayerNumber = player;
                    if capture || assets.is_some() {
                        return Some((shared, assets, Continue(Bind::Launch(ready))));
                    }
                    ready.prepare_launch(world, owner, capture);
                }
                Some((shared, assets, Break(BoundCast::Prepared(ready))))
            })(sim_world)?;
            owner.flush_outputs_in(sim_world);
            if let Some(event) = cloak_event {
                event.deliver(owner, sim_world);
            }
            if let Some((class, player, action)) = assets {
                class.load_assets(owner, &shared, player, action, sim_world);
            }
            phase = match next {
                Break(active @ (BoundCast::Active(..) | BoundCast::Cloaked)) => return Some((shared, active)),
                Break(BoundCast::Prepared(mut ready)) => {
                    if let Some(CastLaunch::Sight(change, _)) = &mut ready.launch {
                        *change = change.take().and_then(|change| change.deliver(owner, sim_world));
                        if change.is_some() {
                            phase = Bind::Sight(ready, shared);
                            continue;
                        }
                    }
                    // Deliver each beam before the next draw. Keep the admitting
                    // session pinned while callbacks can change the live terrain.
                    if let Some(CastLaunch::Infection(super::calamity_disease_fx::Launch::Scatter(scatter))) =
                        &mut ready.launch
                    {
                        if let Some(beam) = scatter.next_beam(sim_world) {
                            phase = Bind::Beam(ready, beam, shared);
                            continue;
                        }
                    }
                    let Some(at) = ready.launch.as_ref().and_then(CastLaunch::observation) else {
                        return Some((shared, BoundCast::Prepared(ready)));
                    };
                    OrderObservation::StartPoint(at).emit(owner, sim_world);
                    Bind::AfterPoint(ready)
                }
                Continue(next) => next,
            };
            let capture = shared.environment.calamities.recording.active();
            match &mut phase {
                Bind::Infected(cast, active) => {
                    let step = cast.infection_step(sim_world, owner, capture);
                    if let Some(target) = step.links.mTargetUnit {
                        infection::infect(&step, active, target, sim_world);
                    }
                }
                Bind::Launch(cast) if capture => {
                    let handle = cast.handle;
                    OrderObservation::Begin { handle }.emit(owner, sim_world);
                    if cast.class.kind == kind::VOLCANO {
                        let at = super::calamity_volcano::launch_point(
                            sim_world.active_casts.head(handle).links.mTargetLocation,
                        );
                        OrderObservation::StartPoint(at).emit(owner, sim_world);
                    }
                }
                _ => {}
            }
        }
    }
}

impl CalamityStart {
    pub fn begin(&self, world: &mut crate::World) -> Option<CastMedia<'_>> {
        let (row, class, request) = self.request(&world.calamity_classes)?;
        // Validate both generations before taking ownership of either.
        if let Destination::Unit(id) = request.target {
            world.units().get(id).expect("synchronous calamity target");
        }
        let mut head = Box::new(CalamityHead::empty());
        let caster = if let Some(id) = request.caster {
            world.units_mut().add_holder(id).expect("synchronous calamity caster");
            let u = world.units().get(id).unwrap();
            head.fields.mOriginatingUnitID = u.rts.mUnitID;
            u.key()
        } else {
            None
        };
        let player = media_player(world, caster);
        head.links.mClass = class;
        head.links.mCasterUnit = caster;
        let class = self.classes[row as usize].as_ref().expect("admitted class");
        Some(CastMedia { target: TargetBinding::New(self, request.target), class, player: Some(player), head })
    }
}

impl<'a> CastMedia<'a> {
    pub fn bind_target(self, world: &mut crate::World) -> PreparedCast<'a> {
        let Self { target, class, player, mut head } = self;
        let TargetBinding::New(start, destination) = target else {
            // Keep saved timers and geometry intact. A rejected caster must
            // still acquire and release any saved target in the usual order.
            let mut missing_link = player.is_none();
            if head.fields.mHasTargetUnit {
                let target = RepairedCasts::retain_saved(world, head.fields.mTargetUnitID);
                head.links.mTargetUnit = target;
                head.fields.mTargetUnitID = class.named_target(head.fields.mTargetUnitID);
                head.fields.mHasTargetUnit = target.is_some();
                missing_link |= target.is_none();
            }
            return PreparedCast {
                class,
                handle: world.active_casts.stage(head),
                launch: None,
                create_helper: false,
                missing_link,
            };
        };
        start.request(&world.calamity_classes).expect("cast resumed in its issuing session");
        let fields = &mut head.fields;
        let mut state = cc::EeCalamityReset::default();
        let (target, at) = match destination {
            Destination::Global => (None, Ge3DPoint::default()),
            Destination::Location(at) => (None, at),
            Destination::Unit(id) => {
                world.units_mut().add_holder(id).expect("synchronous calamity target");
                let u = world.units().get(id).unwrap();
                fields.mHasTargetUnit = true;
                fields.mTargetUnitID = u.rts.mUnitID;
                state.has_target = true;
                if let Some(parent) = u.unit.mComplexUnit.and_then(|key| world.units().get(key)) {
                    state.target_tile_x = parent.rts.mTileX;
                    state.target_tile_y = parent.rts.mTileY;
                    state.target_hit_points = parent.unit.mHitPoints;
                }
                (u.key(), Ge3DPoint::new(u.rts.mTileX as f32, u.rts.mTileY as f32, 0.))
            }
        };
        cc::reset(class.kind, &mut state);
        fields.mBoolPlaceHolder1 = state.bool1;
        fields.mBoolPlaceHolder2 = state.bool2;
        fields.mFloatPlaceHolder1 = state.float1;
        fields.mIntPlaceHolder1 = state.int1;
        fields.mIntPlaceHolder2 = state.int2;
        head.links.mTargetUnit = target;
        head.links.mTargetLocation = at;
        head.tail.mTilePlaceHolder1 = EeCalamityTile { mX: state.tile_x as u32, mY: state.tile_y as u32 };
        PreparedCast {
            class,
            handle: world.active_casts.stage(head),
            launch: None,
            create_helper: state.create_helper,
            missing_link: false,
        }
    }
}

impl PreparedCast<'_> {
    fn infection_step<'a>(&self, world: &crate::World, owner: &'a dyn GameWorld, capture: bool) -> UnitSpell<'a> {
        UnitSpell::read(owner, *self.class, self.handle, world.active_casts.head(self.handle), capture)
    }

    fn prepare_launch(&mut self, world: &mut crate::World, owner: &dyn GameWorld, capture: bool) {
        use super::{calamity_orders as orders, calamity_update::kind};
        let snapshot = world.active_casts.head(self.handle).links;
        let links = &snapshot;
        self.launch = Some(match self.class.kind {
            kind::EARTHQUAKE => {
                CastLaunch::Quake(super::calamity_quake_fx::launch(world, links, self.class.effects[1]))
            }
            kind::TIME_WARP => CastLaunch::Warp(super::calamity_warp::Launch::prepare(world, links.mTargetUnit)),
            kind::CLOAKING => CastLaunch::Cloak(super::calamity_cloak::Cloak::prepare(world, links.mCasterUnit)),
            kind::VOLCANO => {
                CastLaunch::Volcano(super::calamity_volcano::launch(world, self.class, links.mTargetLocation))
            }
            kind::LOGIC_BOMB => CastLaunch::Bomb(super::calamity_bomb_fx::Launch::prepare(world, links, self.class)),
            kind::TELEPORT => {
                CastLaunch::Teleport(super::calamity_teleport::Launch::prepare(world, links.mCasterUnit, self.class))
            }
            kind::LINE_OF_SIGHT => CastLaunch::Sight(
                orders::SightChange::prepare(world, links.mCasterUnit, true, self.class.sight_bonus),
                capture,
            ),
            kind::MORALE => {
                CastLaunch::Morale(orders::start_morale(world, links.mCasterUnit, links.mTargetUnit, self.class))
            }
            kind::CONSCRIPTION => CastLaunch::Conscript(orders::OrderPhase::Conscript.prepare_for(world, links)),
            _ => {
                let mut step = self.infection_step(world, owner, capture);
                let launch = super::calamity_disease_fx::Launch::prepare(world, &mut step);
                world.active_casts.head_mut(self.handle).fields = step.fields;
                CastLaunch::Infection(launch)
            }
        });
    }

    fn activate_quiet(self, active: &mut ActiveCasts, player: u32) -> (CastHandle, u32) {
        debug_assert!(!self.create_helper);
        active.head_mut(self.handle).fields.mPlayerNumber = player;
        active.activate(self.handle, self.class)
    }
}

impl Calamities {
    fn record_start(&self, class: &ClassSnapshot, fields: &EeCalamityFields, started: bool) {
        if self.recording.active() {
            let mut r = super::capture_rec::Bytes::default();
            r.i32(class.kind.into()).u32(fields.mPlayerNumber).f32(fields.mTimeAlive).u32(u32::from(started));
            self.recording.commit(super::capture_rec::tag(b"CALS"), &r.0);
        }
    }
}

/// Capture services shared across cast callbacks.
#[derive(Debug, Default)]
pub struct Calamities {
    /// Capture for this session, including casts during a staged load.
    pub recording: Arc<crate::app::capture::Recording>,
    pub(super) cast_depth: std::sync::atomic::AtomicUsize,
}

/// The casts live beside their unit references and contagion helpers. A handle
/// names one cast in its world for good, whichever list holds the record.
#[derive(Debug, Default)]
pub struct ActiveCasts {
    active: Vec<ActiveRecord>,
    /// Casts between their target binding and their activation or release. Only the
    /// operation that staged one removes it, so clearing the world leaves them.
    staged: Vec<CastRecord>,
    pub(crate) keys: crate::ids::KeyIssuer<CastHandle>,
}

/// A cast outside the active list. No borrow of a record may span the delivery
/// of an output: whoever receives it finds the record by its handle.
#[derive(Debug)]
struct CastRecord {
    handle: CastHandle,
    head: Box<CalamityHead>,
}

impl ActiveCasts {
    fn issue(&mut self, head: Box<CalamityHead>) -> CastRecord {
        CastRecord { handle: self.keys.issue(), head }
    }

    fn stage(&mut self, head: Box<CalamityHead>) -> CastHandle {
        let record = self.issue(head);
        let handle = record.handle;
        self.staged.push(record);
        handle
    }

    fn unstage(&mut self, handle: CastHandle) -> CastRecord {
        let index = self.staged.iter().position(|cast| cast.handle == handle).expect("staged cast");
        self.staged.remove(index)
    }

    /// The record of a cast that is active, starting or being released.
    pub fn get(&self, handle: CastHandle) -> Option<&CalamityHead> {
        let staged = self.staged.iter().map(|cast| (cast.handle, &*cast.head));
        let active = self.active.iter().map(|cast| (cast.handle, &*cast.head));
        staged.chain(active).find_map(|(key, head)| (key == handle).then_some(head))
    }

    pub fn head(&self, handle: CastHandle) -> &CalamityHead {
        self.get(handle).expect("live cast")
    }

    pub fn head_mut(&mut self, handle: CastHandle) -> &mut CalamityHead {
        let staged = self.staged.iter_mut().map(|cast| (cast.handle, &mut *cast.head));
        let active = self.active.iter_mut().map(|cast| (cast.handle, &mut *cast.head));
        staged.chain(active).find_map(|(key, head)| (key == handle).then_some(head)).expect("live cast")
    }
}

/// A disaster borrows its class for one dispatch. A unit spell carries a
/// snapshot between phases. Both publish to the same active slot, but each
/// owns a different subset of the links across a callback.
pub(super) type DisasterStep<'a> = CastStep<'a, &'a ClassSnapshot>;
pub(super) type UnitSpell<'a> = CastStep<'a, ClassSnapshot>;

#[cfg(not(test))]
enum StoppingSpell<'a> {
    Warp { step: UnitSpell<'a>, complex: Option<UnitHandle> },
    Infection(UnitSpell<'a>),
}

pub(super) struct CastStep<'a, C> {
    pub(super) owner: &'a dyn GameWorld,
    pub(super) class: C,
    pub(super) handle: CastHandle,
    pub(super) capture: bool,
    pub(super) fields: EeCalamityFields,
    pub(super) links: EeCalamityLinks,
    pub(super) tile: EeCalamityTile,
    active: Option<(&'a Calamities, usize)>,
}

pub(super) trait CastWrite {
    fn write(&self, head: &mut CalamityHead);
}

impl<'a, C> CastStep<'a, C> {
    pub(super) fn read(
        owner: &'a dyn GameWorld,
        class: C,
        handle: CastHandle,
        head: &CalamityHead,
        capture: bool,
    ) -> Self {
        Self {
            owner,
            class,
            handle,
            capture,
            fields: head.fields,
            links: head.links,
            tile: head.tail.mTilePlaceHolder1,
            active: None,
        }
    }
}

#[cfg(test)]
impl<'a> DisasterStep<'a> {
    pub(super) fn fixture(owner: &'a dyn GameWorld, class: &'a ClassSnapshot, links: EeCalamityLinks) -> Self {
        let mut head = CalamityHead::empty();
        head.links = links;
        Self::read(owner, class, CastHandle::fixture(1), &head, false)
    }
}

impl CastWrite for DisasterStep<'_> {
    fn write(&self, head: &mut CalamityHead) {
        // Camera projection may have updated the viewer's shake strength.
        let factor = head.fields.mEpicenterFactor;
        head.fields = self.fields;
        head.fields.mEpicenterFactor = factor;
        head.links.mTargetUnit = self.links.mTargetUnit;
        head.links.mTargetLocation = self.links.mTargetLocation;
        head.links.mRectangle = self.links.mRectangle;
        head.links.mEffectHandle = self.links.mEffectHandle;
    }
}

#[cfg(test)]
impl<'a> UnitSpell<'a> {
    pub(super) fn fixture(owner: &'a dyn GameWorld, class: &ClassSnapshot, links: EeCalamityLinks) -> Self {
        let mut head = CalamityHead::empty();
        head.links = links;
        Self::read(owner, *class, CastHandle::fixture(1), &head, false)
    }
}

impl CastWrite for UnitSpell<'_> {
    fn write(&self, head: &mut CalamityHead) {
        head.fields = self.fields;
        head.links.mEffectHandle = self.links.mEffectHandle;
        // Only warp moves its target. Infection can reenter unit processing
        // and must leave the live location and both sound nodes alone.
        if self.class.kind == super::calamity_update::kind::TIME_WARP {
            head.links.mTargetLocation = self.links.mTargetLocation;
        }
    }
}

impl<C> CastStep<'_, C>
where
    Self: CastWrite,
{
    /// Start publishes the pending record immediately after it returns.
    /// A registered cast can be observed again during the next effect.
    pub(super) fn commit(&self, sim_world: &mut crate::World) {
        if self.active.is_some() {
            self.commit_in(sim_world);
        }
    }

    pub(super) fn commit_in(&self, world: &mut crate::World) {
        if let Some((_, slot)) = self.active {
            world.active_casts.edit_order(slot, self.handle, |head| self.write(head));
        }
    }
}

/// Every active record has one stable identity, including restored casts.
#[derive(Debug)]
struct ActiveRecord {
    handle: CastHandle,
    kind: i32,
    head: Box<CalamityHead>,
    media: bool,
}

const DISASTERS: &[i32] = {
    use super::calamity_update::kind;
    &[kind::EARTHQUAKE, kind::VOLCANO, kind::METEOR_STORM, kind::HURRICANE]
};

const INFECTIONS: &[i32] = {
    use super::calamity_update::kind;
    &[kind::FIRE, kind::PLAGUE, kind::LEPROSY, kind::AREA_EFFECT, kind::AE_EXTRA_DAMAGE, kind::AE_MIND_CONTROL]
};

/// These orders retain media until release, including after save repair.
const MEDIA_ORDERS: &[i32] = {
    use super::calamity_update::kind;
    &[kind::CLOAKING, kind::MORALE, kind::LOGIC_BOMB, kind::DROP_OBJECT, kind::TELEPORT, kind::TIME_WARP]
};

impl ClassSnapshot {
    fn owns_media(&self) -> bool {
        let kind = self.kind;
        DISASTERS.contains(&kind) || INFECTIONS.contains(&kind) || MEDIA_ORDERS.contains(&kind)
    }
}

impl ClassSnapshot {
    pub fn is_simulation_order(&self) -> bool {
        use super::calamity_update::kind;
        self.owns_media()
            || matches!(
                self.kind,
                kind::SPECIAL_ATTACK | kind::SPECIAL_LOCATION | kind::CONSCRIPTION | kind::LINE_OF_SIGHT
            )
    }
}

impl ActiveRecord {
    fn new(CastRecord { handle, head }: CastRecord, class: &ClassSnapshot, media_loaded: bool) -> Self {
        Self { handle, kind: class.kind, head, media: media_loaded && class.owns_media() }
    }
}

type OrderSnapshot = (CastHandle, i32, EeCalamityFields, EeCalamityLinks);

impl ActiveCasts {
    /// The save and capture readers name the cast by the handle this returns.
    pub fn activate_order(&mut self, head: Box<CalamityHead>, class: &ClassSnapshot) -> (CastHandle, u32) {
        let record = self.issue(head);
        self.push(record, class)
    }

    fn activate(&mut self, handle: CastHandle, class: &ClassSnapshot) -> (CastHandle, u32) {
        let record = self.unstage(handle);
        self.push(record, class)
    }

    fn push(&mut self, record: CastRecord, class: &ClassSnapshot) -> (CastHandle, u32) {
        assert!(class.is_simulation_order());
        debug_assert!(class.owns_media() || class.assets().next().is_none());
        assert_eq!(record.head.links.mClass, class.handle);
        let (handle, slot) = (record.handle, self.active.len() as u32);
        self.active.push(ActiveRecord::new(record, class, true));
        (handle, slot)
    }

    pub(crate) fn order(&self, slot: usize) -> Option<OrderSnapshot> {
        let record = self.active.get(slot)?;
        let head = &record.head;
        Some((record.handle, record.kind, head.fields, head.links))
    }

    pub(super) fn clear_effect(&mut self, slot: usize, handle: CastHandle) {
        self.edit_order(slot, handle, |head| head.links.mEffectHandle.mValue = 0);
    }

    fn edit_order(&mut self, slot: usize, handle: CastHandle, edit: impl FnOnce(&mut CalamityHead)) {
        let current = &mut self.active[slot];
        assert_eq!(current.handle, handle);
        edit(&mut current.head);
    }
}

impl Calamities {
    fn disaster_step<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        class: &'a ClassSnapshot,
        slot: usize,
        snapshot: OrderSnapshot,
    ) -> DisasterStep<'a> {
        let (handle, _, fields, links) = snapshot;
        DisasterStep {
            owner,
            class,
            handle,
            capture: self.recording.active(),
            fields,
            links,
            tile: Default::default(),
            active: Some((self, slot)),
        }
    }

    fn unit_spell_in<'a>(
        &'a self,
        world: &crate::World,
        owner: &'a dyn GameWorld,
        class: &ClassSnapshot,
        slot: usize,
    ) -> UnitSpell<'a> {
        let record = &world.active_casts.active[slot];
        let mut step = UnitSpell::read(owner, *class, record.handle, &record.head, self.recording.active());
        step.active = Some((self, slot));
        step
    }

    #[cfg(not(test))]
    fn dispatch_stop(
        &self,
        owner: &dyn GameWorld,
        slot: usize,
        snapshot: OrderSnapshot,
        unit_spell: Option<StoppingSpell<'_>>,
        sim_world: &mut crate::World,
    ) {
        use super::calamity_update::kind;
        let (handle, kind, fields, links) = snapshot;
        if DISASTERS.contains(&kind) {
            let class = sim_world.calamity_classes.class(ClassKey::Handle(links.mClass)).expect("live disaster class");
            let mut step = self.disaster_step(owner, &class, slot, snapshot);
            match kind {
                kind::EARTHQUAKE => super::calamity_quake::stop(&mut step, sim_world),
                kind::HURRICANE | kind::VOLCANO => super::calamity_hurricane::stop(&mut step, sim_world),
                _ => {}
            }
            step.commit(sim_world);
        } else if let Some(stop) = unit_spell {
            match stop {
                StoppingSpell::Warp { mut step, complex } => {
                    if let Some(complex) = complex {
                        super::calamity_warp::stop(&mut step, complex, sim_world);
                        step.commit(sim_world);
                    }
                    OrderMedia::StopSounds { handle }.emit(owner, sim_world);
                }
                StoppingSpell::Infection(mut step) => {
                    super::calamity_disease::stop(&mut step, sim_world);
                    step.commit(sim_world);
                }
            }
        } else if kind == kind::TELEPORT {
            OrderMedia::StopSounds { handle }.emit(owner, sim_world);
        } else if matches!(kind, kind::LOGIC_BOMB | kind::DROP_OBJECT | kind::MORALE) {
            let cast = Some((slot, handle));
            if kind == kind::MORALE {
                let class =
                    sim_world.calamity_classes.class(ClassKey::Handle(links.mClass)).expect("live morale class");
                if let Some(target) = links.mTargetUnit {
                    super::calamity_orders::EffectEnd::Morale {
                        target,
                        positive: class.positive,
                        applied: fields.mBoolPlaceHolder1,
                        effect: links.mEffectHandle.mValue,
                    }
                    .retire(cast)
                    .finish(owner, self.recording.active(), sim_world);
                }
            } else {
                if kind == kind::DROP_OBJECT {
                    let class =
                        sim_world.calamity_classes.class(ClassKey::Handle(links.mClass)).expect("live drop class");
                    super::calamity_drop::perform(owner, &links, &class, sim_world);
                }
                let end = super::calamity_orders::EffectEnd::Visual(links.mEffectHandle.mValue).retire(cast);
                match links.mTargetUnit.filter(|_| kind == kind::LOGIC_BOMB) {
                    Some(target) => super::calamity_bomb::restore(owner, target, end, &self.recording, sim_world),
                    None => end.finish(owner, self.recording.active(), sim_world),
                }
            }
            OrderMedia::StopSounds { handle }.emit(owner, sim_world);
        }
        if self.recording.active() {
            OrderObservation::Stopped { handle }.emit(owner, sim_world);
        }
    }

    /// Release links while retaining the caller's slot.
    #[cfg(not(test))]
    pub fn release_order(&self, owner: &dyn GameWorld, slot: usize, sim_world: &mut crate::World) -> bool {
        self.release(owner, ReleaseScope::Keep(slot), sim_world)
    }

    /// Ordinary holder decrements stay with the link lookup. Final unit
    /// destruction and media run outside the edit while that link is still visible.
    fn release(&self, owner: &dyn GameWorld, mut scope: ReleaseScope<'_>, sim_world: &mut crate::World) -> bool {
        use std::ops::ControlFlow::{Break, Continue};
        enum Pause {
            #[cfg(not(test))]
            Stop(StopEvent),
            #[cfg(not(test))]
            Sight(CastHandle, super::calamity_orders::SightChange),
            Final(crate::units::FinalRelease),
            Media(CastHandle, Release),
        }
        let mut pass = None;
        #[cfg(not(test))]
        let mut sight: Option<(CastHandle, super::calamity_orders::SightChange)> = None;
        let mut destruction = Destruction::default();
        let mut pending = None;
        loop {
            // A failed start or repair still owns a detached record. Run
            // media there, entering the arena only to release live links.
            if let ReleaseScope::Pending { handle } = &scope {
                loop {
                    let head = sim_world.active_casts.head_mut(*handle);
                    match destruction.advance(&head.fields, &mut head.links) {
                        Some(link @ Release::Unit(_)) => {
                            pending = Some(link);
                            break;
                        }
                        Some(media) => media.present(owner, *handle, sim_world),
                        None => {
                            sim_world.active_casts.unstage(*handle);
                            return true;
                        }
                    }
                }
            }
            #[cfg(not(test))]
            let mut spell = None;
            let next = (|world: &mut crate::World| {
                #[cfg(not(test))]
                if let Some((handle, mut change)) = sight.take() {
                    change.apply_in(world);
                    return Continue(Pause::Sight(handle, change));
                }
                if pass.is_none() {
                    pass = scope.begin(&world.active_casts);
                }
                let Some(pass) = &mut pass else { return Break(false) };
                #[cfg(not(test))]
                if let Some(stop) = pass.advance_stop(world, self.recording.active()) {
                    if let StopEvent::Dispatch { slot, snapshot: (handle, kind, _, links), .. } = stop {
                        use super::calamity_update::kind;
                        if kind == kind::TIME_WARP || INFECTIONS.contains(&kind) {
                            let class = world
                                .calamity_classes
                                .class(ClassKey::Handle(links.mClass))
                                .expect("live unit spell class");
                            let mut step = self.unit_spell_in(world, owner, &class, slot);
                            spell = Some(if kind == kind::TIME_WARP {
                                let complex = super::calamity_warp::prepare_stop(world, &mut step);
                                StoppingSpell::Warp { step, complex }
                            } else {
                                StoppingSpell::Infection(step)
                            });
                        } else if kind == kind::TELEPORT {
                            super::calamity_teleport::stop(world, links.mCasterUnit);
                        } else if kind == kind::LINE_OF_SIGHT {
                            let class =
                                world.calamity_classes.class(ClassKey::Handle(links.mClass)).expect("live sight class");
                            if let Some(change) = super::calamity_orders::SightChange::prepare(
                                world,
                                links.mCasterUnit,
                                false,
                                class.sight_bonus,
                            ) {
                                return Continue(Pause::Sight(handle, change));
                            }
                        }
                    }
                    return Continue(Pause::Stop(stop));
                }
                let slots = &mut pass.links;
                while slots.start < slots.end {
                    let (head, handle, media) = match &scope {
                        ReleaseScope::Pending { handle } => (world.active_casts.head_mut(*handle), *handle, true),
                        _ => {
                            let Some(entry) = world.active_casts.active.get_mut(slots.start) else {
                                return Break(false);
                            };
                            (&mut *entry.head, entry.handle, entry.media)
                        }
                    };
                    match pending.take().or_else(|| destruction.advance(&head.fields, &mut head.links)) {
                        Some(Release::Unit(unit)) => {
                            if let Some(last) = crate::units::FinalRelease::take(world, unit.raw_u64()) {
                                return Continue(Pause::Final(last));
                            }
                        }
                        Some(action) if media => return Continue(Pause::Media(handle, action)),
                        Some(_) => {}
                        None => {
                            slots.start += 1;
                            destruction = Destruction::default();
                        }
                    }
                }
                scope.finish(&world.calamity_classes, &mut world.active_casts);
                Break(true)
            })(sim_world);
            match next {
                Break(found) => return found,
                #[cfg(not(test))]
                Continue(Pause::Sight(handle, change)) => {
                    sight = change.deliver(owner, sim_world).map(|change| (handle, change));
                    if sight.is_none() && self.recording.active() {
                        OrderObservation::Stopped { handle }.emit(owner, sim_world);
                    }
                }
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Cloak(callback))) => callback.deliver(owner, sim_world),
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Stopped(handle))) => {
                    OrderObservation::Stopped { handle }.emit(owner, sim_world)
                }
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Observe(handle))) => {
                    OrderObservation::Stopping { handle }.emit(owner, sim_world)
                }
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Dispatch { slot, snapshot, observe })) => {
                    if observe {
                        OrderObservation::Stopping { handle: snapshot.0 }.emit(owner, sim_world);
                    }
                    self.dispatch_stop(owner, slot, snapshot, spell, sim_world);
                }
                Continue(Pause::Final(last)) => {
                    #[cfg(not(test))]
                    last.finish(owner, sim_world);
                    #[cfg(test)]
                    panic!("fixture must retain its own holder: {last:?}");
                }
                Continue(Pause::Media(handle, action)) => action.present(owner, handle, sim_world),
            }
        }
    }

    /// Stop the original prefix before releasing any of its links. A nested
    /// cast appended during teardown stays ahead of the repaired file records.
    #[cfg(not(test))]
    fn replace_orders(
        &self,
        owner: &dyn GameWorld,
        restored: Option<&mut RepairedCasts>,
        sim_world: &mut crate::World,
    ) {
        self.release(owner, ReleaseScope::Replace { count: 0, restored }, sim_world);
    }

    /// Standalone sessions must also release orders that never reached an update.
    #[cfg(not(test))]
    pub fn destroy_orders(&self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        self.replace_orders(owner, None, sim_world);
    }
}

enum ReleaseScope<'a> {
    Pending { handle: CastHandle },
    Keep(usize),
    Retire { slot: usize, handle: CastHandle },
    Replace { count: usize, restored: Option<&'a mut RepairedCasts> },
}

/// Both passes own the original range. An observer may append orders,
/// but the first reference cannot be released until the last Stop returns.
struct ReleasePass {
    stops: std::ops::Range<usize>,
    links: std::ops::Range<usize>,
    observed: Option<OrderSnapshot>,
    cloak: Option<(CastHandle, super::calamity_cloak::Stop)>,
}

enum StopEvent {
    Cloak(super::calamity_cloak::Callback),
    Stopped(CastHandle),
    Observe(CastHandle),
    Dispatch { slot: usize, snapshot: OrderSnapshot, observe: bool },
}

impl ReleasePass {
    // Resolve a cloak with its slot, then continue directly to the next
    // stop or link release once the sound observer has seen the old flag.
    fn advance_stop(&mut self, world: &mut crate::World, capture: bool) -> Option<StopEvent> {
        use super::calamity_update::kind;
        loop {
            if let Some((handle, mut stop)) = self.cloak.take() {
                if let Some(callback) = stop.advance(world) {
                    self.cloak = Some((handle, stop));
                    return Some(StopEvent::Cloak(callback));
                }
                if capture {
                    return Some(StopEvent::Stopped(handle));
                }
            }
            let next = self.next_stop(&world.active_casts, capture)?;
            if let StopEvent::Dispatch { snapshot: (handle, kind::CLOAKING, _, links), .. } = next {
                self.cloak = Some((handle, super::calamity_cloak::Stop::new(links.mCasterUnit, handle)));
            } else {
                return Some(next);
            }
        }
    }

    fn next_stop(&mut self, casts: &ActiveCasts, capture: bool) -> Option<StopEvent> {
        use super::calamity_update::kind;
        while !self.stops.is_empty() {
            let slot = self.stops.start;
            let observed = self.observed.take();
            let snapshot = observed.or_else(|| casts.order(slot))?;
            let (handle, kind, _, _) = snapshot;
            let observe = capture && observed.is_none();
            // These spells resample live data after Stopping. Retain the
            // original snapshot for the handle and class through reentry.
            if observe
                && (matches!(kind, kind::TIME_WARP | kind::LINE_OF_SIGHT | kind::CLOAKING | kind::TELEPORT)
                    || INFECTIONS.contains(&kind))
            {
                self.observed = Some(snapshot);
                return Some(StopEvent::Observe(handle));
            }
            self.stops.start += 1;
            // Special orders have no Stop action outside capture.
            if !observe && matches!(kind, kind::SPECIAL_ATTACK | kind::SPECIAL_LOCATION | kind::CONSCRIPTION) {
                continue;
            }
            return Some(StopEvent::Dispatch { slot, snapshot, observe });
        }
        None
    }
}

impl ReleaseScope<'_> {
    fn begin(&mut self, casts: &ActiveCasts) -> Option<ReleasePass> {
        let links = match self {
            Self::Pending { .. } => 0..1,
            Self::Keep(slot) | Self::Retire { slot, .. } => *slot..slot.checked_add(1)?,
            Self::Replace { count, .. } => {
                *count = casts.active_count();
                0..*count
            }
        };
        let stops = match self {
            Self::Pending { .. } | Self::Keep(_) => 0..0,
            Self::Retire { .. } | Self::Replace { .. } => links.clone(),
        };
        Some(ReleasePass { stops, links, observed: None, cloak: None })
    }

    fn finish(&mut self, classes: &CalamityClasses, casts: &mut ActiveCasts) {
        match self {
            Self::Pending { handle } => drop(casts.unstage(*handle)),
            Self::Keep(_) => {}
            Self::Retire { slot, handle } => {
                assert_eq!(casts.active_handle(*slot), Some(*handle));
                casts.remove_active(*slot);
            }
            Self::Replace { count, restored } => {
                casts.active.drain(..*count);
                if let Some(records) = restored {
                    for record in records.0.iter_mut().filter_map(Option::take) {
                        let class =
                            classes.class(ClassKey::Handle(record.head.links.mClass)).expect("repaired calamity class");
                        casts.push(record, &class);
                    }
                }
            }
        }
    }
}

#[cfg(not(test))]
impl Retirement<'_> {
    fn release(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        assert!(self.tick.db.release(
            owner,
            ReleaseScope::Retire { slot: self.tick.slot, handle: self.handle },
            sim_world
        ));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TeleportStep {
    Hold,
    Jump,
}

impl EeCalamityFields {
    /// The two saved flags are independent. A long tick can cross both
    /// thresholds, and a restored cast may already have crossed either one.
    fn teleport_steps(&self, class: &ClassSnapshot, alive: bool) -> Option<impl Iterator<Item = TeleportStep> + use<>> {
        if !alive {
            return None;
        }
        let hold = class.teleport_hold_time as f32;
        let due_hold = self.mTimeAlive >= hold && !self.mBoolPlaceHolder1;
        let due_jump = self.mTimeAlive >= class.lifetime - hold && !self.mBoolPlaceHolder2;
        Some([due_hold.then_some(TeleportStep::Hold), due_jump.then_some(TeleportStep::Jump)].into_iter().flatten())
    }

    fn finish_teleport_step(&mut self, step: TeleportStep) {
        match step {
            TeleportStep::Hold => self.mBoolPlaceHolder1 = true,
            TeleportStep::Jump => self.mBoolPlaceHolder2 = true,
        }
    }
}

#[path = "calamity_unit_tick.rs"]
mod unit_tick;

/// Walk the live list in insertion order. A class update can add another
/// instance and retiring one shifts the next instance into the same slot.
pub struct CalamityTick {
    started: bool,
    db: Arc<Calamities>,
    slot: usize,
    elapsed: f32,
}

struct ActiveCast<'a> {
    tick: &'a mut CalamityTick,
    kind: i32,
    pub handle: CastHandle,
}

#[must_use]
struct Retirement<'a> {
    handle: CastHandle,
    tick: &'a mut CalamityTick,
}

impl CalamityTick {
    pub fn begin(db: &Arc<Calamities>, elapsed: f32) -> Self {
        Self { db: db.clone(), slot: 0, elapsed, started: false }
    }

    /// Consume the entire list, including casts appended during this tick.
    #[cfg(not(test))]
    pub fn advance(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use super::calamity_update::kind;
        while let Some(next) = self.sweep(owner, sim_world) {
            let snapshot = match next {
                unit_tick::Next::Unit(completed) => {
                    self.finish_order(owner, completed, sim_world);
                    continue;
                }
                unit_tick::Next::Outside(snapshot) => snapshot,
            };
            let (handle, kind, mut fields, links) = snapshot;
            let slot = self.slot;
            let elapsed = self.elapsed;
            let capture = self.db.recording.active();
            let before = fields.mTimeAlive;
            if capture {
                OrderObservation::Updating { handle, elapsed }.emit(owner, sim_world);
            }
            let disaster = DISASTERS.contains(&kind);
            let class = (capture || disaster)
                .then(|| sim_world.calamity_classes.class(ClassKey::Handle(links.mClass)).expect("live order class"));
            let lifetime = class.as_ref().map_or(0., |c| c.lifetime);
            let result = if disaster {
                let mut step = self.db.disaster_step(owner, class.as_ref().expect("disaster class"), slot, snapshot);
                let result = match kind {
                    kind::EARTHQUAKE => super::calamity_quake::update(&mut step, elapsed, sim_world),
                    kind::HURRICANE => super::calamity_hurricane::update(&mut step, elapsed, sim_world),
                    _ => super::calamity_disaster::update(&mut step, elapsed, sim_world),
                };
                step.commit(sim_world);
                fields = step.fields;
                result
            } else {
                assert_eq!(kind, kind::CONSCRIPTION);
                7
            };
            self.finish_order(
                owner,
                unit_tick::Completed { handle, kind, before, capture, fields, lifetime, result },
                sim_world,
            );
        }
    }

    #[cfg(not(test))]
    fn finish_order(&mut self, owner: &dyn GameWorld, completed: unit_tick::Completed, sim_world: &mut crate::World) {
        let unit_tick::Completed { handle, kind, before, capture, fields, lifetime, result } = completed;
        let slot = self.slot;
        if capture {
            OrderObservation::Updated { handle, result }.emit(owner, sim_world);
        }
        // Updating an order can append casts, but only retirement removes
        // one. The completed snapshot carries the kind even after a run
        // of quiet unit spells advanced the cursor within a single edit.
        let active = ActiveCast { tick: self, handle, kind };
        let retire = active.updated(before, &fields, lifetime, result);
        if capture {
            OrderObservation::Aged { handle, slot: slot as u32, before }.emit(owner, sim_world);
        }
        let Some(retire) = retire else { return };
        retire.release(owner, sim_world);
    }

    fn current(&mut self, casts: &ActiveCasts) -> Option<ActiveCast<'_>> {
        let (handle, kind) = casts.active.get(self.slot).map(|r| (r.handle, r.kind))?;
        Some(ActiveCast { tick: self, kind, handle })
    }
}

impl<'a> ActiveCast<'a> {
    #[cfg(test)]
    fn slot(&self) -> u32 {
        self.tick.slot as u32
    }

    /// Record the same post-update fields used by save capture. The stop
    /// phase must still see the active entry until destruction finishes.
    pub fn updated(self, before: f32, fields: &EeCalamityFields, lifetime: f32, status: i32) -> Option<Retirement<'a>> {
        let recording = &self.tick.db.recording;
        if recording.active() {
            let mut r = super::capture_rec::Bytes::default();
            r.i32(self.kind.into())
                .u32(fields.mPlayerNumber)
                .f32(before)
                .f32(self.tick.elapsed)
                .f32(fields.mTimeAlive)
                .f32(lifetime)
                .i32(status.into());
            recording.commit(super::capture_rec::tag(b"CALU"), &r.0);
        }
        if status == 7 {
            Some(Retirement { tick: self.tick, handle: self.handle })
        } else {
            self.tick.slot += 1;
            None
        }
    }
}

impl Retirement<'_> {
    #[cfg(test)]
    fn handle(&self) -> CastHandle {
        self.handle
    }

    #[cfg(test)]
    pub fn finish(self, owner: &dyn GameWorld) {
        owner.update(|world| {
            let slot = self.tick.slot;
            assert_eq!(world.active_casts.active_handle(slot), Some(self.handle));
            world.active_casts.remove_active(slot);
        });
    }
}

/// Repaired orders wait outside the world until the contagion links and the
/// destination world are installed. Keep holes in file order until then. A load
/// that is given up drops the records with this list.
#[must_use]
pub struct RepairedCasts(Vec<Option<CastRecord>>);

impl RepairedCasts {
    pub fn repair(owner: &dyn GameWorld, records: Vec<Option<CalamityHead>>, sim_world: &mut crate::World) -> Self {
        Self(records.into_iter().map(|record| Self::repair_one(owner, record?, sim_world)).collect())
    }

    fn repair_one(owner: &dyn GameWorld, record: CalamityHead, sim_world: &mut crate::World) -> Option<CastRecord> {
        let class = sim_world.calamity_classes.class(ClassKey::Handle(record.links.mClass))?;
        let request = CastBinding::Saved { class: &class, head: Box::new(record) };
        let (_, BoundCast::Prepared(PreparedCast { handle, missing_link, .. })) = request.acquire(owner, sim_world)?
        else {
            unreachable!("save repair never registers the cast");
        };
        if missing_link {
            let db = sim_world.shared.environment.calamities.clone();
            db.release(owner, ReleaseScope::Pending { handle }, sim_world);
            return None;
        }
        match cc::sound_mode(class.kind) {
            cc::Playback::Node => OrderMedia::StartSound { handle }.emit(owner, sim_world),
            cc::Playback::AtTarget => OrderMedia::PlayAtTarget { handle }.emit(owner, sim_world),
            cc::Playback::Silent => {}
        }
        Some(sim_world.active_casts.unstage(handle))
    }

    /// Use the save's player bucket, never an unrelated unit with the same
    /// low bits. A published roster is authoritative during game restore.
    /// A cast outlives its caster, so a dead unit comes from the save's ghosts.
    fn retain_saved(world: &mut crate::World, id: u32) -> Option<UnitHandle> {
        let slot = (id >> 24) as usize;
        let player = match crate::world::WorldView::from_world(world) {
            Some(view) if slot < view.num_players() as usize => view.player(slot).map(|player| player.key()),
            Some(_) => return None,
            None => crate::ids::PlayerId::from_index(slot).and_then(|player| world.player_key(player)),
        };
        let live = player
            .and_then(|player| crate::units::player_units::player_unit_in(world, player, id))
            .map(|unit| unit.as_handle());
        let unit = UnitHandle::from_u64(live.unwrap_or_else(|| crate::units::world_save::held_ghost(world, id)))?;
        let key = world.units().id_of_handle(unit)?;
        world.units_mut().add_holder(key).expect("saved unit holder");
        Some(unit)
    }

    pub fn handles(&self) -> Vec<Option<CastHandle>> {
        self.0.iter().map(|record| record.as_ref().map(|cast| cast.handle)).collect()
    }

    /// What a contagion helper keeps of the repaired cast at each file index.
    pub fn sources(&self, classes: &CalamityClasses) -> Vec<Option<super::contagion_store::HelperSource>> {
        let source = |cast: &CastRecord| {
            let class = classes.class(ClassKey::Handle(cast.head.links.mClass)).expect("repaired calamity class");
            super::contagion_store::HelperSource {
                calamity: Some(cast.handle),
                functor: class.functor_handle,
                class_flags: class.class_flags,
            }
        };
        self.0.iter().map(|record| record.as_ref().map(source)).collect()
    }

    /// Replace the old manager only when world installation reaches the
    /// calamity phase. Moving registrations preserves every repaired helper link.
    #[cfg(not(test))]
    pub fn install(&mut self, owner: &dyn GameWorld, db: &Calamities, sim_world: &mut crate::World) {
        db.replace_orders(owner, Some(self), sim_world);
    }
}

impl ActiveCasts {
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &CalamityHead> {
        self.active.iter().map(|entry| &*entry.head)
    }

    /// The most recently added live instance, in the same order used for saves.
    pub fn last_active(&self, class_enum: i32) -> Option<CastHandle> {
        self.active.iter().rev().find_map(|entry| (entry.kind == class_enum).then_some(entry.handle))
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    pub fn active_handle(&self, index: usize) -> Option<CastHandle> {
        self.active.get(index).map(|entry| entry.handle)
    }

    pub fn sync_checksum(&self) -> i32 {
        self.active.iter().fold(0i32, |sum, record| {
            let head = &record.head;
            let at = head.links.mTargetLocation;
            let tile = head.tail.mTilePlaceHolder1;
            sum.wrapping_add(checksum(&head.fields, [at.x, at.y, at.z], [tile.mX, tile.mY]))
        })
    }

    pub fn active_handles(&self) -> Vec<CastHandle> {
        self.active.iter().map(|entry| entry.handle).collect()
    }

    pub fn is_active(&self, class_enum: i32) -> bool {
        self.active.iter().any(|entry| class_enum == entry.kind)
    }

    pub fn remove_active(&mut self, index: usize) {
        self.active.remove(index);
    }

    /// Wholesale World::clear drains the whole arena, including all holders.
    /// Forget links into it without running final releases during the borrow.
    pub(crate) fn discard_orders(&mut self) {
        self.clear_active();
    }

    pub fn clear_active(&mut self) {
        self.active.clear();
    }
}

#[test]
fn calamities_keep_database_holes_and_restore_order_per_world() {
    let mut a = crate::World::new();
    let b = crate::World::new();
    let index = &mut a.calamity_classes;
    let handle = Some(CalamityClassHandle::fixture(17));
    let row = ClassSnapshot { handle, kind: 23, ..Default::default() };
    index.replace_classes(vec![None, Some(row)]);
    assert!(index.class(ClassKey::Index(0)).is_none());
    assert_eq!(index.class_index(None), Some(0));
    assert_eq!(index.class_index(handle), Some(1));
    assert_eq!(index.class(ClassKey::Index(1)).unwrap().kind, 23);
    assert_eq!(index.class(ClassKey::Handle(handle)).unwrap().handle, handle);
    assert!(b.calamity_classes.class(ClassKey::Handle(handle)).is_none());
    let mut add = |kind| {
        let mut head = Box::new(CalamityHead::empty());
        head.links.mClass = row.handle;
        head.fields.mPlayerNumber = kind as u32;
        a.active_casts.activate_order(head, &ClassSnapshot { kind, ..row }).0
    };
    add(23);
    let second = add(4);
    let third = add(23);
    assert_eq!(a.active_casts.last_active(23), Some(third));
    a.active_casts.remove_active(0);
    assert_eq!(a.active_casts.active_handles(), [second, third]);
    // Each empty record contributes two missing unit IDs (-1 each).
    assert_eq!(a.active_casts.sync_checksum(), 4 + 23 - 4);
    assert!(a.active_casts.is_active(23));
    assert_eq!(a.active_casts.last_active(4), Some(second));
    assert!(!b.active_casts.is_active(23));
    a.active_casts.remove_active(1);
    assert!(!a.active_casts.is_active(23));
    assert_eq!(a.active_casts.last_active(23), None);
    a.active_casts.clear_active();
    assert!(a.active_casts.active_handle(0).is_none());
    let index = &mut a.calamity_classes;
    index.unload();
    assert!(!index.loaded());
    assert!(index.class(ClassKey::Handle(handle)).is_none());

    let owner = crate::world::game_hooks::WorldAccess::new(a);
    owner.update(|w| {
        w.calamity_classes.replace_classes(vec![Some(row)]);
        assert_eq!(w.calamity_classes.class_count(), 1);
    });
}

/// `Reset`'s numbers (the C++ releases the units and sounds, clears the class, the effect generations and the effect
/// handle).
pub fn reset(f: &mut EeCalamityFields) {
    f.mEpicenterFactor = 1.0;
    f.mHasTargetLocation = false;
    f.mHasTargetUnit = false;
    f.mOriginatingUnitID = !0;
    f.mTimeAlive = 0.0;
    f.mTargetUnitID = !0;
    f.mDiscreteUpdateTime = 0.0;
    f.mInitialized = false;
    f.mIntPlaceHolder1 = 0;
    f.mTimeElapsedSinceLastUpdate = 0.0;
    f.mIntPlaceHolder2 = 0;
    f.mBoolPlaceHolder1 = false;
    f.mBoolPlaceHolder2 = false;
    f.mHeight = 0.0;
    f.mPlayerNumber = 0;
    f.mFloatPlaceHolder1 = 0.0;
    f.mFloatPlaceHolder2 = 0.0;
}

/// A float's bits as the C++'s `*reinterpret_cast<int32_t*>` read them, widened to `long`.
fn bits(value: f32) -> i32 {
    value.to_bits() as i32 as i32
}

/// `GetOutOfSynchChecksum`: the target location's and the float members' bit patterns, the tile, ids, placeholders,
/// player and flags, summed as the C++'s `long` (wrapping; the tile's `unsigned long`s converted).
pub fn checksum(f: &EeCalamityFields, target: [f32; 3], tile: [u32; 2]) -> i32 {
    let flags = [f.mBoolPlaceHolder1, f.mBoolPlaceHolder2, f.mInitialized, f.mHasTargetLocation, f.mHasTargetUnit];
    let mut sum = bits(target[0]).wrapping_add(bits(target[1]));
    let mut rest = bits(target[2])
        .wrapping_add(tile[0] as i32)
        .wrapping_add(tile[1] as i32)
        .wrapping_add(f.mIntPlaceHolder1)
        .wrapping_add(f.mIntPlaceHolder2)
        .wrapping_add(f.mTargetUnitID as i32)
        .wrapping_add(f.mOriginatingUnitID as i32)
        .wrapping_add(f.mPlayerNumber as i32);
    for flag in flags {
        rest = rest.wrapping_add(flag as i32);
    }
    sum = sum.wrapping_add(rest);
    for value in
        [f.mFloatPlaceHolder1, f.mFloatPlaceHolder2, f.mHeight, f.mDiscreteUpdateTime, f.mTimeElapsedSinceLastUpdate]
    {
        sum = sum.wrapping_add(bits(value));
    }
    sum
}

/// Primitive file operations shared by calamities and area effects.
pub trait CalamityIo {
    fn read_ulong(&mut self, out: &mut u32) -> i32;
    fn read_long(&mut self, out: &mut i32) -> i32;
    fn read_f32(&mut self, out: &mut f32) -> i32;
    fn read_bool(&mut self, out: &mut bool) -> i32;
    fn write_ulong(&mut self, value: u32) -> i32;
    fn write_long(&mut self, value: i32) -> i32;
    fn write_f32(&mut self, value: f32) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
}

/// Linked records in a calamity save. Only a file with a live calamity implements these operations.
pub trait CalamityFile: CalamityIo {
    fn rectangle(&mut self) -> i32;
    fn target_location(&mut self) -> i32;
    fn shake_location(&mut self) -> i32;
    fn effect_generation(&mut self) -> i32;
    fn class(&mut self) -> i32;
    fn tile_x(&mut self) -> i32;
    fn tile_y(&mut self) -> i32;
    fn effect_handle(&mut self) -> i32;
    fn target_id(&mut self, sim_world: &crate::World) -> u32;
    fn caster_id(&mut self, sim_world: &crate::World) -> u32;
}

pub(crate) fn read_ulong<H: CalamityIo>(h: &mut H, field: &mut u32) -> i32 {
    h.read_ulong(field)
}
pub(crate) fn read_long<H: CalamityIo>(h: &mut H, field: &mut i32) -> i32 {
    h.read_long(field)
}
pub(crate) fn read_f32<H: CalamityIo>(h: &mut H, field: &mut f32) -> i32 {
    h.read_f32(field)
}
pub(crate) fn read_bool<H: CalamityIo>(h: &mut H, field: &mut bool) -> i32 {
    h.read_bool(field)
}
pub(crate) fn write_ulong<H: CalamityIo>(h: &mut H, value: u32) -> i32 {
    h.write_ulong(value)
}
pub(crate) fn write_long<H: CalamityIo>(h: &mut H, value: i32) -> i32 {
    h.write_long(value)
}
pub(crate) fn write_f32<H: CalamityIo>(h: &mut H, value: f32) -> i32 {
    h.write_f32(value)
}
pub(crate) fn write_bool<H: CalamityIo>(h: &mut H, value: bool) -> i32 {
    h.write_bool(value)
}

fn check(result: i32) -> Result<(), i32> {
    if result == 0 {
        Ok(())
    } else {
        Err(result)
    }
}

fn header(file: &mut impl CalamityFile) -> Result<(), i32> {
    check(file.rectangle())?;
    check(file.target_location())?;
    check(file.shake_location())?;
    check(file.effect_generation())
}

fn tile_and_effect(file: &mut impl CalamityFile) -> Result<(), i32> {
    check(file.tile_x())?;
    check(file.tile_y())?;
    check(file.effect_handle())
}

pub fn load(file: &mut impl CalamityFile, f: &mut EeCalamityFields) -> i32 {
    load_fields(file, f).err().unwrap_or(0)
}

fn load_fields(file: &mut impl CalamityFile, f: &mut EeCalamityFields) -> Result<(), i32> {
    header(file)?;
    check(file.read_ulong(&mut f.mTargetUnitID))?;
    check(file.class())?;
    check(file.read_f32(&mut f.mEpicenterFactor))?;
    check(file.read_f32(&mut f.mFloatPlaceHolder1))?;
    check(file.read_f32(&mut f.mFloatPlaceHolder2))?;
    check(file.read_f32(&mut f.mHeight))?;
    check(file.read_long(&mut f.mIntPlaceHolder1))?;
    check(file.read_long(&mut f.mIntPlaceHolder2))?;
    check(file.read_f32(&mut f.mTimeAlive))?;
    check(file.read_ulong(&mut f.mOriginatingUnitID))?;
    check(file.read_ulong(&mut f.mPlayerNumber))?;
    check(file.read_f32(&mut f.mDiscreteUpdateTime))?;
    check(file.read_f32(&mut f.mTimeElapsedSinceLastUpdate))?;
    tile_and_effect(file)?;
    check(file.read_bool(&mut f.mBoolPlaceHolder1))?;
    check(file.read_bool(&mut f.mBoolPlaceHolder2))?;
    check(file.read_bool(&mut f.mInitialized))?;
    check(file.read_bool(&mut f.mHasTargetLocation))?;
    check(file.read_bool(&mut f.mHasTargetUnit))
}

pub fn save(file: &mut impl CalamityFile, f: &EeCalamityFields, sim_world: &crate::World) -> i32 {
    save_fields(file, f, sim_world).err().unwrap_or(0)
}

fn save_fields(file: &mut impl CalamityFile, f: &EeCalamityFields, sim_world: &crate::World) -> Result<(), i32> {
    header(file)?;
    let target = file.target_id(sim_world);
    check(file.write_ulong(target))?;
    check(file.class())?;
    check(file.write_f32(f.mEpicenterFactor))?;
    check(file.write_f32(f.mFloatPlaceHolder1))?;
    check(file.write_f32(f.mFloatPlaceHolder2))?;
    check(file.write_f32(f.mHeight))?;
    check(file.write_long(f.mIntPlaceHolder1))?;
    check(file.write_long(f.mIntPlaceHolder2))?;
    check(file.write_f32(f.mTimeAlive))?;
    let caster = file.caster_id(sim_world);
    check(file.write_ulong(caster))?;
    check(file.write_ulong(f.mPlayerNumber))?;
    check(file.write_f32(f.mDiscreteUpdateTime))?;
    check(file.write_f32(f.mTimeElapsedSinceLastUpdate))?;
    tile_and_effect(file)?;
    check(file.write_bool(f.mBoolPlaceHolder1))?;
    check(file.write_bool(f.mBoolPlaceHolder2))?;
    check(file.write_bool(f.mInitialized))?;
    check(file.write_bool(f.mHasTargetLocation))?;
    check(file.write_bool(f.mHasTargetUnit))
}

#[cfg(test)]
#[path = "calamity_record_tests.rs"]
mod tests;
