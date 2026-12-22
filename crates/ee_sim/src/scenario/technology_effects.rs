//! Scenario changes to a player's technology tree and computer-player behavior.

use super::aivar::{EeScenarioAiWrite, EE_SCENARIO_AI_CALL_NEXT_ATTACK_TIME_NOW, EE_SCENARIO_AI_KIND_CALL};
use super::effect_types::{AiToggle, Favorite};
use crate::cp::fields::EeCpFields;
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::tech::nodes::{active_tree, BoundTree};

#[derive(Clone, Copy)]
pub enum TechnologyChange {
    Grant,
    Remove,
}

pub trait TechnologyEffects {
    fn change_technology(&mut self, player: i32, change: TechnologyChange, sim_world: &mut crate::World);
    fn computer_effect(&mut self, players: &[i32], effect: ComputerEffect<'_>, sim_world: &mut crate::World);
}

/// Player choice, including its random draw and capture, precedes this edit.
#[derive(Clone, Copy)]
pub enum ComputerEffect<'a> {
    Toggle(AiToggle, bool),
    Favorites([(Favorite, i32); 3]),
    Variables { writes: &'a [EeScenarioAiWrite], deferred: bool },
}

// The production world route had no EpochCount handler and returned zero.
// Keep that comparison separate from the real obsolete epoch stored on a node.
const ADD_EPOCH_BOUND: i32 = 0;

#[derive(Debug, PartialEq)]
enum Epoch<T> {
    Research,
    Available,
    Extend(T, i32, i32),
}

fn unlock_epoch<T>(tech: i32, epoch_bound: i32, range: impl FnOnce() -> (T, i32, i32)) -> Epoch<T> {
    if tech >= epoch_bound {
        return Epoch::Research;
    }
    let (tree, start, end) = range();
    if end < tech {
        Epoch::Extend(tree, start, tech)
    } else {
        Epoch::Available
    }
}

fn allow_wonders(tree: &mut crate::tech::nodes::EeTechTreeFields, kind: i32) {
    const NODE_WONDER: i32 = 4;
    if kind == NODE_WONDER {
        tree.mEpochsBeforeWonders = 0;
    }
}

fn update_toggle(fields: &mut EeCpFields, toggle: AiToggle, on: bool) {
    match toggle {
        AiToggle::Active => unreachable!("activation runs the computer player's setter"),
        AiToggle::Cheating => fields.mIsCheating = on,
        AiToggle::Attack => fields.mCanAttack = on,
        AiToggle::Defense => fields.mCanDefend = on,
        AiToggle::Building => fields.mCanBuild = on,
        AiToggle::Exploration => fields.mCanExplore = on,
        AiToggle::IgnoreOthers => fields.mIgnoreOthers = on,
        AiToggle::Gathering => fields.mCanGather = on,
    }
}

fn update_favorite(fields: &mut EeCpFields, slot: Favorite, class: u32) {
    match slot {
        Favorite::Air => fields.mFavoriteAirType = class,
        Favorite::Land => fields.mFavoriteLandType = class,
        Favorite::Sea => fields.mFavoriteSeaType = class,
    }
}

enum ComputerEdit {
    Toggle(AiToggle, bool),
    Favorites([(Favorite, Option<u32>); 3]),
    Variable(EeScenarioAiWrite),
}

impl ComputerEdit {
    fn apply(self, fields: &mut EeCpFields) {
        match self {
            Self::Toggle(toggle, on) => update_toggle(fields, toggle, on),
            Self::Favorites(choices) => {
                for (slot, class) in choices {
                    if let Some(class) = class {
                        update_favorite(fields, slot, class);
                    }
                }
            }
            Self::Variable(write) => super::ai_store::store(fields, &write, &mut || {}),
        }
    }

    #[cfg(not(test))]
    fn store(mut self, edit: &mut super::world_views::ScenarioEdit<'_, '_>, player: i32) {
        if let Self::Favorites(choices) = &mut self {
            for (slot, class) in choices {
                *class = class.and_then(|id| edit.favorite(*slot, id as i32));
            }
        }
        if let Some(cp) = edit.player(player.into()).and_then(|p| p.computer.as_deref_mut()) {
            self.apply(&mut cp.fields);
        }
    }
}

#[cfg(not(test))]
impl ComputerEffect<'_> {
    fn apply(
        self,
        mut edit: super::world_views::ScenarioEdit<'_, '_>,
        players: &mut std::slice::Iter<'_, i32>,
        source: Option<ScenarioElementId>,
        options: Option<&crate::app::options_fields::EeAppOptionsFields>,
    ) -> Option<super::world_views::AttackPlan> {
        for &player in players {
            let Some(handle) = edit.computer_target(player) else { continue };
            match self {
                Self::Toggle(AiToggle::Active, on) => edit.activate_computer(handle, on),
                Self::Toggle(toggle, on) => ComputerEdit::Toggle(toggle, on).store(&mut edit, player),
                Self::Favorites(choices) => {
                    ComputerEdit::Favorites(choices.map(|(slot, class)| (slot, class.try_into().ok())))
                        .store(&mut edit, player);
                }
                Self::Variables { writes, deferred } => {
                    for &write in writes {
                        if let Some(change) = variable_edit(write) {
                            change.store(&mut edit, player);
                        } else {
                            // The interval call ends the frequency update. The
                            // next player sees the result of this player's draw.
                            return Some(edit.schedule_attack(handle, options));
                        }
                    }
                    if deferred {
                        edit.defer_computer_effect(player, source);
                    }
                }
            }
        }
        None
    }
}

/// Scheduling an attack also reads the world clock, game options and AI random stream.
fn variable_edit(write: EeScenarioAiWrite) -> Option<ComputerEdit> {
    if write.kind == EE_SCENARIO_AI_KIND_CALL && write.field == EE_SCENARIO_AI_CALL_NEXT_ATTACK_TIME_NOW {
        None
    } else {
        Some(ComputerEdit::Variable(write))
    }
}

/// Preserve the temporary effect's allocation and lifetime. The pending list
/// takes a second, independent copy and may decline it while the manager is busy.
pub(super) fn queue_for_player(
    s: &mut super::store::ScenarioStore,
    manager: ScenarioManagerId,
    source: Option<ScenarioElementId>,
    player_choice: u32,
) {
    use super::lists::ScenarioElementKind;
    let copy = s.new_element(ScenarioElementKind::Effects);
    if let Some((dst, src)) = source.filter(|&id| id != copy).and_then(|id| s.get2_mut(copy, id)) {
        dst.as_effect_mut().unwrap().copy_from(src.as_effect().unwrap());
    }
    s.element_mut(copy).unwrap().as_effect_mut().unwrap().mFields.mPlayer = player_choice;
    s.add_pending_copy(manager, Some(copy));
    s.remove_element(copy);
}

#[derive(Clone, Copy)]
pub(super) enum TechnologyPhase {
    Begin(TechnologyChange),
    Replaced,
    Extended,
    MediaLoaded,
}

pub(super) enum TechnologyAction {
    Extend(BoundTree, i32, i32),
    LoadMedia(i32),
    Research(BoundTree, i32),
    ReplaceQueued(Option<crate::ids::UnitClassHandle>),
    Obsolete(BoundTree, i32),
}

/// Validate all possible recipients before the live selector draws a player.
/// Do not run the media query here, since it records a capture row.
#[cfg(not(test))]
pub(super) fn installed_technology(world: &crate::World, effect: &super::fields::EeScenarioEffectFields) -> bool {
    let technology = effect.mTechnology;
    let store = world.tech();
    let index = store.epoch_of(technology);
    if technology < 0 || index < 0 {
        return false;
    }
    super::condition::PlayerChoice::installed_players(world, (effect.mPlayer as i32).into()).all(|player| {
        let Some(id) = player.objects.mTechnologies else { return false };
        let Some(tree) = store.tree(id) else { return false };
        let Some(epoch) = tree.epoch(i64::from(index)) else { return false };
        let Some(node) = store.tree_get(id, technology) else { return false };
        let Some(data) = store.node_data(node) else { return false };
        if crate::tech::tree_objects::attached_player_in(world, id) != Some(player.handle())
            || store.node_data(epoch).is_none_or(|d| d.fields.mID != index)
            || store.fields(epoch).mTree != Some(id)
            || store.fields(node).mTree != Some(id)
            || data.fields.mID != technology
        {
            return false;
        }
        let class = data.fields.mUnitClass;
        let record =
            u16::try_from(class).ok().filter(|&id| id != 0).and_then(|id| world.class(crate::ids::ClassId::new(id)));
        let loads_media = effect.mIsAddTechnology
            && !store.fields(node).mIsUnitMediaLoaded
            && record.is_some_and(|c| {
                crate::tech::tree::needs_unit_media(
                    true,
                    c.fields.mFamily as i32,
                    false,
                    store.epoch_count(),
                    tree.mStartEpoch,
                )
            });
        if data.fields.mMakesUnit || loads_media {
            return record.is_some()
                && player.objects.upgrades.get(class as usize).and_then(|&h| world.upgrade(h)).is_some();
        }
        true
    })
}

/// Re-read the effect and player after every epoch, media or queue callback.
/// A queued replacement can detach the entire tree before obsolescence.
pub(super) fn advance_technology(
    world: &mut crate::World,
    player: Option<crate::ids::PlayerHandle>,
    source: Option<ScenarioElementId>,
    phase: TechnologyPhase,
) -> Option<TechnologyAction> {
    let effect = super::effect_technology::effect_technology(world.scenario(), source);
    let technology = effect.unwrap_or_default();
    let id = active_tree(world, player);
    let require_tree = || id.expect("the player's technology tree");
    let research = match phase {
        TechnologyPhase::Begin(TechnologyChange::Remove) => {
            let id = require_tree();
            let node = world.tech().tree_get(id, technology).expect("the tree's tech node");
            let data = &world.tech().node_data(node).expect("live node data").fields;
            if data.mMakesUnit {
                if let Some(class) =
                    usize::try_from(data.mUnitClass).ok().and_then(|i| world.unit_classes().handle_at(i))
                {
                    return Some(TechnologyAction::ReplaceQueued(Some(class)));
                }
            }
            return Some(TechnologyAction::Obsolete(BoundTree::resolve(world, id)?, technology));
        }
        TechnologyPhase::Replaced => {
            return Some(TechnologyAction::Obsolete(BoundTree::resolve(world, id?)?, technology))
        }
        TechnologyPhase::Begin(TechnologyChange::Grant) => match unlock_epoch(technology, ADD_EPOCH_BOUND, || {
            let id = require_tree();
            let tree = world.tech().tree_fields(id);
            (BoundTree::resolve(world, id), tree.mStartEpoch, tree.mEndEpoch)
        }) {
            Epoch::Extend(Some(tree), start, end) => return Some(TechnologyAction::Extend(tree, start, end)),
            Epoch::Research => true,
            Epoch::Available | Epoch::Extend(None, ..) => false,
        },
        TechnologyPhase::Extended => false,
        TechnologyPhase::MediaLoaded => true,
    };
    let id = require_tree();
    let node = world.tech().tree_get(id, technology).expect("the tree's tech node");
    if matches!(phase, TechnologyPhase::MediaLoaded) {
        world.tech_mut().fields_mut(node).mIsUnitMediaLoaded = true;
    } else {
        crate::tech::nodes::grant_scenario_node(world, node, research);
        if !research {
            return None;
        }
        effect.expect("the running effect");
        let media = crate::tech::tree_objects::needed_unit_media(world, node);
        if let Some(class) = media.filter(|_| !world.tech().fields(node).mIsUnitMediaLoaded) {
            return Some(TechnologyAction::LoadMedia(class));
        }
    }
    let store = world.tech_mut();
    let kind = store.node_data(node).expect("live node data").fields.mKind;
    allow_wonders(store.tree_fields_mut(id), kind);
    Some(TechnologyAction::Research(BoundTree::resolve(world, id)?, technology))
}

fn change_technology(
    scene: super::world_views::ScenarioContext<'_>,
    source: Option<ScenarioElementId>,
    slot: i32,
    change: TechnologyChange,
    load_media: impl Fn(Option<crate::ids::PlayerHandle>, i32, &mut crate::World),
    replace_queued: impl Fn(Option<crate::ids::PlayerHandle>, Option<crate::ids::UnitClassHandle>, &mut crate::World),
    sim_world: &mut crate::World,
) {
    let owner = scene.owner();
    let mut phase = Some(TechnologyPhase::Begin(change));
    while let Some((handle, action)) = scene.edit(|edit| edit.change_technology(slot, source, phase), sim_world) {
        phase = match action {
            TechnologyAction::Extend(tree, start, end) => {
                tree.walk_in(owner).reset_epoch_range(start, end, sim_world);
                Some(TechnologyPhase::Extended)
            }
            TechnologyAction::LoadMedia(class) => {
                load_media(handle, class, sim_world);
                Some(TechnologyPhase::MediaLoaded)
            }
            TechnologyAction::ReplaceQueued(class) => {
                replace_queued(handle, class, sim_world);
                Some(TechnologyPhase::Replaced)
            }
            TechnologyAction::Obsolete(tree, technology) => {
                tree.walk_in(owner).make_obsolete(technology, sim_world);
                None
            }
            TechnologyAction::Research(tree, technology) => {
                tree.walk_in(owner).research(technology, None, sim_world);
                None
            }
        };
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::scenario::host::EeScenarioHost;

    impl TechnologyEffects for EeScenarioHost<'_> {
        fn change_technology(&mut self, player: i32, change: TechnologyChange, sim_world: &mut crate::World) {
            let owner = self.scene.owner();
            change_technology(
                self.scene,
                self.ctx.effect(),
                player,
                change,
                |handle, class, sim_world| {
                    crate::units::upgrade_media::UpgradeRequest::slot(
                        crate::ids::PlayerHandle::opt_u64(handle),
                        class as u32 as usize,
                        crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                    )
                    .submit(owner, sim_world)
                },
                |handle, class, sim_world| {
                    crate::units::uu_body::replace_queued_technology(
                        &mut crate::units::uu_body::game::Game::for_owner(owner),
                        crate::ids::PlayerHandle::opt_u64(handle),
                        class,
                        100000,
                        sim_world,
                    )
                },
                sim_world,
            );
        }

        fn computer_effect(&mut self, players: &[i32], effect: ComputerEffect<'_>, sim_world: &mut crate::World) {
            let source = self.ctx.effect();
            let mut players = players.iter();
            let mut pending: Option<(crate::scenario::world_views::AttackPlan, i32)> = None;
            while let Some(plan) = self.scene.edit(
                |mut edit| {
                    if let Some((plan, minutes)) = pending.take() {
                        plan.commit(&mut edit, minutes)
                    }
                    effect.apply(edit, &mut players, source, self.scene.inputs.game_options)
                },
                sim_world,
            ) {
                let (first, last) = plan.interval;
                pending = Some((plan, self.scene.draw(first, last, sim_world)));
            }
        }
    }
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> TechnologyEffects for T {
    fn change_technology(&mut self, player: i32, change: TechnologyChange, _sim_world: &mut crate::World) {
        let trace = match change {
            TechnologyChange::Grant => Trace::TechAdd,
            TechnologyChange::Remove => Trace::TechRemove,
        };
        self.record(trace, &[i64::from(player)]);
        self.record(Trace::AddPending, &[]);
    }
    fn computer_effect(&mut self, players: &[i32], effect: ComputerEffect<'_>, sim_world: &mut crate::World) {
        use super::host::ScenarioRead;
        for &player in players {
            if self.read(ScenarioRead::PlayerExists(player), sim_world) == 0
                || self.record(Trace::PlayerIsHuman, &[i64::from(player)]) != 0
            {
                continue;
            }
            match effect {
                ComputerEffect::Toggle(toggle, on) => {
                    self.record(Trace::AiToggle, &[i64::from(player), toggle as i64, i64::from(on)]);
                }
                ComputerEffect::Favorites(choices) => {
                    for (slot, class) in choices {
                        if class >= 0 {
                            self.record(Trace::AiFavorite, &[i64::from(player), slot as i64, i64::from(class)]);
                        }
                    }
                }
                ComputerEffect::Variables { writes, deferred } => {
                    for write in writes {
                        self.record(
                            Trace::AiStore,
                            &[
                                i64::from(player),
                                i64::from(write.kind),
                                i64::from(write.field),
                                i64::from(write.long_value),
                                i64::from(write.float_value.to_bits()),
                            ],
                        );
                    }
                    if deferred {
                        let id = self.read(ScenarioRead::PlayerId(player), sim_world);
                        self.record(Trace::AddPendingPlayer, &[id + 6]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::{aivar, lists::ScenarioElementKind, store::ScenarioStore};

    #[test]
    fn borrowed_grant_preserves_the_obsolete_walk_and_media_capture_bytes() {
        let capture = |borrowed: bool| {
            let owner = crate::scenario::world_views::TestOwner::new();
            let (recording, node, tree) = owner.update(|w| {
                let s = w.tech_mut();
                let tree = s.new_tree();
                let node = s.new_node(true);
                let data = s.new_data();
                let f = s.fields_mut(node);
                f.mTree = Some(tree);
                f.mData = Some(data);
                f.mEpoch = 7;
                f.mScenEditorObsoleted = true;
                f.mIsObsolete = true;
                s.tree_fields_mut(tree).epochs_mut().push(node);
                (w.shared.recording.clone(), node, BoundTree::resolve(w, tree).unwrap())
            });
            crate::app::capture::tests::recorded_on("scenario grant", recording, |_| {
                if borrowed {
                    owner.update(|w| crate::tech::nodes::grant_scenario_node(w, node, true));
                } else {
                    owner.update(|sim_world| tree.walk_in(&owner).make_available(node, sim_world));
                    owner.update(|w| {
                        let count = w.tech().epoch_count();
                        let fields = w.tech_mut().fields_mut(node);
                        fields.mEpoch = 0;
                        fields.mObsoleteEpoch = count;
                    });
                    owner.update(|sim_world| tree.walk_in(&owner).set_editor_obsoleted(node, false, false, sim_world));
                    owner.update(|sim_world| tree.walk_in(&owner).set_obsolete(node, false, sim_world));
                }
                let _ = owner.inspect(|w| crate::tech::tree_objects::needed_unit_media(w, node));
            })
        };
        let bytes = capture(true);
        assert!(bytes.windows(4).any(|w| w == b"TNWK"));
        assert!(bytes.windows(4).any(|w| w == b"TNMT"));
        assert_eq!(bytes, capture(false));
    }

    #[test]
    fn a_grant_and_removal_refresh_the_tree_after_media_and_queue_callbacks() {
        let owner = crate::scenario::world_views::TestOwner::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let (player, source, class, [(first, original), (second, replacement)]) = owner.update(|w| {
            let mut class = crate::world::UnitClass::new();
            class.fields.mFamily = 3;
            let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
            let source = w.scenario_mut().new_element(ScenarioElementKind::Effects);
            w.scenario_mut().element_mut(source).unwrap().as_effect_mut().unwrap().mFields.mTechnology = 0;
            let s = w.tech_mut();
            let trees = [false, true].map(|researched| {
                let tree = s.new_tree();
                let epoch = s.new_node(true);
                let data = s.new_data();
                let f = &mut s.data_mut(data).unwrap().fields;
                f.mID = 0;
                f.mKind = 4;
                f.mMakesUnit = true;
                f.mUnitClass = 1;
                let node = s.fields_mut(epoch);
                node.mTree = Some(tree);
                node.mData = Some(data);
                node.mEpoch = 7;
                node.mIsResearched = researched;
                node.mScenEditorObsoleted = true;
                node.mIsUnitMediaLoaded = false;
                node.mIsObsolete = true;
                let fields = s.tree_fields_mut(tree);
                fields.epochs_mut().push(epoch);
                fields.mEpochsBeforeWonders = 3;
                (tree, epoch)
            });
            let mut p = Box::new(crate::world::Player::new());
            p.objects.mTechnologies = Some(trees[0].0);
            w.set_player(slot, p);
            (w.player_key(slot), source, class, trees)
        });
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.mNumPlayers = 2;
        let manager = owner.update(|world| {
            header.rts.mPlayers[1] = world.player_mut(slot).unwrap().as_handle() as usize;
            let manager = world.scenario_mut().new_manager();
            header.fields.mScenarioManager = manager.to_raw() as usize;
            let view = crate::world::WorldView::fixture(&header);
            crate::world::game_hooks::GameSession::publish(world, view.fixture_records());
            manager
        });
        let pending = |world: &crate::World| {
            world.scenario().manager(manager).unwrap().lists.list(ScenarioElementKind::Pending).len()
        };
        let scene = super::super::world_views::ScenarioContext {
            view: Some(crate::world::WorldView::fixture(&header)),
            ..owner.scene()
        };
        owner.update(|sim_world| {
            change_technology(
                scene,
                Some(source),
                1,
                TechnologyChange::Grant,
                |handle, index, _sim_world| {
                    assert_eq!((handle, index), (player, 1));
                    {
                        let w = &mut *_sim_world;
                        assert_eq!(pending(w), 0);
                        let f = w.tech().fields(original);
                        assert!(f.mIsAvailable && !f.mScenEditorObsoleted && !f.mIsObsolete);
                        assert_eq!((f.mEpoch, f.mObsoleteEpoch), (0, w.tech().epoch_count()));
                        assert!(!f.mIsUnitMediaLoaded);
                        w.player_mut(slot).unwrap().objects.mTechnologies = Some(second);
                    }
                },
                |_, _, _sim_world| panic!("grant replaced a queued unit"),
                sim_world,
            )
        });
        owner.inspect(|w| {
            assert_eq!(pending(w), 1);
            assert!(!w.tech().fields(original).mIsUnitMediaLoaded);
            assert!(w.tech().fields(replacement).mIsUnitMediaLoaded);
            assert_eq!(w.tech().tree_fields(first).mEpochsBeforeWonders, 3);
            assert_eq!(w.tech().tree_fields(second).mEpochsBeforeWonders, 0);
        });
        owner.update(|sim_world| {
            change_technology(
                scene,
                Some(source),
                1,
                TechnologyChange::Remove,
                |_, _, _sim_world| panic!("removal loaded media"),
                |handle, queued, _sim_world| {
                    assert_eq!((handle, queued), (player, Some(class)));
                    {
                        let w = &mut *_sim_world;
                        assert_eq!(pending(w), 1);
                        w.player_mut(slot).unwrap().objects.mTechnologies = None;
                    }
                },
                sim_world,
            )
        });
        owner.inspect(|w| {
            assert_eq!(pending(w), 2);
            assert!(w.player(slot).unwrap().objects.mTechnologies.is_none());
        });
    }

    #[test]
    fn epochs_and_wonders_use_separate_unlock_rules() {
        let mut tree =
            crate::tech::nodes::EeTechTreeFields { mEndEpoch: 1, mEpochsBeforeWonders: 4, ..Default::default() };
        let range = || (42, tree.mStartEpoch, tree.mEndEpoch);
        let no_read = || -> (i32, i32, i32) { panic!("non-epoch read") };
        assert_eq!(unlock_epoch(3, ADD_EPOCH_BOUND, no_read), Epoch::Research);
        assert_eq!(unlock_epoch(3, 15, range), Epoch::Extend(42, 0, 3));
        assert_eq!(unlock_epoch(1, 15, range), Epoch::Available);
        assert_eq!(unlock_epoch(300, 15, no_read), Epoch::Research);
        allow_wonders(&mut tree, 0);
        assert_eq!(tree.mEpochsBeforeWonders, 4);
        allow_wonders(&mut tree, 4);
        assert_eq!(tree.mEpochsBeforeWonders, 0);
    }

    #[test]
    fn attack_time_uses_the_clock_without_borrowing_fields() {
        let mut fields = EeCpFields::default();
        let value = EeScenarioAiWrite {
            kind: aivar::EE_SCENARIO_AI_KIND_LONG,
            field: aivar::long::MAX_FLAME_THROWERS,
            long_value: 12,
            ..Default::default()
        };
        variable_edit(value).unwrap().apply(&mut fields);
        assert_eq!(fields.mMaxFlameThrowers, 12);
        let now = EeScenarioAiWrite {
            kind: EE_SCENARIO_AI_KIND_CALL,
            field: EE_SCENARIO_AI_CALL_NEXT_ATTACK_TIME_NOW,
            ..Default::default()
        };
        assert!(variable_edit(now).is_none());
    }

    #[test]
    fn toggles_and_favorites_update_only_the_chosen_setting() {
        let mut f = EeCpFields::default();
        let settings = [
            AiToggle::Cheating,
            AiToggle::Attack,
            AiToggle::Defense,
            AiToggle::Building,
            AiToggle::Exploration,
            AiToggle::IgnoreOthers,
            AiToggle::Gathering,
        ];
        for toggle in settings {
            ComputerEdit::Toggle(toggle, false).apply(&mut f);
        }
        for (i, toggle) in settings.into_iter().enumerate() {
            ComputerEdit::Toggle(toggle, true).apply(&mut f);
            let actual =
                [f.mIsCheating, f.mCanAttack, f.mCanDefend, f.mCanBuild, f.mCanExplore, f.mIgnoreOthers, f.mCanGather];
            assert_eq!(actual, std::array::from_fn(|j| i == j));
            ComputerEdit::Toggle(toggle, false).apply(&mut f);
        }
        f.mFavoriteAirType = 8;
        ComputerEdit::Favorites([(Favorite::Air, None), (Favorite::Land, Some(12)), (Favorite::Sea, Some(24))])
            .apply(&mut f);
        assert_eq!((f.mFavoriteAirType, f.mFavoriteLandType, f.mFavoriteSeaType), (8, 12, 24));
    }

    #[test]
    fn deferred_ai_effect_overrides_only_its_own_player_choice() {
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let source = store.new_element(ScenarioElementKind::Effects);
        let e = store.element_mut(source).unwrap().as_effect_mut().unwrap();
        e.mFields.mPlayer = 4;
        e.mFields.mIntValue1 = 39;
        queue_for_player(&mut store, manager, Some(source), 7);
        queue_for_player(&mut store, manager, Some(source), 9);
        store.manager_mut(manager).unwrap().fields.mB234 = true;
        queue_for_player(&mut store, manager, Some(source), 10);
        assert_eq!(store.element(source).unwrap().as_effect().unwrap().mFields.mPlayer, 4);
        store.remove_element(source);
        let pending = store.manager(manager).unwrap().lists.list(ScenarioElementKind::Pending).to_vec();
        assert_eq!(pending.len(), 2);
        for (id, choice) in pending.into_iter().zip([7, 9]) {
            assert_eq!(
                store.element(id).and_then(|e| e.as_effect()).map(|e| (e.mFields.mPlayer, e.mFields.mIntValue1)),
                Some((choice, 39))
            );
        }
        store.remove_manager(manager);
    }
}
