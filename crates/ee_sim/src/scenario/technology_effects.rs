//! Scenario changes to a player's technology tree and computer-player behavior.

use super::aivar::AiWrite;
use super::{effect_types::Favorite, kinds::AiToggle};
use crate::cp::fields::EeCpFields;
use crate::ids::{ClassId, PlayerId, TechnologyId};
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::tech::nodes::{active_tree, BoundTree};
use crate::tech_tree_ids::EETechKind;

#[derive(Clone, Copy)]
pub enum TechnologyChange {
    Grant,
    Remove,
}

pub trait TechnologyEffects {
    fn change_technology(&mut self, player: PlayerId, change: TechnologyChange, sim_world: &mut crate::World);
    fn computer_effect(&mut self, players: &[PlayerId], effect: ComputerEffect<'_>, sim_world: &mut crate::World);
}

/// Player choice, including its random draw and capture, precedes this edit.
#[derive(Clone, Copy)]
pub enum ComputerEffect<'a> {
    Toggle(AiToggle, bool),
    Favorites([(Favorite, Option<ClassId>); 3]),
    Variables { writes: &'a [AiWrite], deferred: bool },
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

fn unlock_epoch<T>(tech: TechnologyId, epoch_bound: i32, range: impl FnOnce() -> (T, i32, i32)) -> Epoch<T> {
    if tech.raw() >= epoch_bound {
        return Epoch::Research;
    }
    let (tree, start, end) = range();
    if end < tech.raw() {
        Epoch::Extend(tree, start, tech.raw())
    } else {
        Epoch::Available
    }
}

fn allow_wonders(tree: &mut crate::tech::nodes::EeTechTreeFields, kind: Option<EETechKind>) {
    if kind == Some(EETechKind::kTechKindWonder) {
        tree.epochs_before_wonders = 0;
    }
}

fn update_toggle(fields: &mut EeCpFields, toggle: AiToggle, on: bool) {
    match toggle {
        AiToggle::Active => unreachable!("activation runs the computer player's setter"),
        AiToggle::Cheating => fields.is_cheating = on,
        AiToggle::Attack => fields.can_attack = on,
        AiToggle::Defense => fields.can_defend = on,
        AiToggle::Building => fields.can_build = on,
        AiToggle::Exploration => fields.can_explore = on,
        AiToggle::IgnoreOthers => fields.ignore_others = on,
        AiToggle::Gathering => fields.can_gather = on,
    }
}

fn update_favorite(fields: &mut EeCpFields, slot: Favorite, class: ClassId) {
    match slot {
        Favorite::Air => fields.favorite_air_type = class,
        Favorite::Land => fields.favorite_land_type = class,
        Favorite::Sea => fields.favorite_sea_type = class,
    }
}

enum ComputerEdit {
    Toggle(AiToggle, bool),
    Favorites([(Favorite, Option<ClassId>); 3]),
    Variable(AiWrite),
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
            Self::Variable(write) => write.store(fields),
        }
    }

    #[cfg(not(test))]
    fn store(mut self, edit: &mut super::world_views::ScenarioEdit<'_, '_>, player: PlayerId) {
        if let Self::Favorites(choices) = &mut self {
            for (slot, class) in choices {
                *class = class.filter(|&class| edit.can_favor(*slot, class));
            }
        }
        if let Some(cp) = edit.player(player).and_then(|p| p.computer.as_deref_mut()) {
            self.apply(&mut cp.fields);
        }
    }
}

#[cfg(not(test))]
impl ComputerEffect<'_> {
    fn apply(
        self,
        mut edit: super::world_views::ScenarioEdit<'_, '_>,
        players: &mut std::slice::Iter<'_, PlayerId>,
        source: Option<ScenarioElementId>,
        options: Option<&crate::app::options_fields::EeAppOptionsFields>,
    ) -> Option<super::world_views::AttackPlan> {
        for &player in players {
            let Some(handle) = edit.computer_target(player) else { continue };
            match self {
                Self::Toggle(AiToggle::Active, on) => edit.activate_computer(handle, on),
                Self::Toggle(toggle, on) => ComputerEdit::Toggle(toggle, on).store(&mut edit, player),
                Self::Favorites(choices) => {
                    ComputerEdit::Favorites(choices).store(&mut edit, player);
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
fn variable_edit(write: AiWrite) -> Option<ComputerEdit> {
    (!matches!(write, AiWrite::NextAttackNow)).then_some(ComputerEdit::Variable(write))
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
    s.element_mut(copy).unwrap().as_effect_mut().unwrap().fields.player = player_choice;
    s.add_pending_copy(manager, Some(copy));
    s.remove_element(copy);
}

#[derive(Clone, Copy)]
pub(super) enum TechnologyPhase {
    Begin(TechnologyChange),
    Replaced,
    Extended,
}

pub(super) enum TechnologyAction {
    Extend(BoundTree, i32, i32),
    Research(BoundTree, TechnologyId),
    ReplaceQueued(Option<crate::ids::UnitClassHandle>),
    Obsolete(BoundTree, TechnologyId),
}

/// Validate all possible recipients before the live selector draws a player.
#[cfg(not(test))]
pub(super) fn installed_technology(world: &crate::World, effect: &super::fields::EeScenarioEffectFields) -> bool {
    let technology = TechnologyId::new(effect.technology);
    let store = world.tech();
    let index = store.epoch_of(technology);
    if technology.raw() < 0 || index < 0 {
        return false;
    }
    super::condition::PlayerChoice::installed_players(world, (effect.player as i32).into()).all(|player| {
        let Some(id) = player.objects.technologies else { return false };
        let Some(tree) = store.tree(id) else { return false };
        let Some(epoch) = tree.epoch(i64::from(index)) else { return false };
        let Some(node) = store.tree_get(id, technology) else { return false };
        let Some(data) = store.node_data(node) else { return false };
        if crate::tech::tree_objects::attached_player_in(world, id) != Some(player.handle())
            || store.node_data(epoch).is_none_or(|d| d.fields.id != TechnologyId::of_epoch(index))
            || store.fields(epoch).tree != Some(id)
            || store.fields(node).tree != Some(id)
            || data.fields.id != technology
        {
            return false;
        }
        let class = data.fields.unit_class;
        if data.fields.makes_unit {
            return class.filter(|&id| id != crate::ids::ClassId::default()).is_some_and(|id| {
                world.class(id).is_some()
                    && player.objects.upgrades.get(id.index()).and_then(|&h| world.upgrade(h)).is_some()
            });
        }
        true
    })
}

/// Re-read the effect and player after every epoch or queue callback.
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
            // (a scenario may name a technology that a mod left out)
            let node = world.tech().tree_get(id, technology)?;
            let data = &world.tech().node_data(node).expect("live node data").fields;
            if data.makes_unit {
                if let Some(class) = data.unit_class.and_then(|class| world.class(class)) {
                    return Some(TechnologyAction::ReplaceQueued(Some(class.as_handle())));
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
            (BoundTree::resolve(world, id), tree.start_epoch, tree.end_epoch)
        }) {
            Epoch::Extend(Some(tree), start, end) => return Some(TechnologyAction::Extend(tree, start, end)),
            Epoch::Research => true,
            Epoch::Available | Epoch::Extend(None, ..) => false,
        },
        TechnologyPhase::Extended => false,
    };
    let id = require_tree();
    let node = world.tech().tree_get(id, technology)?;
    crate::tech::nodes::grant_scenario_node(world, node, research);
    if !research {
        return None;
    }
    let store = world.tech_mut();
    let kind = store.node_data(node).expect("live node data").fields.kind();
    allow_wonders(store.tree_fields_mut(id), kind);
    Some(TechnologyAction::Research(BoundTree::resolve(world, id)?, technology))
}

fn change_technology(
    scene: super::world_views::ScenarioContext<'_>,
    source: Option<ScenarioElementId>,
    slot: PlayerId,
    change: TechnologyChange,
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
        fn change_technology(&mut self, player: PlayerId, change: TechnologyChange, sim_world: &mut crate::World) {
            let owner = self.scene.owner();
            change_technology(
                self.scene,
                self.ctx.effect(),
                player,
                change,
                |handle, class, sim_world| {
                    crate::units::uu_body::replace_queued_technology(
                        &mut crate::units::uu_body::game::Game::for_owner(owner),
                        handle,
                        class,
                        None,
                        sim_world,
                    )
                },
                sim_world,
            );
        }

        fn computer_effect(&mut self, players: &[PlayerId], effect: ComputerEffect<'_>, sim_world: &mut crate::World) {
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
    fn change_technology(&mut self, player: PlayerId, change: TechnologyChange, _sim_world: &mut crate::World) {
        let trace = match change {
            TechnologyChange::Grant => Trace::TechAdd,
            TechnologyChange::Remove => Trace::TechRemove,
        };
        self.record(trace, &[player.raw().into()]);
        self.record(Trace::AddPending, &[]);
    }
    fn computer_effect(&mut self, players: &[PlayerId], effect: ComputerEffect<'_>, sim_world: &mut crate::World) {
        use super::host::ScenarioRead;
        for &player in players {
            if self.read(ScenarioRead::PlayerExists(player), sim_world) == 0
                || self.record(Trace::PlayerIsHuman, &[player.raw().into()]) != 0
            {
                continue;
            }
            match effect {
                ComputerEffect::Toggle(toggle, on) => {
                    self.record(Trace::AiToggle, &[player.raw().into(), toggle as i64, i64::from(on)]);
                }
                ComputerEffect::Favorites(choices) => {
                    for (slot, class) in choices {
                        if let Some(class) = class {
                            self.record(Trace::AiFavorite, &[player.raw().into(), slot as i64, class.raw().into()]);
                        }
                    }
                }
                ComputerEffect::Variables { writes, deferred } => {
                    for _ in writes {
                        self.record(Trace::AiStore, &[player.raw().into()]);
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
    use crate::ids::FamilyId;
    use crate::scenario::{lists::ScenarioElementKind, store::ScenarioStore};

    #[test]
    fn borrowed_grant_preserves_the_obsolete_walk_capture_bytes() {
        let capture = |borrowed: bool| {
            let owner = crate::scenario::world_views::TestOwner::new();
            let (recording, node, tree) = owner.update(|w| {
                let s = w.tech_mut();
                let tree = s.new_tree();
                let node = s.new_node(true);
                let data = s.new_data();
                let f = s.fields_mut(node);
                f.tree = Some(tree);
                f.data = Some(data);
                f.epoch = 7;
                f.scen_editor_obsoleted = true;
                f.is_obsolete = true;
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
                        fields.epoch = 0;
                        fields.obsolete_epoch = count;
                    });
                    owner.update(|sim_world| tree.walk_in(&owner).set_editor_obsoleted(node, false, false, sim_world));
                    owner.update(|sim_world| tree.walk_in(&owner).set_obsolete(node, false, sim_world));
                }
            })
        };
        let bytes = capture(true);
        assert!(bytes.windows(4).any(|w| w == b"TNWK"));
        assert_eq!(bytes, capture(false));
    }

    #[test]
    fn a_grant_and_a_removal_change_the_tree_and_the_queues() {
        let owner = crate::scenario::world_views::TestOwner::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let (player, source, class, tree, node) = owner.update(|w| {
            let mut class = crate::world::UnitClass::new();
            class.fields.family = FamilyId::new(3);
            let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
            let source = w.scenario_mut().new_element(ScenarioElementKind::Effects);
            w.scenario_mut().element_mut(source).unwrap().as_effect_mut().unwrap().fields.technology = 0;
            let s = w.tech_mut();
            let tree = s.new_tree();
            let node = s.new_node(true);
            let data = s.new_data();
            let f = &mut s.data_mut(data).unwrap().fields;
            f.id = TechnologyId::new(0);
            f.kind = EETechKind::kTechKindWonder as i32;
            f.makes_unit = true;
            f.unit_class = Some(crate::ids::ClassId::new(1));
            let f = s.fields_mut(node);
            f.tree = Some(tree);
            f.data = Some(data);
            f.epoch = 7;
            f.is_researched = true;
            f.scen_editor_obsoleted = true;
            f.is_obsolete = true;
            let fields = s.tree_fields_mut(tree);
            fields.epochs_mut().push(node);
            fields.epochs_before_wonders = 3;
            let mut p = Box::new(crate::world::Player::new());
            p.objects.technologies = Some(tree);
            w.set_player(slot, p);
            (w.player_key(slot), source, class, tree, node)
        });
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.num_players = 2;
        let (manager, published) = owner.update(|world| {
            header.rts.players[1] = Some(world.player_mut(slot).unwrap().handle());
            let manager = world.scenario_mut().new_manager();
            header.fields.scenario_manager = Some(manager);
            (manager, header.publish_in(world))
        });
        let pending = |world: &crate::World| {
            world.scenario().manager(manager).unwrap().lists.list(ScenarioElementKind::Pending).len()
        };
        let scene = super::super::world_views::ScenarioContext { header: Some(published), ..owner.scene() };
        owner.update(|sim_world| {
            change_technology(
                scene,
                Some(source),
                PlayerId::new(1).unwrap(),
                TechnologyChange::Grant,
                |_, _, _sim_world| panic!("grant replaced a queued unit"),
                sim_world,
            )
        });
        owner.inspect(|w| {
            assert_eq!(pending(w), 1);
            let f = w.tech().fields(node);
            assert!(f.is_available && !f.scen_editor_obsoleted && !f.is_obsolete);
            assert_eq!((f.epoch, f.obsolete_epoch), (0, w.tech().epoch_count()));
            assert_eq!(w.tech().tree_fields(tree).epochs_before_wonders, 0);
        });
        owner.update(|sim_world| {
            change_technology(
                scene,
                Some(source),
                PlayerId::new(1).unwrap(),
                TechnologyChange::Remove,
                |handle, queued, _sim_world| {
                    assert_eq!((handle, queued), (player, Some(class)));
                    {
                        let w = &mut *_sim_world;
                        assert_eq!(pending(w), 1);
                        w.player_mut(slot).unwrap().objects.technologies = None;
                    }
                },
                sim_world,
            )
        });
        owner.inspect(|w| {
            assert_eq!(pending(w), 2);
            assert!(w.player(slot).unwrap().objects.technologies.is_none());
        });
    }

    #[test]
    fn epochs_and_wonders_use_separate_unlock_rules() {
        let mut tree =
            crate::tech::nodes::EeTechTreeFields { end_epoch: 1, epochs_before_wonders: 4, ..Default::default() };
        let range = || (42, tree.start_epoch, tree.end_epoch);
        let no_read = || -> (i32, i32, i32) { panic!("non-epoch read") };
        assert_eq!(unlock_epoch(TechnologyId::new(3), ADD_EPOCH_BOUND, no_read), Epoch::Research);
        assert_eq!(unlock_epoch(TechnologyId::new(3), 15, range), Epoch::Extend(42, 0, 3));
        assert_eq!(unlock_epoch(TechnologyId::new(1), 15, range), Epoch::Available);
        assert_eq!(unlock_epoch(TechnologyId::new(300), 15, no_read), Epoch::Research);
        allow_wonders(&mut tree, None);
        assert_eq!(tree.epochs_before_wonders, 4);
        allow_wonders(&mut tree, Some(EETechKind::kTechKindWonder));
        assert_eq!(tree.epochs_before_wonders, 0);
    }

    #[test]
    fn attack_time_uses_the_clock_without_borrowing_fields() {
        let mut fields = EeCpFields::default();
        let value = AiWrite::Long(|fields| &mut fields.max_flame_throwers, 12);
        variable_edit(value).unwrap().apply(&mut fields);
        assert_eq!(fields.max_flame_throwers, 12);
        assert!(variable_edit(AiWrite::NextAttackNow).is_none());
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
                [f.is_cheating, f.can_attack, f.can_defend, f.can_build, f.can_explore, f.ignore_others, f.can_gather];
            assert_eq!(actual, std::array::from_fn(|j| i == j));
            ComputerEdit::Toggle(toggle, false).apply(&mut f);
        }
        f.favorite_air_type = ClassId::new(8);
        ComputerEdit::Favorites([
            (Favorite::Air, None),
            (Favorite::Land, Some(ClassId::new(12))),
            (Favorite::Sea, Some(ClassId::new(24))),
        ])
        .apply(&mut f);
        assert_eq!([f.favorite_air_type, f.favorite_land_type, f.favorite_sea_type], [8, 12, 24].map(ClassId::new));
    }

    #[test]
    fn deferred_ai_effect_overrides_only_its_own_player_choice() {
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let source = store.new_element(ScenarioElementKind::Effects);
        let e = store.element_mut(source).unwrap().as_effect_mut().unwrap();
        e.fields.player = 4;
        e.fields.int_value1 = 39;
        queue_for_player(&mut store, manager, Some(source), 7);
        queue_for_player(&mut store, manager, Some(source), 9);
        store.manager_mut(manager).unwrap().fields.b234 = true;
        queue_for_player(&mut store, manager, Some(source), 10);
        assert_eq!(store.element(source).unwrap().as_effect().unwrap().fields.player, 4);
        store.remove_element(source);
        let pending = store.manager(manager).unwrap().lists.list(ScenarioElementKind::Pending).to_vec();
        assert_eq!(pending.len(), 2);
        for (id, choice) in pending.into_iter().zip([7, 9]) {
            assert_eq!(
                store.element(id).and_then(|e| e.as_effect()).map(|e| (e.fields.player, e.fields.int_value1)),
                Some((choice, 39))
            );
        }
        store.remove_manager(manager);
    }
}
