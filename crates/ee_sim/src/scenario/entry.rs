//! The scenario manager's C++ methods whose bodies were glue around a Rust call, whole in Rust: the capture records'
//! wrappers (`Evaluate`, `Execute`, `SetPlayerAttribute`, `ExpandTokens`, `FindPlacement`, the area queries,
//! `EEChangeUnit`, the manager's `Load`), the host contexts and stream tables each built (`EESMHostContext`,
//! `EESMStream`, the list and round hosts), the elements' `Load`/`Save`, `Copy`, `ReplaceUnit`, `SetName`,
//! `SetParent`, the area's methods and the manager's list entries. Scenario records and capture streams use
//! the simulation's world and scenario store.
//!
//! Each composition keeps the C++'s order of calls (the capture's seed before the run, the record after it).

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

/// Frequency and input count remain fixed during a scenario round. The
/// processed count contributes to the SMEW diagnostic checksum.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScenarioPhysics {
    pub ticks_per_second: u32,
    pub processed: u32,
}

/// Records and preference inputs for one scenario operation.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeScenarioHostContext {
    pub condition: *mut c_void,
    pub unit: *mut c_void,
    pub effect: *mut c_void,
    pub object: *mut c_void,
    pub difficulty: i32,
}

impl Default for EeScenarioHostContext {
    fn default() -> Self {
        let n = std::ptr::null_mut();
        EeScenarioHostContext { condition: n, unit: n, effect: n, object: n, difficulty: 0 }
    }
}

/// `IDS_SE_MAP_NONE` ("<NONE>"): a media name meaning no file.
pub const EE_SCENARIO_IDS_SE_MAP_NONE: u16 = 20009;

/// A media kind's folder and its two extensions (`GetMediaFile`: 0 movie, 1 sound, 2 map picture).
pub fn media_folder(kind: usize) -> (&'static str, [&'static str; 2]) {
    [("Movies\\", [".bik", ".bik"]), ("Sounds\\", [".wav", ".mp3"]), ("Scenarios\\", [".jpg", ".jpg"])][kind]
}

/// `GetMediaFile`'s search: no file for a name of `none` or empty; else the first of the two names found in the
/// folder (`find(path)` true when found), as found or, with `prefix`, with the campaign's prefix before its name;
/// `Err(first name)` when neither is found.
pub fn media_file(
    name: &str,
    none: &str,
    kind: usize,
    prefix: Option<&str>,
    find: &mut dyn FnMut(&str) -> bool,
) -> Result<Option<String>, String> {
    if name == none || name.is_empty() {
        return Ok(None);
    }
    let (folder, extensions) = media_folder(kind);
    let files = [format!("{name}{}", extensions[0]), format!("{name}{}", extensions[1])];
    for f in &files {
        let path = format!("{folder}{f}");
        if find(&path) {
            return Ok(Some(match prefix {
                Some(p) => format!("{folder}{p}{f}"),
                None => path,
            }));
        }
    }
    Err(files[0].clone())
}

/// The capture's wrapper of a run (the C++'s `if (!Active()) return run(); seed; r = run(); record(r, seed)`).
pub fn captured<R: Copy>(
    active: bool,
    seed: &mut dyn FnMut() -> u32,
    run: &mut dyn FnMut() -> R,
    record: &mut dyn FnMut(R, u32),
) -> R {
    if !active {
        return run();
    }
    let s = seed();
    let r = run();
    record(r, s);
    r
}

/// Read the manager alongside its store without re-entering global World access.
pub(crate) fn current_manager_in(world: &crate::World) -> Option<crate::ids::ScenarioManagerId> {
    let view = crate::world::view::WorldView::from_world(world)?;
    crate::ids::ScenarioManagerId::from_raw(view.fields().get().mScenarioManager as usize as u64)
}

/// The scenario manager's areas as the continent manager's `BuildRegions` reads them (`EEAIContinentManager`:
/// for each area, [`crate::scenario::area_fields::region_input`]), with their ids; empty without a manager.
pub fn region_inputs(world: &crate::World) -> (Vec<crate::astar::manager::EeScenarioArea>, Vec<i32>) {
    use crate::scenario::{area_fields, lists};
    let store = world.scenario();
    let Some(manager) = current_manager_in(world).and_then(|id| store.manager(id)) else {
        return Default::default();
    };
    manager
        .lists
        .list(lists::ScenarioElementKind::Areas)
        .iter()
        .map(|&area| {
            let fields = store.element(area).and_then(|element| element.as_area()).map(|a| &a.mFields);
            area_fields::region_input(fields)
        })
        .unzip()
}

#[cfg(not(test))]
pub use game::*;

#[cfg(not(test))]
pub mod game {
    use std::ffi::c_void;

    use super::*;
    use crate::app::capture_record::Record;
    use crate::scenario::area;
    use crate::scenario::host::EeScenarioHost;
    use crate::scenario::lists;
    use crate::scenario::round::EeScenarioRoundHost;
    use crate::scenario::sm_capture::{self, AreaResult};
    use crate::scenario::sm_capture_game as cap;
    use crate::scenario::stream::{manager_load_in, manager_save_in};
    use crate::scenario::{cinematic, objeval, placement};
    use crate::units::game_over::{BeforeScenario, VictoryCheck};
    use std::ops::ControlFlow::{self, Break, Continue};

    /// Presentation commands use the same arena and shared records as their scenario.
    #[derive(Clone, Copy)]
    pub struct ScenarioSession<'w> {
        pub owner: &'w dyn crate::world::game_hooks::GameWorld,
        pub shared: &'w crate::world::game_hooks::SharedWorld,
    }

    impl<'w> v::ScenarioContext<'w> {
        pub(crate) fn round(self) -> EeScenarioRoundHost<'w> {
            EeScenarioRoundHost::new(self.manager().expect("live manager"), None, self)
        }
    }
    /// Retain only the caller's published view over callbacks. Resolve the current
    /// manager anew even when a preceding operation used the same world.
    pub fn end_current_cinematic(owner: &dyn crate::world::game_hooks::GameWorld, view: crate::world::WorldView<'_>) {
        let scene = v::ScenarioContext { owner: Some(owner), ..v::ScenarioContext::from(view) };
        cinematic::end_cinematic(&mut scene.round());
    }
    fn elem_id(p: *mut c_void) -> crate::ids::ScenarioElementId {
        crate::ids::ScenarioElementId::from_raw(p as usize as u64).expect("live scenario element id")
    }
    pub(crate) fn opt_elem_id(p: *mut c_void) -> Option<crate::ids::ScenarioElementId> {
        crate::ids::ScenarioElementId::from_raw(p as usize as u64)
    }
    pub(crate) fn elem_ptr(id: crate::ids::ScenarioElementId) -> *mut c_void {
        core::ptr::with_exposed_provenance_mut(id.to_raw() as usize)
    }
    pub(crate) fn area_state(scene: v::ScenarioContext<'_>, index: u32) -> Option<(bool, bool)> {
        scene.records(|records| {
            let lists = records.current_lists();
            let area = &lists.area(index as usize)?.mFields;
            Some((area.is_unset(), area.is_off_map()))
        })
    }

    use crate::scenario::{cinematic::Cinematic, manager_compose as mc, round, world_views as v};
    impl Cinematic for EeScenarioRoundHost<'_> {
        fn in_cinematic(&mut self) -> bool {
            self.world().in_cinematic()
        }
        fn set_in_cinematic(&mut self, enabled: bool) {
            v::set_in_cinematic(self.world(), enabled)
        }
        fn transition<R>(&mut self, step: impl FnOnce(&mut cinematic::Transition<'_, '_>) -> R) -> R {
            self.scene.edit(|edit| step(&mut edit.transition(self.manager)))
        }
        fn num_players(&mut self) -> u32 {
            self.world().num_players() as u32
        }
        fn restore_camera(&mut self) {
            use crate::world::outputs::{Output, ScenarioCamera};
            self.scene.owner().deliver_immediate(Output::ScenarioCamera(ScenarioCamera::Restore(self.manager)));
        }
        fn restore_game_speed(&mut self) {
            let speed = self.world().fields().get().mSavedGameSpeed;
            self.scene.change_speed(speed);
        }
        fn save_game_speed(&mut self) {
            let view = self.world();
            let speed = view.game_speed();
            v::put_rec(view.fields(), |fields| fields.mSavedGameSpeed = speed);
        }
        fn save_camera(&mut self) {
            use crate::world::outputs::{Output, ScenarioCamera};
            self.scene.owner().deliver_immediate(Output::ScenarioCamera(ScenarioCamera::Save(self.manager)));
        }
        fn unselect(&mut self, index: u32) {
            crate::units::player_body::unselect_all_units(
                &mut crate::units::group_host::GameGroups::for_owner(self.scene.owner()),
                self.world().player(index as usize).map(|p| p.handle()).unwrap_or(0),
            );
        }
        fn copy_selection(&mut self, index: u32) {
            let mut pending = None;
            while let Some(last) = self.transition(|state| state.copy_selection(index as usize, &mut pending)) {
                last.finish(self.scene.owner());
            }
        }
    }
    impl objeval::ObjectHost for EeScenarioHost<'_> {
        fn advance(&mut self, scan: &mut objeval::Scan, resume: objeval::Resume) -> objeval::Boundary {
            let id = elem_id(self.ctx.host().object);
            self.scene.edit(|edit| edit.evaluate_object(id, scan, resume, self.scene.capturing()))
        }

        fn shuffle(&mut self, items: &mut [u32]) {
            crate::units::uu_direct::ai_random_shuffle(items, |low, high| self.scene.draw(low, high));
        }
    }

    pub(crate) fn host_object(
        scene: v::ScenarioContext<'_>,
        index: i32,
    ) -> Option<crate::scenario::fields::EeScenarioObjectFields> {
        scene.records(|records| records.current_lists().object(index as u32 as usize).map(|o| o.mFields))
    }

    fn host<'a>(ctx: &'a mut EeScenarioHostContext, scene: v::ScenarioContext<'a>) -> EeScenarioHost<'a> {
        EeScenarioHost { ctx: crate::scenario::host::ScenarioHostTarget::Host(ctx), scene }
    }
    fn with_run(e: *mut c_void, scene: v::ScenarioContext<'_>, f: impl FnOnce(&mut EeScenarioHost<'_>)) {
        let mut run = crate::scenario::run_state::EeScenarioRun::new(e);
        let mut h = EeScenarioHost { ctx: crate::scenario::host::ScenarioHostTarget::Run(&mut run), scene };
        f(&mut h);
    }

    // SAFETY (every entry below): the C++ member passes its live `this` and its arguments as its own declaration
    // names them, on the thread that owns the object; no Rust reference lives across a call back into the C++.

    // --------------------------------------------------------------------------------------- the condition
    pub(in crate::scenario) fn resolve_condition(
        scene: v::ScenarioContext<'_>,
        difficulty: i32,
        id: crate::ids::ScenarioElementId,
        seed: Option<u32>,
        evaluation: crate::scenario::condition::Evaluation,
    ) -> bool {
        let mut ctx = EeScenarioHostContext { difficulty, ..Default::default() };
        let result = evaluation.resolve(&mut host(&mut ctx, scene));
        if let Some(seed) = seed {
            cap::ee_scenario_cap_condition(scene, id, result, seed);
        }
        result
    }

    // ------------------------------------------------------------------------------------------ the object
    /// `EESMObject::Evaluate` (with the SMOB record).
    pub(crate) fn evaluate_indexed(scene: v::ScenarioContext<'_>, index: u32, include_dead: bool) -> Option<bool> {
        evaluate_selected(scene, include_dead, |records, seed| {
            Some((objeval::Start::at(&records.current_lists(), index, seed)?, ()))
        })
        .map(|(result, ())| result)
    }

    /// Resolve token IDs, dialogue speakers or indexed objects together with
    /// their first scan. Resume outside the edit for draws and nested effects.
    pub(in crate::scenario) fn evaluate_selected<T>(
        scene: v::ScenarioContext<'_>,
        include_dead: bool,
        select: impl FnOnce(v::ScenarioRecords<'_>, Option<u32>) -> Option<(objeval::Start, T)>,
    ) -> Option<(bool, T)> {
        let seed = scene.capturing().then(|| scene.seed());
        let objeval::Evaluation { start, scan, boundary, inputs } =
            scene.edit(|edit| edit.start_scan(include_dead, seed, select))?;
        let mut ctx = EeScenarioHostContext { object: elem_ptr(start.id), ..Default::default() };
        let mut h = host(&mut ctx, scene.for_object());
        let result = objeval::finish(&mut h, scan, boundary);
        if let Some(before) = start.before {
            cap::ee_scenario_cap_object_end(scene, start.id, include_dead, result, &before);
        }
        Some((result, inputs))
    }

    /// `EESMObject::PickUnitType`.
    pub(crate) fn pick_object_type(scene: v::ScenarioContext<'_>, index: u32) -> i32 {
        let pick = scene.records(|records| records.class_pick(&records.current_lists(), index));
        scene.choose_class(pick)
    }

    /// `EESMObject::FindPlacement` (with the SMFP record; a retry is the whole call again without the random try).
    pub(crate) fn find_placement(
        scene: v::ScenarioContext<'_>,
        search: placement::Search,
        unit_type: u32,
        point: &mut ee_base::math::types::Ge2DPoint,
    ) -> bool {
        let mut location = [point.x, point.y];
        let found = attempt_placement(scene, search, unit_type, &mut location, true);
        [point.x, point.y] = location;
        found
    }

    fn attempt_placement(
        scene: v::ScenarioContext<'_>,
        search: placement::Search,
        unit_type: u32,
        location: &mut [f32; 2],
        random: bool,
    ) -> bool {
        let seed = scene.capturing().then(|| scene.seed());
        let mut ctx = EeScenarioHostContext::default();
        let mut h = host(&mut ctx, scene);
        let result =
            placement::find_placement(&mut h, &search.fields, search.area.as_ref(), unit_type, random, location);
        let found = if result == placement::EE_SCENARIO_PLACEMENT_RETRY {
            let retry = scene.records(|records| placement::Search::read(&records.lists(), search.object));
            attempt_placement(scene, retry, unit_type, location, false)
        } else {
            result == placement::EE_SCENARIO_PLACEMENT_FOUND
        };
        if let Some(seed) = seed {
            let position = if found { *location } else { [0., 0.] };
            cap::ee_scenario_cap_placement(scene, search.object, unit_type, random, found, position, seed);
        }
        found
    }

    /// Rename the object and the generated conditions of the published manager.
    pub fn object_set_name_for(world: &mut crate::World, id: crate::ids::ScenarioElementId, name: &[u8]) {
        let manager = current_manager_in(world);
        lists::set_object_name(world.scenario_mut(), manager, id, name);
    }

    pub fn object_set_parent_for(world: &mut crate::World, id: crate::ids::ScenarioElementId, parent: i32) {
        let manager = current_manager_in(world);
        lists::set_parent(world.scenario_mut(), manager, id, parent);
    }

    /// `EEChangeUnit` (with the SMCU record: the unit read again by id after, as a kill may free it).
    pub(crate) fn ee_scenario_en_change_unit(
        scene: v::ScenarioContext<'_>,
        target: crate::scenario::unit_change::UnitIdentity,
        change: crate::scenario::effect_types::AttributeChange,
        maximum: u32,
        random: bool,
    ) {
        let seed = if scene.capturing() { scene.seed() } else { 0 };
        let mut h = crate::scenario::host_native::LiveChange::new(scene, target.handle);
        crate::scenario::unit_change::change_unit(&mut h, change, maximum, random);
        capture_change(scene, target.id, change, maximum, random, seed);
    }

    pub(in crate::scenario) fn apply_attributes(
        scene: v::ScenarioContext<'_>,
        targets: crate::scenario::unit_effects::AttributeTargets,
        change: crate::scenario::effect_types::AttributeChange,
    ) {
        let mut walk = crate::scenario::unit_effects::AttributeWalk::new(targets, change);
        while !walk.finished() {
            let recording = scene.capturing();
            let seed = if recording { scene.seed() } else { 0 };
            let Some((target, next)) = scene.edit(|edit| edit.apply_attributes(&mut walk, recording)) else { break };
            let mut h = crate::scenario::host_native::LiveChange::new(scene, target.handle);
            crate::scenario::unit_change::resume_change(&mut h, next);
            capture_change(scene, target.id, change, 0, false, seed);
        }
    }

    fn capture_change(
        scene: v::ScenarioContext<'_>,
        id: i32,
        change: crate::scenario::effect_types::AttributeChange,
        maximum: u32,
        random: bool,
        s: u32,
    ) {
        let crate::scenario::effect_types::AttributeChange { attribute, percent, amount: minimum, mode } = change;
        if scene.capturing() {
            let args: [i32; 7] = [attribute as i32, percent as i32, id, minimum, maximum as i32, random as i32, mode];
            let after = u32::try_from(id).ok().map(crate::world::unit::UnitKey::PlayerBucket);
            cap::ee_scenario_cap_unit_change(
                scene,
                crate::scenario::sm_capture::ChangeTarget::Unit(after),
                &args,
                s,
                crate::save_versions::CURRENT,
            );
        }
    }

    /// A single manager update. No manager or arena borrow survives a
    /// presentation, a trigger evaluation or a timed effect.
    pub struct Round<'w> {
        host: EeScenarioRoundHost<'w>,
        schedule: round::Schedule,
        before: Option<BeforeScenario>,
        offline_manager: Option<crate::ids::ScenarioManagerId>,
    }

    enum Boundary {
        Present(round::RoundAction),
        Check(VictoryCheck),
        Resolved(i64),
    }

    impl<'w> Round<'w> {
        /// Snapshot the campaign prefix at the same boundary as the tick inputs.
        pub fn with_sound_prefix(mut self, prefix: &'w [u8]) -> Self {
            self.host.scene.inputs.sound_prefix = prefix;
            self
        }

        /// Preserve the host frequency independently of scenario speed changes.
        pub fn with_physics(mut self, physics: ScenarioPhysics) -> Self {
            self.host.scene.physics = Some(physics);
            self
        }

        /// Assemble capture before the world is released, including any
        /// trigger that just returned from a reentrant condition callback.
        fn advance(&mut self, world: &mut crate::World) -> (round::Work, sm_capture::RoundRecords) {
            let scene = self.host.scene;
            // Sample once, before the first dialog, camera or effect. Ending
            // a cinematic can expose a result already set on entry.
            self.before.get_or_insert_with(|| BeforeScenario::read(world, self.host.manager, scene.cinematic()));
            let (work, trigger) = self.host.resume(world, &mut self.schedule);
            let mut capture = if matches!(work, round::Work::CompletedRound) && scene.capturing() {
                sm_capture::round_in(
                    world,
                    &mut cap::Files,
                    self.host.manager,
                    scene.view,
                    crate::save_versions::CURRENT,
                )
            } else {
                sm_capture::RoundRecords::default()
            };
            capture.trigger = trigger;
            (work, capture)
        }

        /// Drive gameplay to the next presentation boundary. Publish SMTE,
        /// optional SMSV and SMUP outside the borrow and before checking
        /// for a cinematic exit or selecting further work.
        /// Resume after each presentation request until the single result
        /// check is returned. The caller must drive that check to completion.
        pub fn run(&mut self) -> ControlFlow<VictoryCheck, round::RoundAction> {
            match self.drive() {
                Boundary::Present(action) => Continue(action),
                Boundary::Check(check) => Break(check),
                Boundary::Resolved(_) => unreachable!("only the offline driver resolves the result"),
            }
        }

        fn result(&mut self) -> VictoryCheck {
            let manager = self.host.scene.manager().or(self.offline_manager).expect("live scenario manager");
            let before = self.before.take().expect("one result check per round");
            before.after(manager, self.host.world().into())
        }

        fn drive(&mut self) -> Boundary {
            use round::{RoundAction, Work};
            let scene = self.host.scene;
            let offline = self.offline_manager.is_some();
            loop {
                // An exit callback can replace the manager or expose a hidden result.
                if !offline && self.schedule.finished() {
                    return Boundary::Check(self.result());
                }
                let work = scene.owner().update(|world| loop {
                    if self.schedule.finished() {
                        return Break(self.result().resolve_offline(world));
                    }
                    let (work, capture) = self.advance(world);
                    // Idle ticks and offline camera steps have no callback. Keep
                    // the borrow through the ending check when nothing is pending.
                    if !world.has_outputs() && capture.is_empty() {
                        match work {
                            Work::Idle | Work::CompletedRound => continue,
                            Work::Camera | Work::Finished { exit_cinematic: false } if offline => continue,
                            _ => {}
                        }
                    }
                    return Continue((work, capture));
                });
                let (work, capture) = match work {
                    Break(result) => return Boundary::Resolved(result),
                    Continue(next) => next,
                };
                capture.publish(scene.recording.expect("live scenario recording"));
                match work {
                    Work::Dialog => return Boundary::Present(RoundAction::Dialog),
                    Work::Camera if offline => {}
                    Work::Camera => return Boundary::Present(RoundAction::Camera),
                    Work::Trigger(trigger) => self.schedule.start_trigger(trigger, scene),
                    Work::TriggerCall(call) => self.schedule.resume_trigger(scene, self.host.difficulty(), call),
                    Work::Timed(effect, cinematic) => execute_effect(scene, effect, cinematic),
                    Work::EndCinematic { manager, elapsed } => {
                        cinematic::finish_end(&mut EeScenarioRoundHost::new(manager, None, scene), elapsed)
                    }
                    Work::Weather(Some(change)) => {
                        crate::scenario::player_effects::finish_weather(scene.owner(), change)
                    }
                    Work::Weather(None) => {}
                    Work::Finished { exit_cinematic: true } => cinematic::exit_cinematic(&mut self.host),
                    Work::Idle | Work::CompletedRound | Work::Finished { exit_cinematic: false } => {}
                }
            }
        }
    }

    // ------------------------------------------------------------------------------------------ the effect
    /// `EESMEffect::SetPlayerAttribute` (with the SMPA record).
    pub(crate) fn set_player_attribute(
        scene: v::ScenarioContext<'_>,
        source: Option<crate::ids::ScenarioElementId>,
        player: i32,
        request: crate::scenario::player::SetAttribute,
    ) {
        use crate::scenario::player::{Plan, SetAttribute};
        let SetAttribute { attribute, mode, amount } = request;
        let mut run = || match request.plan(scene.view, player) {
            Plan::Skip => {}
            Plan::RandomResource => {
                let attribute = scene.draw(2, 6) as u32;
                set_player_attribute(scene, source, player, SetAttribute { attribute, ..request });
            }
            Plan::AllResources => {
                for attribute in 2..=6 {
                    set_player_attribute(scene, source, player, SetAttribute { attribute, ..request });
                }
            }
            Plan::Apply(change) => scene.edit(|edit| edit.attribute(player, source, change)),
        };
        captured(scene.capturing(), &mut || scene.seed(), &mut run, &mut |(), s| {
            cap::ee_scenario_cap_player_attribute(
                scene,
                player,
                attribute,
                mode,
                amount,
                s,
                crate::save_versions::CURRENT,
            )
        });
    }

    /// The scheduler selected the ID and fields together. Execute outside
    /// its borrow and resolve the live element again during capture.
    pub(crate) fn execute_effect(scene: v::ScenarioContext<'_>, effect: mc::ScheduledEffect, cinematic: bool) {
        let e = elem_ptr(effect.id);
        let mut run = || with_run(e, scene, |h| crate::scenario::effect::execute(h, &effect.action, cinematic));
        captured(scene.capturing(), &mut || scene.seed(), &mut run, &mut |(), s| {
            cap::ee_scenario_cap_effect(scene, effect.id, cinematic, s, crate::save_versions::CURRENT)
        });
    }

    /// `EESMEffect::CreateUnits`: on its own effect run, the effect's object (none: nothing); create.rs's units, which
    /// become the object's units when it made any.
    pub(crate) fn ee_scenario_en_effect_create_units(scene: v::ScenarioContext<'_>, e: *mut c_void) {
        with_run(e, scene, |h| {
            use crate::scenario::create::{create_new, Creation, Step};
            let mut creation = Creation::new(elem_id(e));
            while let Some((object, step)) = scene.records(|records| creation.advance(&records)) {
                h.ctx.host_mut().object = elem_ptr(object);
                match step {
                    Step::Create { index, fields } => {
                        create_new(h, index, &fields);
                        let created = &h.ctx.run_state_mut().expect("effect run").lists().created;
                        if !created.is_empty() {
                            scene.edit(|edit| edit.object(object, objeval::ObjectEdit::Created(created)));
                        }
                        break;
                    }
                    Step::Copy(unit) => {
                        crate::scenario::placement_effects::create_unit(h, unit.player, unit.class, Some(unit.index))
                    }
                }
            }
        });
    }

    /// The scheduled message remains valid across nested evaluations.
    pub(crate) fn expand_message(
        scene: v::ScenarioContext<'_>,
        run: &mut crate::scenario::run_state::EeScenarioRun,
        kept: &[u8],
    ) {
        let effect = run.ctx.effect;
        let capture = scene.capturing();
        let s = if capture { scene.seed() } else { 0 };
        let mut ctx = EeScenarioHostContext { effect, ..Default::default() };
        let expanded = crate::scenario::tokens::expand_tokens(&mut host(&mut ctx, scene), kept);
        let result = std::ffi::CString::new(expanded).unwrap_or_default();
        if capture {
            cap::ee_scenario_cap_tokens(scene, kept, result.as_bytes(), s);
        }
        run.text.assign_bytes(result.as_bytes());
    }

    // ------------------------------------------------------------------------- the media strings, messages
    /// `EESMMediaStrings::Load` / `Save` (the seven strings).
    pub fn ee_scenario_en_media_io(
        m: &mut crate::scenario::elements::EESMMediaStrings,
        mut file: ee_base::fs::FileHandle,
        save: bool,
    ) -> i32 {
        super::super::stream::media_io(m, &mut file, save)
    }

    // ----------------------------------------------------------------------------------------- the manager
    /// The caller releases the load borrow before publishing its SMSV bytes.
    #[must_use]
    pub struct ManagerLoad {
        record: Option<Record>,
        result: i32,
    }

    impl ManagerLoad {
        pub fn finish(self) -> i32 {
            if let Some(record) = self.record {
                record.commit();
            }
            self.result
        }
    }

    pub fn manager_load_for(
        world: &mut crate::World,
        manager: crate::ids::ScenarioManagerId,
        mut file: ee_base::fs::FileHandle,
        (major, minor): (u32, u32),
        source: crate::save_versions::LoadSource,
    ) -> ManagerLoad {
        let current = current_manager_in(world);
        let store = world.scenario_mut();
        lists::reset(store, manager, current);
        let result = manager_load_in(store, manager, &mut file, (major, minor), source);
        let record = world
            .shared
            .recording
            .active()
            .then(|| sm_capture::loaded_in(world, &mut cap::Files, manager, result, (major, minor)));
        ManagerLoad { record, result }
    }

    /// `EEScenarioManager::Save`.
    pub fn manager_save_for(
        world: &mut crate::World,
        mid: crate::ids::ScenarioManagerId,
        mut file: ee_base::fs::FileHandle,
        version: (u32, u32),
    ) -> i32 {
        manager_save_in(world.scenario_mut(), mid, &mut file, version)
    }

    pub(crate) fn capture_class_change(
        scene: v::ScenarioContext<'_>,
        args: &[i32; 7],
        player_id: i32,
        upgrade: Option<&crate::world::stats_fields::EeUnitsUnitClassUpgradeFields>,
        seed: u32,
    ) {
        cap::ee_scenario_cap_unit_change(
            scene,
            crate::scenario::sm_capture::ChangeTarget::Class { player_id, upgrade },
            args,
            seed,
            crate::save_versions::CURRENT,
        );
    }

    /// Run this tick with the same difficulty preference for every trigger.
    pub fn begin_round<'w>(
        manager: crate::ids::ScenarioManagerId,
        difficulty: i32,
        view: crate::world::WorldView<'w>,
        owner: &'w dyn crate::world::game_hooks::GameWorld,
        shared: &'w crate::world::game_hooks::SharedWorld,
        speed: f32,
        tick_seconds: f32,
    ) -> Round<'w> {
        let scene = v::ScenarioContext::live(view, owner, shared);
        Round {
            host: EeScenarioRoundHost::new(manager, Some(difficulty), scene),
            schedule: round::Schedule::new(speed, tick_seconds),
            before: None,
            offline_manager: None,
        }
    }

    /// Advance one unpaused physics tick without a renderer. Dialogs
    /// receive normal logical IDs and wait for explicit completion. Camera
    /// requests leave the presentation state alone and never gate gameplay.
    /// Return the visible match result after scenario effects, or zero
    /// when play continues or a cinematic hides the outcome.
    pub fn run_offline_round<'w>(
        manager: crate::ids::ScenarioManagerId,
        difficulty: i32,
        view: crate::world::WorldView<'w>,
        owner: &'w dyn crate::world::game_hooks::GameWorld,
        shared: &'w crate::world::game_hooks::SharedWorld,
        speed: f32,
        tick_seconds: f32,
    ) -> i64 {
        let scene = v::ScenarioContext::live(view, owner, shared);
        let mut round = Round {
            host: EeScenarioRoundHost::new(manager, Some(difficulty), scene),
            schedule: round::Schedule::offline(speed, tick_seconds),
            before: None,
            offline_manager: Some(manager),
        };
        match round.drive() {
            Boundary::Resolved(result) => result,
            _ => unreachable!("offline round has no presentation boundary"),
        }
    }

    /// Install the built-in entries before the new manager handle escapes.
    pub fn create_manager(world: &mut crate::World) -> crate::ids::ScenarioManagerId {
        let current = current_manager_in(world);
        let store = world.scenario_mut();
        let id = store.new_manager();
        lists::reset(store, id, current);
        id
    }

    /// A startup retains the published view and the owning session. Media
    /// preparation is optional and may change the manager before replay.
    pub struct Startup<'w> {
        scene: v::ScenarioContext<'w>,
        ctx: EeScenarioHostContext,
        media: Option<MediaPreparation>,
        replay: Option<mc::PendingReplay>,
    }

    struct MediaPreparation {
        manager: crate::ids::ScenarioManagerId,
        cursor: lists::MediaCursor,
        chosen: Option<crate::scenario::manager::EeScenarioUnitClassMedia>,
        loaded: Option<crate::scenario::manager::EeScenarioUnitClassMedia>,
    }

    #[must_use]
    pub enum StartupStep {
        Choose(lists::CreateMedia),
        Load { player: u64, media: crate::scenario::manager::EeScenarioUnitClassMedia },
        Apply(Box<mc::ScheduledEffect>),
    }

    impl<'w> Startup<'w> {
        pub fn new(
            view: crate::world::WorldView<'w>,
            owner: &'w dyn crate::world::game_hooks::GameWorld,
            shared: &'w crate::world::game_hooks::SharedWorld,
        ) -> Self {
            Self {
                scene: v::ScenarioContext::live(view, owner, shared),
                ctx: Default::default(),
                media: None,
                replay: None,
            }
        }

        /// Pending effects use the same prefix as ordinary scenario rounds.
        pub fn with_sound_prefix(mut self, prefix: &'w [u8]) -> Self {
            self.scene.inputs.sound_prefix = prefix;
            self
        }

        /// Preserve the host frequency independently of scenario speed changes.
        pub fn with_physics(mut self, physics: ScenarioPhysics) -> Self {
            self.scene.physics = Some(physics);
            self
        }
        /// Pin the original manager before releasing its previous media.
        pub fn prepare_media(&mut self) -> mc::MediaRelease {
            let manager = self.scene.manager().expect("live manager");
            self.media = Some(MediaPreparation { manager, cursor: Default::default(), chosen: None, loaded: None });
            mc::MediaRelease::prepare(manager)
        }

        /// Commit the previous load and continue straight into replay when
        /// preparation finishes. Re-resolve the manager at that transition:
        /// a load can replace it, and each effect can replace a later slot.
        pub fn resume(&mut self, world: &mut crate::World) -> Option<StartupStep> {
            if let Some(step) = self.next_media(world) {
                return Some(step);
            }
            let replay =
                self.replay.get_or_insert_with(|| mc::PendingReplay::new(self.scene.manager().expect("live manager")));
            replay.resume(world.scenario_mut()).map(|effect| StartupStep::Apply(Box::new(effect)))
        }

        fn next_media(&mut self, world: &mut crate::World) -> Option<StartupStep> {
            let media = self.media.as_mut()?;
            loop {
                let selected = if let Some(chosen) = media.chosen.take() {
                    chosen
                } else {
                    let Some(candidate) = media.cursor.resume(world.scenario_mut(), media.manager, media.loaded.take())
                    else {
                        self.media = None;
                        return None;
                    };
                    match candidate.prepare(world, self.scene) {
                        Ok(Some(selected)) => selected,
                        Ok(None) => continue,
                        Err(draw) => return Some(StartupStep::Choose(draw)),
                    }
                };
                if let Some(player) = selected.bind(world, self.scene) {
                    return Some(StartupStep::Load { player, media: selected });
                }
            }
        }

        /// Media resolution can draw a player. Loads and effects may reenter
        /// the store, so perform all three after releasing the startup borrow.
        pub fn apply(&mut self, step: StartupStep) {
            match step {
                StartupStep::Choose(candidate) => {
                    let chosen = candidate.choose(&mut host(&mut self.ctx, self.scene));
                    self.media.as_mut().expect("active media preparation").chosen = chosen;
                }
                StartupStep::Load { player, media } => {
                    crate::units::host_fwd::player_class_media(
                        self.scene.owner(),
                        player,
                        media.mUnitClass,
                        crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                    );
                    self.media.as_mut().expect("active media preparation").loaded = Some(media);
                }
                StartupStep::Apply(effect) => execute_effect(self.scene, *effect, false),
            }
        }
    }
    impl round::OfflineRound {
        /// Complete the native saved-game startup once, after installing the
        /// roster and all effect inputs. A checkpoint of a running session
        /// already includes those effects and must skip this load phase.
        pub fn start_saved(
            &mut self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            mut inputs: round::OfflineInputs<'_>,
        ) -> Result<(), round::RoundError> {
            use crate::scenario::{effect::TimedEffect, round::RoundError, trigger_members::OfflineTrigger};
            let shared = owner.tick_session().ok_or(RoundError::MissingSession)?;
            let manager = self.victory.manager;
            enum SavedWork {
                Unload { player: u64, class: i32 },
                Media(StartupStep),
                Replay(Option<Box<crate::scenario::effect::EffectCall>>),
            }
            let scene = v::ScenarioContext {
                inputs,
                offline: Some(OfflineTrigger {
                    manager,
                    difficulty: self.difficulty,
                    time_of_day: self.time_of_day,
                    cinematic: self.victory.cinematic,
                }),
                offline_speed: Some(self.speed),
                offline_local: self.victory.local,
                owner: Some(owner),
                shared: Some(shared),
                recording: Some(&shared.recording),
                ..Default::default()
            };
            let mut startup = Startup { scene, ctx: Default::default(), media: None, replay: None };
            let mut starting = true;
            let mut release = Some(startup.prepare_media());
            let mut replay = mc::PendingReplay::new(manager);
            let mut pending = None;
            loop {
                // Empty media passes lead directly into pending replay. Only
                // release the world for a player draw, media, effect or output.
                let call = owner.update(|world| -> Result<_, RoundError> {
                    let state = world.scenario().manager(manager).ok_or(RoundError::MissingManager)?;
                    if starting {
                        if !state.fields.mB234 {
                            return Ok(Break(()));
                        }
                        starting = false;
                        inputs.population = inputs.population.or(world.population_rules);
                        startup.scene.inputs = inputs;
                    }
                    if let Some(cursor) = &mut release {
                        if let Some(media) = cursor.resume(world.scenario_mut()) {
                            let player = v::roster_player(world, None, media.mPlayer).map_or(0, |p| p.handle());
                            return Ok(Continue(SavedWork::Unload { player, class: media.mUnitClass }));
                        }
                        release = None;
                    }
                    if let Some(step) = startup.next_media(world) {
                        return Ok(Continue(SavedWork::Media(step)));
                    }
                    loop {
                        world.bind_offline_round(Some(self.victory));
                        let effect =
                            pending.take().or_else(|| replay.next_id(world.scenario_mut()).map(TimedEffect::pending));
                        let Some(effect) = effect else { return Ok(Break(())) };
                        let next = effect
                            .advance(
                                world,
                                &mut self.victory,
                                &mut self.time_of_day,
                                inputs,
                                Some((self.difficulty, &mut self.speed)),
                            )
                            .map_err(RoundError::Effect)?;
                        if next.is_some() || world.has_outputs() {
                            return Ok(Continue(SavedWork::Replay(next.map(Box::new))));
                        }
                    }
                })?;
                match call {
                    Break(()) => return Ok(()),
                    Continue(SavedWork::Unload { player, class }) => crate::units::host_fwd::player_class_media(
                        owner,
                        player,
                        class,
                        crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                    ),
                    Continue(SavedWork::Media(step)) => startup.apply(step),
                    Continue(SavedWork::Replay(None)) => {}
                    Continue(SavedWork::Replay(Some(boundary))) => pending = boundary.run(owner, shared, inputs),
                }
            }
        }
    }
    // -------------------------------------------------------------------------------------------- the area
    fn deliver_area(scene: v::ScenarioContext<'_>, record: Option<Record>) {
        if let (Some(sink), Some(record)) = (scene.recording, record) {
            sink.commit(record.tag, &record.data);
        }
    }

    /// Missing areas suppress capture. A missing unit still records a miss.
    fn contains(scene: v::ScenarioContext<'_>, index: u32, point: area::AreaPoint) -> Option<bool> {
        let (hit, record) = scene.records(|records| {
            let mut geography = records.geography();
            geography.continents = scene.inputs.continents;
            let (id, hit, result) = geography.query(&records.current_lists(), index, point)?;
            let record = if scene.capturing() {
                sm_capture::area(scene.capture_scope, &records.lists(), id, result)
            } else {
                None
            };
            Some((hit, record))
        })?;
        deliver_area(scene, record);
        Some(hit)
    }

    pub(crate) fn area_contains_unit(scene: v::ScenarioContext<'_>, index: u32, unit: i32) -> Option<bool> {
        contains(scene, index, area::AreaPoint::Unit(unit))
    }

    pub(crate) fn area_contains_tile(scene: v::ScenarioContext<'_>, index: u32, tile: (i32, i32)) -> bool {
        contains(scene, index, area::AreaPoint::Tile(tile.0, tile.1)).expect("live area")
    }

    pub(crate) fn area_center(scene: v::ScenarioContext<'_>, index: u32) -> Option<area::AreaCenter> {
        let (center, record) = scene.edit(|edit| {
            let mut area = edit.area(index)?;
            let center = area.effect_center()?;
            let (x, y) = center.tile;
            let record =
                if scene.capturing() { area.capture(scene.capture_scope, AreaResult::Center(x, y)) } else { None };
            Some((center, record))
        })?;
        deliver_area(scene, record);
        Some(center)
    }

    pub(crate) fn area_tiles(scene: v::ScenarioContext<'_>, index: u32) -> Vec<(i32, i32)> {
        let (tiles, record) = scene.edit(|edit| {
            let Some(mut area) = edit.area(index) else { return (Vec::new(), None) };
            let (tiles, tick) = area.refresh_tiles();
            let record = if scene.capturing() {
                let hash = crate::scenario::object_reads::tiles_hash(tiles.iter().copied());
                let result = AreaResult::Tiles { time: tick as i32, count: tiles.len(), hash };
                area.capture(scene.capture_scope, result)
            } else {
                None
            };
            (tiles, record)
        });
        deliver_area(scene, record);
        tiles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_runs_once_without_the_capture() {
        let log = std::cell::RefCell::new(Vec::new());
        let r = captured(
            false,
            &mut || {
                log.borrow_mut().push("seed");
                7
            },
            &mut || {
                log.borrow_mut().push("run");
                true
            },
            &mut |_, _| log.borrow_mut().push("record"),
        );
        assert!(r);
        assert_eq!(*log.borrow(), vec!["run"]);
    }

    #[test]
    fn captured_takes_the_seed_before_the_run() {
        let log = std::cell::RefCell::new(Vec::new());
        let mut got = None;
        let r = captured(
            true,
            &mut || {
                log.borrow_mut().push("seed");
                7
            },
            &mut || {
                log.borrow_mut().push("run");
                5
            },
            &mut |r, s| {
                log.borrow_mut().push("record");
                got = Some((r, s));
            },
        );
        assert_eq!(r, 5);
        assert_eq!(got, Some((5, 7)));
        assert_eq!(*log.borrow(), vec!["seed", "run", "record"]);
    }

    #[test]
    fn media_files_are_searched_in_order() {
        let mut asked = Vec::new();
        // the second extension found, with the campaign prefix
        let r = media_file("intro", "<NONE>", 1, Some("pre_"), &mut |p| {
            asked.push(p.to_string());
            p.ends_with(".mp3")
        });
        assert_eq!(r, Ok(Some("Sounds\\pre_intro.mp3".to_string())));
        assert_eq!(asked, vec!["Sounds\\intro.wav", "Sounds\\intro.mp3"]);
        assert_eq!(media_file("map", "<NONE>", 2, None, &mut |_| true), Ok(Some("Scenarios\\map.jpg".into())));
        assert_eq!(media_file("<NONE>", "<NONE>", 2, None, &mut |_| true), Ok(None));
        assert_eq!(media_file("", "<NONE>", 1, None, &mut |_| true), Ok(None));
        assert_eq!(media_file("x", "<NONE>", 1, None, &mut |_| false), Err("x.wav".to_string()));
    }

    /// The trigger end operator (once EESMObject.cpp's static_assert).
    #[test]
    fn trigger_numbers() {
        assert_eq!(crate::scenario::ids::EE_SCENARIO_SM_TRIGGER_OPERATOR_END, 0);
    }

    #[test]
    fn context_record_sizes_and_defaults() {
        assert_eq!(std::mem::size_of::<EeScenarioHostContext>(), 5 * std::mem::size_of::<usize>());
        let context = EeScenarioHostContext::default();
        assert!(context.condition.is_null() && context.unit.is_null());
        assert!(context.effect.is_null() && context.object.is_null());
        assert_eq!(context.difficulty, 0);
    }
}
