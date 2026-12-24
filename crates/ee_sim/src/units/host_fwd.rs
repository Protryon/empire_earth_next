//! Calls from the unit, sight, doppelganger and ghost hosts into the simulation.
//! These operations cover area effects, activation, physics, world tables, civilization powers and combat.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
#![deny(unreachable_patterns, non_snake_case)]

use crate::ids::{ClassId, GoalId, GraphicObjectHandle, PlayerId, UnitClassHandle, UnitHandle};
use crate::units::audio::{self, Playback};
use crate::units::cu_body::CuHost;
use ee_data::known;

use super::cu_small::ModelChange;
use super::dop_records::RecordUpdate;
use super::step::UnitStep;
use crate::units::rec::with_unit_in;

/// Copies the [`crate::world::unit_class_fields::EeUnitsUnitClassFields`] of `class` in `world`, if present.
pub(crate) fn class_fields_in(
    world: &crate::World,
    class: Option<UnitClassHandle>,
) -> Option<crate::world::unit_class_fields::EeUnitsUnitClassFields> {
    crate::units::rec::ClassRef::Handle(class).resolve(world).map(|c| c.fields)
}

/// Resolve the tool style against the same session as the unit's technology tree.
pub(crate) fn high_tech_tools(world: &crate::World, unit: UnitHandle) -> bool {
    let epoch = crate::world::UnitView::from_world_handle(world, unit)
        .and_then(|view| view.player_in(world)?.player().objects.technologies)
        .map_or(0, |tree| world.tech().tree_fields(tree).current_epoch);
    world.data.rules.epoch(epoch).is_some_and(|media| media.high_tech_tools)
}

pub(crate) fn class_of_kind_in(
    world: &crate::World,
    class: Option<UnitClassHandle>,
    kinds: crate::units::kinds::ClassKinds,
) -> Option<UnitClassHandle> {
    let category = class_fields_in(world, class)?.category;
    class.filter(|_| crate::units::kinds::class_kinds_of(category).is(kinds))
}

/// `EEComplexUnit::mPhysicalModel.GetLocation()` as a 4x4 matrix.
pub(crate) fn unit_transform(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &crate::World,
) -> [[f32; 4]; 4] {
    with_unit_in(owner, unit, |u| u.physical_model.location.m, sim_world).unwrap_or([[0.0; 4]; 4])
}

/// `unit->mPhysicalModel.GetFrame()` / `SetFrame(frame)`.
pub(crate) fn unit_frame(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &crate::World,
) -> u32 {
    with_unit_in(owner, unit, |u| u.physical_model.frame, sim_world).unwrap_or(0)
}
/// The model and its current animation are consumed together by sound and tag queries.
pub(crate) struct UnitModel {
    pub graphics: std::sync::Arc<crate::geom::graphic_store::GraphicTable>,
    pub handle: Option<GraphicObjectHandle>,
    pub animation: usize,
    pub weapon_tag: usize,
    pub frame: u32,
}

impl UnitModel {
    pub(crate) fn box_top(&self, animation: usize, frame: u32) -> [f32; 3] {
        self.graphics.lookup(self.handle).map_or([0.; 3], |row| row.box_top(animation, frame))
    }

    pub(crate) fn linked(world: &crate::World, record: Option<&crate::world::Unit>) -> Self {
        let model = record.and_then(|u| {
            let class = u.unit.unit_class.and_then(|id| world.class(id));
            crate::units::uu_body::linked_graphic(world, u, class)
        });
        UnitModel::from_record(world, record, model)
    }

    pub(super) fn from_record(
        world: &crate::World,
        record: Option<&crate::world::Unit>,
        handle: Option<GraphicObjectHandle>,
    ) -> Self {
        Self {
            graphics: world.graphics().clone(),
            handle,
            animation: record.map_or(0, |u| u.complex.animation as usize),
            weapon_tag: record.map_or(0, |u| u.complex.weapon_tag_point as usize),
            frame: record.map_or(0, |u| u.physical_model.frame),
        }
    }
}

/// Resolve and pay for the placed class after creation callbacks. The
/// lookup and debit must both use the player's current technology tree.
pub(super) fn pay_class(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: crate::ids::PlayerHandle,
    class: Option<UnitClassHandle>,
    sim_world: &mut crate::World,
) {
    super::player::PlayerEdit::run(
        owner,
        player,
        |edit| {
            let world = &mut *edit.world;
            let technology = super::rec::ClassRef::Handle(class).resolve(world).and_then(|c| c.fields.technology);
            let node = world
                .player_by_handle(player)
                .and_then(|p| p.objects.technologies)
                .and_then(|tree| world.tech().tree_get(tree, technology?));
            if let Some(player) = Some(player) {
                crate::cp::player_game::pay_in(world, player, node, known::unit::CITIZEN.raw().into(), 1.);
            }
        },
        sim_world,
    );
}

pub(crate) fn unit_request(
    unit: Option<UnitHandle>,
    graphic_effect: Option<crate::world::graphic_effects::GraphicEffectId>,
    keeps_unit: bool,
) -> crate::world::effects::EffectRequest<'static> {
    use crate::world::effects::{EffectPlace, EffectRequest};
    EffectRequest { graphic_effect, place: EffectPlace::Unit { unit, keeps_unit, tag_point: 0, goal_index: 0 } }
}

pub(crate) fn emit_unit_effect(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    effect: Option<crate::world::graphic_effects::GraphicEffectId>,
    keeps_unit: bool,
    sim_world: &mut crate::World,
) {
    crate::world::outputs::MediaRequest::effect(unit_request(unit, effect, keeps_unit)).submit(owner, sim_world);
}

pub(super) use super::uu_cases::linked_tail_in;

const POWER_CAMOUFLAGE: i32 = crate::tech_consts::EECivPowerID::kCivPowerCamouflage as i32;

/// Scan until the next minimap callback. The unit can change during that
/// callback, so only carry the next effect index across the boundary.
pub(crate) fn restore_cloaks(
    world: &mut crate::World,
    unit: UnitHandle,
    mut index: usize,
) -> Option<(usize, crate::app::minimap::live::UnitDot)> {
    use crate::units::rec;
    loop {
        let (record, class) = rec::unit_and_class_in(world, unit)?;
        let effects = record.complex.affecting_area_effects.items();
        index = effects
            .iter()
            .enumerate()
            .skip(index)
            .find(|(_, effect)| crate::tech::area_effect::affects_cloak(&world.area_effects.fields(**effect)))?
            .0
            + 1;

        // Camouflage can outlast a cloak aura.
        let player = super::player_units::Roster::OwnerOf(Some(unit));
        if super::player_civ::has_power_in(world, player, POWER_CAMOUFLAGE)
            && world.tech().civ.power(POWER_CAMOUFLAGE).is_some_and(|power| {
                let cx = &record.complex;
                crate::tech::area_effect::camouflage_active(
                    crate::units::script::command_kind(world, cx.command)
                        == crate::unit_ids::EEUnitActionID::kActionIdle,
                    cx.camouflage_timer,
                    cx.u32c > 0,
                ) && crate::app::unit_sets::contains_in(
                    world,
                    power.unit_set as u32 as usize,
                    class.map(|c| c.fields.unit_type).unwrap_or_default(),
                )
            })
        {
            continue;
        }
        let show = crate::units::uu_reads::cloaked_from_viewer(world, record);
        let cloakable = class.is_some_and(|c| c.fields.is_cloakable);
        crate::units::player_rest::CloakChange::Cloakable(cloakable).apply_in(world.units_mut(), unit);
        if show {
            let record = world.units().get_by_handle(unit)?;
            if let Some(dot) = crate::app::minimap::live::UnitDot::read(world, record) {
                return Some((index, dot));
            }
        }
    }
}

use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::goal_calls;

/// Plan each model change from a single snapshot. Resolving a graphic against
/// the shared graphics catalog and releasing the old model happen afterwards.
#[derive(Clone, Copy)]
pub(super) enum ModelSource {
    Farm,
    Scaled(Option<crate::geom::catalog::ModelId>),
    Animation,
    Part(Option<GraphicObjectHandle>, usize),
    Foundation,
}

enum ModelAsset {
    Direct(Option<crate::geom::catalog::ModelId>),
    Part(Option<GraphicObjectHandle>, usize),
    Main(Option<GraphicObjectHandle>),
}

pub(super) struct ModelTarget {
    id: crate::ids::UnitId,
    handle: UnitHandle,
    asset: ModelAsset,
    graphics: std::sync::Arc<crate::geom::graphic_store::GraphicTable>,
}

impl super::cu_records::RecordQuery for ModelSource {
    type Value = Option<ModelTarget>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let (id, handle) = if matches!(self, Self::Farm) {
            let complex = world.units().get_by_handle(unit)?.unit.complex_unit?;
            (complex, world.units().key_of(complex)?)
        } else {
            let unit = unit?;
            (world.units().id_of_handle(unit)?, unit)
        };
        let u = world.units().get(id)?;
        let class = || world.class(u.unit.unit_class?);
        let asset = match self {
            Self::Farm => ModelAsset::Direct(None),
            Self::Scaled(model) => ModelAsset::Direct(model),
            Self::Animation => {
                ModelAsset::Part(super::uu_body::linked_graphic(world, u, class()), u.complex.animation as usize)
            }
            Self::Part(graphic, part) => ModelAsset::Part(graphic, part),
            Self::Foundation => ModelAsset::Main(super::uu_body::foundation_graphic(world, u.rts.player, class())),
        };
        Some(ModelTarget { id, handle, asset, graphics: world.graphics().clone() })
    }
}
impl ModelSource {
    pub(super) fn install(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        foundation: bool,
        sim_world: &mut crate::World,
    ) {
        let source = if foundation { Self::Foundation } else { Self::Animation };
        source.place(owner, unit, ModelChange::Placement, sim_world);
    }

    fn place(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        change: ModelChange,
        sim_world: &mut crate::World,
    ) {
        use super::cu_records::RecordQuery;
        if let Some(target) = self.live_in(owner, Some(unit), sim_world) {
            target.install(owner, change, sim_world);
        }
    }
}
/// The model is resolved before the unit is edited.
struct ModelInstall {
    id: crate::ids::UnitId,
    placement: super::cu_small::ModelPlacement,
    change: ModelChange,
    parts: Option<super::cu_life::GraphicComponents>,
}

impl RecordUpdate for ModelInstall {
    type Output = ();

    fn apply(self, world: &mut crate::World, handle: UnitHandle) {
        let mut step = UnitStep::for_tick(world, handle);
        self.change.install(&mut step, self.id, self.placement);
        if let Some(parts) = self.parts {
            if let Some(unit) = step.key.and_then(|key| step.world.units_mut().get_mut(key)) {
                super::cu_life::LifeUpdate::LoadParts(parts).apply(&mut unit.complex);
            }
        }
    }
}

impl ModelTarget {
    fn install(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        change: ModelChange,
        sim_world: &mut crate::World,
    ) {
        let handle = self.handle;
        // A full animated model load also initializes the moving parts.
        let animated = match (&self.asset, &change) {
            (ModelAsset::Part(graphic, _), ModelChange::Placement) => Some((self.graphics.clone(), *graphic)),
            _ => None,
        };
        let (id, placement) = self.replace();
        let parts = animated.map(|(library, graphic)| library.components(graphic));
        ModelInstall { id, placement, change, parts }.commit_in(owner, handle, sim_world);
    }

    /// The next edit rechecks the generation before publishing placement.
    pub(super) fn replace(self) -> (crate::ids::UnitId, super::cu_small::ModelPlacement) {
        let Self { id, asset, graphics, .. } = self;
        let model = match asset {
            ModelAsset::Main(graphic) => graphics.main(graphic),
            ModelAsset::Part(graphic, part) => graphics.model(graphic, part),
            ModelAsset::Direct(model) => model,
        };
        (id, super::cu_small::ModelPlacement { model })
    }
}
/// Read the complex owner and publish scale and geometry only to that generation.
pub fn place_farm(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    built: Option<crate::world::unit::BuiltModel>,
    sim_world: &mut crate::World,
) {
    ModelSource::Farm.place(owner, unit, ModelChange::Farm(built), sim_world);
}

/// Placement reads the player's upgrade for the class's actual unit type.
/// Missing classes fall back to sound slot zero but never supply a scale.
pub(super) struct PlacementUpgrade {
    pub(super) origin: Option<[i64; 2]>,
    creation_sound: Option<audio::Cue>,
}

pub(super) enum Placement {
    Origin(ClassId, [f32; 2]),
    Finish(crate::units::uh_body::Creation),
}

pub(super) fn placement_upgrade(world: &crate::World, player: PlayerId, phase: Placement) -> PlacementUpgrade {
    use crate::units::uh_body::Creation;
    let view = crate::world::WorldView::from_world(world);
    let local = matches!(phase, Placement::Finish(_))
        && player == view.as_ref().and_then(|w| w.current_player_id()).unwrap_or(PlayerId::GAIA);
    let (unit_type, center) = match phase {
        Placement::Origin(kind, center) => (kind, Some(center)),
        Placement::Finish(Creation::Unit { kind, .. }) => (kind, None),
        Placement::Finish(Creation::Building(unit)) => {
            let sound = crate::units::rec::unit_in(world, unit)
                .filter(|_| local)
                .and_then(|u| world.upgrade(u.unit.stats)?.links.creation_sound);
            return PlacementUpgrade { origin: None, creation_sound: sound.map(|sound| audio::Cue::new(world, sound)) };
        }
    };
    let player = super::rec::order_player(world, player.index());
    let class = world.unit_classes().at(unit_type.index());
    let slot = class.map_or(0, |k| k.fields.unit_type.index());
    let upgrade = player
        .as_ref()
        .and_then(|p| world.player_by_handle(p.key()))
        .and_then(|p| p.objects.upgrades.get(slot))
        .and_then(|&id| world.upgrade(id));
    let origin = center.and_then(|point| {
        let map = super::rec::order_map(world)?;
        let scale = class.and(upgrade).map_or(0., |u| u.fields.scale);
        crate::units::hack::building_origin(point, scale, |x, y| map.tile(x, y).is_some())
    });
    let creation_sound = player.and(upgrade.filter(|_| local)).and_then(|u| u.links.creation_sound);
    PlacementUpgrade { origin, creation_sound: creation_sound.map(|sound| audio::Cue::new(world, sound)) }
}

impl RecordUpdate<PlayerId> for crate::units::uh_body::Creation {
    type Output = ();

    fn apply(self, world: &mut crate::World, player: PlayerId) {
        if let Self::Unit { unit, .. } = self {
            crate::units::uc_body::ready_placed_unit(world, unit);
        }
        if let Some(cue) = placement_upgrade(world, player, Placement::Finish(self)).creation_sound {
            cue.queue(world, Playback::DefaultVolume);
        }
    }
}

impl crate::units::uh_body::PlacementServices for crate::units::uh_body::game::UhGame<'_> {
    fn finish_placement(
        &mut self,
        source: crate::units::uh_body::Creation,
        player: PlayerId,
        sim_world: &mut crate::World,
    ) {
        source.commit_in(self.0, player, sim_world);
    }
}

/// Gather goals count only on the pursuer walk, which also excludes launchers.
pub(crate) fn pursuing_in(
    world: &crate::World,
    candidate: UnitHandle,
    target: UnitHandle,
    include_gather: bool,
) -> bool {
    let query = super::unit_queries::UnitQueries { unit: candidate, class: None }.resolve(world);
    let Some(unit) = query.unit() else { return false };
    if include_gather && unit.complex.launcher_class.is_some() {
        return false;
    }
    let goal = query.current_goal();
    if goal.is_kind(K::kGoalAttackUnit) {
        let attacked = match goal.record.map(|g| &g.state) {
            Some(crate::world::GoalKind::AttackUnit(attack)) => attack.target,
            _ => None,
        };
        return super::rec::complex_of(query.world, attacked) == Some(target);
    }
    include_gather && goal.is_kind(K::kGoalGather) && goal.gather_resource() == Some(target)
}

impl crate::units::cu_body::UnitActions for crate::units::cu_body::game::Game<'_> {
    fn set_scaled_model(
        &mut self,
        unit: Option<UnitHandle>,
        model: Option<crate::geom::catalog::ModelId>,
        sim_world: &mut crate::World,
    ) {
        if let Some(unit) = unit {
            ModelSource::Scaled(model).place(self.world_owner(), unit, ModelChange::Scaled, sim_world);
        }
    }
    fn try_create_remains(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let owner = crate::units::cu_body::CuHost::world_owner(self);
        super::uc_create::RemainsSource::Dying(unit).spawn(owner, sim_world);
    }
    fn append_goal_copy(
        &mut self,
        unit: Option<UnitHandle>,
        entry: crate::units::goals::QueueEntry,
        sim_world: &mut crate::World,
    ) {
        crate::units::goals::append_copy(crate::units::cu_body::CuHost::world_owner(self), unit, entry, sim_world);
    }
    fn queue_goal(&mut self, unit: Option<UnitHandle>, entry: (Option<GoalId>, i64), sim_world: &mut crate::World) {
        let (goal, queue) = entry;
        crate::units::goals::unit_queue_goal_in(
            crate::units::cu_body::CuHost::world_owner(self),
            unit,
            crate::units::goals::QueueEntry { index: queue as u32 as usize, goal },
            sim_world,
        );
    }
    fn set_goal(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        options: (bool, i64),
        sim_world: &mut crate::World,
    ) {
        let (keep, queue) = options;
        if let Ok(index) = usize::try_from(queue as i32) {
            crate::units::goals::unit_set_goal_in(
                crate::units::cu_body::CuHost::world_owner(self),
                unit,
                crate::units::goals::QueueEntry { index, goal },
                keep,
                sim_world,
            );
        }
    }
    fn flee_goal(&mut self, unit: Option<UnitHandle>, point: &mut [f32; 4], sim_world: &mut crate::World) {
        let goal = goal_calls::goal_new_location_in(
            crate::units::cu_body::CuHost::world_owner(self),
            true,
            crate::units::location::EeUnitsLocationGoal {
                location: [point[0], point[1], 0.],
                forced_move: true,
                ..Default::default()
            },
            sim_world,
        );
        crate::units::goals::unit_set_goal_in(
            crate::units::cu_body::CuHost::world_owner(self),
            unit,
            crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
            false,
            sim_world,
        );
    }
    fn set_animation_model(&mut self, unit: Option<UnitHandle>, frame: u32, sim_world: &mut crate::World) {
        if let Some(id) = sim_world.units().id_of_handle(unit) {
            super::cu_small::place_animation_frame(sim_world, id, frame);
        }
    }
    fn model_sound1(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> Option<crate::ids::SoundObjectHandle> {
        graphic.graphics.part(graphic.handle, part as usize, crate::geom::graphic::Tags::Count).sounds[0]
    }
    fn model_sound2(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> Option<crate::ids::SoundObjectHandle> {
        graphic.graphics.part(graphic.handle, part as usize, crate::geom::graphic::Tags::Count).sounds[1]
    }
    fn goal_queue_clear(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        crate::units::goals::clear_queue_in(crate::units::cu_body::CuHost::world_owner(self), unit, index, sim_world);
    }
    fn goal_clone(
        &mut self,
        _unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        crate::units::goal_obj::clone_unit_order_in(crate::units::cu_body::CuHost::world_owner(self), goal, sim_world)
    }
    fn graphic_num_parts(
        &mut self,
        _unit: Option<UnitHandle>,
        other: &super::cu_body::AnimationModel,
        _sim_world: &mut crate::World,
    ) -> usize {
        other.graphics.turret_count(other.handle)
    }
}
