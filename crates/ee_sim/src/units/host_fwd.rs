//! Calls from the unit, sight, doppelganger and ghost hosts into the simulation.
//! These operations cover area effects, activation, physics, world tables, civilization powers and combat.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
#![deny(unreachable_patterns, non_snake_case)]

use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::units::audio::{self, Playback};
use crate::units::cu_body::CuHost;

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
pub(crate) fn high_tech_tools(world: &crate::World, unit: u64) -> bool {
    let epoch = crate::world::UnitView::from_world_handle(world, unit)
        .and_then(|view| view.player_in(world)?.player().objects.mTechnologies)
        .map_or(0, |tree| world.tech().tree_fields(tree).mCurrentEpoch);
    world.data.rules.epoch(epoch).is_some_and(|media| media.high_tech_tools)
}

/// `EEPlayer::SetUnitClassMedia` / `UnloadUnitClassMedia` / `LoadUnitClassButtons` / `UnloadUnitClassButtons`:
/// looks up `player->mUnitClassUpgrades[unit_type]` (if in bounds) and calls `EEUnitClassUpgrade::Media`.
pub fn player_class_media(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    unit_type: i32,
    media_op: crate::units::upgrade_media::Request,
    sim_world: &mut crate::World,
) {
    crate::units::upgrade_media::UpgradeRequest::slot(player, unit_type as u32 as usize, media_op)
        .submit(owner, sim_world);
}

use crate::units::upgrade_media::game::unit_class_media;

pub(crate) fn class_of_kind_in(
    world: &crate::World,
    class: Option<UnitClassHandle>,
    mask: u64,
) -> Option<UnitClassHandle> {
    let cat = class_fields_in(world, class)?.mCategory as usize;
    if cat < crate::units::kinds::EE_UNIT_CLASS_KINDS.len() && crate::units::kinds::EE_UNIT_CLASS_KINDS[cat] & mask != 0
    {
        class
    } else {
        None
    }
}

/// `EEComplexUnit::mPhysicalModel.GetLocation()` as a 4x4 matrix.
pub(crate) fn unit_transform(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    sim_world: &crate::World,
) -> [[f32; 4]; 4] {
    with_unit_in(owner, unit, |u| u.physical_model.location.m, sim_world).unwrap_or([[0.0; 4]; 4])
}

/// `unit->mPhysicalModel.GetFrame()` / `SetFrame(frame)`.
pub(crate) fn unit_frame(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, sim_world: &crate::World) -> u32 {
    with_unit_in(owner, unit, |u| u.physical_model.frame, sim_world).unwrap_or(0)
}
/// The model and its current animation are consumed together by sound and tag queries.
pub(crate) struct UnitModel {
    pub graphics: std::sync::Arc<crate::geom::graphic_store::GraphicLibrary>,
    pub handle: u64,
    pub animation: usize,
    pub weapon_tag: usize,
    pub frame: u32,
}

impl UnitModel {
    pub(crate) fn box_top(&self, animation: usize, frame: u32) -> [f32; 3] {
        self.graphics.lookup(self.handle as usize).map_or([0.; 3], |row| row.box_top(animation, frame))
    }

    pub(crate) fn linked(world: &crate::World, record: Option<&crate::world::Unit>) -> Self {
        let model = record.map_or(0, |u| {
            let class = u.unit.mUnitClass.and_then(|id| world.class(id));
            crate::units::uu_body::linked_graphic(world, u, class).raw() as u64
        });
        UnitModel::from_record(world, record, model)
    }

    pub(super) fn from_record(world: &crate::World, record: Option<&crate::world::Unit>, handle: u64) -> Self {
        Self {
            graphics: world.shared.graphics.clone(),
            handle,
            animation: record.map_or(0, |u| u.complex.mAnimation as usize),
            weapon_tag: record.map_or(0, |u| u.complex.mWeaponTagPoint as usize),
            frame: record.map_or(0, |u| u.physical_model.frame),
        }
    }
}

/// `RTSDummyHead(link) != NULL`: whether `link` is `&gWorld.mUnits`.
pub(crate) fn is_dummy_head(link: u64) -> bool {
    link == crate::units::placement::HEAD as u64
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
            let technology = super::rec::ClassRef::Handle(class).resolve(world).map_or(0, |c| c.fields.mTechnology);
            let node = world
                .player_by_handle(player)
                .and_then(|p| p.objects.mTechnologies)
                .and_then(|tree| world.tech().tree_get(tree, technology))
                .map_or(0, crate::ids::TechNodeId::to_raw);
            if let Some(player) = Some(player) {
                crate::cp::player_game::pay_in(world, player, node, 0x20, 1.);
            }
        },
        sim_world,
    );
}

pub(crate) fn unit_request(
    unit: u64,
    graphic_effect: u64,
    keeps_unit: bool,
) -> crate::world::effects::EffectRequest<'static> {
    use crate::world::effects::{EffectPlace, EffectRequest};
    EffectRequest { graphic_effect, place: EffectPlace::Unit { unit, keeps_unit, tag_point: 0, goal_index: 0 } }
}

pub(crate) fn emit_unit_effect(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    effect: u64,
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
    unit: u64,
    mut index: usize,
) -> Option<(usize, crate::app::minimap::live::UnitDot)> {
    use crate::units::rec;
    loop {
        let (record, class) = rec::unit_and_class_in(world, unit)?;
        let effects = record.complex.mAffectingAreaEffects.items();
        index = effects
            .iter()
            .enumerate()
            .skip(index)
            .find(|(_, effect)| crate::tech::area_effect::affects_cloak(&world.area_effects.fields(**effect)))?
            .0
            + 1;

        // Camouflage can outlast a cloak aura.
        let player = super::player_units::Roster::OwnerOf(unit);
        if super::player_civ::has_power_in(world, player, POWER_CAMOUFLAGE)
            && world.tech().civ.power(POWER_CAMOUFLAGE).is_some_and(|power| {
                let cx = &record.complex;
                crate::tech::area_effect::camouflage_active(
                    crate::units::script::command_kind(world, cx.mCommand) == 5000,
                    cx.mCamouflageTimer,
                    cx.mU32C > 0,
                ) && crate::app::unit_sets::contains_in(
                    world,
                    power.mUnitSet as u32 as usize,
                    class.map_or(0, |c| c.fields.mUnitType),
                )
            })
        {
            continue;
        }
        let show = crate::units::uu_reads::cloaked_from_viewer(world, record);
        let cloakable = class.is_some_and(|c| c.fields.mIsCloakable);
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
    Scaled(u64),
    Animation,
    Part(u64, usize),
    Foundation,
}

enum ModelAsset {
    Direct(u64),
    Part(u64, usize),
    Main(u64),
}

pub(super) struct ModelTarget {
    id: crate::ids::UnitId,
    handle: u64,
    current: Option<crate::geom::model_handle::ModelHandle>,
    asset: ModelAsset,
    graphics: std::sync::Arc<crate::geom::graphic_store::GraphicLibrary>,
    models: crate::geom::model_library::ModelReader,
}

impl super::cu_records::RecordQuery for ModelSource {
    type Value = Option<ModelTarget>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let (id, handle) = if matches!(self, Self::Farm) {
            let complex = world.units().get_by_handle(unit)?.unit.mComplexUnit?;
            (complex, world.units().key_of(complex))
        } else {
            (world.units().id_of_handle(unit)?, unit)
        };
        let u = world.units().get(id)?;
        let class = || world.class(u.unit.mUnitClass?);
        let asset = match self {
            Self::Farm => ModelAsset::Direct(0),
            Self::Scaled(raw) => ModelAsset::Direct(raw),
            Self::Animation => ModelAsset::Part(
                super::uu_body::linked_graphic(world, u, class()).raw() as u64,
                u.complex.mAnimation as usize,
            ),
            Self::Part(graphic, part) => ModelAsset::Part(graphic, part),
            Self::Foundation => {
                ModelAsset::Main(super::uu_body::foundation_graphic(world, u.rts.mPlayer, class()).raw() as u64)
            }
        };
        Some(ModelTarget {
            id,
            handle: UnitHandle::opt_u64(handle),
            current: u.physical_model.model,
            asset,
            graphics: world.shared.graphics.clone(),
            models: world.shared.models.clone(),
        })
    }
}
impl ModelSource {
    pub(super) fn load_media(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        foundation: bool,
        sim_world: &mut crate::World,
    ) {
        let source = if foundation { Self::Foundation } else { Self::Animation };
        source.place(owner, unit, ModelChange::Placement, sim_world);
    }

    fn place(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        change: ModelChange,
        sim_world: &mut crate::World,
    ) {
        use super::cu_records::RecordQuery;
        if let Some(target) = self.live_in(owner, UnitHandle::from_u64(unit), sim_world) {
            target.install(owner, change, sim_world);
        }
    }
}
/// The graphics catalog and collision model are resolved before publication.
/// Recheck the handle after those operations release the previous model.
struct ModelInstall {
    id: crate::ids::UnitId,
    placement: super::cu_small::ModelPlacement,
    change: ModelChange,
    parts: Option<super::cu_life::GraphicComponents>,
}

impl RecordUpdate for ModelInstall {
    type Output = ();

    fn apply(self, world: &mut crate::World, handle: u64) {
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
        // Resolve those after collision cleanup, outside the unit arena.
        let animated = match (&self.asset, &change) {
            (ModelAsset::Part(graphic, _), ModelChange::Placement) => Some((self.graphics.clone(), *graphic)),
            _ => None,
        };
        let (id, placement) = self.replace();
        let parts = animated.map(|(library, graphic)| library.components(graphic));
        ModelInstall { id, placement, change, parts }.commit_in(owner, handle, sim_world);
    }

    /// Resolve graphics and release the previous model outside the arena.
    /// The next edit rechecks the generation before publishing placement.
    pub(super) fn replace(self) -> (crate::ids::UnitId, super::cu_small::ModelPlacement) {
        let Self { id, current, asset, graphics, models, .. } = self;
        let model = match asset {
            ModelAsset::Main(graphic) => graphics.main(graphic),
            ModelAsset::Part(graphic, part) => graphics.model(graphic, part),
            ModelAsset::Direct(raw) => crate::geom::model_handle::ModelHandle::from_raw(raw),
        };
        (id, super::cu_small::ModelPlacement::replace(&models, current, model))
    }
}
/// Read the complex owner and its old model together. Releasing that model
/// can reenter gameplay, so publish scale and geometry only to the original generation.
pub fn place_farm(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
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
    Origin(i32, [f32; 2]),
    Finish(crate::units::uh_body::Creation),
}

pub(super) fn placement_upgrade(world: &crate::World, player: i64, phase: Placement) -> PlacementUpgrade {
    use crate::units::uh_body::Creation;
    let view = crate::world::WorldView::from_world(world);
    let local = matches!(phase, Placement::Finish(_))
        && player == i64::from(view.as_ref().and_then(|w| w.current_player()).map_or(0, |p| p.rts().get().mPlayerID));
    let (unit_type, center) = match phase {
        Placement::Origin(kind, center) => (kind, Some(center)),
        Placement::Finish(Creation::Unit { kind, .. }) => (kind, None),
        Placement::Finish(Creation::Building(unit)) => {
            let creation_sound = if local {
                crate::units::rec::unit_in(world, unit)
                    .and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)))
                    .map_or(0, |u| u.links.mCreationSound.raw() as u64)
            } else {
                0
            };
            return PlacementUpgrade { origin: None, creation_sound: Some(audio::Cue::new(world, creation_sound)) };
        }
    };
    let player = super::rec::order_player(world, player as usize);
    let class = world.unit_classes().at(unit_type as usize);
    let slot = class.map_or(0, |k| k.fields.mUnitType as usize);
    let upgrade = player
        .as_ref()
        .and_then(|p| world.player_by_handle(p.handle()))
        .and_then(|p| p.objects.upgrades.get(slot))
        .and_then(|&id| world.upgrade(id));
    let origin = center.and_then(|point| {
        let map = super::rec::order_map(world)?;
        let scale = class.and(upgrade).map_or(0., |u| u.fields.mScale);
        crate::units::hack::building_origin(point, scale, |x, y| map.tile(x, y).is_some())
    });
    let creation_sound = player.map(|_| upgrade.filter(|_| local).map_or(0, |u| u.links.mCreationSound.raw() as u64));
    PlacementUpgrade { origin, creation_sound: creation_sound.map(|id| audio::Cue::new(world, id)) }
}

impl RecordUpdate<i64> for crate::units::uh_body::Creation {
    type Output = ();

    fn apply(self, world: &mut crate::World, player: i64) {
        if let Self::Unit { handle, .. } = self {
            crate::units::uc_body::ready_placed_unit(world, handle);
        }
        let cue = placement_upgrade(world, player, Placement::Finish(self)).creation_sound.expect("live player");
        if cue.handle != 0 {
            cue.queue(world, Playback::DefaultVolume);
        }
    }
}

impl crate::units::uh_body::PlacementServices for crate::units::uh_body::game::UhGame<'_> {
    fn finish_placement(&mut self, source: crate::units::uh_body::Creation, player: i64, sim_world: &mut crate::World) {
        source.commit_in(self.0, player, sim_world);
    }
}

/// Gather goals count only on the pursuer walk, which also excludes launchers.
pub(crate) fn pursuing_in(world: &crate::World, candidate: u64, target: u64, include_gather: bool) -> bool {
    let query = super::unit_queries::UnitQueries { unit: candidate, class: None }.resolve(world);
    let Some(unit) = query.unit() else { return false };
    if include_gather && unit.complex.mLauncherClass.is_some() {
        return false;
    }
    let goal = query.current_goal();
    if goal.is_kind(K::kGoalAttackUnit) {
        let attacked = match goal.record.map(|g| &g.state) {
            Some(crate::world::GoalKind::AttackUnit(attack)) => UnitHandle::opt_u64(attack.target),
            _ => 0,
        };
        return super::rec::UnitKey::ComplexOf(attacked).resolve(query.world).map_or(0, |(_, u)| u.as_handle())
            == target;
    }
    include_gather && goal.is_kind(K::kGoalGather) && goal.gather_resource() == UnitHandle::from_u64(target)
}

impl crate::units::cu_body::UnitActions for crate::units::cu_body::game::Game<'_> {
    fn set_scaled_model(&mut self, unit: Option<UnitHandle>, model: u64, sim_world: &mut crate::World) {
        ModelSource::Scaled(model).place(self.world_owner(), UnitHandle::opt_u64(unit), ModelChange::Scaled, sim_world);
    }
    fn try_create_remains(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let owner = crate::units::cu_body::CuHost::world_owner(self);
        super::uc_create::RemainsSource::Dying(UnitHandle::opt_u64(unit)).spawn(owner, sim_world);
    }
    fn append_goal_copy(
        &mut self,
        unit: Option<UnitHandle>,
        entry: crate::units::goals::QueueEntry,
        sim_world: &mut crate::World,
    ) {
        crate::units::goals::append_copy(
            crate::units::cu_body::CuHost::world_owner(self),
            UnitHandle::opt_u64(unit),
            entry,
            sim_world,
        );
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
    fn unload_buttons(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        unit_class_media(
            crate::units::cu_body::CuHost::world_owner(self),
            UnitHandle::opt_u64(unit),
            crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS,
            sim_world,
        );
    }
    fn load_buttons(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        unit_class_media(
            crate::units::cu_body::CuHost::world_owner(self),
            UnitHandle::opt_u64(unit),
            crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
            sim_world,
        );
    }
    fn set_animation_model(&mut self, unit: Option<UnitHandle>, frame: u32, sim_world: &mut crate::World) {
        ModelSource::Animation.place(
            self.world_owner(),
            UnitHandle::opt_u64(unit),
            ModelChange::Frame(frame),
            sim_world,
        );
    }
    fn model_sound1(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> u64 {
        graphic.graphics.part(graphic.handle, part as usize, crate::geom::graphic::Tags::Count).sounds[0] as u64
    }
    fn model_sound2(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> u64 {
        graphic.graphics.part(graphic.handle, part as usize, crate::geom::graphic::Tags::Count).sounds[1] as u64
    }
    fn goal_queue_clear(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        crate::units::goals::clear_queue_in(
            crate::units::cu_body::CuHost::world_owner(self),
            UnitHandle::opt_u64(unit),
            index,
            sim_world,
        );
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
