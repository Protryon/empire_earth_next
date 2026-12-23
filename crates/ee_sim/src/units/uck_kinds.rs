//! Choose the most specific unit class behavior before invoking any simulation callbacks.
#[cfg(not(test))]
use super::unit_queries::DispatchClass;
use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::{actions::ActionSequence, kinds::*, rec::UnitRef, update::UpdateSequence};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Action {
    Sequence(ActionSequence),
    Missile,
    Projectile,
}
/// An action notification resolved after the command changed. Gameplay code
/// runs only after the caller releases the unit and class tables.
#[cfg_attr(test, derive(Debug, Copy, Clone, PartialEq, Eq))]
pub(crate) struct ActionChange {
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    action: Action,
    #[cfg(not(test))]
    entry: super::upd_entry::ActionEntry,
    #[cfg(not(test))]
    shot: Option<crate::combat::shots::ShotAction>,
}

impl ActionChange {
    pub(crate) fn for_part(world: &crate::World, part: Option<UnitHandle>) -> Self {
        Self::for_unit(world, crate::units::rec::complex_of(world, part))
    }

    pub(crate) fn for_unit(world: &crate::World, unit: impl Into<UnitRef>) -> Self {
        let unit = unit.into();
        Self::read(super::unit_queries::UnitQueries { unit, class: None }.resolve(world).current_class())
    }

    fn read(target: super::unit_queries::Target<'_>) -> Self {
        let class = target.class_handle();
        let action = action_for(target.dispatch_class().map_or(0, |c| class_kinds_of(c.fields.mCategory)));
        #[cfg(not(test))]
        let entry = super::upd_entry::ActionEntry::read(&target);
        Self {
            class,
            unit: target.handle,
            action,
            #[cfg(not(test))]
            shot: matches!(action, Action::Missile | Action::Projectile)
                .then(|| crate::combat::shots::ShotAction::read(&target, entry.capture)),
            #[cfg(not(test))]
            entry,
        }
    }
}

#[test]
fn action_change_resolves_the_current_class_of_the_complex_unit() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = 3;
    let handle = world.unit_classes_mut().insert(id, class);
    let (cid, complex) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(cid).unwrap().unit.mUnitClass = Some(id);
    let mut part = Box::new(crate::world::Unit::new(false));
    part.unit.mComplexUnit = Some(cid);
    let (_, part) = world.units_mut().insert(part, false);
    let change = ActionChange::for_part(&world, UnitHandle::from_u64(part));
    assert_eq!(
        (change.unit, change.class, change.action),
        (UnitHandle::from_u64(complex), Some(handle), action_for(class_kinds_of(3)))
    );
    world.units_mut().remove(cid);
    let stale = ActionChange::for_part(&world, UnitHandle::from_u64(part));
    assert_eq!((stale.unit, stale.class, stale.action), (None, None, action_for(0)));
}

fn action_for(k: u64) -> Action {
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        Action::Sequence(ActionSequence::AirAnimal)
    } else if k & EE_CLASS_KIND_AIRPLANE != 0 {
        Action::Sequence(ActionSequence::Airplane)
    } else if k & EE_CLASS_KIND_BUILDING_PRIEST != 0 {
        Action::Sequence(ActionSequence::BuildingPriest)
    } else if k & EE_CLASS_KIND_GATE != 0 {
        Action::Sequence(ActionSequence::Gate)
    } else if k & EE_CLASS_KIND_HELICOPTER_PRIEST != 0 {
        Action::Sequence(ActionSequence::HelicopterPriest)
    } else if k & EE_CLASS_KIND_HELICOPTER_TRANSPORT != 0 {
        Action::Sequence(ActionSequence::HelicopterTransport)
    } else if k & EE_CLASS_KIND_MINING_BUILDING != 0 {
        Action::Sequence(ActionSequence::MiningBuilding)
    } else if k & EE_CLASS_KIND_PLANET_SPACESHIP != 0 {
        Action::Sequence(ActionSequence::PlanetSpaceship)
    } else if k & EE_CLASS_KIND_BASIC_CITIZEN != 0 {
        Action::Sequence(ActionSequence::Citizen)
    } else if k & EE_CLASS_KIND_BASIC_PRIEST != 0 {
        Action::Sequence(ActionSequence::BasicPriest)
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        Action::Sequence(ActionSequence::Building)
    } else if k & EE_CLASS_KIND_HELICOPTER != 0 {
        Action::Sequence(ActionSequence::Helicopter)
    } else if k & EE_CLASS_KIND_LAND != 0 {
        Action::Sequence(ActionSequence::Land)
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        Action::Sequence(ActionSequence::Landable)
    } else if k & EE_CLASS_KIND_MISSILE != 0 {
        Action::Missile
    } else if k & EE_CLASS_KIND_NAVAL != 0 {
        Action::Sequence(ActionSequence::Naval)
    } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
        Action::Projectile
    } else if k & EE_CLASS_KIND_SPACESHIP != 0 {
        Action::Sequence(ActionSequence::Spaceship)
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        Action::Sequence(ActionSequence::SubmergedNaval)
    } else {
        Action::Sequence(ActionSequence::Base)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Update {
    Sequence(UpdateSequence),
    Bomb,
    Priest,
    Torpedo,
    Citizen,
    Missile,
    Projectile,
    None,
}
fn update_for(k: u64) -> Update {
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        Update::Sequence(UpdateSequence::AirAnimal)
    } else if k & EE_CLASS_KIND_FORTRESS != 0 {
        Update::Sequence(UpdateSequence::Fortress)
    } else if k & EE_CLASS_KIND_BOMB != 0 {
        Update::Bomb
    } else if k & EE_CLASS_KIND_BUILDING_PRIEST != 0 {
        Update::Priest
    } else if k & EE_CLASS_KIND_GATE != 0 {
        Update::Sequence(UpdateSequence::Gate)
    } else if k & EE_CLASS_KIND_HELICOPTER_TRANSPORT != 0 {
        Update::Sequence(UpdateSequence::HelicopterTransport)
    } else if k & EE_CLASS_KIND_LAND_CITIZEN != 0 {
        Update::Sequence(UpdateSequence::LandCitizen)
    } else if k & EE_CLASS_KIND_LAND_TRANSPORT != 0 {
        Update::Sequence(UpdateSequence::LandTransport)
    } else if k & EE_CLASS_KIND_MINING_BUILDING != 0 {
        Update::Sequence(UpdateSequence::MiningBuilding)
    } else if k & EE_CLASS_KIND_NAVAL_BUILDING != 0 {
        Update::Sequence(UpdateSequence::NavalBuilding)
    } else if k & EE_CLASS_KIND_NAVAL_CITIZEN != 0 {
        Update::Sequence(UpdateSequence::NavalCitizen)
    } else if k & EE_CLASS_KIND_SPACE_BUILDING != 0 {
        Update::Sequence(UpdateSequence::SpaceBuilding)
    } else if k & EE_CLASS_KIND_TORPEDO != 0 {
        Update::Torpedo
    } else if k & EE_CLASS_KIND_AMBIENT != 0 {
        Update::Sequence(UpdateSequence::Ambient)
    } else if k & EE_CLASS_KIND_BASIC_CITIZEN != 0 {
        Update::Citizen
    } else if k & EE_CLASS_KIND_BASIC_PRIEST != 0 {
        Update::Sequence(UpdateSequence::BasicPriest)
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        Update::Sequence(UpdateSequence::Building)
    } else if k & EE_CLASS_KIND_HELICOPTER != 0 {
        Update::Sequence(UpdateSequence::Helicopter)
    } else if k & EE_CLASS_KIND_LAND != 0 {
        Update::Sequence(UpdateSequence::Land)
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        Update::Sequence(UpdateSequence::Landable)
    } else if k & EE_CLASS_KIND_MISSILE != 0 {
        Update::Missile
    } else if k & EE_CLASS_KIND_NAVAL != 0 {
        Update::Sequence(UpdateSequence::Naval)
    } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
        Update::Projectile
    } else if k & EE_CLASS_KIND_SPACESHIP != 0 {
        Update::Sequence(UpdateSequence::Spaceship)
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        Update::Sequence(UpdateSequence::SubmergedNaval)
    } else if k & EE_CLASS_KIND_TRANSPORT != 0 {
        Update::Sequence(UpdateSequence::Transport)
    } else {
        Update::None
    }
}

/// The AI can change the class and animation. Capture the live unit's
/// identity, initial frame and update body together after the AI returns.
pub(super) struct ClassUpdate {
    #[cfg(not(test))]
    capture: Option<std::sync::Arc<crate::app::capture::Recording>>,
    target: crate::units::upd_entry::UpdateTarget,
    class: UnitClassHandle,
    update: Update,
    shot: Option<crate::combat::shots::ShotTick>,
}

impl ClassUpdate {
    pub(super) fn for_unit(world: &mut crate::World, unit: impl Into<UnitRef>) -> Option<Self> {
        let id = unit.into().id_in(world.units())?;
        let unit = world.units().get(id)?;
        let class = world.class(unit.unit.mUnitClass?)?;
        let mut step = Self::read(world, unit, class);
        step.target.unit.id = Some(id);
        if step.update == Update::Bomb {
            if let Some(blink) = super::ucs_shots::BombBlink::read(world, unit, class) {
                blink.apply(world);
            }
        }
        Some(step)
    }

    fn read(world: &crate::World, unit: &crate::world::Unit, class: &crate::world::UnitClass) -> Self {
        let update = update_for(class_kinds_of(class.fields.mCategory));
        Self {
            #[cfg(not(test))]
            capture: world.shared.recording.active().then(|| world.shared.recording.clone()),
            target: crate::units::upd_entry::UpdateTarget::from_unit(unit),
            class: class.as_handle(),
            shot: matches!(update, Update::Bomb | Update::Projectile | Update::Missile | Update::Torpedo)
                .then(|| crate::combat::shots::ShotTick::read(world, unit)),
            update: match update {
                Update::Priest
                    if unit.complex.mIsFoundation
                        && unit.unit.mHitPoints > 0
                        && unit.complex.mCurrentPhysicsAction != 2 =>
                {
                    Update::None
                }
                update => update,
            },
        }
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Effect {
    None,
    Catalina,
    Naval,
    Dock,
    Land,
    Trail,
    Projectile,
}
fn effect_for(k: u64) -> Effect {
    if k & (EE_CLASS_KIND_AIR_ANIMAL
        | EE_CLASS_KIND_FORTRESS
        | EE_CLASS_KIND_HELICOPTER_PRIEST
        | EE_CLASS_KIND_HELICOPTER_TRANSPORT
        | EE_CLASS_KIND_SPACE_BUILDING)
        != 0
    {
        return Effect::None;
    }
    if k & EE_CLASS_KIND_AIRPLANE != 0 {
        Effect::Catalina
    } else if k
        & (EE_CLASS_KIND_NAVAL_BUILDING
            | EE_CLASS_KIND_SEA_ANIMAL
            | EE_CLASS_KIND_TORPEDO
            | EE_CLASS_KIND_BASIC_CITIZEN
            | EE_CLASS_KIND_BASIC_PRIEST
            | EE_CLASS_KIND_NAVAL
            | EE_CLASS_KIND_TRANSPORT)
        != 0
    {
        Effect::Naval
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        Effect::Dock
    } else if k & EE_CLASS_KIND_LAND != 0 {
        Effect::Land
    } else if k & EE_CLASS_KIND_MISSILE != 0 {
        Effect::Trail
    } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
        Effect::Projectile
    } else {
        Effect::None
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Arrival {
    Decided(bool),
    OffshoreBuilding,
    Transport,
    Naval,
    Submerged,
}
fn arrival_for(k: u64, landing: impl FnOnce(bool) -> bool, base: impl FnOnce() -> bool) -> Arrival {
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        Arrival::Decided(landing(true))
    } else if k & (EE_CLASS_KIND_NAVAL_BUILDING | EE_CLASS_KIND_SPACE_BUILDING) != 0 {
        Arrival::OffshoreBuilding
    } else if k & EE_CLASS_KIND_NAVAL_TRANSPORT != 0 {
        Arrival::Transport
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        Arrival::Decided(landing(false))
    } else if k & EE_CLASS_KIND_NAVAL != 0 {
        Arrival::Naval
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        Arrival::Submerged
    } else {
        Arrival::Decided(base())
    }
}

/// All three bodies read the path start. Surface ships accept a slow
/// request immediately, whereas a submarine at its final tile tests its
/// radius first. An unordered radius comparison counts as arrival.
fn water_arrival(world: &crate::World, u: &crate::world::Unit, kind: Arrival, value: f32) -> bool {
    use ee_base::math::um::floor;
    let slow = value <= 0.05;
    if u.complex.mCollisionState == 8 || (kind != Arrival::Submerged && slow) {
        return true;
    }
    let path = u.waypoints.as_deref();
    let point = path.and_then(|l| l.path_start()).map(|v| v.0).unwrap_or_default();
    let at_tile = [u.rts.mTileX, u.rts.mTileY] == [floor(point[0]), floor(point[1])];
    if kind == Arrival::OffshoreBuilding {
        return at_tile;
    }
    let radius = u.complex.mCollisionRadius;
    if at_tile
        && (path.is_some_and(|l| l.len() > 1)
            || (kind == Arrival::Naval && radius >= 2.)
            || (u.owned_goal_queue(0).is_some_and(|q| q.goal(1).is_some())
                && u.complex
                    .mGoalState
                    .and_then(|id| world.goals().get(id))
                    .is_some_and(|g| g.kind == crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8)))
    {
        return radius.partial_cmp(&value) != Some(std::cmp::Ordering::Less);
    }
    slow
}

#[derive(Clone, Copy)]
pub(super) enum Room {
    Decided(bool),
    Fortress { player: Option<PlayerHandle>, weight: i32 },
}

impl Room {
    pub(super) fn read(
        world: &crate::World,
        transport: super::unit_queries::UnitQueries,
        cargo: Option<UnitHandle>,
    ) -> Self {
        let k = super::uck_dispatch::class_kinds(world, transport.class);
        if k & EE_CLASS_KIND_FORTRESS != 0 {
            let player =
                super::rec::player_handle_in(world, transport.resolve(world).unit().and_then(|u| u.rts.mPlayer));
            let weight =
                super::rec::unit_and_class_in(world, cargo).and_then(|(_, c)| c).map_or(0, |c| c.fields.mWeight);
            return Self::Fortress { player: PlayerHandle::from_u64(player), weight };
        }
        Self::Decided(
            k & (EE_CLASS_KIND_HELICOPTER_TRANSPORT
                | EE_CLASS_KIND_LAND_TRANSPORT
                | EE_CLASS_KIND_NAVAL_TRANSPORT
                | EE_CLASS_KIND_SPACE_TRANSPORT)
                != 0,
        )
    }

    /// Keep the population capture ahead of the limit calculation.
    pub(super) fn fits(
        self,
        world: &mut crate::World,
        population: impl FnOnce(&crate::World, Option<PlayerHandle>) -> i32,
        limit: impl FnOnce(&mut crate::World, Option<PlayerHandle>) -> i32,
    ) -> bool {
        match self {
            Self::Decided(result) => result,
            Self::Fortress { player, weight } => population(world, player).wrapping_add(weight) <= limit(world, player),
        }
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::combat::{cg_query::*, shots::game as shots};
    use crate::units::{cls_host, uc_body::game::Game, ucb_release, ucs_shots};

    pub(crate) fn collect_surrounding(
        world: &crate::World,
        objects: (Option<UnitClassHandle>, Option<UnitHandle>),
        corners: i32,
        append: bool,
        tiles: &mut Vec<[i32; 2]>,
    ) {
        let k = world.unit_classes().by_handle(objects.0).map_or(0, |c| class_kinds_of(c.fields.mCategory));
        if k & EE_CLASS_KIND_GATE != 0 {
            crate::units::ucb_gate::game::collect_surrounding(world, objects, corners, append, tiles);
        } else if k & EE_CLASS_KIND_BUILDING != 0 {
            ucb_release::game::collect_surrounding(world, objects, corners, append, tiles);
        } else {
            let objects = (objects.0, objects.1);
            crate::units::uc_rest::game::base_ring(world, objects, corners, append, tiles);
        }
    }
    pub fn action_changed_in(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        action_in_scope_in(owner, CaptureScope::default(), class, unit, sim_world);
    }
    pub(crate) fn action_in_scope_in(
        owner: &dyn crate::world::game_hooks::GameWorld,
        scope: CaptureScope,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        change_for(owner, unit, DispatchClass::Given(class), sim_world).deliver_in(owner, scope, sim_world);
    }

    /// A supplied dispatch class may differ from the unit's current class.
    fn change_for(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        class: DispatchClass,
        sim_world: &crate::World,
    ) -> ActionChange {
        let given = match class {
            DispatchClass::Own => None,
            DispatchClass::Given(class) => class,
        };
        crate::units::unit_queries::UnitQueries { unit, class: given }.inspect_target_for(
            owner,
            |target| {
                ActionChange::read(match class {
                    DispatchClass::Own => target.current_class(),
                    DispatchClass::Given(_) => target,
                })
            },
            sim_world,
        )
    }

    /// Re-read the current action after a unit callback. Rerouted planes
    /// still dispatch the base action when their class has disappeared.
    pub(crate) fn current_action(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        require_class: bool,
        sim_world: &mut crate::World,
    ) {
        let change = change_for(owner, unit, DispatchClass::Own, sim_world);
        if !require_class || change.class.is_some() {
            change.deliver(owner, sim_world);
        }
    }

    impl ActionChange {
        pub(crate) fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
            self.deliver_in(owner, CaptureScope::default(), sim_world);
        }
        fn deliver_in(
            self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            scope: CaptureScope,
            sim_world: &mut crate::World,
        ) {
            let kind = match self.action {
                Action::Sequence(sequence) => return self.entry.run(owner, self.class, sequence, sim_world),
                Action::Missile => shots::Action::Missile,
                Action::Projectile => shots::Action::Projectile,
            };
            self.shot.expect("shot action").run(owner, scope, self.class, self.unit, &self.entry, kind, sim_world);
        }
    }

    pub(crate) fn action_for_owner(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        action_changed_in(owner, class, unit, sim_world);
    }

    /// The tick already selected the update in the last AI phase, or at slot
    /// lookup for disabled units. Gameplay starts after that borrow ends.
    pub(in crate::units) fn run_update(
        owner: &dyn crate::world::game_hooks::GameWorld,
        update: ClassUpdate,
        sim_world: &mut crate::World,
    ) -> Option<crate::units::update_steps::Sequence> {
        let unit = update.target.unit.handle;
        let class = update.class;
        match update.update {
            Update::Sequence(kind) => {
                return Some(crate::units::update_steps::Sequence {
                    kind,
                    target: update.target,
                    class,
                    capture: update.capture.is_some(),
                });
            }
            Update::Priest => {
                if ucb_release::priest_update(
                    &mut Game::for_owner(owner),
                    Some(class),
                    UnitHandle::from_u64(unit),
                    sim_world,
                ) {
                    crate::units::ucp_people::game::convert_due(
                        owner,
                        Some(class),
                        UnitHandle::from_u64(unit),
                        sim_world,
                    );
                }
            }
            kind @ (Update::Torpedo | Update::Missile | Update::Bomb | Update::Projectile) => {
                let tick = match kind {
                    Update::Torpedo => crate::combat::shots::FlightTimer::Torpedo,
                    Update::Missile => crate::combat::shots::FlightTimer::Missile,
                    _ => crate::combat::shots::FlightTimer::Projectile,
                };
                update.shot.expect("shot update").run(
                    owner,
                    Some(class),
                    UnitHandle::from_u64(unit),
                    update.capture.as_deref(),
                    tick,
                    sim_world,
                );
            }
            Update::Citizen => crate::units::ucp_people::game::citizen(owner, unit, sim_world),
            Update::None => {}
        }
        None
    }

    pub(crate) fn update_effects(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: impl Into<UnitRef>,
        sim_world: &mut crate::World,
    ) {
        let row = unit.into();
        let unit = row.handle;
        use crate::units::uc_view::ClassEffect;
        enum Emission {
            Trail(ClassEffect),
            Ripples(ClassEffect),
            Projectile(ucs_shots::ProjectileEffects),
        }
        // Release the arena before consulting detail settings or emitting anything.
        let effect = (crate::units::unit_queries::UnitQueries { class, unit: row }).inspect_target_for(
            owner,
            |target| {
                let ctx = target.dispatch()?;
                let cls = &ctx.class.fields;
                let effect = effect_for(class_kinds_of(cls.mCategory));
                let links = &ctx.class.links;
                match effect {
                    Effect::None => return None,
                    Effect::Projectile => {
                        return ucs_shots::ProjectileEffects::read(ctx.world, ctx.unit?, ctx.class)
                            .map(Emission::Projectile)
                    }
                    Effect::Trail => {
                        let trail = links.mTrailEffect;
                        if trail.is_null() {
                            return None;
                        }
                        let u = ctx.unit?;
                        return (u.unit.mHitPoints > 0 && u.complex.mVelocity != 0.0)
                            .then(|| Emission::Trail(ClassEffect::new(ctx.world, trail)));
                    }
                    Effect::Dock
                        if ![ee_data::known::unit::B_DOCK, ee_data::known::unit::B_NAVY_YARD]
                            .contains(&(cls.mUnitType as i32)) =>
                    {
                        return None
                    }
                    _ => {}
                }
                let ripple = links.mRippleEffect;
                if ripple.is_null() {
                    return None;
                }
                let u = ctx.unit?;
                let hp = u.unit.mHitPoints;
                let due = match effect {
                    Effect::Catalina => {
                        ctx.world.class(u.unit.mUnitClass?)?.fields.mUnitType == ee_data::known::unit::A_CATALINA as u32
                            && hp != 0
                    }
                    Effect::Land => hp > 0,
                    _ => hp != 0,
                };
                // Most units stand on dry land: skip their effect's detail check.
                let due = due && crate::units::uc_anim::RippleStep::on_water(ctx.world, u);
                due.then(|| Emission::Ripples(ClassEffect::new(ctx.world, ripple)))
            },
            sim_world,
        );
        match effect {
            Some(Emission::Projectile(step)) => {
                step.emit(&mut Game::for_owner(owner), class, UnitHandle::from_u64(unit), sim_world)
            }
            Some(Emission::Trail(link)) if link.detailed() => crate::units::uc_anim::update_trail(
                &mut Game::for_owner(owner),
                class,
                UnitHandle::from_u64(unit),
                sim_world,
            ),
            Some(Emission::Ripples(link)) if link.detailed() => {
                crate::units::uc_anim::update_ripples(&mut Game::for_owner(owner), class, row, sim_world)
            }
            _ => {}
        }
    }

    /// Resolve arrival from the same class, path and goal as the capture inputs.
    pub(crate) fn has_arrived(
        world: &crate::World,
        unit: Option<UnitHandle>,
        value: f32,
        note: &mut crate::units::ucbd_note::Note,
    ) -> bool {
        let Some((u, c)) = crate::units::rec::unit_and_class_in(world, unit) else {
            note.i(-2).i(if unit.is_none() { -2 } else { 0 }).f(value);
            return false;
        };
        let class = c.map(|c| c.as_handle());
        let kinds = c.map_or(0, |c| class_kinds_of(c.fields.mCategory));
        note.i(c.map_or(-2, |c| i64::from(c.fields.mUnitType))).i(i64::from(u.rts.mUnitID)).f(value);
        use super::super::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
        if value <= 2.5
            && c.is_some_and(|c| matches!(c.fields.mDomains, EE_MOVEMENT_SEA | EE_MOVEMENT_SPACE))
            && u.key().is_some_and(|key| crate::units::waypoints::near_fleet_waypoint(world, key, u, value))
        {
            return true;
        }
        let check = arrival_for(
            kinds,
            |animal| crate::units::cls_air::Approach::read(world, class, u).arrived(value, animal),
            || {
                crate::units::cls_move::base_has_arrived(
                    world,
                    u,
                    c.map_or(0.0, |c| c.fields.mInnerCollisionSphere),
                    value,
                )
            },
        );
        match check {
            Arrival::Decided(result) => result,
            Arrival::Transport => cls_host::naval_transport_arrived(world, unit, value),
            Arrival::OffshoreBuilding | Arrival::Naval | Arrival::Submerged => water_arrival(world, u, check, value),
        }
    }
    pub(crate) fn select_to_release(
        world: &mut crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
    ) -> Option<ucb_release::Departure> {
        let flags = world.unit_classes().by_handle(class).map_or(0, |c| class_kinds_of(c.fields.mCategory));
        let naval = flags & (EE_CLASS_KIND_NAVAL_BUILDING | EE_CLASS_KIND_SPACE_BUILDING) != 0;
        if !naval && flags & EE_CLASS_KIND_BUILDING == 0 {
            return None;
        }
        ucb_release::reserve_departure(world, unit, naval)
    }
}
#[cfg(test)]
#[path = "uck_kinds_tests.rs"]
mod tests;
