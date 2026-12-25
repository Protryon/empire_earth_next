//! A cast from its order to its record: the caster, the target, and the effect that is launched.

use super::*;

/// A lease on numeric descriptors prevents unloading the corresponding game
/// resources before Start returns. It carries no callbacks or resource owners.
#[derive(Debug)]
pub(super) struct CalamityStart {
    pub(super) order: CastOrder,
    pub(super) classes: Arc<Classes>,
    pub(super) cast: Option<ResolvedCast>,
}

impl PartialEq for CalamityStart {
    fn eq(&self, other: &Self) -> bool {
        self.order == other.order && self.cast == other.cast && Arc::ptr_eq(&self.classes, &other.classes)
    }
}

impl CalamityStart {
    /// A different session can have identical class numbers and unit generations.
    pub fn request(
        &self,
        classes: &CalamityClasses,
    ) -> Option<(CalamityId, Option<CalamityClassHandle>, ResolvedCast)> {
        let cast = self.cast?;
        if !classes.lends(&self.classes) {
            return None;
        }
        let class = self.classes.get(usize::from(self.order.class.raw()))?.as_ref()?;
        Some((self.order.class, class.handle, cast))
    }

    /// CALT and CALS must be written before this order's CALC.
    pub fn finish(self, world: &crate::World) {
        let recording = &world.shared.environment.calamities.recording;
        if recording.active() && world.calamity_classes.lends(&self.classes) {
            super::super::capture_rec::calamity(recording, self.order, self.cast.is_some());
        }
    }
}

pub(super) enum BoundCast<'a> {
    Cloaked,
    Prepared(PreparedCast<'a>),
    Active(CastHandle, u32),
}

/// Fresh and restored casts both acquire the caster before the target.
/// Media requests, initial infection and capture observations can reenter.
/// Complete as much of the cast as possible before each such boundary.
pub(super) enum CastBinding<'a> {
    Started(PreparedCast<'a>),
    Cloak {
        caster: Option<UnitHandle>,
        area: crate::ids::AreaEffectHandle,
        class: &'a ClassSnapshot,
        wave: super::super::cloak_group::Propagation,
    },
    New(&'a CalamityStart),
    Saved {
        class: &'a ClassSnapshot,
        head: Box<CalamityHead>,
    },
}

pub(super) enum TargetBinding<'a> {
    New(&'a CalamityStart, Destination),
    Saved,
}

#[must_use]
pub(super) struct CastTargeting<'a> {
    pub(super) target: TargetBinding<'a>,
    pub(super) class: &'a ClassSnapshot,
    /// A saved cast names a caster that is gone.
    pub(super) missing_caster: bool,
    pub(super) head: Box<CalamityHead>,
}

/// Prepared after target retention and Begin, never during save repair.
pub(super) enum CastLaunch {
    Quake(Option<Ge3DPoint>),
    Warp(super::super::calamity_warp::Launch),
    Cloak(Option<super::super::calamity_cloak::Cloak>),
    Volcano(f32),
    Infection(super::super::calamity_disease_fx::Launch),
    Bomb(Option<super::super::calamity_bomb_fx::Launch>),
    Teleport(Option<super::super::calamity_teleport::Launch>),
    Morale(u32),
    Sight(Option<super::super::calamity_orders::SightChange>, bool),
    Conscript(super::super::calamity_orders::PreparedOrder),
}

impl CastLaunch {
    /// The observer sees the frozen launch point before the effect manager
    /// checks the live units and assigns the next effect handle.
    fn observation(&self) -> Option<Ge3DPoint> {
        match self {
            Self::Bomb(Some(bomb)) => bomb.observation(),
            Self::Infection(super::super::calamity_disease_fx::Launch::Area(area)) => area.observation(),
            _ => None,
        }
    }

    fn after_point(&mut self, world: &mut crate::World) {
        match self {
            Self::Bomb(Some(bomb)) => bomb.after_point(world),
            Self::Infection(super::super::calamity_disease_fx::Launch::Area(area)) => area.after_point(world),
            _ => unreachable!("only a pending point resumes launch"),
        }
    }
}

#[must_use]
pub(super) struct PreparedCast<'a> {
    pub(super) class: &'a ClassSnapshot,
    /// Its record in the world, staged until the cast is activated or released.
    pub(super) handle: CastHandle,
    pub(super) create_helper: bool,
    pub(super) launch: Option<CastLaunch>,
    pub(super) missing_link: bool,
}

impl<'a> CastBinding<'a> {
    fn begin_saved(
        world: &mut crate::World,
        class: &'a ClassSnapshot,
        mut head: Box<CalamityHead>,
    ) -> CastTargeting<'a> {
        let caster_id = head.fields.originating_unit_id;
        let caster = RepairedCasts::retain_saved(world, caster_id);
        head.links.caster_unit = caster;
        let missing_caster = caster.is_none() && caster_id != u32::MAX;
        CastTargeting { target: TargetBinding::Saved, class, missing_caster, head }
    }

    pub(super) fn acquire(
        self,
        owner: &dyn GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<(Arc<crate::world::game_hooks::SharedWorld>, BoundCast<'a>)> {
        use std::ops::ControlFlow::{Break, Continue};

        use super::super::{calamity_infection as infection, contagion_store::ActiveHelper};
        enum Bind<'a> {
            Caster(CastBinding<'a>),
            Infected(PreparedCast<'a>, ActiveHelper),
            Launch(PreparedCast<'a>),
            AfterPoint(PreparedCast<'a>),
            Sight(PreparedCast<'a>, Arc<crate::world::game_hooks::SharedWorld>),
            Beam(PreparedCast<'a>, super::super::calamity_disease_fx::Beam, Arc<crate::world::game_hooks::SharedWorld>),
        }
        let player = match &self {
            Self::New(start) => Some(start.order.player),
            Self::Saved { .. } | Self::Started(_) | Self::Cloak { .. } => None,
        };
        let mut phase = Bind::Caster(self);
        loop {
            let mut cloak_event = None;
            let (shared, next) = (|world: &mut crate::World| {
                let shared = world.shared.clone();
                let capture = shared.environment.calamities.recording.active();
                let mut ready = match phase {
                    Bind::Caster(binding) => {
                        let targeting = match binding {
                            Self::New(start) => start.begin(world)?,
                            Self::Saved { class, head } => Self::begin_saved(world, class, head),
                            Self::Cloak { caster, area, class, mut wave } => {
                                cloak_event =
                                    super::super::calamity_cloak::activate(world, &mut wave, caster, area, class);
                                if cloak_event.is_some() {
                                    let resume = Self::Cloak { caster, area, class, wave };
                                    return Some((shared, Continue(Bind::Caster(resume))));
                                }
                                return Some((shared, Break(BoundCast::Cloaked)));
                            }
                            Self::Started(cast) => {
                                let (handle, slot) = world.active_casts.activate(cast.handle, cast.class);
                                return Some((shared, Break(BoundCast::Active(handle, slot))));
                            }
                        };
                        targeting.bind_target(world)
                    }
                    Bind::Infected(cast, active) => {
                        let id = active.finish(&mut world.contagions);
                        world.active_casts.head_mut(cast.handle).fields.int_place_holder1 = id;
                        cast
                    }
                    Bind::Beam(cast, beam, origin) => {
                        beam.emit(world);
                        return Some((origin, Break(BoundCast::Prepared(cast))));
                    }
                    Bind::Sight(mut cast, origin) => {
                        let Some(CastLaunch::Sight(Some(change), _)) = &mut cast.launch else {
                            unreachable!("sight resume")
                        };
                        change.apply_in(world);
                        return Some((origin, Break(BoundCast::Prepared(cast))));
                    }
                    Bind::AfterPoint(mut cast) => {
                        cast.launch.as_mut().expect("point launch").after_point(world);
                        return Some((shared, Break(BoundCast::Prepared(cast))));
                    }
                    Bind::Launch(mut cast) => {
                        cast.prepare_launch(world, owner, capture);
                        return Some((shared, Break(BoundCast::Prepared(cast))));
                    }
                };
                // Repair never replays Reset or Start. Live fire and plague
                // infect the held target before assigning the casting player.
                let Some(player) = player else { return Some((shared, Break(BoundCast::Prepared(ready)))) };
                // With no assets or capture these launches have no work
                // between target retention and registration. In particular
                // they never reserve a visual or issue a sound.
                if matches!(ready.class.kind, Some(Calamity::kCalamityMorale | Calamity::kCalamityDropObject))
                    && !capture
                    && ready.class.assets().next().is_none()
                    && !world.has_outputs()
                {
                    let (handle, slot) = ready.activate_quiet(&mut world.active_casts, player);
                    return Some((shared, Break(BoundCast::Active(handle, slot))));
                }
                // A location-only quake has no origin to resolve. Finish it
                // after the outputs, including Begin, without reopening the arena.
                if ready.class.kind == Some(Calamity::kCalamityEarthquake)
                    && world.active_casts.head(ready.handle).links.caster_unit.is_none()
                {
                    return Some((shared, Break(BoundCast::Prepared(ready))));
                }
                if ready.class.kind.is_some_and(|kind| INFECTIONS.contains(&kind))
                    || matches!(
                        ready.class.kind,
                        Some(
                            Calamity::kCalamityLogicBomb
                                | Calamity::kCalamityMorale
                                | Calamity::kCalamityConscription
                                | Calamity::kCalamityTeleport
                                | Calamity::kCalamityVolcano
                                | Calamity::kCalamityCloaking
                                | Calamity::kCalamityLineOfSight
                                | Calamity::kCalamityEarthquake
                                | Calamity::kCalamityTimeWarp
                        )
                    )
                {
                    if ready.create_helper {
                        ready.create_helper = false;
                        let step = ready.infection_step(world, owner, capture);
                        let (id, active) = infection::create_in(world, &step);
                        if let Some(active) = active {
                            return Some((shared, Continue(Bind::Infected(ready, active))));
                        }
                        world.active_casts.head_mut(ready.handle).fields.int_place_holder1 = id;
                    }
                    world.active_casts.head_mut(ready.handle).fields.player_number = player;
                    if capture {
                        return Some((shared, Continue(Bind::Launch(ready))));
                    }
                    ready.prepare_launch(world, owner, capture);
                }
                Some((shared, Break(BoundCast::Prepared(ready))))
            })(sim_world)?;
            owner.flush_outputs_in(sim_world);
            if let Some(event) = cloak_event {
                event.deliver(owner, sim_world);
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
                    if let Some(CastLaunch::Infection(super::super::calamity_disease_fx::Launch::Scatter(scatter))) =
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
                    if let Some(target) = step.links.target_unit {
                        infection::infect(&step, active, target, sim_world);
                    }
                }
                Bind::Launch(cast) if capture => {
                    let handle = cast.handle;
                    OrderObservation::Begin { handle }.emit(owner, sim_world);
                    if cast.class.kind == Some(Calamity::kCalamityVolcano) {
                        let at = super::super::calamity_volcano::launch_point(
                            sim_world.active_casts.head(handle).links.target_location,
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
    pub fn begin(&self, world: &mut crate::World) -> Option<CastTargeting<'_>> {
        let (row, class, request) = self.request(&world.calamity_classes)?;
        // Validate both generations before taking ownership of either.
        if let Destination::Unit(id) = request.target {
            world.units().get(id).expect("synchronous calamity target");
        }
        let mut head = Box::new(CalamityHead::empty());
        let caster = if let Some(id) = request.caster {
            world.units_mut().add_holder(id).expect("synchronous calamity caster");
            let u = world.units().get(id).unwrap();
            head.fields.originating_unit_id = u.rts.unit_id;
            u.key()
        } else {
            None
        };
        head.links.class = class;
        head.links.caster_unit = caster;
        let class = self.classes[usize::from(row.raw())].as_ref().expect("admitted class");
        Some(CastTargeting { target: TargetBinding::New(self, request.target), class, missing_caster: false, head })
    }
}

impl<'a> CastTargeting<'a> {
    pub fn bind_target(self, world: &mut crate::World) -> PreparedCast<'a> {
        let Self { target, class, missing_caster, mut head } = self;
        let TargetBinding::New(start, destination) = target else {
            // Keep saved timers and geometry intact. A rejected caster must
            // still acquire and release any saved target in the usual order.
            let mut missing_link = missing_caster;
            if head.fields.has_target_unit {
                let target = RepairedCasts::retain_saved(world, head.fields.target_unit_id);
                head.links.target_unit = target;
                head.fields.target_unit_id = class.named_target(head.fields.target_unit_id);
                head.fields.has_target_unit = target.is_some();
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
                fields.has_target_unit = true;
                fields.target_unit_id = u.rts.unit_id;
                state.has_target = true;
                if let Some(parent) = u.unit.complex_unit.and_then(|key| world.units().get(key)) {
                    state.target_tile = parent.rts.tile_xy;
                    state.target_hit_points = parent.unit.hit_points;
                }
                let [x, y] = u.rts.tile_or_far().map(|v| v as f32);
                (u.key(), Ge3DPoint::new(x, y, 0.))
            }
        };
        if let Some(kind) = class.kind {
            cc::reset(kind, &mut state);
        }
        fields.bool_place_holder1 = state.bool1;
        fields.bool_place_holder2 = state.bool2;
        fields.float_place_holder1 = state.float1;
        fields.int_place_holder1 = state.int1;
        fields.int_place_holder2 = state.int2;
        head.links.target_unit = target;
        head.links.target_location = at;
        head.tail.tile_place_holder1 = EeCalamityTile { x: state.tile_x as u32, y: state.tile_y as u32 };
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
        use super::super::calamity_orders as orders;
        let snapshot = world.active_casts.head(self.handle).links;
        let links = &snapshot;
        self.launch = Some(match self.class.kind {
            Some(Calamity::kCalamityEarthquake) => {
                CastLaunch::Quake(super::super::calamity_quake_fx::launch(world, links, self.class.effects[1]))
            }
            Some(Calamity::kCalamityTimeWarp) => {
                CastLaunch::Warp(super::super::calamity_warp::Launch::prepare(world, links.target_unit))
            }
            Some(Calamity::kCalamityCloaking) => {
                CastLaunch::Cloak(super::super::calamity_cloak::Cloak::prepare(world, links.caster_unit))
            }
            Some(Calamity::kCalamityVolcano) => {
                CastLaunch::Volcano(super::super::calamity_volcano::launch(world, self.class, links.target_location))
            }
            Some(Calamity::kCalamityLogicBomb) => {
                CastLaunch::Bomb(super::super::calamity_bomb_fx::Launch::prepare(world, links, self.class))
            }
            Some(Calamity::kCalamityTeleport) => CastLaunch::Teleport(
                super::super::calamity_teleport::Launch::prepare(world, links.caster_unit, self.class),
            ),
            Some(Calamity::kCalamityLineOfSight) => CastLaunch::Sight(
                orders::SightChange::prepare(world, links.caster_unit, true, self.class.sight_bonus),
                capture,
            ),
            Some(Calamity::kCalamityMorale) => {
                CastLaunch::Morale(orders::start_morale(world, links.caster_unit, links.target_unit, self.class))
            }
            Some(Calamity::kCalamityConscription) => {
                CastLaunch::Conscript(orders::OrderPhase::Conscript.prepare_for(world, links))
            }
            _ => {
                let mut step = self.infection_step(world, owner, capture);
                let launch = super::super::calamity_disease_fx::Launch::prepare(world, &mut step);
                world.active_casts.head_mut(self.handle).fields = step.fields;
                CastLaunch::Infection(launch)
            }
        });
    }

    pub(super) fn activate_quiet(self, active: &mut ActiveCasts, player: u32) -> (CastHandle, u32) {
        debug_assert!(!self.create_helper);
        active.head_mut(self.handle).fields.player_number = player;
        active.activate(self.handle, self.class)
    }
}
