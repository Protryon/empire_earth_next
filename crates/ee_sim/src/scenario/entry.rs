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
    use crate::scenario::host::ScenarioRead;
    use std::ffi::c_void;

    use super::*;
    use crate::app::capture_record::Record;
    use crate::ids::ScenarioElementId;
    use crate::scenario::area;
    use crate::scenario::area_fields::EeScenarioAreaRect;
    use crate::scenario::elements::EESMArea;
    use crate::scenario::host::EeScenarioHost;
    use crate::scenario::lists;
    use crate::scenario::round::EeScenarioRoundHost;
    use crate::scenario::sm_capture::{self, AreaResult};
    use crate::scenario::sm_capture_game as cap;
    use crate::scenario::stream::{manager_load_in, manager_save_in};
    use crate::scenario::{cinematic, objeval, placement, trigger_members};
    use crate::world::unit_arrays::VecMember;

    /// Engine-owned state and presentation for one scenario execution.
    pub trait ScenarioGame:
        crate::scenario::effect_bindings::EffectBindings + crate::scenario::effect_bindings::ScenarioServices
    {
        fn last_checksum() -> u32;
        fn checksum(flags: u32) -> u32;
        fn restore_checksum(value: u32) -> u32;
        fn camera() -> Option<crate::scenario::world_views::ScenarioCamera>;
        fn latency(value: u32);
        fn hide_messages();
        fn stop_sounds();
        fn letterbox_out();
        fn letterbox_in();
        fn fade_in();
        fn save_game_speed() -> f32;
        fn restore_game_speed();
        fn close_main_form();
        fn ui_state(state: u32);
        fn cursor_lock(locked: bool);
        fn mouse_pointer(index: i32);
        fn center_mouse();
    }

    impl<'w> v::ScenarioContext<'w> {
        pub(crate) fn round<G>(self) -> EeScenarioRoundHost<'w, G> {
            EeScenarioRoundHost::new(self.manager().expect("live manager"), None, self)
        }
    }
    /// Retain only the caller's published view over callbacks. Resolve the current
    /// manager anew even when a preceding operation used the same world.
    pub fn current_round<'w, G: ScenarioGame>(
        owner: &'w dyn crate::world::game_hooks::GameWorld,
        view: crate::world::WorldView<'w>,
    ) -> EeScenarioRoundHost<'w, G> {
        let scene = v::ScenarioContext { owner: Some(owner), ..v::ScenarioContext::from(view) };
        scene.round()
    }
    /// Resolve the active manager in the same borrow as its queued changes.
    /// Finish all game callbacks before entering this scope.
    pub(crate) fn edit_current_scenario(
        scene: v::ScenarioContext<'_>,
        edit: impl FnOnce(&mut store::ScenarioStore, crate::ids::ScenarioManagerId),
    ) {
        scene.owner().update(|world| {
            if let Some(manager) = current_manager_in(world) {
                edit(world.scenario_mut(), manager);
            }
        });
    }

    pub(crate) fn current_element(
        scene: v::ScenarioContext<'_>,
        kind: lists::ScenarioElementKind,
        index: usize,
    ) -> Option<crate::ids::ScenarioElementId> {
        scene.current_lists(|lists| lists.list(kind).get(index).copied())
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
        scene.current_lists(|lists| {
            let area = &lists.area(index as usize)?.mFields;
            Some((area.is_unset(), area.is_off_map()))
        })
    }

    use crate::scenario::{cinematic::Cinematic, manager_compose as mc, round, store, world_views as v};
    impl<G: ScenarioGame> Cinematic for EeScenarioRoundHost<'_, G> {
        fn in_cinematic(&mut self) -> bool {
            self.world().in_cinematic()
        }
        fn set_in_cinematic(&mut self, enabled: bool) {
            v::set_in_cinematic(self.world(), enabled)
        }
        fn latency(&mut self, ms: u32) {
            G::latency(ms)
        }
        fn transition<R>(&mut self, step: impl FnOnce(&mut cinematic::Transition<'_, '_>) -> R) -> R {
            self.scene
                .owner()
                .update(|world| step(&mut cinematic::Transition::new(world, self.manager, self.scene.view)))
        }
        fn post_hide(&mut self) {
            G::hide_messages()
        }
        fn num_players(&mut self) -> u32 {
            self.world().num_players() as u32
        }
        fn letterbox_out(&mut self) {
            G::letterbox_out()
        }
        fn restore_camera(&mut self) {
            if let Some(camera) = G::camera() {
                camera.restore_camera(self.scene.owner(), self.manager)
            }
        }
        fn restore_game_speed(&mut self) {
            G::restore_game_speed()
        }
        fn form_ui_state(&mut self, state: u32) {
            G::ui_state(state)
        }
        fn form_cursor_lock(&mut self, lock: bool) {
            G::cursor_lock(lock)
        }
        fn mouse_pointer(&mut self, cursor: i32) {
            G::mouse_pointer(cursor);
        }
        fn mouse_center(&mut self) {
            G::center_mouse()
        }
        fn fade_in(&mut self) {
            G::fade_in()
        }
        fn stop_sounds(&mut self) {
            G::stop_sounds()
        }
        fn save_game_speed(&mut self) {
            G::save_game_speed();
        }
        fn close_main_form(&mut self) {
            G::close_main_form()
        }
        fn save_camera(&mut self) {
            if let Some(camera) = G::camera() {
                camera.save_camera(self.scene.owner(), self.manager)
            }
        }
        fn unselect(&mut self, index: u32) {
            crate::units::player_body::unselect_all_units(
                &mut crate::units::group_host::GameGroups::for_owner(self.scene.owner()),
                self.world().player(index as usize).map(|p| p.handle()).unwrap_or(0),
            );
        }
        fn copy_selection(&mut self, index: u32) {
            v::copy_selection(self.scene, index)
        }
        fn letterbox_in(&mut self) {
            G::letterbox_in()
        }
    }
    impl<G: ScenarioGame> objeval::ObjectHost for EeScenarioHost<'_, G> {
        fn fields(&mut self) -> crate::scenario::fields::EeScenarioObjectFields {
            let id = elem_id(self.ctx.host().object);
            self.scene.current_lists(|lists| lists.object_by_id(id).map(|o| o.mFields).unwrap_or_default())
        }

        fn edit_object(&mut self, edit: objeval::ObjectEdit<'_>) {
            edit_object_units(self.scene, elem_id(self.ctx.host().object), edit);
        }
    }

    fn edit_object_units(scene: v::ScenarioContext<'_>, id: ScenarioElementId, edit: objeval::ObjectEdit<'_>) {
        use objeval::ObjectEdit;
        // No unit slice survives a random draw, which can trigger nested gameplay.
        let shuffled = matches!(edit, ObjectEdit::FinishRebuild).then(|| {
            let mut items =
                scene.current_lists(|lists| lists.object_by_id(id).expect("live object").mUnits.items.clone());
            crate::units::uu_direct::ai_random_shuffle(&mut items, |low, high| scene.draw(low, high));
            items
        });
        scene.owner().update(|world| {
            // Resolve all sources before mutating the destination. The
            // parent may refer to the same object.
            let source = match edit {
                ObjectEdit::CopyParent(index) => store::current_lists_in(world, |lists| {
                    lists.object(index).map_or_else(Vec::new, |obj| obj.mUnits.items.clone())
                }),
                ObjectEdit::Rebuild(players, filter) => v::matching_player_units(world, scene.view, players, filter),
                _ => Vec::new(),
            };
            let obj = world.scenario_mut().element_mut(id).and_then(|e| e.as_object_mut());
            // Unit creation can remove its destination via a callback.
            let Some(obj) = obj else {
                assert!(matches!(edit, ObjectEdit::Created(_)), "live object");
                return;
            };
            match edit {
                ObjectEdit::Created(items) => obj.mUnits.assign(items),
                ObjectEdit::CopyParent(_) | ObjectEdit::Rebuild(..) => obj.mUnits.items = source,
                ObjectEdit::FinishRebuild => {
                    let mut items = shuffled.expect("shuffled object list");
                    objeval::finish_rebuild(&mut obj.mFields, &mut items);
                    obj.mUnits.items = items;
                }
                ObjectEdit::Clear => obj.mUnits.clear(),
                ObjectEdit::Erase(index) => obj.mUnits.remove(index),
            }
        });
    }

    /// The object reads of the record (objeval.rs, placement.rs): a unit count and id of the context's object or of
    /// the manager's object `a`; else None.
    fn object_read(
        scene: v::ScenarioContext<'_>,
        ctx: &crate::scenario::host::ScenarioHostTarget<'_>,
        op: ScenarioRead,
    ) -> Option<i64> {
        let (object, unit) = match op {
            ScenarioRead::ContextUnitCount => (None, None),
            ScenarioRead::ContextUnitAt(index) => (None, Some(index)),
            ScenarioRead::ObjectUnitCount(index) => (Some(index), None),
            ScenarioRead::ObjectUnitAt(index, unit) => (Some(index), Some(unit)),
            _ => return None,
        };
        Some(scene.current_lists(|lists| {
            let object = match object {
                Some(index) => lists.object(index as usize),
                None => lists.object_by_id(elem_id(ctx.host().object)),
            }
            .expect("live object");
            let units = object.mUnits.as_slice();
            unit.map_or(units.len() as i64, |index| i64::from(units[index as usize]))
        }))
    }

    /// Reads still needed after the world and player queries in `Host::read`.
    pub(crate) fn read<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        ctx: &mut crate::scenario::host::ScenarioHostTarget<'_>,
        op: ScenarioRead,
    ) -> i64 {
        if let Some(v) = object_read(scene, ctx, op) {
            return v;
        }
        if op == ScenarioRead::CaptureSeed {
            // the capture's seed (-1 outside a capture)
            return if scene.capturing() { scene.seed() as i64 } else { -1 };
        }
        let hctx = ctx.host_mut();
        crate::scenario::host_native::read::<G>(scene, hctx, op)
    }

    pub(crate) fn host_object(
        scene: v::ScenarioContext<'_>,
        index: i32,
    ) -> Option<crate::scenario::fields::EeScenarioObjectFields> {
        scene.current_lists(|lists| lists.object(index as u32 as usize).map(|o| o.mFields))
    }

    fn host<'a, G: ScenarioGame>(
        ctx: &'a mut EeScenarioHostContext,
        scene: v::ScenarioContext<'a>,
    ) -> EeScenarioHost<'a, G> {
        EeScenarioHost {
            ctx: crate::scenario::host::ScenarioHostTarget::Host(ctx),
            scene,
            game: std::marker::PhantomData,
        }
    }
    fn with_run<G: ScenarioGame>(
        e: *mut c_void,
        scene: v::ScenarioContext<'_>,
        f: impl FnOnce(&mut EeScenarioHost<'_, G>),
    ) {
        let mut run = crate::scenario::run_state::EeScenarioRun::new(e);
        let mut h = EeScenarioHost {
            ctx: crate::scenario::host::ScenarioHostTarget::Run(&mut run),
            scene,
            game: std::marker::PhantomData,
        };
        f(&mut h);
    }

    // SAFETY (every entry below): the C++ member passes its live `this` and its arguments as its own declaration
    // names them, on the thread that owns the object; no Rust reference lives across a call back into the C++.

    // --------------------------------------------------------------------------------------- the condition
    /// `EESMCondition::Evaluate` (with the SMCE record).
    pub(crate) fn evaluate_condition<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        id: crate::ids::ScenarioElementId,
        test: &crate::scenario::condition::EeScenarioCondition,
        difficulty: i32,
    ) -> bool {
        let mut run = || {
            let mut ctx = EeScenarioHostContext { condition: elem_ptr(id), difficulty, ..Default::default() };
            crate::scenario::condition::evaluate(&mut host::<G>(&mut ctx, scene), test)
        };
        captured(scene.capturing(), &mut || scene.seed(), &mut run, &mut |r, s| {
            cap::ee_scenario_cap_condition::<G>(scene, id, r, s)
        })
    }

    // ------------------------------------------------------------------------------------------ the object
    /// `EESMObject::Evaluate` (with the SMOB record).
    pub(crate) fn evaluate_object<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        id: ScenarioElementId,
        include_dead: bool,
    ) -> bool {
        let seed = scene.capturing().then(|| scene.seed());
        let (fields, before) = scene.current_lists(|lists| {
            let object = lists.object_by_id(id);
            let fields = object.map(|o| o.mFields).unwrap_or_default();
            let before = seed.map(|seed| {
                let units = object.map_or(&[][..], |o| o.mUnits.items.as_slice());
                sm_capture::object_before(units, seed)
            });
            (fields, before)
        });
        let mut ctx = EeScenarioHostContext { object: elem_ptr(id), ..Default::default() };
        let mut h = host::<G>(&mut ctx, scene.for_object());
        let result = objeval::evaluate_from(&mut h, include_dead, fields);
        if let Some(before) = before {
            cap::ee_scenario_cap_object_end::<G>(scene, id, include_dead, result, &before);
        }
        result
    }

    /// `EESMObject::PickUnitType`.
    pub(crate) fn pick_object_type<G: ScenarioGame>(scene: v::ScenarioContext<'_>, index: u32) -> i32 {
        let filter = scene.current_lists(|lists| {
            let fields = &lists.object(index as usize).expect("live object").mFields;
            crate::scenario::object::EeScenarioObjectFilter::from(fields)
        });
        let mut ctx = EeScenarioHostContext::default();
        let mut h = host::<G>(&mut ctx, scene);
        crate::scenario::object::pick_unit_type(&mut h, &filter) as i32
    }

    /// `EESMObject::FindPlacement` (with the SMFP record; a retry is the whole call again without the random try).
    pub(crate) fn ee_scenario_en_find_placement<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        o: *mut c_void,
        unit_type: u32,
        x: &mut f32,
        y: &mut f32,
        try_random: bool,
    ) -> bool {
        let mut location = [*x, *y];
        let r = if !scene.capturing() {
            find_placement_uncaptured::<G>(scene, o, unit_type, &mut location, try_random)
        } else {
            let s = scene.seed();
            let r = find_placement_uncaptured::<G>(scene, o, unit_type, &mut location, try_random);
            let (px, py) = if r { (location[0], location[1]) } else { (0.0, 0.0) };
            cap::ee_scenario_cap_placement::<G>(scene, o, unit_type, try_random, r, [px, py], s);
            r
        };
        *x = location[0];
        *y = location[1];
        r
    }

    fn find_placement_uncaptured<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        o: *mut c_void,
        unit_type: u32,
        location: &mut [f32; 2],
        random: bool,
    ) -> bool {
        let (obj_fields, record) = scene.owner().inspect(|world| {
            let lists = store::ScenarioLists::new(world.scenario(), scene.manager());
            let fields = lists.object_by_id(elem_id(o)).expect("live object").mFields;
            let area = lists.area(fields.mArea as usize).map(|a| a.mFields.record());
            (fields, area)
        });
        let mut ctx = EeScenarioHostContext::default();

        let mut h = host::<G>(&mut ctx, scene);
        let result =
            placement::find_placement(&mut h, &obj_fields, record.as_ref(), unit_type as u32, random, location);
        if result == placement::EE_SCENARIO_PLACEMENT_RETRY {
            if !scene.capturing() {
                return find_placement_uncaptured::<G>(scene, o, unit_type, location, false);
            }
            let s = scene.seed();
            let r = find_placement_uncaptured::<G>(scene, o, unit_type, location, false);
            let (px, py) = if r { (location[0], location[1]) } else { (0.0, 0.0) };
            cap::ee_scenario_cap_placement::<G>(scene, o, unit_type, false, r, [px, py], s);
            return r;
        }
        result == placement::EE_SCENARIO_PLACEMENT_FOUND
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
    pub(crate) fn ee_scenario_en_change_unit<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        target: crate::scenario::unit_change::UnitIdentity,
        change: crate::scenario::effect_types::AttributeChange,
        maximum: u32,
        random: bool,
    ) {
        let crate::scenario::effect_types::AttributeChange { attribute, percent, amount: minimum, mode } = change;
        let s = if scene.capturing() { scene.seed() } else { 0 };
        use crate::scenario::unit_change::UnitIdentity;
        let UnitIdentity { handle: unit, id } = target;
        {
            let mut h = crate::scenario::host_native::LiveChange::new(scene, unit);
            crate::scenario::unit_change::change_unit(&mut h, change, maximum, random);
        }
        if scene.capturing() {
            let args: [i32; 7] = [attribute as i32, percent as i32, id, minimum, maximum as i32, random as i32, mode];
            let after = if id >= 0 { scene.saved_unit(id, UnitIdentity::read) } else { UnitIdentity::MISSING };
            cap::ee_scenario_cap_unit_change::<G>(
                scene,
                crate::scenario::sm_capture::ChangeTarget::Unit(after),
                &args,
                s,
                crate::save_versions::CURRENT,
            );
        }
    }

    // ----------------------------------------------------------------------------------------- the trigger
    /// `EESMTrigger::Evaluate` (with the SMTE record).
    impl<G: ScenarioGame> EeScenarioRoundHost<'_, G> {
        pub fn evaluate_trigger(&self, trigger: round::Trigger) {
            let scene = self.scene;
            let seed = trigger.before.map(|_| scene.seed());
            let mut ctx = EeScenarioHostContext { difficulty: self.difficulty(), ..Default::default() };
            trigger_members::evaluate_trigger(&mut host::<G>(&mut ctx, scene), trigger.id, trigger.time, scene);
            if let Some((before, seed)) = trigger.before.zip(seed) {
                cap::ee_scenario_cap_trigger::<G>(trigger.id, &before, scene, trigger.time, seed);
            }
        }

        pub fn execute_timed(&self, effect: mc::ScheduledEffect, cinematic: bool) {
            execute_effect::<G>(self.scene, effect, cinematic);
        }

        /// Return owned bytes so publishing never holds the scheduler borrow.
        pub fn advance_round(
            &self,
            world: &mut crate::World,
            schedule: &mut round::Schedule,
        ) -> (round::Work, Option<sm_capture::RoundRecords>) {
            let work = self.resume(world, schedule);
            let capture = (matches!(work, round::Work::CompletedRound) && self.scene.capturing()).then(|| {
                sm_capture::round_in(
                    world,
                    &mut cap::Files,
                    self.manager,
                    self.scene.view,
                    self.scene.random,
                    crate::save_versions::CURRENT,
                )
            });
            (work, capture)
        }
    }

    // ------------------------------------------------------------------------------------------ the effect
    /// `EESMEffect::SetPlayerAttribute` (with the SMPA record).
    pub(crate) fn ee_scenario_en_effect_set_player_attribute<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        e: *mut c_void,
        player: i32,
        attribute: u32,
        mode: i32,
        amount: i32,
    ) {
        let mut run = || {
            let mut ctx = EeScenarioHostContext { effect: e, ..Default::default() };
            let mut h = host::<G>(&mut ctx, scene);
            crate::scenario::player::set_player_attribute(&mut h, player, attribute, mode, amount);
        };
        captured(scene.capturing(), &mut || scene.seed(), &mut run, &mut |(), s| {
            cap::ee_scenario_cap_player_attribute::<G>(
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
    fn execute_effect<G: ScenarioGame>(scene: v::ScenarioContext<'_>, effect: mc::ScheduledEffect, cinematic: bool) {
        let e = elem_ptr(effect.id);
        let mut run = || with_run::<G>(e, scene, |h| crate::scenario::effect::execute(h, &effect.action, cinematic));
        captured(scene.capturing(), &mut || scene.seed(), &mut run, &mut |(), s| {
            cap::ee_scenario_cap_effect::<G>(scene, effect.id, cinematic, s, crate::save_versions::CURRENT)
        });
    }

    /// `EESMEffect::CreateUnits`: on its own effect run, the effect's object (none: nothing); create.rs's units, which
    /// become the object's units when it made any.
    pub(crate) fn ee_scenario_en_effect_create_units<G: ScenarioGame>(scene: v::ScenarioContext<'_>, e: *mut c_void) {
        with_run::<G>(e, scene, |h| {
            let Some((index, object, fields)) = scene.current_lists(|lists| {
                let index = lists.by_id(elem_id(e)).and_then(|e| e.as_effect()).expect("live effect").mFields.mObject;
                let object = *lists.list(lists::ScenarioElementKind::Objects).get(index as usize)?;
                let fields = lists.object_by_id(object).expect("live object").mFields;
                Some((index, object, fields))
            }) else {
                return;
            };
            h.ctx.host_mut().object = elem_ptr(object);
            if crate::scenario::create::create_units(h, index as i32, &fields) {
                let created = &h.ctx.run_state_mut().expect("effect run").lists().created;
                if !created.is_empty() {
                    edit_object_units(scene, object, objeval::ObjectEdit::Created(created));
                }
            }
        });
    }

    /// The scheduled message remains valid across nested evaluations.
    pub(crate) fn expand_message<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        run: &mut crate::scenario::run_state::EeScenarioRun,
        kept: &[u8],
    ) {
        let effect = run.ctx.effect;
        let capture = scene.capturing();
        let s = if capture { scene.seed() } else { 0 };
        let mut ctx = EeScenarioHostContext { effect, ..Default::default() };
        let expanded = crate::scenario::tokens::expand_tokens(&mut host::<G>(&mut ctx, scene), kept);
        let result = std::ffi::CString::new(expanded).unwrap_or_default();
        if capture {
            cap::ee_scenario_cap_tokens::<G>(scene, kept, result.as_bytes(), s);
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

    pub(crate) fn capture_class_change<G: ScenarioGame>(
        scene: v::ScenarioContext<'_>,
        args: &[i32; 7],
        player_id: i32,
        upgrade: Option<&crate::world::stats_fields::EeUnitsUnitClassUpgradeFields>,
        seed: u32,
    ) {
        cap::ee_scenario_cap_unit_change::<G>(
            scene,
            crate::scenario::sm_capture::ChangeTarget::Class { player_id, upgrade },
            args,
            seed,
            crate::save_versions::CURRENT,
        );
    }

    /// Run this tick with the same difficulty preference for every trigger.
    pub fn begin_round<'w, G: ScenarioGame>(
        manager: crate::ids::ScenarioManagerId,
        difficulty: i32,
        view: crate::world::WorldView<'w>,
        owner: &'w dyn crate::world::game_hooks::GameWorld,
        shared: &'w crate::world::game_hooks::SharedWorld,
    ) -> EeScenarioRoundHost<'w, G> {
        let scene = v::ScenarioContext::live(view, owner, shared);
        EeScenarioRoundHost::new(manager, Some(difficulty), scene)
    }

    /// Install the built-in entries before the new manager handle escapes.
    pub fn create_manager(world: &mut crate::World) -> crate::ids::ScenarioManagerId {
        let current = current_manager_in(world);
        let store = world.scenario_mut();
        let id = store.new_manager();
        lists::reset(store, id, current);
        id
    }

    /// A startup retains only the published view and callback resources.
    /// The caller owns the manager cursors and borrows the store between calls.
    pub struct Startup<'w> {
        scene: v::ScenarioContext<'w>,
        ctx: EeScenarioHostContext,
    }
    impl<'w> Startup<'w> {
        pub fn new(
            view: crate::world::WorldView<'w>,
            owner: &'w dyn crate::world::game_hooks::GameWorld,
            shared: &'w crate::world::game_hooks::SharedWorld,
        ) -> Self {
            Self { scene: v::ScenarioContext::live(view, owner, shared), ctx: Default::default() }
        }
        pub fn manager(&self) -> crate::ids::ScenarioManagerId {
            self.scene.manager().expect("live manager")
        }
        pub fn resolve_media<G: ScenarioGame>(
            &mut self,
            candidate: lists::CreateMedia,
        ) -> Option<crate::scenario::manager::EeScenarioUnitClassMedia> {
            candidate.resolve(&mut host::<G>(&mut self.ctx, self.scene))
        }
        pub fn replay<G: ScenarioGame>(&self, effect: mc::ScheduledEffect) {
            execute_effect::<G>(self.scene, effect, false);
        }
    }
    /// `EEScenarioManager::ExportText` (`export`) or `ImportTriggerText` (`kind`, `validate`) of the open `file`.
    pub fn transfer_text<F: crate::scenario::text_file::FormatError>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        view: Option<crate::world::WorldView<'_>>,
        manager: Option<crate::ids::ScenarioManagerId>,
        file: &mut ee_base::fs::spec::EeFsSpec,
        export: bool,
        kind: u32,
        validate: bool,
    ) -> i32 {
        let scene = v::ScenarioContext { view, owner: Some(owner), ..Default::default() };
        let manager = manager.or_else(|| scene.manager()).expect("live text manager");
        crate::scenario::text_file::transfer::<F>(scene, manager, file, export, kind, validate)
    }

    // -------------------------------------------------------------------------------------------- the area
    /// Run `f` on the live area `a` in [`crate::scenario::store::ScenarioStore`].
    fn with_area<R>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        a: *mut c_void,
        f: impl FnOnce(&mut EESMArea) -> R,
    ) -> R {
        crate::scenario::store::with_area_mut(owner, elem_id(a), f).expect("live area")
    }

    /// `EESMArea::SetAnchor`.
    pub fn ee_scenario_en_area_set_anchor(
        owner: &dyn crate::world::game_hooks::GameWorld,
        a: *mut c_void,
        x: i32,
        y: i32,
    ) {
        with_area(owner, a, |area| {
            area.mFields.set_anchor(x, y);
            area.mTiles.clear();
        });
    }

    /// `EESMArea::SetRectangle` (as `GERectangle(left, top, right, bottom)`).
    pub fn ee_scenario_en_area_set_rectangle(
        owner: &dyn crate::world::game_hooks::GameWorld,
        a: *mut c_void,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    ) {
        with_area(owner, a, |area| {
            area.mFields.set_rectangle(EeScenarioAreaRect { mBottom: bottom, mLeft: left, mRight: right, mTop: top });
            area.mTiles.clear();
        });
    }

    fn area_record(world: &crate::World, id: crate::ids::ScenarioElementId) -> area::EeScenarioAreaRecord {
        world.scenario().element(id).and_then(|e| e.as_area()).expect("live area").mFields.record()
    }

    fn area_id(world: &crate::World, index: u32) -> Option<crate::ids::ScenarioElementId> {
        store::current_lists_in(world, |lists| {
            lists.list(lists::ScenarioElementKind::Areas).get(index as usize).copied()
        })
    }

    fn area_capture(
        world: &crate::World,
        scene: v::ScenarioContext<'_>,
        id: ScenarioElementId,
        result: AreaResult,
    ) -> Option<Record> {
        if !scene.capturing() {
            return None;
        }
        let lists = store::ScenarioLists::new(world.scenario(), scene.manager());
        sm_capture::area(scene.capture_scope, &lists, id, result)
    }

    fn deliver_area(scene: v::ScenarioContext<'_>, record: Option<Record>) {
        if let (Some(sink), Some(record)) = (scene.recording, record) {
            sink.commit(record.tag, &record.data);
        }
    }

    enum AreaPoint {
        Unit(i32),
        Tile(i32, i32),
    }

    /// Missing areas suppress capture. A missing unit still records a miss.
    fn contains(scene: v::ScenarioContext<'_>, index: u32, point: AreaPoint) -> Option<bool> {
        let (hit, record) = scene.owner().inspect(|world| {
            let area = area_id(world, index)?;
            let mut geography = area::Geography { world, view: scene.view };
            let (hit, result) = match point {
                AreaPoint::Tile(x, y) => {
                    let hit = area::contains_tile(&mut geography, &area_record(world, area), x, y);
                    (hit, AreaResult::Tile { x, y, hit })
                }
                AreaPoint::Unit(unit) => {
                    let handle = crate::units::uu_cases::world_unit_in(world, unit as u32);
                    let (id, hit) = if handle == 0 {
                        (-1, false)
                    } else {
                        let source = world.units().get_by_handle(handle);
                        let position = source.map(|u| (u.rts.mTileX as i32, u.rts.mTileY as i32)).unwrap_or_default();
                        let previous = source.and_then(|u| u.unit.mComplexUnit).map(|id| {
                            world
                                .units()
                                .get(id)
                                .map(|u| (u.complex.mU0DC.x as i32, u.complex.mU0DC.y as i32))
                                .unwrap_or_default()
                        });
                        let hit = area::contains_unit(&mut geography, &area_record(world, area), position, previous);
                        (source.map_or(0, |u| u.rts.mUnitID as i32), hit)
                    };
                    (hit, AreaResult::Unit { id, hit })
                }
            };
            Some((hit, area_capture(world, scene, area, result)))
        })?;
        deliver_area(scene, record);
        Some(hit)
    }

    pub(crate) fn area_contains_unit(scene: v::ScenarioContext<'_>, index: u32, unit: i32) -> Option<bool> {
        contains(scene, index, AreaPoint::Unit(unit))
    }

    pub(crate) fn area_contains_tile(scene: v::ScenarioContext<'_>, index: u32, tile: (i32, i32)) -> bool {
        contains(scene, index, AreaPoint::Tile(tile.0, tile.1)).expect("live area")
    }

    fn cached_area<T>(
        scene: v::ScenarioContext<'_>,
        index: u32,
        refresh: impl FnOnce(&mut crate::World, ScenarioElementId) -> (T, AreaResult),
    ) -> Option<T> {
        let (value, record) = scene.owner().update(|world| {
            let id = area_id(world, index)?;
            let (value, result) = refresh(world, id);
            Some((value, area_capture(world, scene, id, result)))
        })?;
        deliver_area(scene, record);
        Some(value)
    }

    pub(crate) fn area_center(scene: v::ScenarioContext<'_>, index: u32) -> (i32, i32) {
        cached_area(scene, index, |world, id| {
            let mut record = area_record(world, id);
            let tile = area::center_tile(&mut area::Geography { world, view: scene.view }, &mut record);
            let area = world.scenario_mut().element_mut(id).and_then(|e| e.as_area_mut()).expect("live area");
            area.mFields.mCenterTile.mX = record.center_x;
            area.mFields.mCenterTile.mY = record.center_y;
            (tile, AreaResult::Center(tile.0, tile.1))
        })
        .expect("live area")
    }

    /// `EESMArea::GetTiles` refreshes an empty cache or one unread for
    /// 3000 ticks. Every read restarts the timer and returns a snapshot.
    pub(crate) fn area_tiles(scene: v::ScenarioContext<'_>, index: u32) -> Vec<(i32, i32)> {
        use crate::scenario::area_fields::EeScenarioAreaPoint;
        cached_area(scene, index, |world, id| {
            let tick = crate::world::view::WorldView::from_world(world)
                .and_then(|w| w.physics())
                .map_or(0, |p| p.mCurrentTick as u32);
            let area = world.scenario_mut().element_mut(id).and_then(|e| e.as_area_mut()).expect("live area");
            let count = area.mTiles.len();
            let stale = if area.mFields.tiles_stale(count, tick) {
                area.mTiles.clear();
                Some(area.mFields.record())
            } else {
                None
            };
            // Geometry reads only borrowed terrain and town data. End the
            // mutable element borrow during the walk, keeping the same world.
            let rebuilt = stale.map(|record| {
                area::tiles(&mut area::Geography { world, view: scene.view }, &record)
                    .into_iter()
                    .map(|(x, y)| EeScenarioAreaPoint { mX: x, mY: y })
                    .collect::<Vec<_>>()
            });
            let area = world.scenario_mut().element_mut(id).and_then(|e| e.as_area_mut()).expect("live area");
            if let Some(tiles) = rebuilt {
                area.mTiles.with(|v| v.extend_from_slice(&tiles));
            }
            area.mFields.mTilesTime = tick;
            let tiles_xy: Vec<_> = area.mTiles.as_slice().iter().map(|p| (p.mX, p.mY)).collect();
            let hash =
                if scene.capturing() { crate::scenario::object_reads::tiles_hash(tiles_xy.iter().copied()) } else { 0 };
            let result = AreaResult::Tiles { time: tick as i32, count: tiles_xy.len(), hash };
            (tiles_xy, result)
        })
        .unwrap_or_default()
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
