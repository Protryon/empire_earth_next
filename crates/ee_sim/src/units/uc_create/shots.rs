//! Projectiles: how they are armed, launched and placed.

use super::*;

/// A death spawn reserves its ground goal before replacing the owner.
/// A weapon resolves the target and inherits motion after the transfer.
#[derive(Clone, Copy)]
pub(in crate::units) enum Projectile {
    Weapon { class: Option<UnitClassHandle>, target: Option<UnitHandle> },
    Death,
}

pub(super) enum ArmStage {
    Launcher,
    Owner(super::super::cu_world::PendingLink),
    Motion,
}

pub(super) enum ArmResult {
    Release(super::super::cu_world::PendingLink, super::super::step::FinalRelease),
    Order(super::super::goals::PendingCombatOrder),
    Armed(Option<UnitHandle>),
}

pub(super) struct Arming {
    pub(super) projectile: Projectile,
    pub(super) source: Option<UnitHandle>,
    pub(super) shot: Option<UnitHandle>,
    pub(super) point: [f32; 3],
    pub(super) ground: Option<GoalId>,
}

impl Arming {
    pub(super) fn advance(&mut self, step: super::super::step::UnitStep<'_>, stage: ArmStage) -> ArmResult {
        use super::super::cu_world::PendingLink;
        use super::super::goals::{CombatOrder, PendingCombatOrder};
        use super::super::step::UnitStep;

        let complex = step.handle;
        let world = step.world;
        let point = self.point;
        match stage {
            ArmStage::Launcher => {
                match self.projectile {
                    Projectile::Weapon { class, .. } => {
                        UnitEdit::Launcher(class).apply_in(world, complex);
                    }
                    Projectile::Death => {
                        self.ground = super::super::goal_obj::GoalSeed::Ground(point).insert_in(world, false);
                        UnitEdit::Velocity(0.).apply_in(world, complex);
                        UnitEdit::OwnLauncher.apply_in(world, complex);
                    }
                }
                if let Some((link, last)) = PendingLink::projectile(UnitStep::for_tick(world, complex), self.source) {
                    return ArmResult::Release(link, last);
                }
            }
            ArmStage::Owner(link) => link.finish(UnitStep::for_tick(world, complex)),
            ArmStage::Motion => return self.motion(world),
        }
        let order = match self.projectile {
            Projectile::Weapon { target, .. } => CombatOrder::Launch { target, point }.begin(world, self.shot),
            Projectile::Death => {
                UnitEdit::ProjectileStart(point).apply_in(world, complex);
                let goal = self.ground.expect("a ground point needs no targets");
                PendingCombatOrder::install(world, complex, goal, false)
            }
        };
        if order.needs_callback() {
            ArmResult::Order(order)
        } else if matches!(self.projectile, Projectile::Death) {
            ArmResult::Armed(complex)
        } else {
            self.motion(world)
        }
    }

    fn motion(&self, world: &mut crate::World) -> ArmResult {
        ArmResult::Armed(super::super::step::UnitStep::for_tick(world, self.source).inherit_motion(self.shot))
    }
}

impl Projectile {
    pub(in crate::units) fn arm(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        source: Option<UnitHandle>,
        shot: Option<UnitHandle>,
        point: [f32; 3],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let mut arming = Arming { projectile: self, source, shot, point, ground: None };
        let mut stage = ArmStage::Launcher;
        let mut recipient = None;
        loop {
            // Resolve the launcher's complex link only at entry. Keep the
            // original recipient across order and final-release callbacks.
            let (complex, next) = owner.update_in(sim_world, |world| {
                let complex = *recipient.get_or_insert_with(|| super::super::rec::complex_of(world, shot));
                (complex, arming.advance(super::super::step::UnitStep::for_tick(world, complex), stage))
            });
            stage = match next {
                ArmResult::Release(link, last) => {
                    #[cfg(not(test))]
                    {
                        last.finish(owner, sim_world);
                        ArmStage::Owner(link)
                    }
                    #[cfg(test)]
                    {
                        let _ = link;
                        panic!("unexpected final release of projectile owner {:?}", last.unit)
                    }
                }
                ArmResult::Order(order) => {
                    order.finish(owner, sim_world);
                    if matches!(self, Self::Death) {
                        return complex;
                    }
                    ArmStage::Motion
                }
                ArmResult::Armed(handle) => return handle,
            };
        }
    }
}

/// A bomber hands off its passengers before the transform is written.
/// Keep the original projectile class across that callback, but re-resolve
/// the recipient and the launcher's creation effect after it returns.
pub(super) enum ShotPlacement {
    Transfer { recipient: Option<UnitHandle>, projectile: Option<UnitClassHandle> },
    Ready { projectile: Option<UnitClassHandle>, effect: Option<GraphicEffectId> },
}

pub(super) fn position_shot_in(
    world: &mut crate::World,
    source: UnitQueries,
    shot: Option<UnitHandle>,
    carried_class: Option<Option<UnitClassHandle>>,
    launch: GeTransformation,
    transferred: Option<Option<UnitClassHandle>>,
) -> ShotPlacement {
    let profile = ClassProfile::in_world(world, source.class).unwrap_or_default();
    let projectile = transferred.or(carried_class).unwrap_or(profile.projectile);
    let recipient = super::super::rec::complex_of(world, shot);
    if transferred.is_none()
        && super::super::rec::unit_and_class_in(world, source.unit)
            .and_then(|(_, c)| c)
            .is_some_and(|c| c.fields.is_paratrooper_bomber)
    {
        return ShotPlacement::Transfer { recipient, projectile };
    }
    UnitEdit::Transform(launch.m).apply_in(world, recipient);
    ShotPlacement::Ready { projectile, effect: profile.creation_effect }
}

/// Both launch paths install the effect before setting the launcher and attack goal.
#[allow(clippy::too_many_arguments)]
fn arm_shot<H: UcCreateRust + ?Sized>(
    h: &mut H,
    UnitQueries { class, unit }: UnitQueries,
    shot: Option<UnitHandle>,
    shot_class: Option<UnitClassHandle>,
    effect: Option<GraphicEffectId>,
    target: Option<UnitHandle>,
    location: [f32; 3],
    sim_world: &mut crate::World,
) {
    if let Some(effect) = effect {
        h.attach_effect(shot, effect, false, sim_world);
    }
    #[cfg(not(test))]
    let complex = Projectile::Weapon { class, target }.arm(h.action_owner(), unit, shot, location, sim_world);
    #[cfg(test)]
    let complex = {
        let complex = h.complex_handle(shot, sim_world);
        h.edit_unit(complex, UnitEdit::Launcher(class), sim_world);
        h.set_projectile_owner(complex, unit);
        h.assign_projectile_goal(shot, target, location, sim_world);
        h.inherit_motion(unit, shot, sim_world)
    };
    h.launch_projectile(shot_class, complex, location, sim_world);
}

/// Launch and capture the same owned chain, from the local tag to its parents.
pub(super) fn chained_launch<H: UcCreateRust + ?Sized>(
    h: &mut H,
    input: &mut EeCombatLaunchIn,
    point: Option<TagChain>,
    tag: u64,
    trace: FormulaTrace,
) -> EeCombatLaunchOut {
    let chain = if let Some(tag) = point {
        input.point = tag.point;
        tag.transforms
    } else {
        Vec::new()
    };
    input.chain = chain.len() as i32;
    let out = launch(input, &chain);
    h.capture_formula(
        trace,
        crate::combat::captured::UnitCapture::Launch { tag: tag as u32, input, chain: &chain, output: &out },
    );
    out
}

/// The source's class supplies the unit type. The launcher, which may be
/// another class, supplies the projectile and the building and special flags.
pub struct Shot {
    pub projectile: Option<UnitClassHandle>,
    pub unit_type: ClassId,
    pub special: bool,
    pub has_special: bool,
    pub building: bool,
    pub bomb: bool,
    pub tag: u32,
    pub location: GeTransformation,
    pub scale: f32,
}

pub struct LaunchSource {
    pub(super) input: EeCombatLaunchIn,
    pub(super) chain: Option<TagChain>,
    pub(super) trace: FormulaTrace,
}

impl Shot {
    pub(in crate::units) fn prepare(
        self,
        count: usize,
        trace: FormulaTrace,
        select: impl FnOnce(usize) -> Option<TagChain>,
    ) -> LaunchSource {
        let input = EeCombatLaunchIn {
            kind: LaunchKind::Shot,
            special: i32::from(self.special),
            has_special: i32::from(self.has_special),
            capital: i32::from(
                self.unit_type == known::unit::SP15_CAPITAL_SHIP
                    || self.unit_type == known::unit::X_CAPITAL_SHIP_YAMATO,
            ),
            legionnaire: i32::from(self.unit_type == known::unit::X04_ROMAN_LEGIONNAIRE),
            point_count: count as i32,
            weapon_index: self.tag as i32,
            building: i32::from(self.building),
            turn: i32::from(!self.bomb),
            location: flatten(&self.location),
            scale: self.scale,
            ..Default::default()
        };
        let chain = usize::try_from(launch_index(&input)).ok().and_then(select);
        LaunchSource { input, chain, trace }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SpecialShot {
    Ordinary,
    Special,
    Flaming { class: Option<UnitClassHandle>, player: crate::ids::PlayerId },
}

impl super::super::step::UnitStep<'_> {
    /// Goal assignment may have changed either unit. No callbacks intervene
    /// between copying the launcher's speed and its current height.
    pub(super) fn inherit_motion(self, shot: Option<UnitHandle>) -> Option<UnitHandle> {
        let complex = super::super::rec::complex_of(self.world, shot);
        let velocity = self.key.and_then(|id| self.world.units().get(id)).map_or(0., |u| u.complex.velocity);
        UnitEdit::Velocity(velocity).apply_in(self.world, complex);
        let height =
            self.key.and_then(|id| self.world.units().get(id)).map_or(0., |u| u.physical_model.location.m[2][3]);
        UnitEdit::Height(height).apply_in(self.world, complex);
        complex
    }

    pub(in crate::units) fn shot(self, class: Option<UnitClassHandle>) -> Shot {
        let unit = self.key.and_then(|id| self.world.units().get(id));
        let launcher = self.world.unit_classes().by_handle(class);
        let projectile = launcher.and_then(|c| self.world.class(c.links.projectile_class?));
        let stats = unit.and_then(|u| self.world.upgrade(u.unit.stats));
        Shot {
            projectile: projectile.map(|c| c.as_handle()),
            unit_type: unit
                .and_then(|u| self.world.class(u.unit.unit_class?))
                .map(|c| c.fields.unit_type)
                .unwrap_or_default(),
            special: unit.is_some_and(|u| u.complex.is_special_attack),
            has_special: launcher.is_some_and(|c| c.fields.has_special_attack),
            building: launcher.is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryBuilding),
            bomb: projectile.is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryBomb),
            tag: unit.map_or(0, |u| u.complex.weapon_tag_point),
            location: unit.map_or(GeTransformation::IDENTITY, |u| u.physical_model.location),
            scale: stats.map_or(0., |s| s.fields.scale),
        }
    }

    /// Re-check after tag projection and combat capture, before spawning.
    pub(in crate::units) fn special_shot(self, flaming: bool) -> SpecialShot {
        let Some(id) = self.key else { return SpecialShot::Ordinary };
        if !self.world.units().get(id).is_some_and(|u| u.complex.is_special_attack) {
            return SpecialShot::Ordinary;
        }
        if !flaming {
            return SpecialShot::Special;
        }
        let power = known::civ_power::FLAMING_ARROWS;
        let ty = self.world.tech().civ.power(power).map(|p| p.unit_type).unwrap_or_default();
        let class = self.world.unit_classes().handle_at(ty as usize);
        let player = crate::world::view::UnitView::from_world_id(self.world, id)
            .and_then(|u| u.player_in(self.world))
            .map_or(crate::ids::PlayerId::GAIA, |p| p.player_id());
        SpecialShot::Flaming { class, player }
    }
}

/// `LaunchShot(unit, target, location, cargo)`: a projectile (or the carried cargo) launched from the unit's weapon
/// tag point toward the target or ground point (the launch, its tile and the special attack's choices ee_combat's).
pub fn launch_shot<H: PlacementHost + UcCreateRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    location: [f32; 3],
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let prepared = h.prepare_launch(class, unit, false, sim_world);
    fire(h, UnitQueries { class, unit }, prepared, target, location, cargo, sim_world);
}

/// `LaunchFromTurret(unit, target, location)`: the class's projectile fired from the unit's turret weapon point
/// (ee_combat's launch_from_turret); without a turret part, a plain `LaunchShot`.
pub fn launch_from_turret<H: PlacementHost + UcCreateRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    location: [f32; 3],
    sim_world: &mut crate::World,
) {
    let prepared = h.prepare_launch(class, unit, true, sim_world);
    fire(h, UnitQueries { class, unit }, prepared, target, location, None, sim_world);
}

/// Capture the formula before looking up the projectile. A missing turret
/// uses the normal weapon tag and ordinary tile placement.
fn fire<H: PlacementHost + UcCreateRust + ?Sized>(
    h: &mut H,
    source: UnitQueries,
    LaunchSource { mut input, chain, trace }: LaunchSource,
    target: Option<UnitHandle>,
    location: [f32; 3],
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let turret = input.kind == LaunchKind::Turret;
    let tag = if turret {
        TAG_CBLT
    } else {
        input.target = location;
        TAG_CBLS
    };
    let out = chained_launch(h, &mut input, chain, tag, trace);
    let mut pass = ShotPass {
        source,
        target,
        cargo,
        launch: unflatten(&out.launch),
        tile: out.tile,
        created: None,
        carried: None,
    };
    let mut stage = if turret { ShotStage::Mount } else { ShotStage::Tile(out.flaming != 0) };
    loop {
        #[cfg(not(test))]
        let call = h.action_owner().update_in(sim_world, |world| pass.advance(world, stage));
        #[cfg(test)]
        let call = pass.recorded(h, stage, sim_world);
        let unit = source.unit;
        stage = match call {
            ShotCall::Flaming(class, player) => {
                pass.carried = Some(class);
                pass.created = h.spawn_on_tile(class, unit, pass.tile, player, sim_world);
                ShotStage::Attack
            }
            ShotCall::Idle => {
                h.start_unit_action(unit, EEUnitActionID::kActionIdle, sim_world);
                ShotStage::Clear
            }
            ShotCall::Publish(next) => next,
            ShotCall::Move => {
                pass.created = cargo;
                pass.carried = Some(h.move_unit_to(cargo, pass.tile, sim_world));
                ShotStage::Position(None)
            }
            ShotCall::Spawn(class, player) => {
                pass.carried = None;
                if turret {
                    pass.created = h.spawn_at(class, unit, pass.launch.m, player, sim_world);
                    // The mounted projectile already has its transform.
                    // Spawn callbacks can change both the class and effect.
                    let profile = h.class_profile(source.class, sim_world);
                    #[cfg(not(test))]
                    let class = profile.projectile;
                    #[cfg(test)]
                    let class = h.projectile_class(source.class, sim_world);
                    arm_shot(h, source, pass.created, class, profile.creation_effect, target, location, sim_world);
                    break;
                } else {
                    pass.created = h.spawn_on_tile(class, unit, pass.tile, player, sim_world);
                    ShotStage::Position(None)
                }
            }
            ShotCall::Place(ShotPlacement::Transfer { recipient, projectile }) => {
                #[cfg(not(test))]
                crate::units::uu_body::game::transfer_passengers(h.action_owner(), recipient, unit, sim_world);
                #[cfg(test)]
                h.transfer_passengers(unit, recipient);
                ShotStage::Position(Some(projectile))
            }
            ShotCall::Place(ShotPlacement::Ready { projectile, effect }) => {
                arm_shot(h, source, pass.created, projectile, effect, target, location, sim_world);
                break;
            }
        };
    }
}

pub(super) struct ShotPass {
    pub(super) source: UnitQueries,
    pub(super) target: Option<UnitHandle>,
    pub(super) cargo: Option<UnitHandle>,
    pub(super) launch: GeTransformation,
    pub(super) tile: [i32; 2],
    pub(super) created: Option<UnitHandle>,
    pub(super) carried: Option<Option<UnitClassHandle>>,
}

pub(super) enum ShotStage {
    Mount,
    Tile(bool),
    Attack,
    Clear,
    Choose,
    Position(Option<Option<UnitClassHandle>>),
}

pub(super) enum ShotCall {
    Flaming(Option<UnitClassHandle>, crate::ids::PlayerId),
    Idle,
    Publish(ShotStage),
    Move,
    Spawn(Option<UnitClassHandle>, crate::ids::PlayerId),
    Place(ShotPlacement),
}

impl ShotPass {
    /// A flaming arrow runs creation callbacks before checking the target.
    /// Ordinary shots can read the site, class and player in one phase.
    pub(super) fn advance(&mut self, world: &mut crate::World, mut stage: ShotStage) -> ShotCall {
        let UnitQueries { class, unit } = self.source;
        loop {
            stage = match stage {
                ShotStage::Tile(flaming) => {
                    self.tile = launch_tile_in(world, self.tile, position(&self.launch));
                    let next = match super::super::step::UnitStep::for_tick(world, unit).special_shot(flaming) {
                        SpecialShot::Ordinary => ShotStage::Choose,
                        SpecialShot::Special => ShotStage::Attack,
                        SpecialShot::Flaming { class, player } => return ShotCall::Flaming(class, player),
                    };
                    // The selected tile is stable, but queued callbacks can
                    // replace the target or player. Never retry this phase.
                    if world.has_outputs() {
                        return ShotCall::Publish(next);
                    }
                    next
                }
                ShotStage::Attack => {
                    let target = super::super::rec::unit_class_handle_in(world, self.target);
                    if !super::super::uh_body::attack_class(world, unit, target) {
                        return ShotCall::Idle;
                    }
                    ShotStage::Clear
                }
                ShotStage::Clear => {
                    UnitEdit::SpecialAttack(false).apply_in(world, unit);
                    if world.has_outputs() {
                        return ShotCall::Publish(ShotStage::Choose);
                    }
                    ShotStage::Choose
                }
                ShotStage::Choose if self.cargo.is_some() => return ShotCall::Move,
                ShotStage::Choose if self.created.is_some() => ShotStage::Position(None),
                ShotStage::Choose | ShotStage::Mount => {
                    let projectile = ClassProfile::in_world(world, class).and_then(|p| p.projectile);
                    return ShotCall::Spawn(
                        projectile,
                        spawn_owner_in(world, unit).unwrap_or(crate::ids::PlayerId::GAIA),
                    );
                }
                ShotStage::Position(transferred) => {
                    return ShotCall::Place(position_shot_in(
                        world,
                        self.source,
                        self.created,
                        self.carried,
                        self.launch,
                        transferred,
                    ))
                }
            }
        }
    }

    #[cfg(test)]
    fn recorded(
        &mut self,
        h: &mut (impl PlacementHost + UcCreateRust + ?Sized),
        stage: ShotStage,
        sim_world: &mut crate::World,
    ) -> ShotCall {
        let UnitQueries { unit, class } = self.source;
        let mut projectile = self.carried.unwrap_or_else(|| h.projectile_class(class, sim_world));
        match stage {
            ShotStage::Tile(flaming) => {
                let (tile, special) = h.launch_site(unit, self.tile, position(&self.launch), flaming);
                assert_eq!(special, SpecialShot::Ordinary);
                self.tile = tile;
                if self.cargo.is_some() {
                    return ShotCall::Move;
                }
                return ShotCall::Spawn(projectile, h.unit_player_id(unit, sim_world));
            }
            ShotStage::Mount => return ShotCall::Spawn(projectile, h.unit_player_id(unit, sim_world)),
            ShotStage::Position(transferred) => {
                if let Some(saved) = transferred {
                    projectile = saved;
                } else if h.paratrooper_bomber(unit, sim_world) {
                    return ShotCall::Place(ShotPlacement::Transfer {
                        recipient: h.complex_handle(self.created, sim_world),
                        projectile,
                    });
                }
                let recipient = h.complex_handle(self.created, sim_world);
                h.edit_unit(recipient, UnitEdit::Transform(self.launch.m), sim_world);
            }
            _ => panic!("unexpected special shot in ordinary launch fixture"),
        }
        ShotCall::Place(ShotPlacement::Ready { projectile, effect: h.class_profile(class, sim_world).creation_effect })
    }
}
