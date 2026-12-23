//! Timed actions for a session with installed player slots and an explicit
//! manager. Reject unsupported data before selecting a player or drawing RNG.
use super::{daylight_hour, requested_attribute, trigger_changes};
#[cfg(not(test))]
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::{PlayerId, ScenarioElementId};
use crate::scenario::condition::PlayerChoice;
use crate::scenario::fields::EeScenarioEffectFields;
#[cfg(not(test))]
use crate::scenario::kinds::UnitAttribute;
#[cfg(not(test))]
use crate::scenario::kinds::{AiToggle, ComputerAction, ConditionKind, MediaKind, ObjectAction, Stance, TaskAction};
use crate::scenario::kinds::{EffectAction, GameAction, PlayerAction, PlayerValue};
use crate::scenario::lists::ScenarioElementKind::Effects;
use crate::scenario::player::{Plan, SetAttribute};
use crate::scenario::player_effects::change_trigger_in;
use crate::scenario::{round::PopulationRules, trigger_members::OfflineTrigger, world_views::ScenarioEdit};
use crate::units::game_over::OfflineVictory;
use crate::world::game_hooks::GameWorld;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectError {
    MissingSession,
    MissingManager,
    MissingEffect,
    MissingObject(u32),
    UnsupportedObject(u32),
    MissingTrigger(u32),
    UnsupportedAttribute(u32),
    Unsupported { kind: u32, action: u32 },
}

enum SeatAction {
    Result(bool),
    Attribute(SetAttribute, i32),
    Visibility(bool),
}

impl SeatAction {
    /// The actions done here on each chosen seat in turn. The others go to the live executor.
    fn read(e: &EeScenarioEffectFields, population: Option<PopulationRules>) -> Result<Self, EffectError> {
        Ok(match e.action() {
            Some(EffectAction::Player(PlayerAction::Victory)) => Self::Result(true),
            Some(EffectAction::Player(PlayerAction::Defeat)) => Self::Result(false),
            Some(EffectAction::Player(PlayerAction::SetAttribute)) => {
                let limit = match e.mPlayerAttribute {
                    8 => population.ok_or(EffectError::UnsupportedAttribute(8))?.player_limit,
                    0..=6 | 10..=61 => 0, // These plans never consult the population limit.
                    other => return Err(EffectError::UnsupportedAttribute(other)),
                };
                Self::Attribute(requested_attribute(e), limit)
            }
            Some(EffectAction::Player(PlayerAction::VisibilityOn)) => Self::Visibility(true),
            Some(EffectAction::Player(PlayerAction::VisibilityOff)) => Self::Visibility(false),
            _ => return Err(unsupported(e)),
        })
    }
}

fn unsupported(e: &EeScenarioEffectFields) -> EffectError {
    EffectError::Unsupported { kind: e.mType, action: e.action_code() }
}

/// Whether the live executor does an action, on state this one cannot reach.
#[cfg(not(test))]
fn needs_live(action: EffectAction, e: &EeScenarioEffectFields) -> bool {
    match action {
        EffectAction::Object(_) | EffectAction::Media(_) | EffectAction::Computer(_) => true,
        EffectAction::Player(action) => match action {
            PlayerAction::ScriptCamera
            | PlayerAction::ModifyTechTree
            | PlayerAction::AwardCivPoints
            | PlayerAction::FadeIn
            | PlayerAction::FadeOut
            | PlayerAction::MiniMapFlare => true,
            PlayerAction::Diplomacy => e.mDiplomacy <= 2,
            PlayerAction::Victory
            | PlayerAction::Defeat
            | PlayerAction::SetAttribute
            | PlayerAction::VisibilityOn
            | PlayerAction::VisibilityOff => false,
        },
        EffectAction::Game(action) => {
            matches!(action, GameAction::Calamity | GameAction::GraphicEffect | GameAction::AmbientWeather)
        }
        EffectAction::Trigger(_) => false,
    }
}

/// Return the requested draw only for an existing seat. Re-read its values
/// on resumption since an RNG observer can replace the player.
fn attribute(
    world: &mut crate::World,
    slot: PlayerId,
    request: SetAttribute,
    limit: i32,
    trigger: OfflineTrigger,
    source: ScenarioElementId,
) -> Option<SetAttribute> {
    let player = world.player(slot)?;
    match request.for_player(player, limit) {
        Plan::RandomResource => return Some(request),
        Plan::AllResources => {
            for index in PlayerValue::RESOURCES {
                if let Some(draw) =
                    attribute(world, slot, SetAttribute { attribute: index, ..request }, limit, trigger, source)
                {
                    return Some(draw);
                }
            }
        }
        Plan::Apply(change) => {
            let mut edit = ScenarioEdit::new(world, None);
            edit.offline = Some(trigger);
            edit.attribute(i32::from(slot.raw()), Some(source), change);
        }
        Plan::Skip => {}
    }
    None
}

/// Check every possible upgrade before picking a random owner or class.
/// A map selection uses each living member's actual owner and class. A
/// name edit on members instead changes the unit's own stats record.
#[cfg(not(test))]
fn installed_classes(
    world: &crate::World,
    object: &crate::scenario::elements::EESMObject,
    trigger: OfflineTrigger,
    geography: &mut crate::scenario::area::Geography<'_, '_>,
    e: &EeScenarioEffectFields,
    action: ObjectAction,
    sim_world: &crate::World,
) -> bool {
    use crate::scenario::{class_effects::installed_upgrade, object::ClassPick, world_views::ScenarioRecords};
    let records = ScenarioRecords::installed(world, trigger);
    let fields = &object.mFields;
    let rename = action == ObjectAction::ClassName;
    let selected = super::selects(fields);
    let rebuild = selected && !fields.mIsSelectOnMap && (fields.mIsDynamic || object.mUnits.items.is_empty());
    if selected || (rename && !object.mUnits.items.is_empty()) {
        let candidates;
        let (ids, nonempty) = if rebuild {
            let Some(rebuilt) = records.rebuild_candidates(e.mObject, geography, sim_world) else { return false };
            candidates = rebuilt;
            (candidates.members.as_slice(), candidates.guaranteed_nonempty)
        } else {
            (object.mUnits.items.as_slice(), !object.mUnits.items.is_empty())
        };
        for &id in ids {
            let saved = crate::scenario::unit_views::SavedUnit::resolve(world, id);
            let Some(unit) = world.units().get_by_handle(saved.handle).filter(|u| u.unit.mHitPoints > 0) else {
                continue;
            };
            if rename {
                if world.upgrade(unit.unit.mStats).is_none() {
                    return false;
                }
            } else {
                let Some(class) = unit.unit.mUnitClass.and_then(|c| world.class(c)) else { return false };
                let Some(player) = unit.rts.mPlayer.and_then(|id| world.player(id)) else { return false };
                let Some(recipient) =
                    PlayerId::from_index(player.rts.mPlayerID as usize).and_then(|slot| world.player(slot))
                else {
                    return false;
                };
                if !installed_upgrade(world, recipient, class.fields.mUnitType, e.mAttribute) {
                    return false;
                }
            }
        }
        if !rename || nonempty {
            return true;
        }
    }
    // The final predicates may reject every candidate. Validate the class
    // name fallback as well, without making its optional random draw.
    let classes = match records.class_pick(&records.current_lists(), e.mObject, sim_world) {
        ClassPick::Fixed(id) if id >= 0 => vec![id],
        ClassPick::Fixed(_) => return false,
        ClassPick::Draw(ids) => ids,
    };
    PlayerChoice::installed_players(world, (fields.mOwner as i32).into()).all(|player| {
        classes.iter().all(|&ty| {
            if rename {
                let Some(class) = u16::try_from(ty).ok().and_then(|id| world.class(crate::ids::ClassId::new(id)))
                else {
                    return false;
                };
                player
                    .objects
                    .upgrades
                    .get(class.fields.mUnitType as usize)
                    .is_some_and(|&h| world.upgrade(h).is_some())
            } else {
                installed_upgrade(world, player, ty as u32, e.mAttribute)
            }
        })
    })
}

/// Validate the complete selection before the first edit or random draw.
/// Explicit unit attributes bypass object evaluation, exactly as in the
/// live effect executor. Queued class changes carry their own type and seat.
#[cfg(not(test))]
fn check_object(
    world: &crate::World,
    trigger: OfflineTrigger,
    e: &EeScenarioEffectFields,
    action: ObjectAction,
    inputs: crate::scenario::round::OfflineInputs<'_>,
    sim_world: &crate::World,
) -> Result<(), EffectError> {
    use crate::scenario::{area::Geography, store::ScenarioLists, trigger_members::supported_object};
    let unsupported = unsupported(e);
    let (task, stance) = (e.task(), e.stance());
    let changed = UnitAttribute::from_number(e.mAttribute);
    match action {
        ObjectAction::Create
        | ObjectAction::Freeze
        | ObjectAction::Unfreeze
        | ObjectAction::Kill
        | ObjectAction::Remove
        | ObjectAction::Owner
        | ObjectAction::ClassName
        | ObjectAction::Face => {}
        ObjectAction::TaskObject => {
            use crate::tech::calamity_class::{target_kind, ClassKey, TargetKind};
            // A location spell aimed at an object still prepares the group.
            // object_order then skips the cast. Unit casts require the caster's tech nodes.
            match task {
                TaskAction::Normal | TaskAction::Patrol | TaskAction::AttackMove | TaskAction::Load => {}
                TaskAction::Calamity(index) => {
                    let class = world.calamity_classes.class(ClassKey::Index(index)).ok_or(unsupported)?;
                    if class.handle.is_none() || class.kind.map(target_kind) != Some(TargetKind::Location) {
                        return Err(unsupported);
                    }
                }
                TaskAction::Unload | TaskAction::Garrison | TaskAction::NoCalamity => return Err(unsupported),
            }
        }
        ObjectAction::TaskArea => {
            if !matches!(task, TaskAction::Normal | TaskAction::Patrol | TaskAction::AttackMove | TaskAction::Unload) {
                return Err(unsupported);
            }
        }
        ObjectAction::Stance => {
            let known = match stance {
                Some(Stance::Behavior(index)) => {
                    crate::world::unit_fields::behavior_id_from_index(world, index).is_some()
                }
                stance => stance.is_some(),
            };
            if !known {
                return Err(unsupported);
            }
        }
        // Carrier Strike uses NONE on an object attribute effect. The live
        // unsigned comparison selects the class path. It retains the pending
        // change for each selected class without modifying any statistic.
        ObjectAction::UnitAttribute | ObjectAction::ClassAttribute
            if matches!(changed, Some(UnitAttribute::Bonus(_))) || e.mAttribute == super::NONE =>
        {
            if e.mAttributeUnitType != 0 || e.mAttributeUnit != super::NONE {
                let player = usize::try_from(e.mAttributePlayer)
                    .ok()
                    .and_then(PlayerId::from_index)
                    .and_then(|id| world.player(id));
                return if e.mAttributeUnitType != 0
                    && player.is_some_and(|p| {
                        crate::scenario::class_effects::installed_upgrade(world, p, e.mAttributeUnitType, e.mAttribute)
                    }) {
                    Ok(())
                } else {
                    Err(unsupported)
                };
            }
        }
        ObjectAction::UnitAttribute | ObjectAction::ClassAttribute => {
            use UnitAttribute as A;
            if !matches!(
                changed,
                Some(
                    A::HitPoints
                        | A::AnyResource
                        | A::Resource(_)
                        | A::FlightTime
                        | A::Ammunition
                        | A::ReloadTime
                        | A::Scale
                        | A::Power
                        | A::RottingTime
                        | A::Variable(_)
                )
            ) {
                return Err(EffectError::UnsupportedAttribute(e.mAttribute));
            }
            if e.mAttributeUnit != super::NONE {
                return Ok(());
            }
            if e.mAttributeUnitType != 0 {
                return Err(unsupported);
            }
        }
    }
    let lists = ScenarioLists::new(world.scenario(), Some(trigger.manager));
    let object = lists.object(e.mObject as usize).ok_or(EffectError::MissingObject(e.mObject))?;
    if action == ObjectAction::Create {
        // Reset installs the None object at slot zero. It is an empty map
        // selection, so the ordinary copy walk ends before any draw.
        if e.mObject == 0
            && object.mUnits.items.is_empty()
            && object.mFields == crate::scenario::fields::object_defaults()
        {
            return Ok(());
        }
        return crate::scenario::create::installed_creation(world, trigger, object, inputs.continents, sim_world)
            .then_some(())
            .ok_or(unsupported);
    }
    // Freeze and kill use an existing map selection without re-evaluating
    // the predicate, even when an area is unavailable after a load.
    if matches!(action, ObjectAction::Freeze | ObjectAction::Unfreeze | ObjectAction::Kill | ObjectAction::Remove)
        && (object.mFields.mIsSelectOnMap || (!object.mFields.mIsDynamic && !object.mUnits.items.is_empty()))
    {
        return Ok(());
    }
    let mut geography = Geography::new(world, None);
    geography.continents = inputs.continents;
    geography.capture = crate::astar::area_ops::GeometryCapture::Suppressed;
    if !supported_object(&lists, &geography, e.mObject) {
        return Err(EffectError::UnsupportedObject(e.mObject));
    }
    // A transfer evaluates even stored selections. Validate dependency
    // cycles first and cover every candidate before the live shuffle.
    if action == ObjectAction::Owner {
        let records = crate::scenario::world_views::ScenarioRecords::installed(world, trigger);
        let candidates = records.rebuild_candidates(e.mObject, &mut geography, sim_world).ok_or(unsupported)?;
        return crate::scenario::create::installed_conversion(world, &candidates.members, e.mNewOwner)
            .then_some(())
            .ok_or(unsupported);
    }
    let stance_order =
        action == ObjectAction::Stance && matches!(stance, Some(Stance::Explore | Stance::Idle | Stance::TownPatrol));
    let tasked = matches!(action, ObjectAction::TaskObject | ObjectAction::TaskArea);
    if stance_order || tasked || action == ObjectAction::Face {
        let mut land_speed: Option<f32> = None;
        if action == ObjectAction::TaskObject {
            lists.object(e.mTaskObject as usize).ok_or(EffectError::MissingObject(e.mTaskObject))?;
            if !supported_object(&lists, &geography, e.mTaskObject) {
                return Err(EffectError::UnsupportedObject(e.mTaskObject));
            }
            // Check all possible targets before selecting or shuffling either object.
            if matches!(task, TaskAction::Normal | TaskAction::Patrol | TaskAction::Load) {
                let records = crate::scenario::world_views::ScenarioRecords::installed(world, trigger);
                let targets =
                    records.rebuild_candidates(e.mTaskObject, &mut geography, sim_world).ok_or(unsupported)?;
                for id in targets.members {
                    let saved = records.saved(id);
                    let Some(target) = saved.effect() else { continue };
                    if task == TaskAction::Patrol {
                        let (x, y) = target.tile;
                        if target.on_tile
                            && !world.map().is_some_and(|map| map.terrain.is_valid_tile(x as u32, y as u32))
                        {
                            return Err(unsupported);
                        }
                        continue;
                    }
                    let unit = world.units().get_by_handle(saved.handle).ok_or(unsupported)?;
                    let class = unit.unit.mUnitClass.and_then(|key| world.class(key)).ok_or(unsupported)?;
                    if task == TaskAction::Load && target.transport && target.complex() {
                        let carrier = world.units().get_by_handle(target.complex_handle).ok_or(unsupported)?;
                        if target.category == crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport as u32 {
                            let speed = class.fields.mMaxVelocity;
                            if !speed.is_finite() || speed < 0. {
                                return Err(unsupported);
                            }
                            land_speed = Some(land_speed.unwrap_or_default().max(speed));
                        }
                        if carrier.owned_goal_queue(0).is_none()
                            || world.upgrade(carrier.unit.mStats).is_none()
                            || !crate::units::rec::standalone_orders(world)
                            || crate::astar::world_view::search_terrain(world).is_none()
                        {
                            return Err(unsupported);
                        }
                    }
                }
            }
        } else if action == ObjectAction::TaskArea {
            let destination = lists.area(e.mTaskArea as usize).ok_or(unsupported)?;
            if task == TaskAction::Patrol
                && !world.map().is_some_and(|map| crate::scenario::create::installed_rectangle(map, destination))
            {
                return Err(unsupported);
            }
            let area = &destination.mFields;
            if area.is_unset() || area.is_off_map() || (area.mSelectMode == 1 && !geography.has_continents()) {
                return Err(unsupported);
            }
        }
        // Group preparation detaches and enables sources. Validate every
        // possible mover before even drawing the area destination. Aircraft
        // and off-map placement have separate launch and placement paths.
        let needs_group = tasked || (stance_order && stance != Some(Stance::Idle));
        if needs_group && !geography.has_map() {
            return Err(unsupported);
        }
        let records = crate::scenario::world_views::ScenarioRecords::installed(world, trigger);
        let candidates = records.rebuild_candidates(e.mObject, &mut geography, sim_world).ok_or(unsupported)?;
        for id in candidates.members {
            let saved = crate::scenario::unit_views::SavedUnit::resolve(world, id);
            let Some(unit) = saved.effect() else { continue };
            let selected = match action {
                ObjectAction::Stance => unit.alive_complex(),
                ObjectAction::Face => crate::scenario::unit_effects::can_face(unit),
                _ => crate::scenario::task::taskable(&unit),
            };
            if !selected {
                continue;
            }
            let root = world.units().get_by_handle(unit.complex_handle).ok_or(unsupported)?;
            if action == ObjectAction::Face && e.mUsesPercent {
                // Immediate facing reapplies the root's transform and settles it
                // on the terrain. A different tile would also trigger relocation.
                let map = crate::units::rec::MapSource::Order.select(world).ok_or(unsupported)?;
                let pose = &root.physical_model.location.m;
                let (x, y) = (root.rts.mTileX, root.rts.mTileY);
                if root.unit.mUnitClass.and_then(|id| world.class(id)).is_none()
                    || !pose[0][3].is_finite()
                    || !pose[1][3].is_finite()
                    || ee_base::math::um::floor(pose[0][3]) != x
                    || ee_base::math::um::floor(pose[1][3]) != y
                    || !map.terrain.is_valid_tile(x as u32, y as u32)
                    || map.tile(i64::from(x), i64::from(y)).is_none()
                {
                    return Err(unsupported);
                }
                continue;
            }
            // A missing primary queue silently drops the newly allocated goal.
            if root.owned_goal_queue(0).is_none() {
                return Err(unsupported);
            }
            if !needs_group {
                continue;
            }
            // Stance groups follow the root owner. Movement buckets use
            // the selected part's seat, even if its owner differs.
            let slot = if stance_order { root.rts.mPlayer } else { PlayerId::from_index(unit.player_index as usize) };
            let slot = slot.ok_or(unsupported)?;
            let owner = world.player(slot).ok_or(unsupported)?;
            if tasked && task == TaskAction::Patrol && !crate::scenario::create::installed_patrol(world, slot, root) {
                return Err(unsupported);
            }
            if owner.group_lists.is_none()
                || (stance == Some(Stance::TownPatrol) && stance_order && owner.lists.is_none())
            {
                return Err(unsupported);
            }
            // Formation layout reads the complex root's class and stats.
            let class = root.unit.mUnitClass.and_then(|id| world.class(id)).ok_or(unsupported)?;
            // The land rendezvous indexes a line by the carrier's share of
            // the combined speed. A share of one would index past the end.
            if let Some(speed) = land_speed {
                let passenger = class.fields.mMaxVelocity;
                if class.fields.mCanEnterLandTransports && (!passenger.is_finite() || speed + passenger <= speed) {
                    return Err(unsupported);
                }
            }
            // A loaded transport builds and tests the unload goal before
            // clearing any old orders. Land carriers compare continent IDs.
            // A missing terrain table would make two unknown regions equal.
            // Shoreline searches and fortress sight have extra dependencies.
            if action == ObjectAction::TaskArea
                && task == TaskAction::Unload
                && unit.cargo > 0
                && (!crate::units::rec::standalone_orders(world)
                    || class.fields.mCategory != crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport as u32
                    || crate::astar::world_view::search_terrain(world).is_none())
            {
                return Err(unsupported);
            }
            if world.upgrade(root.unit.mStats).is_none()
                || class.fields.mDomains & crate::unit_ids::EEUnitMovementFlag::kMovementAir as u8 != 0
                || class.fields.has_role(ee_data::unit_roles::Role::Airplane)
                || unit.air
                || unit.flies()
                || unit.container.is_some()
                || !unit.on_tile
                || !crate::scenario::task::on_map_or_carried(&unit)
            {
                return Err(unsupported);
            }
        }
    }
    let attribute = matches!(action, ObjectAction::UnitAttribute | ObjectAction::ClassAttribute);
    if (action == ObjectAction::ClassName || (attribute && UnitAttribute::is_of_classes(e.mAttribute)))
        && !installed_classes(world, object, trigger, &mut geography, e, action, sim_world)
    {
        return Err(unsupported);
    }
    Ok(())
}

/// Graphics and immediate spells use the same place selectors. Validate
/// their inputs before loading media, shuffling tiles or changing a selection.
#[cfg(not(test))]
fn check_placement(
    world: &crate::World,
    trigger: OfflineTrigger,
    e: &EeScenarioEffectFields,
    inputs: crate::scenario::round::OfflineInputs<'_>,
) -> Result<(), EffectError> {
    use crate::scenario::{trigger_members::supported_object, world_views::ScenarioRecords};
    let unsupported = unsupported(e);
    if e.action() == Some(EffectAction::Game(GameAction::Calamity)) {
        use crate::tech::calamity_class::ClassKey;
        // Row zero draws a random class, which can require other systems.
        // Do not consume that draw until all possible classes are supported.
        let class = world.calamity_classes.class(ClassKey::Index(e.mPlacedEffect)).ok_or(unsupported)?;
        if e.mPlacedEffect == 0
            || !matches!(class.kind, Some(Calamity::kCalamityPlague | Calamity::kCalamityLeprosy))
            || class.handle.is_none()
            || class.functor.is_none()
            || !crate::units::rec::standalone_orders(world)
            || crate::app::unit_sets::set_handle_in(world, class.unit_set as usize).is_none()
            || (class.kind == Some(Calamity::kCalamityLeprosy)
                && world.map().and_then(|map| map.unit_regions_ref()).is_none())
        {
            return Err(unsupported);
        }
    } else {
        let table = &world.shared.graphic_effects;
        if table.count() == 0 {
            return Err(unsupported);
        }
        // In a populated catalog an absent graphic row is a defined no-op.
        if table.get(e.mPlacedEffect) == 0 {
            return Ok(());
        }
    }
    let records = ScenarioRecords::installed(world, trigger);
    let lists = records.current_lists();
    let mut geography = records.geography();
    geography.continents = inputs.continents;
    if e.mUsesPlaceArea {
        if let Some(area) = lists.area(e.mPlaceArea as usize) {
            let area = &area.mFields;
            if !area.is_unset()
                && !area.is_off_map()
                && (!geography.has_map() || (area.mSelectMode == 1 && !geography.has_continents()))
            {
                return Err(unsupported);
            }
        }
    } else if !supported_object(&lists, &geography, e.mPlaceObject) {
        return Err(EffectError::UnsupportedObject(e.mPlaceObject));
    }
    Ok(())
}

/// Speaker evaluation follows token expansion and recipient selection. Verify
/// the installed inputs before any of those operations can consume a draw.
#[cfg(not(test))]
fn check_message(
    world: &crate::World,
    trigger: OfflineTrigger,
    inputs: crate::scenario::round::OfflineInputs<'_>,
    speaker: Option<u32>,
    text: &[u8],
) -> Result<(), EffectError> {
    use crate::scenario::{
        lists::ScenarioElementKind as Kind, trigger_members::supported_object, world_views::ScenarioRecords,
    };
    let records = ScenarioRecords::installed(world, trigger);
    let lists = records.current_lists();
    let mut geography = records.geography();
    geography.continents = inputs.continents;
    if let Some(speaker) = speaker {
        lists.object(speaker as usize).ok_or(EffectError::MissingObject(speaker))?;
        if !supported_object(&lists, &geography, speaker) {
            return Err(EffectError::UnsupportedObject(speaker));
        }
    }
    let references = crate::scenario::tokens::references(text);
    if references.as_ref().is_some_and(Vec::is_empty) {
        return Ok(());
    }
    let needed = |reference| references.as_ref().is_none_or(|ids| ids.contains(&reference));
    use crate::scenario::tokens::Reference;
    for (index, &id) in lists.list(Kind::Objects).iter().enumerate() {
        let Some(object) = lists.by_id(id) else { continue };
        if Some(index as u32) != speaker
            && needed(Reference::Object(object.id() as i32))
            && !supported_object(&lists, &geography, index as u32)
        {
            return Err(EffectError::UnsupportedObject(index as u32));
        }
    }
    for &id in lists.list(Kind::Conditions) {
        let Some(c) = lists.by_id(id).and_then(|e| e.as_condition()) else { continue };
        let fields = &c.mFields;
        if fields.is(ConditionKind::PlayerAttribute)
            && PlayerValue::from_number(fields.mAttribute) == Some(PlayerValue::PopulationLimit)
            && needed(Reference::Player(fields.mID as i32))
            && !records.supports_population(fields.mPlayer, inputs.population.or(world.population_rules))
        {
            return Err(EffectError::UnsupportedAttribute(fields.mAttribute));
        }
    }
    Ok(())
}

/// Execute a due effect in the specified manager. The queue has already
/// tested cinematic eligibility. Only media actions need that entry flag.
pub fn apply_offline(
    owner: &dyn GameWorld,
    victory: &mut OfflineVictory,
    id: ScenarioElementId,
    cinematic: bool,
    time_of_day: &mut f32,
    sim_world: &mut crate::World,
) -> Result<(), EffectError> {
    apply_offline_with_inputs(owner, victory, id, cinematic, time_of_day, Default::default(), sim_world)
}

/// Apply a due effect with the same scenario data as its trigger.
pub fn apply_offline_with_inputs(
    owner: &dyn GameWorld,
    victory: &mut OfflineVictory,
    id: ScenarioElementId,
    cinematic: bool,
    time_of_day: &mut f32,
    inputs: crate::scenario::round::OfflineInputs<'_>,
    sim_world: &mut crate::World,
) -> Result<(), EffectError> {
    let session = owner.tick_session().ok_or(EffectError::MissingSession)?;
    let mut effect = TimedEffect::new(id, cinematic);
    loop {
        let next = owner.update_in(sim_world, |world| {
            world.bind_offline_round(Some(*victory));
            effect.advance(world, victory, time_of_day, inputs, None)
        })?;
        let Some(call) = next else { return Ok(()) };
        let Some(more) = call.run(owner, session, inputs, sim_world) else { return Ok(()) };
        effect = more;
    }
}

/// A timer can run to completion under the scheduler's borrow, or yield
/// a call with the exact inputs sampled before releasing that borrow.
pub(in crate::scenario) struct TimedEffect {
    pub(in crate::scenario) id: ScenarioElementId,
    source: crate::scenario::lists::ScenarioElementKind,
    #[cfg(not(test))]
    cinematic: bool,
    #[cfg(not(test))]
    entrance: Option<Entrance>,
    players: Option<Players>,
}

#[cfg(not(test))]
struct Entrance {
    previous: f32,
    speed: f32,
    next_slot: usize,
    copy: bool,
    pending: Option<crate::units::group_obj::SelectionCopy>,
}

struct Players {
    action: SeatAction,
    trigger: OfflineTrigger,
    targets: std::vec::IntoIter<i32>,
    drawn: Option<(PlayerId, SetAttribute)>,
}

pub(in crate::scenario) struct EffectCall(Call);

enum Call {
    Select(TimedEffect, PlayerChoice),
    Resource(TimedEffect, PlayerId, SetAttribute),
    #[cfg(not(test))]
    CancelStormRoutes(crate::world::environment::WeatherChange),
    #[cfg(not(test))]
    Unselect {
        effect: TimedEffect,
        player: crate::ids::PlayerHandle,
    },
    #[cfg(not(test))]
    ReleaseSelection {
        effect: TimedEffect,
        last: crate::units::FinalRelease,
    },
    #[cfg(not(test))]
    Gameplay {
        effect: Box<crate::scenario::manager_compose::ScheduledEffect>,
        trigger: OfflineTrigger,
        options: Option<Box<crate::app::options_fields::EeAppOptionsFields>>,
        speed: Option<f32>,
        local: Option<PlayerId>,
        population: Option<PopulationRules>,
        cinematic: bool,
    },
}

impl TimedEffect {
    pub(in crate::scenario) fn new(id: ScenarioElementId, _cinematic: bool) -> Self {
        Self {
            id,
            source: Effects,
            #[cfg(not(test))]
            cinematic: _cinematic,
            #[cfg(not(test))]
            entrance: None,
            players: None,
        }
    }

    #[cfg(not(test))]
    pub(in crate::scenario) fn pending(id: ScenarioElementId) -> Self {
        Self { source: crate::scenario::lists::ScenarioElementKind::Pending, ..Self::new(id, false) }
    }

    /// Selection callbacks can release units or replace a seat. Resolve
    /// each selection against the installed roster after the previous call.
    #[cfg(not(test))]
    fn enter(
        mut self,
        world: &mut crate::World,
        manager: crate::ids::ScenarioManagerId,
        speed: Option<&mut f32>,
    ) -> Result<Option<EffectCall>, EffectError> {
        use crate::scenario::cinematic;
        let entrance = self.entrance.as_mut().expect("pending cinematic");
        loop {
            // Finish the original pair after releasing an old member, even
            // if the player or manager was replaced by the callback.
            if entrance.pending.is_none() {
                world.scenario().manager(manager).ok_or(EffectError::MissingManager)?;
                let Some((index, player)) = world
                    .players()
                    .find(|(slot, player)| {
                        slot.index() >= entrance.next_slot
                            && player.objects.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw) != 0
                    })
                    .map(|(slot, player)| (slot.index(), player.handle()))
                else {
                    break;
                };
                if !entrance.copy || index != entrance.next_slot {
                    entrance.next_slot = index;
                    entrance.copy = true;
                    return Ok(Some(EffectCall(Call::Unselect { effect: self, player })));
                }
            }
            let mut state = cinematic::Transition::new(world, manager, None);
            if let Some(last) = state.copy_selection(entrance.next_slot, &mut entrance.pending) {
                return Ok(Some(EffectCall(Call::ReleaseSelection { effect: self, last })));
            }
            entrance.next_slot += 1;
            entrance.copy = false;
        }
        cinematic::finish_entry(world, manager);
        world.change_cinematic_speed(entrance.previous, entrance.speed);
        if let Some(speed) = speed {
            *speed = entrance.speed;
        }
        Ok(None)
    }

    pub(in crate::scenario) fn advance(
        mut self,
        world: &mut crate::World,
        victory: &mut OfflineVictory,
        time_of_day: &mut f32,
        inputs: crate::scenario::round::OfflineInputs<'_>,
        round: Option<(i32, &mut f32)>,
    ) -> Result<Option<EffectCall>, EffectError> {
        #[cfg(not(test))]
        if self.entrance.is_some() {
            return self.enter(world, victory.manager, round.map(|(_, speed)| speed));
        }
        if self.players.is_some() {
            return self.apply_players(world, victory);
        }
        let id = self.id;
        let manager = victory.manager;
        // Snapshot the match options alongside the effect. Its RNG draws can
        // reenter the session and install different options for a later action.
        let options = inputs.game_options.copied().or(world.standalone_options);
        let difficulty = round
            .as_ref()
            .map_or_else(|| options.map_or(0, |options| options.mDifficulty as i32), |(difficulty, _)| *difficulty);
        let trigger = OfflineTrigger { manager, difficulty, time_of_day: *time_of_day, cinematic: victory.cinematic };
        let store = world.scenario();
        let lists = &store.manager(manager).ok_or(EffectError::MissingManager)?.lists;
        if !lists.list(self.source).contains(&id) {
            return Err(EffectError::MissingEffect);
        }
        let e = store.element(id).and_then(|e| e.as_effect()).ok_or(EffectError::MissingEffect)?.mFields;
        let action = e.action();
        match action {
            #[cfg(not(test))]
            Some(action) if needs_live(action, &e) => {
                match action {
                    EffectAction::Object(action) => check_object(world, trigger, &e, action, inputs, world)?,
                    EffectAction::Media(MediaKind::PlaySound | MediaKind::ChangeText) => {}
                    EffectAction::Media(kind @ (MediaKind::SendDialogue | MediaKind::SendChat)) => {
                        let text = store.element(id).and_then(|element| element.as_effect()).unwrap().mMessage.bytes();
                        let speaker = (kind == MediaKind::SendDialogue).then_some(e.mObject);
                        check_message(world, trigger, inputs, speaker, text)?;
                    }
                    EffectAction::Game(GameAction::Calamity | GameAction::GraphicEffect) => {
                        check_placement(world, trigger, &e, inputs)?;
                    }
                    EffectAction::Game(_) => {
                        if !world.storms.has_manager() {
                            return Err(unsupported(&e));
                        }
                        // A capture needs the live effect after delivery. Earlier
                        // outputs can also replace the installed storm manager.
                        // Otherwise keep the toggle in the scheduler's borrow and
                        // only yield when a live route must be cancelled.
                        if !world.shared.recording.active() && !world.has_outputs() {
                            let pending = ScenarioEdit::new(world, None).change_weather(e.mIsOn);
                            return Ok(pending.map(|change| EffectCall(Call::CancelStormRoutes(change))));
                        }
                    }
                    EffectAction::Player(PlayerAction::ScriptCamera) => {
                        use crate::scenario::{
                            area::Geography, store::ScenarioLists, trigger_members::supported_object,
                        };
                        let lists = ScenarioLists::new(store, Some(manager));
                        let mut geography = Geography::new(world, None);
                        geography.continents = inputs.continents;
                        // The live camera allows empty or missing endpoints. Validate
                        // both existing targets before player selection or ResetPath.
                        for (is_area, area, object) in [
                            (e.mUsesLocationArea, e.mLocationArea, e.mLocationObject),
                            (e.mUsesTargetArea, e.mTargetArea, e.mTargetObject),
                        ] {
                            if is_area {
                                let Some(area) = lists.area(area as usize) else { continue };
                                let area = &area.mFields;
                                if !area.is_unset()
                                    && !area.is_off_map()
                                    && (!geography.has_map() || (area.mSelectMode == 1 && !geography.has_continents()))
                                {
                                    return Err(unsupported(&e));
                                }
                            } else if object != 0
                                && lists.object(object as usize).is_some()
                                && !supported_object(&lists, &geography, object)
                            {
                                return Err(EffectError::UnsupportedObject(object));
                            }
                        }
                    }
                    EffectAction::Player(PlayerAction::MiniMapFlare) => {
                        use crate::scenario::{
                            area::Geography, store::ScenarioLists, trigger_members::supported_object,
                        };
                        let lists = ScenarioLists::new(store, Some(manager));
                        let mut geography = Geography::new(world, None);
                        geography.continents = inputs.continents;
                        let unsupported = unsupported(&e);
                        if !geography.has_map()
                            || PlayerChoice::installed_players(world, (e.mPlayer as i32).into())
                                .any(|p| p.events.events.is_none() && p.events.deferred.is_none())
                        {
                            return Err(unsupported);
                        }
                        if e.mUsesLocationArea {
                            let area = &lists.area(e.mLocationArea as usize).ok_or(unsupported)?.mFields;
                            if area.mSelectMode == 1
                                && !area.is_off_map()
                                && !area.is_unset()
                                && !geography.has_continents()
                            {
                                return Err(unsupported);
                            }
                        } else {
                            lists
                                .object(e.mLocationObject as usize)
                                .ok_or(EffectError::MissingObject(e.mLocationObject))?;
                            if !supported_object(&lists, &geography, e.mLocationObject) {
                                return Err(EffectError::UnsupportedObject(e.mLocationObject));
                            }
                        }
                    }
                    EffectAction::Player(PlayerAction::ModifyTechTree) => {
                        if !crate::scenario::technology_effects::installed_technology(world, &e) {
                            return Err(unsupported(&e));
                        }
                    }
                    EffectAction::Player(PlayerAction::Diplomacy) => {
                        // Team reconciliation also recomputes share bonuses. Both
                        // scenario conditions and stance edits need the same rules.
                        let inconsistent = inputs.population.zip(world.population_rules).is_some_and(|(a, b)| a != b);
                        let missing_limit = inputs.population.or(world.population_rules).is_none()
                            && world.players().any(|(_, p)| p.fields.mWonderState.powers.contains(&4));
                        let sight = || world.players().filter(|(_, p)| p.rts.mSaveVisMap);
                        let missing_lists = sight().nth(1).is_some() && sight().any(|(_, p)| p.lists.is_none());
                        if inconsistent || missing_limit || missing_lists {
                            return Err(unsupported(&e));
                        }
                    }
                    EffectAction::Player(_) | EffectAction::Trigger(_) => {}
                    EffectAction::Computer(action) => {
                        // Validate before any player selection or random draw.
                        let available = match action {
                            ComputerAction::Toggle => AiToggle::from_code(e.mAIToggle).is_some(),
                            ComputerAction::Variable => {
                                crate::scenario::aivar::supported_variable(&e, options.as_ref())
                            }
                            // Classic AI scripts and MaintainObject are inert in the live executor.
                            ComputerAction::MilitaryTarget
                            | ComputerAction::MilitaryGroup
                            | ComputerAction::BuildObject
                            | ComputerAction::MaintainObject
                            | ComputerAction::FavoriteUnits => true,
                        };
                        if !available {
                            return Err(unsupported(&e));
                        }
                    }
                }
                let effect = crate::scenario::manager_compose::ScheduledEffect::read(store, id);
                let diplomacy = EffectAction::Player(PlayerAction::Diplomacy);
                if action == diplomacy && world.population_rules.is_none() {
                    world.population_rules = inputs.population;
                }
                return Ok(Some(EffectCall(Call::Gameplay {
                    effect: Box::new(effect),
                    trigger,
                    options: options.map(Box::new),
                    speed: round.map(|(_, speed)| *speed),
                    local: victory.local,
                    population: inputs.population.or(world.population_rules),
                    cinematic: self.cinematic,
                })));
            }
            Some(EffectAction::Player(_)) => {
                let action = SeatAction::read(&e, inputs.population.or(world.population_rules))?;
                let count = world.players().last().map_or(0, |(id, _)| u32::from(id.raw()) + 1);
                let choice = PlayerChoice::read((e.mPlayer as i32).into(), count, |slot, human| {
                    PlayerId::from_index(slot as usize).and_then(|id| world.player(id)).is_some_and(|p| {
                        if human {
                            p.is_human()
                        } else {
                            p.is_computer() || p.computer().is_some()
                        }
                    })
                });
                self.players = Some(Players { action, trigger, targets: Vec::new().into_iter(), drawn: None });
                match choice.fixed() {
                    Ok(slots) => {
                        self.players.as_mut().unwrap().targets = slots.into_iter();
                        return self.apply_players(world, victory);
                    }
                    Err(choice) => return Ok(Some(EffectCall(Call::Select(self, choice)))),
                }
            }
            Some(EffectAction::Trigger(state)) => {
                if !change_trigger_in(world.scenario_mut(), manager, e.mTrigger, trigger_changes(state)) {
                    return Err(EffectError::MissingTrigger(e.mTrigger));
                }
            }
            Some(EffectAction::Game(GameAction::DaylightHour)) => *time_of_day = daylight_hour(&e),
            Some(EffectAction::Game(GameAction::DayNightCycle)) => world.set_scenario_cycle(e.mCycleTime),
            #[cfg(not(test))]
            Some(EffectAction::Game(GameAction::StartCinematic)) => {
                let unsupported = unsupported(&e);
                let speed = round.map(|(_, speed)| speed);
                let previous = speed
                    .as_deref()
                    .copied()
                    .or_else(|| world.standalone_speed())
                    .filter(|s| s.is_finite() && *s > 0.)
                    .ok_or(unsupported)?;
                let next = super::cinematic_speed(&e);
                if !victory.cinematic {
                    // A player with no installed selection groups and no
                    // viewed unit is already clear. Partial pairs are invalid.
                    for (_, p) in world.players().filter(|(slot, _)| slot.index() != 0) {
                        let active = p.objects.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw);
                        let selected = p.objects.mSelectedGroup.map_or(0, crate::ids::GroupId::to_raw);
                        if active == 0 && selected == 0 && p.objects.mViewedUnit.is_none() {
                            continue;
                        }
                        if world.groups().get_raw(active).is_none() || world.groups().get_raw(selected).is_none() {
                            return Err(unsupported);
                        }
                    }
                    crate::scenario::cinematic::enter_offline(world, manager, previous);
                    victory.cinematic = true;
                    self.entrance = Some(Entrance { previous, speed: next, next_slot: 1, copy: false, pending: None });
                    return self.enter(world, manager, speed);
                }
                // StartCinematic itself is idempotent. The speed instruction
                // following it still applies on repeated requests.
                world.change_cinematic_speed(previous, next);
                if let Some(speed) = speed {
                    *speed = next;
                }
            }
            Some(EffectAction::Game(GameAction::EndCinematic)) => {
                crate::scenario::cinematic::end_offline_after_dialogue(world, manager, id, victory.cinematic)
            }
            Some(
                EffectAction::Object(_) | EffectAction::Media(_) | EffectAction::Game(_) | EffectAction::Computer(_),
            )
            | None => return Err(unsupported(&e)),
        }
        Ok(None)
    }

    fn apply_players(
        mut self,
        world: &mut crate::World,
        victory: &mut OfflineVictory,
    ) -> Result<Option<EffectCall>, EffectError> {
        let id = self.id;
        let manager = victory.manager;
        let Players { action, trigger, targets, drawn } = self.players.as_mut().expect("player effect");
        let trigger = *trigger;
        world.scenario().manager(manager).ok_or(EffectError::MissingManager)?;
        if let Some((slot, request)) = drawn.take() {
            let _ = attribute(world, slot, request, 0, trigger, id);
        }
        for slot in targets.by_ref().filter_map(|index| PlayerId::from_index(index as usize)) {
            match *action {
                SeatAction::Attribute(request, limit) => {
                    if let Some(draw) = attribute(world, slot, request, limit, trigger, id) {
                        return Ok(Some(EffectCall(Call::Resource(self, slot, draw))));
                    }
                }
                SeatAction::Result(won) => {
                    if slot.raw() == 0 {
                        continue;
                    }
                    if victory.player_result(world, slot, won) {
                        use crate::world::outputs::{MediaRequest, ScenarioNotice};
                        MediaRequest::scenario_notice(ScenarioNotice::SeatOut(u32::from(slot.raw()))).queue(world);
                        if victory.cinematic {
                            crate::scenario::cinematic::end_offline(world, manager);
                        }
                        if victory.local == Some(slot) {
                            MediaRequest::scenario_notice(ScenarioNotice::LocalPlayerOut).queue(world);
                        }
                    }
                    if let Some(p) = world.player(slot).filter(|p| p.computer().is_some()) {
                        let handle = p.handle();
                        crate::cp::player_ops::set_active_in(world, handle, false);
                    }
                }
                SeatAction::Visibility(enabled) => {
                    let mut edit = ScenarioEdit::new(world, None);
                    edit.offline = Some(trigger);
                    edit.visibility(i32::from(slot.raw()), enabled, victory.local == Some(slot));
                }
            }
        }
        Ok(None)
    }
}

impl EffectCall {
    pub(in crate::scenario) fn run(
        self,
        _owner: &dyn GameWorld,
        shared: &crate::world::game_hooks::SharedWorld,
        _inputs: crate::scenario::round::OfflineInputs<'_>,
        sim_world: &mut crate::World,
    ) -> Option<TimedEffect> {
        match self.0 {
            Call::Select(mut effect, choice) => {
                let players = effect.players.as_mut().expect("player selector");
                let (_, targets) = choice.resolve(true, |low, high| sim_world.draw_int(low, high));
                players.targets = targets.into_iter();
                Some(effect)
            }
            Call::Resource(mut effect, slot, request) => {
                let players = effect.players.as_mut().expect("resource draw");
                players.drawn = Some((slot, SetAttribute { attribute: sim_world.draw_int(2, 6) as u32, ..request }));
                Some(effect)
            }
            #[cfg(not(test))]
            Call::CancelStormRoutes(change) => {
                crate::scenario::player_effects::finish_weather(_owner, change, sim_world);
                None
            }
            #[cfg(not(test))]
            Call::Unselect { effect, player } => {
                let mut groups = crate::units::group_host::GameGroups::for_owner(_owner);
                crate::units::player_body::unselect_all_units(&mut groups, player, sim_world);
                Some(effect)
            }
            #[cfg(not(test))]
            Call::ReleaseSelection { effect, last } => {
                last.finish(_owner, sim_world);
                Some(effect)
            }
            #[cfg(not(test))]
            Call::Gameplay { effect, trigger, options, speed, local, population, cinematic } => {
                use crate::scenario::{entry::execute_effect, world_views::ScenarioContext};
                let scene = ScenarioContext {
                    inputs: crate::scenario::round::OfflineInputs {
                        game_options: options.as_deref(),
                        population,
                        .._inputs
                    },
                    offline_speed: speed,
                    offline_clock: sim_world.standalone_daylight(),
                    offline_local: local,
                    offline: Some(trigger),
                    owner: Some(_owner),
                    shared: Some(shared),
                    recording: Some(&shared.recording),
                    ..Default::default()
                };
                execute_effect(scene, *effect, cinematic, sim_world);
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "offline_effect_tests.rs"]
mod tests;
