//! Scenario changes to a player's technology tree and computer-player behavior.

use super::aivar::{EeScenarioAiWrite, EE_SCENARIO_AI_CALL_NEXT_ATTACK_TIME_NOW, EE_SCENARIO_AI_KIND_CALL};
use super::effect_types::{AiToggle, Favorite};
use crate::cp::fields::EeCpFields;
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::tech::nodes::{active_tree, ActiveTree, BoundTree};
use crate::units::player::PlayerQuery;

pub trait TechnologyEffects {
    fn add_technology(&mut self, player: i32);
    fn remove_technology(&mut self, player: i32);
    fn queue_technology_effect(&mut self);
    fn player_is_human(&mut self, player: i32) -> bool;
    fn set_ai_toggle(&mut self, player: i32, toggle: AiToggle, on: bool);
    fn set_ai_favorite(&mut self, player: i32, slot: Favorite, class: u32);
    fn store_ai_variable(&mut self, player: i32, write: EeScenarioAiWrite);
    fn queue_ai_effect(&mut self, player_choice: u32);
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

/// The clock setter can re-enter the world. Never acquire a fields borrow for it.
fn apply_ai_write(
    write: EeScenarioAiWrite,
    next_attack_now: impl FnOnce(),
    update: impl FnOnce(&mut dyn FnMut(&mut EeCpFields)),
) {
    if write.kind == EE_SCENARIO_AI_KIND_CALL && write.field == EE_SCENARIO_AI_CALL_NEXT_ATTACK_TIME_NOW {
        next_attack_now();
    } else {
        update(&mut |fields| super::ai_store::store(fields, &write, &mut || {}));
    }
}

/// Preserve the temporary effect's allocation and lifetime. The pending list
/// takes a second, independent copy and may decline it while the manager is busy.
fn queue_for_player(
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
enum AddPhase {
    Begin,
    Extended,
    MediaLoaded,
}

enum AddAction {
    Extend(BoundTree, i32, i32),
    LoadMedia(i32),
    Research(BoundTree, i32),
}

/// Only resetting the epoch range or loading class media can change the
/// target before research. Re-resolve the effect and player after either.
fn advance_add(
    world: &mut crate::World,
    player: u64,
    source: Option<ScenarioElementId>,
    phase: AddPhase,
) -> Option<AddAction> {
    let effect = super::effect_bindings::effect_technology(world.scenario(), source);
    let technology = effect.unwrap_or_default();
    let id = active_tree(world, player).expect("the player's technology tree");
    let research = match phase {
        AddPhase::Begin => match unlock_epoch(technology, ADD_EPOCH_BOUND, || {
            let tree = world.tech().tree_fields(id);
            (BoundTree::resolve(world, id), tree.mStartEpoch, tree.mEndEpoch)
        }) {
            Epoch::Extend(Some(tree), start, end) => return Some(AddAction::Extend(tree, start, end)),
            Epoch::Research => true,
            Epoch::Available | Epoch::Extend(None, ..) => false,
        },
        AddPhase::Extended => false,
        AddPhase::MediaLoaded => true,
    };
    let node = world.tech().tree_get(id, technology).expect("the tree's tech node");
    if matches!(phase, AddPhase::MediaLoaded) {
        world.tech_mut().fields_mut(node).mIsUnitMediaLoaded = true;
    } else {
        crate::tech::nodes::grant_scenario_node(world, node, research);
        if !research {
            return None;
        }
        effect.expect("the running effect");
        let media = crate::tech::tree_objects::needed_unit_media(world, node);
        if let Some(class) = media.filter(|_| !world.tech().fields(node).mIsUnitMediaLoaded) {
            return Some(AddAction::LoadMedia(class));
        }
    }
    let store = world.tech_mut();
    let kind = store.node_data(node).expect("live node data").fields.mKind;
    allow_wonders(store.tree_fields_mut(id), kind);
    Some(AddAction::Research(BoundTree::resolve(world, id)?, technology))
}

fn add_technology(
    owner: &dyn crate::world::game_hooks::GameWorld,
    source: Option<ScenarioElementId>,
    player: impl Fn() -> u64,
    load_media: impl Fn(u64, i32),
) {
    let mut phase = AddPhase::Begin;
    loop {
        let handle = player();
        let Some(action) = owner.update(|world| advance_add(world, handle, source, phase)) else { return };
        phase = match action {
            AddAction::Extend(tree, start, end) => {
                tree.walk_in(owner).reset_epoch_range(start, end);
                AddPhase::Extended
            }
            AddAction::LoadMedia(class) => {
                load_media(handle, class);
                AddPhase::MediaLoaded
            }
            AddAction::Research(tree, technology) => {
                tree.walk_in(owner).research(technology, None);
                return;
            }
        };
    }
}

enum Removal {
    ReplaceQueued(u64),
    Obsolete(BoundTree, i32),
}

/// Only a queued unit replacement can change the tree before obsolescence.
fn remove_technology(
    owner: &dyn crate::world::game_hooks::GameWorld,
    source: Option<ScenarioElementId>,
    player: impl Fn() -> u64,
    replace_queued: impl FnOnce(u64, u64),
) {
    let mut replace = Some(replace_queued);
    loop {
        let handle = player();
        let action = owner.inspect(|world| {
            let technology = super::effect_bindings::effect_technology(world.scenario(), source).unwrap_or_default();
            if replace.is_some() {
                let p = crate::world::PlayerView::from_world_handle(world, handle).expect("a scenario player");
                let tree = p.player().objects.mTechnologies.expect("the player's technology tree");
                let node = world.tech().tree_get(tree, technology).expect("the tree's tech node");
                let data = &world.tech().node_data(node).expect("live node data").fields;
                if data.mMakesUnit {
                    if let Some(class) =
                        usize::try_from(data.mUnitClass).ok().and_then(|i| world.unit_classes().handle_at(i))
                    {
                        return Some(Removal::ReplaceQueued(class));
                    }
                }
            }
            Some(Removal::Obsolete(ActiveTree.read(world, handle)?, technology))
        });
        match action {
            Some(Removal::ReplaceQueued(class)) => replace.take().expect("first queued replacement")(handle, class),
            Some(Removal::Obsolete(tree, technology)) => {
                tree.walk_in(owner).make_obsolete(technology);
                return;
            }
            None => return,
        }
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::cp::player_game::{set_active_in, set_next_attack_time_in};
    use crate::scenario::{entry, host::EeScenarioHost};
    use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};

    impl<G: entry::ScenarioGame> TechnologyEffects for EeScenarioHost<'_, G> {
        fn add_technology(&mut self, player: i32) {
            let owner = self.scene.owner();
            add_technology(
                owner,
                entry::opt_elem_id(self.ctx.host().effect),
                || self.scene.player(player as usize).unwrap_or_default(),
                |handle, class| {
                    crate::units::upgrade_media::game::player_slot(
                        owner,
                        handle,
                        class as u32 as usize,
                        crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                    )
                },
            );
        }
        fn remove_technology(&mut self, player: i32) {
            let owner = self.scene.owner();
            remove_technology(
                owner,
                entry::opt_elem_id(self.ctx.host().effect),
                || self.scene.player(player as usize).unwrap_or_default(),
                |handle, class| {
                    crate::units::uu_body::replace_queued_technology(
                        &mut crate::units::uu_body::game::Game::for_owner(owner),
                        handle,
                        class,
                        100000,
                    )
                },
            );
        }

        fn queue_technology_effect(&mut self) {
            let source = entry::opt_elem_id(self.ctx.host().effect);
            entry::edit_current_scenario(self.scene, |s, manager| s.add_pending_copy(manager, source));
        }
        fn player_is_human(&mut self, player: i32) -> bool {
            let handle = self.scene.player(player as usize).unwrap_or_default();
            self.scene.owner().inspect(|w| kind_of(w, handle)) == EeUnitsPlayerKindTag::Human
        }
        fn set_ai_toggle(&mut self, player: i32, toggle: AiToggle, on: bool) {
            if toggle == AiToggle::Active {
                set_active_in(self.scene.owner(), self.scene.player(player as usize).unwrap_or_default(), on);
            } else {
                self.scene.edit_computer(player.into(), &mut |fields| update_toggle(fields, toggle, on));
            }
        }
        fn set_ai_favorite(&mut self, player: i32, slot: Favorite, class: u32) {
            self.scene.edit_computer(player.into(), &mut |fields| update_favorite(fields, slot, class));
        }
        fn store_ai_variable(&mut self, player: i32, write: EeScenarioAiWrite) {
            apply_ai_write(
                write,
                || {
                    let time = self.scene.view.map_or(0, |view| view.game_time() as u32);
                    set_next_attack_time_in(
                        self.scene.owner(),
                        self.scene.player(player as usize).unwrap_or_default(),
                        time,
                    );
                },
                |edit| self.scene.edit_computer(player.into(), edit),
            );
        }
        fn queue_ai_effect(&mut self, player_choice: u32) {
            let source = entry::opt_elem_id(self.ctx.host().effect);
            entry::edit_current_scenario(self.scene, |s, manager| queue_for_player(s, manager, source, player_choice));
        }
    }
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> TechnologyEffects for T {
    fn add_technology(&mut self, player: i32) {
        self.record(Trace::TechAdd, &[i64::from(player)]);
    }
    fn remove_technology(&mut self, player: i32) {
        self.record(Trace::TechRemove, &[i64::from(player)]);
    }
    fn queue_technology_effect(&mut self) {
        self.record(Trace::AddPending, &[]);
    }
    fn player_is_human(&mut self, player: i32) -> bool {
        self.record(Trace::PlayerIsHuman, &[i64::from(player)]) != 0
    }
    fn set_ai_toggle(&mut self, player: i32, toggle: AiToggle, on: bool) {
        self.record(Trace::AiToggle, &[i64::from(player), toggle as i64, i64::from(on)]);
    }
    fn set_ai_favorite(&mut self, player: i32, slot: Favorite, class: u32) {
        self.record(Trace::AiFavorite, &[i64::from(player), slot as i64, i64::from(class)]);
    }
    fn store_ai_variable(&mut self, player: i32, write: EeScenarioAiWrite) {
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
    fn queue_ai_effect(&mut self, player_choice: u32) {
        self.record(Trace::AddPendingPlayer, &[i64::from(player_choice)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::{aivar, lists::ScenarioElementKind, store};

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
                    tree.walk_in(&owner).make_available(node);
                    owner.update(|w| {
                        let count = w.tech().epoch_count();
                        let fields = w.tech_mut().fields_mut(node);
                        fields.mEpoch = 0;
                        fields.mObsoleteEpoch = count;
                    });
                    tree.walk_in(&owner).set_editor_obsoleted(node, false, false);
                    tree.walk_in(&owner).set_obsolete(node, false);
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
            (w.player_handle(slot), source, class, trees)
        });
        add_technology(
            &owner,
            Some(source),
            || player,
            |handle, index| {
                assert_eq!((handle, index), (player, 1));
                owner.update(|w| {
                    let f = w.tech().fields(original);
                    assert!(f.mIsAvailable && !f.mScenEditorObsoleted && !f.mIsObsolete);
                    assert_eq!((f.mEpoch, f.mObsoleteEpoch), (0, w.tech().epoch_count()));
                    assert!(!f.mIsUnitMediaLoaded);
                    w.player_mut(slot).unwrap().objects.mTechnologies = Some(second);
                });
            },
        );
        owner.inspect(|w| {
            assert!(!w.tech().fields(original).mIsUnitMediaLoaded);
            assert!(w.tech().fields(replacement).mIsUnitMediaLoaded);
            assert_eq!(w.tech().tree_fields(first).mEpochsBeforeWonders, 3);
            assert_eq!(w.tech().tree_fields(second).mEpochsBeforeWonders, 0);
        });
        remove_technology(
            &owner,
            Some(source),
            || player,
            |handle, queued| {
                assert_eq!((handle, queued), (player, class));
                owner.update(|w| w.player_mut(slot).unwrap().objects.mTechnologies = None);
            },
        );
        owner.inspect(|w| assert!(w.player(slot).unwrap().objects.mTechnologies.is_none()));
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
        apply_ai_write(value, || panic!("unexpected clock"), |edit| edit(&mut fields));
        assert_eq!(fields.mMaxFlameThrowers, 12);
        let now = EeScenarioAiWrite {
            kind: EE_SCENARIO_AI_KIND_CALL,
            field: EE_SCENARIO_AI_CALL_NEXT_ATTACK_TIME_NOW,
            ..Default::default()
        };
        let mut called = false;
        apply_ai_write(now, || called = true, |_| panic!("unexpected fields borrow"));
        assert!(called);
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
            update_toggle(&mut f, toggle, false);
        }
        for (i, toggle) in settings.into_iter().enumerate() {
            update_toggle(&mut f, toggle, true);
            let actual =
                [f.mIsCheating, f.mCanAttack, f.mCanDefend, f.mCanBuild, f.mCanExplore, f.mIgnoreOthers, f.mCanGather];
            assert_eq!(actual, std::array::from_fn(|j| i == j));
            update_toggle(&mut f, toggle, false);
        }
        for (slot, class) in [(Favorite::Air, 8), (Favorite::Land, 12), (Favorite::Sea, 24)] {
            update_favorite(&mut f, slot, class);
        }
        assert_eq!((f.mFavoriteAirType, f.mFavoriteLandType, f.mFavoriteSeaType), (8, 12, 24));
    }

    #[test]
    fn deferred_ai_effect_overrides_only_its_own_player_choice() {
        let owner = crate::scenario::world_views::fixture_scene(None).owner();
        let manager = store::new_manager(owner);
        let source = store::new_element(owner, ScenarioElementKind::Effects);
        store::with_effect_mut(owner, source, |e| {
            e.mFields.mPlayer = 4;
            e.mFields.mIntValue1 = 39;
        });
        crate::scenario::world_views::write_world(|world| {
            queue_for_player(world.scenario_mut(), manager, Some(source), 7)
        });
        crate::scenario::world_views::write_world(|world| {
            queue_for_player(world.scenario_mut(), manager, Some(source), 9)
        });
        store::with_manager_mut(owner, manager, |m| m.fields.mB234 = true);
        crate::scenario::world_views::write_world(|world| {
            queue_for_player(world.scenario_mut(), manager, Some(source), 10)
        });
        assert_eq!(store::with_effect(owner, source, |e| e.mFields.mPlayer), Some(4));
        store::remove_element(owner, source);
        let pending =
            store::with_manager(owner, manager, |m| m.lists.list(ScenarioElementKind::Pending).to_vec()).unwrap();
        assert_eq!(pending.len(), 2);
        for (id, choice) in pending.into_iter().zip([7, 9]) {
            assert_eq!(
                store::with_effect(owner, id, |e| (e.mFields.mPlayer, e.mFields.mIntValue1)),
                Some((choice, 39))
            );
        }
        store::remove_manager(owner, manager);
    }
}
