//! The walks over the game's own tree, and its transfer to and from a file.

use super::*;
use ee_base::fs::ResultCode as _;

/// A tree operation borrows the installed generation. The walk retains
/// only the tree ID when an event, interface or media callback can reenter.
pub(super) struct TreeMutation<'a> {
    pub(super) world: &'a mut crate::World,
    pub(super) id: TechTreeId,
}

impl<'a> TreeMutation<'a> {
    pub(super) fn new(world: &'a mut crate::World, id: TechTreeId) -> Self {
        Self { world, id }
    }

    pub(super) fn event(
        self,
        event: i32,
        id: TechnologyId,
        unit: Option<crate::ids::UnitId>,
    ) -> crate::scenario::event::PendingEvent {
        crate::scenario::event::PendingEvent::prepare(self.world, self.id, event, id, unit)
    }

    pub(super) fn refresh(self, change: TechRefresh) {
        change.apply(self.world, self.id)
    }

    /// Computer players must receive the epoch callback before the stat
    /// changes. Other players can finish the update in this borrow.
    #[cfg(not(test))]
    fn research_recipient(&mut self, id: TechnologyId) -> Option<crate::cp::player_game::EpochReached> {
        let player = crate::tech::tree_objects::tree_owner_in(self.world, self.id)?;
        if let Some(event) = crate::cp::player_game::EpochReached::begin(self.world, player, id) {
            return Some(event);
        }
        self.record_research(player);
        None
    }

    #[cfg(not(test))]
    fn record_research(&mut self, player: PlayerHandle) {
        crate::units::player_stats::series(player, Statistic::Research).raise_in(self.world, 1);
    }

    pub(super) fn record_progress(self, change: EpochProgress) {
        #[cfg(test)]
        let _ = change;
        #[cfg(not(test))]
        {
            let world = self.world;
            // A published roster slot alone cannot receive a staged tree's statistics.
            let player = crate::tech::tree_objects::attached_player_in(world, self.id);
            let series = crate::units::player_stats::series(player, Statistic::Epoch);
            match change {
                EpochProgress::Researched => series.raise_in(world, 1),
                EpochProgress::Set(0) => (),
                EpochProgress::Set(epoch) | EpochProgress::Reset { start: epoch, .. } => series.set_in(world, epoch),
            }
        }
    }
}

pub struct TreeWalk<'a> {
    pub(super) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(super) recording: std::sync::Arc<crate::app::capture::Recording>,
    pub(super) t: Tree,
    walks: crate::tech::capture_rec::Walks,
    epoch_steps: Vec<[i32; 2]>,
}

impl<'a> TreeWalk<'a> {
    pub(super) fn bind(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        id: TechTreeId,
        recording: std::sync::Arc<crate::app::capture::Recording>,
    ) -> Self {
        Self { owner, recording, t: Tree(id), walks: Default::default(), epoch_steps: Vec::new() }
    }
}

impl TreeRecords for TreeWalk<'_> {
    fn tree(&self) -> Tree {
        self.t
    }
    fn verify_failed(&mut self, line: i32, _sim_world: &mut crate::World) {
        ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", line as u32, "false");
    }
    fn read_store<R>(&self, f: impl FnOnce(&store::TechStore, &crate::World) -> R, sim_world: &crate::World) -> R {
        f(sim_world.tech(), sim_world)
    }
    fn write_store<R>(&mut self, f: impl FnOnce(&mut store::TechStore) -> R, sim_world: &mut crate::World) -> R {
        self.commit_node(|store| (f(store), NodeNotice::None), sim_world)
    }
}

impl TechHost for TreeWalk<'_> {
    fn active_recording(&self) -> Option<std::sync::Arc<crate::app::capture::Recording>> {
        self.recording.active().then(|| self.recording.clone())
    }
    fn research_node(
        &mut self,
        n: TechNodeId,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> ResearchResult {
        cap::research_node(self, self.t, n, unit, sim_world)
    }
    fn research_epoch(
        &mut self,
        e: TechNodeId,
        id: TechnologyId,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> ResearchResult {
        cap::research_epoch(self, self.t, e, id, unit, sim_world)
    }
    fn set_prerequisite(&mut self, n: TechNodeId, id: TechnologyId, sim_world: &mut crate::World) {
        cap::set_prerequisite(self, self.t, n, id, sim_world)
    }
    fn add_sol(&mut self, e: TechNodeId, sim_world: &mut crate::World) {
        cap::add_sol(self, self.t, e, sim_world)
    }
    fn update_availability(&mut self, e: TechNodeId, sim_world: &mut crate::World) {
        cap::update_availability(self, self.t, e, sim_world)
    }
    fn walk_begin(&mut self) {
        if self.recording.active() {
            self.walks.begin();
        }
    }
    fn walk_step(&mut self, id: TechnologyId, action: i32) {
        self.walks.step(id, action);
    }
    fn walk(
        &mut self,
        kind: i32,
        with_tree: bool,
        node: Option<TechNodeId>,
        a: i32,
        b: i32,
        result: i32,
        sim_world: &crate::World,
    ) {
        let steps = self.walks.finish();
        cap::walk(self, self.t, cap::Walk { kind, with_tree, node, a, b, result }, &steps, sim_world);
    }
    fn capture_epochs(&mut self, change: EpochChange, sim_world: &crate::World) {
        cap::epochs_record(self, self.t, change, sim_world)
    }
    fn begin_epoch_steps(&mut self, epoch: i32, sim_world: &crate::World) -> EpochWalk {
        let walk = self.read_store(
            |store, world| {
                let suppression = store.events.suppress();
                let fields = store.tree_fields(self.t.0);
                let slots = fields.epochs().len() as i32;
                // Compare published handles, including the two null slots before publication.
                let local = (0..slots).contains(&epoch)
                    && crate::world::WorldView::from_world(world).is_none_or(|view| {
                        view.player(fields.player_index as usize).map(|p| p.key())
                            == view.current_player().map(|p| p.key())
                    });
                EpochWalk { _suppression: suppression, slots, local }
            },
            sim_world,
        );
        self.epoch_steps.clear();
        walk
    }
    fn epoch_step(&mut self, step: i32, epoch: i32) {
        if self.recording.active() {
            self.epoch_steps.push([step, epoch]);
        }
    }
    fn capture_research(&mut self, epoch: i32, walk: EpochWalk, sim_world: &crate::World) {
        let steps = std::mem::take(&mut self.epoch_steps);
        cap::research_to_epoch_record(self, self.t, epoch, walk.local, &steps, sim_world)
    }
    fn commit_node<R>(
        &mut self,
        change: impl FnOnce(&mut store::TechStore) -> (R, NodeNotice),
        sim_world: &mut crate::World,
    ) -> R {
        let (result, pending) = self.owner.update_in(sim_world, |world| {
            let tree = TreeMutation::new(world, self.t.0);
            let (result, notice) = change(tree.world.tech_mut());
            let pending = match notice {
                NodeNotice::None => None,
                NodeNotice::EpochStatistic(change) => {
                    tree.record_progress(change);
                    None
                }
                NodeNotice::Refresh(change) => {
                    tree.refresh(change);
                    None
                }
                #[cfg(not(test))]
                NodeNotice::Event { event, id, unit } => Some(tree.event(event, id, unit)),
                #[cfg(test)]
                NodeNotice::Event { .. } => None::<crate::scenario::event::PendingEvent>,
            };
            (result, pending)
        });
        #[cfg(not(test))]
        if let Some(event) = pending {
            event.dispatch(self.owner, sim_world);
        }
        #[cfg(test)]
        let _ = pending;
        result
    }
    #[cfg(not(test))]
    fn show_epoch(&mut self, epoch: i32, sim_world: &mut crate::World) {
        if let Some(player) = crate::tech::tree_objects::attached_player_in(sim_world, self.t.0) {
            crate::tech::traits::show_epoch(self.owner, player, epoch, sim_world);
            let args = [sim_world.script_player(player), ScriptValue::Whole(epoch.into())];
            sim_world.announce(SimEvent::EpochAdvanced, &args);
        }
    }
    fn refresh(&mut self, change: TechRefresh, sim_world: &mut crate::World) {
        self.commit_node(|_| ((), NodeNotice::Refresh(change)), sim_world);
    }
    fn finish_research(&mut self, id: TechnologyId, node: Option<TechNodeId>, sim_world: &mut crate::World) {
        enum Pause {
            Outputs,
            #[cfg(not(test))]
            Enter(crate::cp::player_game::EpochReached),
        }
        let mut refresh = Some(if node.is_some() { TechRefresh::Group } else { TechRefresh::CurrentEpoch });
        let mut recipient = Some(id);
        #[cfg(not(test))]
        let mut completed: Option<crate::cp::player_game::EpochComplete> = None;
        while let Some(pause) = (|world: &mut crate::World| {
            let tree = &mut TreeMutation::new(world, self.t.0);
            if let Some(change) = refresh.take() {
                change.apply(tree.world, tree.id);
                if tree.world.has_outputs() {
                    return Some(Pause::Outputs);
                }
            }
            if let Some(id) = recipient.take() {
                #[cfg(not(test))]
                if let Some(event) = tree.research_recipient(id) {
                    return Some(Pause::Enter(event));
                }
                #[cfg(test)]
                tree.world.researched(id);
                if node.is_some() && tree.world.has_outputs() {
                    return Some(Pause::Outputs);
                }
            }
            #[cfg(not(test))]
            if let Some(event) = completed.take() {
                let player = event.finish(tree.world);
                tree.record_research(player);
                if node.is_some() && tree.world.has_outputs() {
                    return Some(Pause::Outputs);
                }
            }
            if let Some(node) = node {
                let f = tree.world.tech_mut().fields_mut(node);
                f.research_delay = tree::research_delay_after(f.research_delay);
            }
            None
        })(sim_world)
        {
            match pause {
                Pause::Outputs => self.owner.flush_outputs_in(sim_world),
                #[cfg(not(test))]
                Pause::Enter(event) => completed = Some(event.enter(self.owner, sim_world)),
            }
        }
        #[cfg(not(test))]
        if sim_world.hears(SimEvent::ResearchCompleted) {
            if let Some(player) = crate::tech::tree_objects::attached_player_in(sim_world, self.t.0) {
                let args = [sim_world.script_player(player), ScriptValue::Whole(id.raw().into())];
                sim_world.announce(SimEvent::ResearchCompleted, &args);
            }
        }
    }
    fn finish_obsolete(&mut self, sim_world: &mut crate::World) {
        TechRefresh::Group.apply(sim_world, self.t.0);
        self.owner.flush_outputs_in(sim_world);
    }
}

/// The concrete player archive transfers only file primitives through
/// the file. Its memory and disk backends never invoke simulation callbacks.
/// Generic TechFile users can still reacquire their records between fields.
pub(super) struct Archive<'f> {
    pub(super) tree: Tree,
    pub(super) file: &'f mut ee_base::fs::GameFile,
}

impl TreeRecords for Archive<'_> {
    fn tree(&self) -> Tree {
        self.tree
    }
    fn verify_failed(&mut self, line: i32, _sim_world: &mut crate::World) {
        ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", line as u32, "false");
    }
    fn read_store<R>(&self, f: impl FnOnce(&store::TechStore, &crate::World) -> R, sim_world: &crate::World) -> R {
        f(sim_world.tech(), sim_world)
    }
    fn write_store<R>(&mut self, f: impl FnOnce(&mut store::TechStore) -> R, sim_world: &mut crate::World) -> R {
        f(sim_world.tech_mut())
    }
}

impl TechFile for Archive<'_> {
    fn read_long(&mut self, value: &mut i32, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::read_long(self.file, value).code()
    }
    fn read_bool(&mut self, value: &mut bool, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::read_bool(self.file, value).code()
    }
    fn write_long(&mut self, value: i32, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::write_long(self.file, value).code()
    }
    fn write_bool(&mut self, value: bool, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::write_bool(self.file, value).code()
    }
}

// Each top-level mutation starts with empty capture state. Nested operations
// keep using that same host so capture depth and callbacks stay ordered.
impl TreeWalk<'_> {
    pub fn research_node_now(mut self, node: TechNodeId, sim_world: &mut crate::World) -> ResearchResult {
        let t = self.t;
        cap::research_node(&mut self, t, node, None, sim_world)
    }
    pub fn set_editor_obsoleted(mut self, node: TechNodeId, value: bool, recurse: bool, sim_world: &mut crate::World) {
        node_set_editor_obsoleted(&mut self, node, value, recurse, sim_world);
    }
    pub fn set_obsolete(mut self, node: TechNodeId, value: bool, sim_world: &mut crate::World) {
        node_set_obsolete(&mut self, node, value, sim_world);
    }
    pub(crate) fn make_available(mut self, node: TechNodeId, sim_world: &mut crate::World) {
        node_make_available(&mut self, node, sim_world);
    }
    #[cfg(not(test))]
    pub(crate) fn research_epoch_kind(mut self, epoch: TechNodeId, kind: EETechKind, sim_world: &mut crate::World) {
        epoch_research_kind(&mut self, epoch, kind, true, sim_world);
    }
    pub fn research(mut self, id: TechnologyId, researcher: Option<crate::ids::UnitId>, sim_world: &mut crate::World) {
        let t = self.t;
        cap::research(&mut self, t, id, researcher, sim_world);
    }
    pub fn set_epoch(mut self, epoch: i32, sim_world: &mut crate::World) {
        let t = self.t;
        tree_set_epoch(&mut self, t, epoch, sim_world);
    }
    pub fn advance_epoch(mut self, sim_world: &mut crate::World) {
        let t = self.t;
        tree_advance_epoch(&mut self, t, sim_world);
    }
    pub fn reset_epoch_range(mut self, start: i32, end: i32, sim_world: &mut crate::World) {
        let t = self.t;
        tree_reset_epoch_range(&mut self, t, start, end, sim_world);
    }
    pub fn apply_saved_state(mut self, apply_obsoleted: bool, apply_research: bool, sim_world: &mut crate::World) {
        let t = self.t;
        #[cfg(not(test))]
        {
            if let Some(player) = crate::tech::tree_objects::attached_player_in(sim_world, t.0) {
                crate::tech::traits::restore(self.owner, player, sim_world);
            }
        }
        tree_apply_saved_state(&mut self, t, apply_obsoleted, apply_research, sim_world);
    }
    #[cfg(not(test))]
    pub(crate) fn set_node_available(mut self, id: TechnologyId, on: bool, sim_world: &mut crate::World) {
        tree_set_node_available(&mut self, id, on, sim_world);
    }
    pub(crate) fn make_obsolete(mut self, id: TechnologyId, sim_world: &mut crate::World) {
        let t = self.t;
        tree_make_obsolete(&mut self, t, id, sim_world);
    }
    pub(crate) fn require(mut self, id: TechnologyId, prerequisite: TechnologyId, sim_world: &mut crate::World) {
        tree_set_prerequisite(&mut self, id, prerequisite, sim_world);
    }
}
