//! Orders issued by a calamity. Resolve the actors and price together before
//! capture, then release the world for goal destruction, payment and effects.

use super::calamity_class::{ClassSnapshot, Phase};
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::ClassId;
use crate::ids::{CastHandle, PlayerHandle, TechNodeId, UnitHandle};
use crate::units::rec;
use crate::world::{
    effects::{EffectHandle, EffectPlace, EffectRequest},
    game_hooks::GameWorld,
};
use ee_data::known;

pub(super) fn start_morale(
    world: &mut crate::World,
    caster: Option<UnitHandle>,
    target: Option<UnitHandle>,
    class: &ClassSnapshot,
) -> u32 {
    let graphic_effect = class.effects[0];
    if graphic_effect.is_none() || rec::unit_in(world, target).is_none() || rec::unit_in(world, caster).is_none() {
        return 0;
    }
    let place = EffectPlace::BetweenUnits { from: caster, to: rec::complex_of(world, target) };
    world.create_effect(EffectRequest { graphic_effect, place }).handle.0
}

fn morale_count(world: &mut crate::World, target: Option<UnitHandle>, positive: bool) -> Option<&mut i32> {
    let id = rec::unit_in(world, target)?.unit.complex_unit?;
    let part = &mut world.units_mut().get_mut(id)?.complex;
    Some(if positive { &mut part.positive_morale } else { &mut part.negative_morale })
}

/// A missing attachment leaves the opening effect in place. A configured
/// attachment replaces it even when effect admission returns no handle.
pub(super) fn apply_morale(world: &mut crate::World, target: Option<UnitHandle>, positive: bool, previous: u32) -> u32 {
    let Some((_, class)) = rec::unit_and_class_in(world, target) else { return previous };
    let graphic_effect = class.and_then(|class| class.links.morale_effect);
    let mut handle = previous;
    if graphic_effect.is_some() {
        let place = EffectPlace::Unit { unit: target, keeps_unit: false, tag_point: 0, goal_index: 0 };
        handle = world.create_effect(EffectRequest { graphic_effect, place }).handle.0;
        if previous != 0 {
            world.destroy_effect(EffectHandle(previous));
        }
    }
    if let Some(count) = morale_count(world, target, positive) {
        *count = count.wrapping_add(1);
    }
    handle
}

/// Remove the previous visual and its applied counter together. A failed
/// effect reservation can still have applied a morale change.
pub(super) enum EffectEnd {
    Visual(u32),
    Morale { target: UnitHandle, positive: bool, applied: bool, effect: u32 },
}

impl EffectEnd {
    fn apply(self, world: &mut crate::World) {
        let effect = match self {
            Self::Visual(effect) => effect,
            Self::Morale { target, positive, applied, effect } => {
                if rec::unit_in(world, target).is_none() {
                    return;
                }
                if applied {
                    if let Some(count) = morale_count(world, Some(target), positive) {
                        *count = count.wrapping_sub(1);
                    }
                }
                effect
            }
        };
        if effect != 0 {
            world.destroy_effect(EffectHandle(effect));
        }
    }

    pub(super) fn retire(self, cast: Option<(usize, CastHandle)>) -> RetiringEffect {
        match self {
            Self::Visual(0) => RetiringEffect { pending: None, cast: None },
            _ => RetiringEffect { pending: Some(self), cast },
        }
    }
}

/// Capture can change the target. The active link must still be visible
/// during both capture and destruction, and cleared before StopSounds.
pub(super) struct RetiringEffect {
    pending: Option<EffectEnd>,
    cast: Option<(usize, CastHandle)>,
}

impl RetiringEffect {
    pub(super) fn advance(&mut self, world: &mut crate::World) {
        if let Some(end) = self.pending.take() {
            end.apply(world);
            if world.has_outputs() {
                return;
            }
        }
        if let Some((slot, handle)) = self.cast.take() {
            world.active_casts.clear_effect(slot, handle);
        }
    }

    pub(super) fn finish(self, owner: &dyn GameWorld, capture: bool, sim_world: &mut crate::World) {
        self.finish_after(owner, || capture, None, sim_world);
    }

    pub(super) fn finish_after(
        mut self,
        owner: &dyn GameWorld,
        capture: impl Fn() -> bool,
        mut bomb: Option<(UnitHandle, super::calamity_bomb::Restore)>,
        sim_world: &mut crate::World,
    ) {
        let mut observed = false;
        while bomb.is_some() || self.pending.is_some() || self.cast.is_some() {
            if bomb.is_none() && !observed {
                observed = true;
                if capture() {
                    if let Some(EffectEnd::Visual(effect) | EffectEnd::Morale { effect, .. }) = &self.pending {
                        if *effect != 0 {
                            super::calamity_record::OrderObservation::DestroyEffect(*effect).emit(owner, sim_world);
                        }
                    }
                }
            }
            let callback = (|world: &mut crate::World| {
                if let Some((target, stage)) = bomb.take() {
                    if let Some(pause) = stage.advance(world, target) {
                        return Some((target, pause));
                    }
                    // Deliver any wonder notifications and capture before
                    // destroying the visual. A quiet restore can retire now.
                    if world.has_outputs() || capture() {
                        return None;
                    }
                }
                self.advance(world);
                None
            })(sim_world);
            if bomb.is_some() || self.pending.is_some() || self.cast.is_some() || callback.is_some() {
                owner.flush_outputs_in(sim_world);
            }
            if let Some((target, pause)) = callback {
                bomb = Some((target, pause.resume(owner, sim_world)));
            }
        }
    }
}

/// SightOffHere can move the caster or change its complex unit. Keep the
/// original caster generation, but sample the part, sight and tile again.
pub(super) struct SightChange {
    key: crate::ids::UnitId,
    starting: bool,
    bonus: f32,
    applied: bool,
    #[cfg(not(test))]
    projection: Option<(crate::units::sight_host::PreparedSight, [u32; 2])>,
}

impl SightChange {
    pub(super) fn prepare(
        world: &mut crate::World,
        caster: Option<UnitHandle>,
        starting: bool,
        bonus: f32,
    ) -> Option<Self> {
        let key = rec::unit_id_in(world, caster)?;
        let unit = world.units().get(key)?;
        if !starting && unit.unit.hit_points <= 0 {
            return None;
        }
        let mut change = Self {
            key,
            starting,
            bonus,
            applied: false,
            #[cfg(not(test))]
            projection: crate::units::sight_host::PreparedSight::complex(
                world,
                world.units().key_of_opt(unit.unit.complex_unit),
                None,
            ),
        };
        #[cfg(not(test))]
        if change.projection.is_some() || world.has_outputs() {
            return Some(change);
        }
        // No visibility callback separates this read from the change.
        change.apply_in(world);
        None
    }

    pub(super) fn apply_in(&mut self, world: &mut crate::World) {
        self.applied = true;
        let units = world.units_mut();
        let part = units.get(self.key).and_then(|u| u.unit.complex_unit);
        let Some(unit) = part.and_then(|id| units.get_mut(id)) else { return };
        let sight = &mut unit.complex.sight;
        *sight = if self.starting { *sight + self.bonus } else { *sight - self.bonus };
        #[cfg(not(test))]
        {
            let handle = unit.key();
            self.projection = crate::units::sight_host::PreparedSight::complex(world, handle, None);
        }
    }

    /// Off requires a fresh lookup. On completes this change.
    pub(super) fn deliver(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<Self> {
        #[cfg(not(test))]
        {
            let mut this = self;
            if let Some((sight, tile)) = this.projection.take() {
                sight.run(owner, tile, this.applied, sim_world);
            }
            (!this.applied).then_some(this)
        }
        #[cfg(test)]
        {
            let _ = owner;
            (!self.applied).then_some(self)
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum OrderPhase {
    Attack,
    Location,
    Conscript,
}

#[derive(Debug, PartialEq)]
pub enum Observation {
    SpecialAttack(u32),
    SpecialLocation,
}

#[derive(Debug, PartialEq)]
enum Special {
    Attack { target: Option<UnitHandle>, id: u32 },
    Location([f32; 3]),
}

#[derive(Debug, PartialEq)]
struct Spell {
    target: UnitHandle,
    player: PlayerHandle,
    node: Option<TechNodeId>,
    unit_type: ClassId,
}

impl Spell {
    fn affordable(&self, world: &crate::World) -> bool {
        use crate::units::player::PlayerQuery;
        #[cfg(not(test))]
        {
            use crate::units::player_econ::game::Purchase;
            let query = crate::cp::player_game::AffordQuery {
                node: self.node,
                unit_type: self.unit_type.raw().into(),
                count: 1,
            };
            Purchase { query, base: false }.read(world, Some(self.player))
        }
        #[cfg(test)]
        {
            crate::units::player::AffordQuote { node: self.node, unit_class: self.unit_type.raw().into(), count: 1 }
                .read(world, Some(self.player))
                .1
        }
    }

    fn resolve(world: &crate::World, caster: Option<UnitHandle>, target: Option<UnitHandle>) -> Option<Self> {
        let target = rec::complex_of(world, target)?;
        if rec::unit_in(world, target)?.unit.hit_points <= 0 {
            return None;
        }
        let (caster, class) = rec::unit_and_class_in(world, caster)?;
        let unit_type = class?.fields.unit_type;
        let player = world.player_key(caster.rts.player?)?;
        let node = world
            .player_by_handle(player)?
            .objects
            .technologies
            .and_then(|tree| world.tech().tree_get(tree, known::tech::CONSCRIPTION_SPELL));
        Some(Self { target, player, node, unit_type })
    }
}

#[derive(Debug, PartialEq)]
enum Order {
    Special { actor: Option<UnitHandle>, order: Special },
    Conscription(Option<Spell>),
    Expired,
}

#[derive(Debug, PartialEq)]
pub struct PreparedOrder(Order);

impl OrderPhase {
    pub fn select(class: Calamity, phase: Phase) -> Option<Self> {
        match (class, phase) {
            (Calamity::kCalamitySpecialAttack, Phase::Update { .. }) => Some(Self::Attack),
            (Calamity::kCalamitySpecialLocation, Phase::Update { .. }) => Some(Self::Location),
            (Calamity::kCalamityConscription, Phase::Start) => Some(Self::Conscript),
            _ => None,
        }
    }

    pub fn prepare(
        self,
        world: &crate::World,
        [caster, target]: [Option<UnitHandle>; 2],
        location: [f32; 3],
    ) -> PreparedOrder {
        let order = match self {
            Self::Conscript => {
                let spell = Spell::resolve(world, caster, target).filter(|spell| spell.affordable(world));
                return PreparedOrder(Order::Conscription(spell));
            }
            Self::Attack => {
                // The part's own health and ID matter here, unlike conscription.
                let Some(u) = rec::unit_in(world, target).filter(|u| u.unit.hit_points > 0) else {
                    return PreparedOrder(Order::Expired);
                };
                Special::Attack { target, id: u.rts.unit_id }
            }
            Self::Location => Special::Location(location),
        };
        PreparedOrder(Order::Special { actor: rec::complex_of(world, caster), order })
    }
}

impl PreparedOrder {
    pub fn observation(&self) -> Option<Observation> {
        let Order::Special { order, .. } = &self.0 else { return None };
        Some(match order {
            Special::Attack { id, .. } => Observation::SpecialAttack(*id),
            Special::Location(_) => Observation::SpecialLocation,
        })
    }

    // Payment and goal installation are linked by integration tests only.
    #[cfg(test)]
    pub fn execute(self, _: &dyn crate::world::game_hooks::GameWorld, _sim_world: &mut crate::World) -> i32 {
        match self.0 {
            Order::Conscription(None) => 1,
            Order::Expired => 7,
            _ => panic!("live order execution requires the integration build"),
        }
    }

    #[cfg(not(test))]
    pub fn execute(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> i32 {
        use crate::units::{
            cu_body::{self, game::Game},
            cu_life, cu_misc,
            goals::CombatOrder,
            player_kind, ucp_people,
        };
        match self.0 {
            Order::Conscription(spell) => {
                if let Some(Spell { target, player, node, unit_type }) = spell {
                    use ee_data::known::tech::CONSCRIPTION_UPGRADE;
                    player_kind::pay(owner, player, node, unit_type, 1., sim_world);
                    cu_misc::play_effect(
                        &mut Game::for_owner(owner),
                        Some(target),
                        Some(CONSCRIPTION_UPGRADE),
                        sim_world,
                    );
                    ucp_people::game::play_effect(owner, Some(target), CONSCRIPTION_UPGRADE, sim_world);
                }
                1
            }
            Order::Expired => 7,
            Order::Special { actor, order } => {
                cu_life::clear_goals(&mut Game::for_owner(owner), actor, 0, sim_world);
                let (command, attack) = match order {
                    Special::Attack { target, .. } => (CombatOrder::Attack { target, flag: true }, true),
                    Special::Location(point) => (CombatOrder::ForcedMove(point), false),
                };
                command.assign(owner, actor, sim_world);
                cu_body::special_order_action(owner, actor, attack, sim_world);
                7
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TechnologyId;
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};

    #[test]
    fn morale_replaces_the_beam_on_the_original_target_and_buffs_its_complex_part() {
        use crate::world::{game_hooks::TestOwner, outputs::Output};
        let mut world = crate::World::new();
        let graphic = |kind| {
            Some(
                world
                    .shared
                    .graphic_effects
                    .fixture(ee_data::tables::EeDataGraphicEffectFields { kind, ..Default::default() }, None),
            )
        };
        let beam = graphic(0x14);
        let attachment = graphic(9);
        let class = ClassSnapshot { effects: [beam, None, None, None], ..Default::default() };
        let mut template = UnitClass::new();
        template.links.morale_effect = attachment;
        let id = ClassId::new(1);
        world.unit_classes_mut().insert(id, template);
        let (parent, complex) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let unit = world.units_mut().get_mut(parent).unwrap();
        unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.complex_unit = Some(parent);
        unit.complex.positive_morale = i32::MAX;
        let mut part = Box::new(Unit::new(false));
        part.rts.object_kind.value = crate::units::kinds::EE_OBJECT_UNIT;
        part.unit.complex_unit = Some(parent);
        part.unit.unit_class = Some(id);
        let (_, target) = world.units_mut().insert(part, false);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        let count = || owner.inspect(|w| w.units().get(parent).unwrap().complex.positive_morale);
        let opening = owner.update(|world| {
            assert_eq!(start_morale(world, None, Some(target), &class), 0);
            start_morale(world, Some(target), Some(target), &class)
        });
        let applied = owner.update(|world| apply_morale(world, Some(target), true, opening));
        assert_eq!((opening, applied), (1, 2));
        assert_eq!(count(), i32::MIN);
        owner.update(|sim_world| {
            EffectEnd::Morale { target, positive: true, applied: true, effect: applied }
                .retire(None)
                .finish(owner, false, sim_world)
        });
        assert_eq!(count(), i32::MAX);
        assert_eq!(
            owner.update(crate::World::take_outputs).unwrap(),
            [
                Output::Effect {
                    request: EffectRequest {
                        graphic_effect: beam,
                        place: EffectPlace::BetweenUnits { from: Some(target), to: Some(complex) }
                    },
                    reserved: Some(EffectHandle(1))
                },
                Output::Effect {
                    request: EffectRequest {
                        graphic_effect: attachment,
                        place: EffectPlace::Unit { unit: Some(target), keeps_unit: false, tag_point: 0, goal_index: 0 }
                    },
                    reserved: Some(EffectHandle(2))
                },
                Output::DestroyEffect(EffectHandle(1)),
                Output::DestroyEffect(EffectHandle(2)),
            ]
        );

        // A beam is invalid as a unit attachment. Even a refused replacement
        // releases the previous effect and still applies the morale bonus.
        owner.update(|w| {
            w.unit_classes_mut().get_mut(id).unwrap().links.morale_effect = beam;
        });
        assert_eq!(owner.update(|world| apply_morale(world, Some(target), true, 77)), 0);
        assert_eq!(count(), i32::MIN);
        assert_eq!(owner.update(crate::World::take_outputs).unwrap(), [Output::DestroyEffect(EffectHandle(77))]);
    }

    #[test]
    fn morale_preserves_an_unreplaced_effect_and_releases_only_applied_counts() {
        use crate::world::{game_hooks::TestOwner, outputs::Output};
        let mut world = crate::World::new();
        let (id, target) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        let count = || owner.inspect(|w| w.units().get(id).unwrap().complex.negative_morale);
        assert_eq!(owner.update(|world| apply_morale(world, Some(target), false, 80)), 80);
        owner.update(|sim_world| {
            let gone = UnitHandle::fixture(usize::MAX);
            EffectEnd::Morale { target: gone, positive: false, applied: true, effect: 80 }
                .retire(None)
                .finish(owner, false, sim_world)
        });
        owner.update(|sim_world| {
            EffectEnd::Morale { target, positive: false, applied: false, effect: 0 }
                .retire(None)
                .finish(owner, false, sim_world)
        });
        assert_eq!(count(), 1);
        assert_eq!(owner.update(crate::World::take_outputs), None);
        owner.update(|sim_world| {
            EffectEnd::Morale { target, positive: false, applied: true, effect: 80 }
                .retire(None)
                .finish(owner, false, sim_world)
        });
        assert_eq!(count(), 0);
        assert_eq!(owner.update(crate::World::take_outputs).unwrap(), [Output::DestroyEffect(EffectHandle(80))]);
    }

    #[test]
    fn sight_changes_the_complex_part_but_only_checks_caster_health_on_stop() {
        let mut world = crate::World::new();
        let (parent, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(parent).unwrap().complex.sight = 6.25;
        let mut caster = Box::new(Unit::new(false));
        caster.unit.complex_unit = Some(parent);
        caster.unit.hit_points = 0;
        let (part, handle) = world.units_mut().insert(caster, false);
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let sight = || owner.0.lock().unwrap().units().get(parent).unwrap().complex.sight;
        let change = |starting| {
            assert!(SightChange::prepare(&mut owner.0.lock().unwrap(), Some(handle), starting, 1.5).is_none());
        };
        change(true);
        assert_eq!(sight(), 7.75);
        owner.0.lock().unwrap().units_mut().get_mut(parent).unwrap().unit.hit_points = 1;
        change(false);
        assert_eq!(sight(), 7.75);
        {
            let mut world = owner.0.lock().unwrap();
            world.units_mut().get_mut(parent).unwrap().unit.hit_points = 0;
            world.units_mut().get_mut(part).unwrap().unit.hit_points = 1;
        }
        change(false);
        assert_eq!(sight(), 6.25);
    }

    #[test]
    fn sight_resume_resolves_the_part_again_before_restoring_visibility() {
        let sim_world = &mut crate::World::new();
        let owner = crate::world::game_hooks::TestOwner::default();
        let mut world = crate::World::new();
        let (caster, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let [(first, _), (second, _)] = [0, 1].map(|_| {
            let mut part = Box::new(Unit::new(true));
            part.complex.sight = 4.;
            world.units_mut().insert(part, false)
        });
        world.units_mut().get_mut(caster).unwrap().unit.complex_unit = Some(first);
        let change = SightChange { key: caster, starting: true, bonus: 2., applied: false };
        let mut pending = change.deliver(&owner, sim_world).unwrap();
        world.units_mut().get_mut(caster).unwrap().unit.complex_unit = Some(second);
        pending.apply_in(&mut world);
        assert!(pending.deliver(&owner, sim_world).is_none());
        assert_eq!(world.units().get(first).unwrap().complex.sight, 4.);
        assert_eq!(world.units().get(second).unwrap().complex.sight, 6.);
    }

    #[test]
    fn order_phases_only_replace_the_actionable_pass() {
        let update = Phase::Update { elapsed: 10. };
        assert_eq!(OrderPhase::select(Calamity::kCalamityConscription, Phase::Start), Some(OrderPhase::Conscript));
        assert_eq!(OrderPhase::select(Calamity::kCalamityConscription, update), None);
        assert_eq!(OrderPhase::select(Calamity::kCalamitySpecialAttack, Phase::Start), None);
        assert_eq!(OrderPhase::select(Calamity::kCalamitySpecialAttack, update), Some(OrderPhase::Attack));
        assert_eq!(OrderPhase::select(Calamity::kCalamitySpecialLocation, update), Some(OrderPhase::Location));
        assert_eq!(OrderPhase::select(Calamity::kCalamityFire, update), None);
    }

    #[test]
    fn special_orders_use_the_complex_caster_and_the_original_target_part() {
        let mut world = crate::World::new();
        let (parent, actor) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let mut part = Box::new(Unit::new(false));
        part.unit.complex_unit = Some(parent);
        part.rts.unit_id = 0xffff_fffe;
        part.unit.hit_points = 1;
        let (id, target) = world.units_mut().insert(part, false);
        let at = [4., -2., 1.25];
        let attack = OrderPhase::Attack.prepare(&world, [Some(target), Some(target)], at);
        assert_eq!(attack.observation(), Some(Observation::SpecialAttack(0xffff_fffe)));
        assert_eq!(
            attack.0,
            Order::Special { actor: Some(actor), order: Special::Attack { target: Some(target), id: 0xffff_fffe } }
        );
        world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
        world.units_mut().get_mut(parent).unwrap().unit.hit_points = 1;
        let expired = OrderPhase::Attack.prepare(&world, [Some(target), Some(target)], at);
        assert_eq!(expired.observation(), None);
        assert_eq!(expired.0, Order::Expired);
        let location = OrderPhase::Location.prepare(&world, [Some(target), None], at);
        assert_eq!(location.observation(), Some(Observation::SpecialLocation));
        assert_eq!(location.0, Order::Special { actor: Some(actor), order: Special::Location(at) });
    }

    #[test]
    fn conscription_resolves_the_players_spell_only_for_a_living_complex_target() {
        let mut world = crate::World::new();
        let tech = world.tech_mut();
        let global = tech.global_tree();
        tech.grow_epochs(global, 1);
        let tree = tech.create_player_tree();
        tech.grow_epochs(tree, 1);
        let epoch = tech.tree_fields(tree).epochs()[0];
        let node = tech.new_node(false);
        let data = tech.new_data();
        tech.fields_mut(node).tree = Some(tree);
        tech.fields_mut(node).data = Some(data);
        tech.data_mut(data).unwrap().fields.id = TechnologyId::new(1920);
        tech.data_mut(data).unwrap().fields.costs[3] = 15;
        tech.index_database_node(epoch, 0, node);
        let seat = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.objects.technologies = Some(tree);
        world.set_player(seat, player);
        let class_id = ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.unit_type = ClassId::new(91);
        world.unit_classes_mut().insert(class_id, class);
        let mut caster = Box::new(Unit::new(true));
        caster.rts.player = Some(seat);
        caster.unit.unit_class = Some(class_id);
        let (_, caster) = world.units_mut().insert(caster, false);
        let (id, target) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let mut part = Box::new(Unit::new(false));
        part.unit.complex_unit = Some(id);
        part.unit.hit_points = 0;
        let (_, part) = world.units_mut().insert(part, false);
        world.units_mut().get_mut(id).unwrap().unit.hit_points = 5;
        assert_eq!(
            Spell::resolve(&world, Some(caster), Some(part)),
            Some(Spell {
                target,
                player: world.player_key(seat).unwrap(),
                node: Some(node),
                unit_type: ClassId::new(91)
            })
        );
        let order = |w: &crate::World| OrderPhase::Conscript.prepare(w, [Some(caster), Some(part)], [0.; 3]).0;
        world.player_mut(seat).unwrap().saved.resource_caps[3] = 14;
        assert_eq!(order(&world), Order::Conscription(None));
        world.player_mut(seat).unwrap().saved.resource_caps[3] = 15;
        assert!(matches!(order(&world), Order::Conscription(Some(_))));
        assert_eq!(world.player(seat).unwrap().saved.resource_caps[3], 15);
        world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
        assert_eq!(Spell::resolve(&world, Some(caster), Some(part)), None);
        assert_eq!(Spell::resolve(&world, Some(caster), None), None);
    }
}
