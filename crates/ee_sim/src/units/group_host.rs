//! Group operations on live game records. World borrows end before a game callback
//! can inspect the same player or unit again.
#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)] // `c_long` is 32 bits on Windows and 64 elsewhere

use std::ffi::c_void;

use crate::astar::pm::{FileIn, FileOut, Item, RequestRecord};
use crate::astar::request;
use crate::formations::units::{
    place_at, replace_formation, with_formation_fields, with_formation_fields_ref, FormationChange, FormationSource,
    Placement,
};
use crate::units::group_obj::{
    self as go, EeUnitsGroup, EeUnitsPlayerGroups, FormationState, GroupHost, GroupUnit, PathWaits, SavedPaths, G,
};
use crate::units::save_prim::{Primitive, SaveIo};
use crate::world::{UnitView, WorldRead, WorldView};

// the fill's USFL record (TEST ONLY)
use crate::units::pick_sweep::game::ee_units_fill_capture;

/// The game's world for the groups.
pub struct GameGroups;

fn read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    crate::units::host_fwd::with_world_read(f)
}

/// A unit's fields the bodies read, over the views (zeros for 0).
fn unit_of(world: &crate::World, v: &UnitView) -> GroupUnit {
    let (x, y) = v.tile_xy();
    let mut u = GroupUnit {
        id: v.id(),
        hit_points: v.hit_points(),
        valid: v.valid(),
        has_tile: v.tile_in(world).is_some(),
        has_tile_node: v.has_tile_node(),
        resource_amount: if v.is_unit() { v.resource_amount() } else { 0 },
        tile_x: x,
        tile_y: y,
        player: v.player_in(world).map_or(0, |p| p.handle()),
        complex: if v.is_unit() { v.complex_unit_handle_in(world) } else { 0 },
        ..GroupUnit::default()
    };
    if v.is_complex() {
        let c = v.complex_fields();
        u.location = v.location();
        u.disabled = c.mIsDisabled;
        u.built = v.is_built();
        u.container = world.units().handle_of_opt(v.container_id());
        u.active_group = v.active_group_handle();
    }
    if let Some(c) = v.class_in(world) {
        let f = &c.unit_class().fields;
        u.class = c.handle();
        u.unit_type = c.unit_type() as u32 as i32 as i64;
        u.kind_flags = f.mKindFlags as i64;
        u.category = c.category() as u32 as i32 as i64;
        u.land_building = c.land_building();
        u.domains = f.mDomains;
        u.melee = f.mIsMelee;
    }
    if let Some(s) = v.stats() {
        let f = &s.upgrade().fields;
        u.stats = s.handle();
        u.max_hit_points = s.max_hit_points();
        u.range = s.range();
        u.scale = s.scale();
        u.attack = f.mAttack;
        u.max_velocity = f.mMaxVelocity;
        let t = f.mAreaEffectTemplates;
        u.ae_templates = [t[0] as i64, t[1] as i64, t[2] as i64, t[3] as i64];
        u.ae_scale = f.mAreaEffectScale;
    }
    u
}

/// Runs `f` on a live player's group lists.
pub(crate) fn with_lists<R>(player: u64, f: impl FnOnce(&mut EeUnitsPlayerGroups) -> R) -> R {
    go::with_player_groups_mut(player, f).expect("live player for group lists")
}

/// Runs `f` on a live `PlayerView` for `player`.
fn with_player<R>(player: u64, f: impl FnOnce(crate::world::PlayerView<'_>) -> R) -> Option<R> {
    read(|t| crate::units::host_fwd::player_view(t, player).map(f))
}

/// Runs `f` on a live formation's fields record.
fn with_formation_ref<R>(formation: u64, f: impl FnOnce(&crate::formations::units::EeFormationFields) -> R) -> R {
    with_formation_fields_ref(formation, f)
}

/// Runs `f` mutably on a live formation's fields record.
fn with_formation<R>(formation: u64, f: impl FnOnce(&mut crate::formations::units::EeFormationFields) -> R) -> R {
    with_formation_fields(formation, f)
}

/// Runs `f` on a live path request.
fn with_request<R>(path: u64, f: impl FnOnce(&request::PathRequest) -> R) -> R {
    request::with_request(path, |q| f(q)).expect("live path request")
}

fn read_unit<R>(unit: u64, f: impl FnOnce(&crate::world::unit::Unit) -> R) -> Option<R> {
    crate::units::rec::with_unit(unit, f)
}

fn edit_unit(unit: u64, f: impl FnOnce(&mut crate::world::unit::Unit)) {
    crate::units::rec::with_unit_mut(unit, f);
}

impl go::GroupRecords for crate::World {
    fn snapshot(&self, unit: u64) -> GroupUnit {
        UnitView::from_world_handle(self, unit).map_or_else(GroupUnit::default, |view| unit_of(self, &view))
    }

    fn next_validation(
        &self,
        _: &crate::world::group::Groups,
        pending: &[u64],
        start: usize,
    ) -> Option<(usize, go::Validation)> {
        go::next_validation_in(self, pending, start)
    }

    fn class_count(&self) -> u64 {
        u64::from(self.unit_classes().len() as u32)
    }

    fn player_upgrades(&self, player: u64) -> &[u64] {
        self.player_by_handle(player).map_or(&[], |p| p.objects.upgrades.as_slice())
    }

    fn current_selection(&self) -> Option<(u64, u64)> {
        let p = WorldView::from_world(self)?.current_player()?;
        Some((p.handle(), p.selected_group_handle()))
    }

    fn upgrade_values(&self, upgrade: u64) -> (i32, i32, i32, i64) {
        let Some(upgrade) = self.upgrade(upgrade) else { return (0, 0, 0, 0) };
        let f = &upgrade.fields;
        let unit_type =
            upgrade.class_id().and_then(|id| self.class(id)).map_or(0, |c| c.fields.mUnitType as u32 as i32 as i64);
        (f.mFlightTime, f.mMaxHitPoints, f.mAreaEffectTemplates[0], unit_type)
    }
}

impl GroupHost for GameGroups {
    type Records = crate::World;
    fn inspect<R>(&self, read: impl FnOnce(&crate::world::group::Groups, &Self::Records) -> R) -> R {
        crate::world::game_hooks::with_world(|world| read(world.groups(), world))
    }
    fn reference_unit(&mut self, unit: u64) {
        crate::units::cu_fwd_view::add_unit_ref(unit);
    }
    fn dereference_unit(&mut self, unit: u64) {
        crate::units::cu_fwd_view::release_unit_ref(unit);
    }
    fn set_active_group_member(&mut self, unit: u64, group: u64) {
        edit_unit(unit, |u| u.complex.mActiveGroup = crate::ids::GroupId::from_raw(group));
    }
    fn world_unit(&mut self, id: i64) -> u64 {
        crate::world::game_hooks::world_unit(id as i32 as u32)
    }
    fn is_complex(&mut self, unit: u64) -> bool {
        read_unit(unit, |u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT).unwrap_or(false)
    }
    fn acquire_formation(&mut self, group: Option<u64>, source: FormationSource) -> u64 {
        replace_formation(match group {
            Some(group) => FormationChange::Group { group, source },
            None => FormationChange::Replace { old: 0, source },
        })
    }
    fn formation_dereference(&mut self, formation: u64) {
        crate::formations::units::formation_dereference(formation);
    }
    // the formation's members: its Rust record (formations/units.rs; units round 14)
    fn formation_kind(&mut self, formation: u64) -> i64 {
        with_formation_ref(formation, |f| f.mType as i64)
    }
    fn formation_center(&mut self, formation: u64) -> [f32; 3] {
        with_formation_ref(formation, |f| f.mCenter)
    }
    fn set_formation_center(&mut self, formation: u64, center: [f32; 3]) {
        with_formation(formation, |f| f.mCenter = center)
    }
    fn formation_place(&mut self, formation: u64, center: [f32; 3], units: &[u64]) -> Vec<[f32; 3]> {
        place_at(center, Placement::Path { formation, units }).into_iter().map(|s| s.position).collect()
    }
    fn formation_state(&mut self, formation: u64) -> FormationState {
        with_formation_ref(formation, |f| {
            let mut orientation = [0.0f32; 16];
            for (k, v) in f.mOrientation.iter().flatten().enumerate() {
                orientation[k] = *v;
            }
            FormationState { orientation, center: f.mCenter, heading: f.mHeading, b5c: f.mB5C }
        })
    }
    fn set_formation_state(&mut self, formation: u64, s: &FormationState) {
        with_formation(formation, |f| {
            for (k, v) in f.mOrientation.iter_mut().flatten().enumerate() {
                *v = s.orientation[k];
            }
            f.mCenter = s.center;
            f.mHeading = s.heading;
            f.mB5C = s.b5c;
        })
    }
    fn terrain_flags(&mut self, unit: u64) -> [u8; 17] {
        // the unit's class's GetTerrainFlags (gather_spot.rs)
        let class = crate::units::rec::unit_class_handle(unit);
        crate::units::gather_spot::class_terrain_flags(class, unit).map(u8::from)
    }
    fn continent_of(&mut self, unit: u64) -> u16 {
        crate::astar::world_view::cm().map_or(0, |manager| manager.unit_continent_id(unit))
    }
    fn continent_at(&mut self, x: i64, y: i64) -> u16 {
        // `gContinentManager.GetContinent(EETileCoordinate(x, y), kAIPathNonSpace)` (cm_queries.rs)
        cm().region_id(x as i32, y as i32, 4)
    }
    fn subsector_at(&mut self, x: i64, y: i64) -> (i64, i64) {
        // `gContinentManager.GetPathSubSectorAt(x, y)->GetLocation()` (cm_inline.rs)
        let sub = cm().sub_sector_at(x as i32, y as i32);
        crate::astar::objects::with_sub(sub, |rec, _| (rec.location.x as i64, rec.location.y as i64)).unwrap_or((0, 0))
    }
    fn path_area_at(&mut self, x: i64, y: i64) -> u16 {
        path_area_id_at(x as i32, y as i32)
    }
    fn slot_area_at(&mut self, x: i64, y: i64) -> Option<u16> {
        // `(unsigned long)` of the tile's `long` coordinates against the map's size
        let (ux, uy) = (x as i32 as u32, y as i32 as u32);
        let (w, h) = map_dimensions();
        if (ux as u64) < (w as u32 as u64) && (uy as u64) < (h as u32 as u64) {
            Some(self.path_area_at(x, y))
        } else {
            None
        }
    }
    fn path_request(&mut self, player_id: u32, from: (i64, i64), to: (i64, i64), flags: &[u8; 17]) -> u64 {
        // `RequestPath(player, from, to, flags, 1, -1, NULL, 0)` (the flags' player 0)
        let f = request::EePathAsgFlags { player: 0, flags: flags.map(|b| b != 0) };
        request::request_path(player_id as i32 as i64, from, to, &f, 1, -1, 0, false)
    }
    fn path_cancel(&mut self, path: u64) {
        request::cancel(path);
    }
    fn path_reference(&mut self, path: u64) {
        // SAFETY: the group's live request
        request::reference(path);
    }
    fn path_dereference(&mut self, path: u64) {
        // SAFETY: the group's reference
        request::dereference(path);
    }
    fn path_done(&mut self, path: u64) -> bool {
        with_request(path, |r| r.r.done)
    }
    fn path_id(&mut self, path: u64) -> i64 {
        with_request(path, |r| i64::from(r.r.id))
    }
    fn path_tiles(&mut self, path: u64) -> Vec<(i64, i64)> {
        with_request(path, |r| r.path.iter().map(|t| (i64::from(t[0]), i64::from(t[1]))).collect())
    }
    fn set_group_path(&mut self, unit: u64, points: &[[f32; 3]]) {
        // `unit->SetGroupPathGoals(points)` (waypoints.rs)
        crate::units::waypoints::ee_units_waypoints_group_path_goals(unit, points);
    }
    fn clear_build_targets(&mut self, unit: u64) {
        crate::units::cu_world::clear_build_targets(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn time(&mut self) -> i32 {
        // `(long)TMGetTime()`
        ee_base::time::ee_time_get() as i32
    }
    fn post_selection(&mut self) {
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.icon_bar_once();
        }
    }
    fn post_saved_group(&mut self, index: i32) {
        // (the C++ tests `gUserInterface != NULL` first)
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.saved_group(i64::from(index));
        }
    }
    fn player_group_slots(&mut self, player: u64) -> go::PlayerGroupSlots {
        crate::units::player::with_player(player, |pl| go::PlayerGroupSlots {
            active: pl.objects.mActiveGroup.raw() as u64,
            selected: pl.objects.mSelectedGroup.raw() as u64,
            hot_keys: pl.objects.mGroups.map(|g| g.raw() as u64),
        })
        .unwrap_or_default()
    }
    fn player_group(&mut self, player: u64, index: i64) -> u64 {
        let Ok(index) = usize::try_from(index) else { return 0 };
        crate::units::player::with_player(player, |pl| {
            pl.objects.mGroups.get(index).map_or(0, |group| group.raw() as u64)
        })
        .unwrap_or(0)
    }
    fn player_id(&mut self, player: u64) -> u32 {
        with_player(player, |p| p.id()).unwrap_or(0)
    }
    fn player_groups(&mut self, player: u64, list: go::GroupList) -> Vec<u64> {
        with_lists(player, |l| l.get(list).to_vec())
    }
    fn player_groups_clear(&mut self, player: u64, list: go::GroupList) {
        with_lists(player, |l| l.get_mut(list).clear())
    }
    fn player_groups_erase(&mut self, player: u64, list: go::GroupList, group: u64) {
        with_lists(player, |l| l.erase_first(list, group))
    }
    fn player_selection(&mut self, player: u64) -> go::SelectionPair {
        crate::units::player::with_player(player, |pl| go::SelectionPair {
            active: pl.objects.mActiveGroup.raw() as u64,
            selected: pl.objects.mSelectedGroup.raw() as u64,
        })
        .unwrap_or_default()
    }
    fn player_groups_push(&mut self, player: u64, list: go::GroupList, group: u64) {
        with_lists(player, |l| l.get_mut(list).push(group))
    }
    fn compute_values(&mut self, group: u64) {
        crate::units::ag::compute_values(&mut crate::units::ag_host::AgGame, group)
    }
    fn goal_location(&mut self, goal: u64) -> [f32; 3] {
        crate::units::ag::AgHost::goal_location(&mut crate::units::ag_host::AgGame, goal)
    }
    fn delete_goal(&mut self, goal: u64) {
        crate::units::goal_obj::delete_goal(goal);
    }
    fn goal_moves_together(&mut self, goal: u64) -> bool {
        // SAFETY: a live goal's kind byte
        let kind = crate::units::goal_obj::goal_kind_at(goal as usize);
        kind == GOAL_LOCATION && crate::units::location::get(goal).group_movement
    }
    fn keeps(&mut self, test: u32, id: u32) -> bool {
        use crate::units::group::{keeps_citizen, keeps_ground_attacker, keeps_non_citizen};
        crate::units::store::with_store(|store| {
            let unit = store.get(id);
            match test {
                0 => keeps_non_citizen(unit),
                1 => keeps_ground_attacker(unit),
                _ => keeps_citizen(unit),
            }
        })
    }
    fn fill_members(&mut self, player: u64, ids: &[u32], slot: i64) -> Vec<u32> {
        let taken = crate::units::ffi::fill_members(ids, slot);
        ee_units_fill_capture(100, player, ids, slot, &taken);
        taken
    }
    fn clear_area_outlines(&mut self) {
        crate::units::rec::MapSource::Active(0).edit(|m| m.tile_runs.clear());
    }
    fn area_outlines(&mut self, areas: &[[i64; 4]], continents: &[u16]) {
        // Resolve the RTS map once. The continent lookup may re-enter the world,
        // so detach the output buffer until the last edge has been visited.
        let map = crate::units::rec::MapSource::terrain(0);
        let Some((space, mut runs)) = map.edit(|m| (m.terrain.is_space_map(), std::mem::take(&mut m.tile_runs))) else {
            return;
        };
        crate::terrain::raise::selection_runs(
            areas,
            continents,
            space,
            &mut |x, y| crate::astar::world_view::registered().region_id(x, y, 4),
            &mut runs,
        );
        map.edit(|m| m.tile_runs = runs);
    }
    fn area_effect_radius(&mut self, template: i64) -> f32 {
        crate::world::game_hooks::area_records().template_radius(template as u32)
    }
    fn player_units(&mut self, player: u64) -> Vec<u64> {
        with_player(player, |p| crate::units::player_units::player_unit_handles(p, false)).unwrap_or_default()
    }
    fn world_players(&mut self) -> Vec<u64> {
        read(|t| {
            WorldView::global(t).map_or_else(Vec::new, |w| {
                (0..w.num_players() as usize).map(|i| w.player(i).map_or(0, |p| p.handle())).collect()
            })
        })
    }
}

impl crate::units::selection::SelectionHost for GameGroups {
    fn player_unit(&mut self, player: u64, id: i64) -> u64 {
        crate::units::player_units::player_unit(player, id as u32)
    }
    fn selectable(&mut self, unit: u64) -> bool {
        crate::units::rec::with_unit_class(unit, |_, c| {
            let f = &c.fields;
            crate::units::cls_dispatch::selectable(f.mCategory as usize, f.mUnitType, f.mIsFlare)
        })
        .unwrap_or(true)
    }
    fn has_doppelganger(&mut self, player: u64, unit: u64) -> bool {
        // `gDoppelgangerManager.HasDoppelganger(unit's tile, unit, player's id)` (dm_body.rs)
        let tile = crate::units::rec::unit_tile_handle(unit);
        let id = self.player_id(player);
        crate::units::dm_body::has_doppelganger_of(
            &mut crate::units::dm_body::game::Game::default(),
            tile,
            unit,
            i64::from(id),
        )
    }
    fn play_sound(&mut self, player: u64, unit: u64, cue: crate::units::selection::Sound) {
        let sound = crate::world::game_hooks::with_world_mut(|w| {
            let selection = cue == crate::units::selection::Sound::Selection;
            let world = WorldView::from_world(w);
            if selection && !world.as_ref()?.fields().get().mExecutingLocalSelection {
                return None;
            }
            let local = world.map(|view| view.current_player().map_or(0, |p| p.handle()));
            let slot = w.sound_turns.next(selection);
            let unit = w.units().get_by_handle(unit)?;
            let stats = crate::ids::StatsHandle::opt_u64(unit.unit.mStats);
            // Advance the sound turn even for a remote player. Only playback
            // is local, and must run after releasing the unit arena.
            let sound = w.upgrade(stats)?.links.media_slot(slot);
            (Some(player) == local && sound != 0).then_some(sound)
        });
        if let Some(sound) = sound {
            crate::units::audio::play(sound, crate::units::audio::Playback::DefaultVolume);
        }
    }
    fn acknowledgement_delay(&mut self) -> u32 {
        // `gWorldTable.GetLongValue(kWorldAcknowledgementDelay)`
        ee_data::tables::ee_data_world_entry(
            ee_data::world_constants::EEWorldConstant::kWorldAcknowledgementDelay as u32,
        )
        .mLongValue as u32
    }
    fn viewed_unit(&mut self, player: u64) -> u64 {
        with_player(player, |p| p.viewed_unit_handle()).unwrap_or(0)
    }
    fn set_viewed_unit(&mut self, player: u64, unit: u64) {
        crate::units::player::with_player_mut(player, |p| {
            p.objects.mViewedUnit = crate::units::player_objects::RtsUnitHandle::from_raw(unit as usize);
        });
    }
    fn sees_all(&mut self, player: u64) -> bool {
        with_player(player, |p| p.sees_all()).unwrap_or(false)
    }
    fn acknowledged(&mut self, player: u64) -> (i32, i32) {
        crate::units::player::with_player(player, |p| {
            (p.fields.mLastAcknowledgedGroup, p.fields.mLastAcknowledgementTime)
        })
        .unwrap_or_default()
    }
    fn set_acknowledged(&mut self, player: u64, group: i32, time: i32) {
        crate::units::player::with_player_mut(player, |p| {
            p.fields.mLastAcknowledgedGroup = group;
            p.fields.mLastAcknowledgementTime = time;
        });
    }
    fn select_pick(&mut self, player: u64, ids: &[u32]) -> Vec<u32> {
        let picked = crate::units::ffi::select_pick(player, ids);
        crate::units::pick_sweep::game::ee_units_select_pick_capture(100, player, ids, &picked);
        picked
    }
}

impl crate::units::selection::UpgradesHost for GameGroups {
    fn init_upgrade(&mut self, upgrade: u64) {
        crate::units::uc_rest::upgrade_init(&mut crate::units::uc_body::game::Game::default(), upgrade);
    }
    fn flight_time(&mut self, complex: u64) -> i32 {
        read_unit(complex, |u| u.complex.mFlightTime).unwrap_or(0)
    }
    fn set_hit_points(&mut self, unit: u64, value: i32) {
        crate::units::eu_body::game::set_hit_points(unit, i64::from(value));
    }
    fn set_flight_time(&mut self, complex: u64, value: i32) {
        edit_unit(complex, |u| u.complex.mFlightTime = value);
    }
    fn make_area_effects(&mut self, complex: u64) {
        crate::units::cu_world::make_area_effects(&mut crate::units::cu_body::game::Game::default(), complex);
    }
}

impl PathWaits for GameGroups {
    fn await_path(&mut self, request_id: i64, group: G, key: i64) {
        // the group referenced for the wait (group_obj.rs restore_active); the attach releases it
        let g = group as u64;
        request::await_request(
            request_id as i32 as i64,
            Box::new(move |r| {
                // SAFETY: the waiting group, referenced until now
                go::path_resolved(&mut GameGroups, g as G, key, r)
            }),
        );
    }
}

/// `kGoalLocation`
const GOAL_LOCATION: u8 = 1;

/// The saved game's file (the player save's primitives, `EESaveFilePrimitive` over the `FSFile`) and its path
/// requests.
struct SaveFile {
    file: *mut c_void,
}
impl SaveIo for SaveFile {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        crate::units::player_save::SaveCtx::from_ptr(self.file).transfer(field)
    }
}

impl FileOut for SaveFile {
    fn put(&mut self, item: Item) {
        match item {
            Item::I32(v) => self.write_long(v),
            Item::U32(v) => self.write_ulong(v),
            Item::Bool(v) => self.write_bool(v),
            _ => unreachable!("a request's record is longs, unsigned longs and bools"),
        };
    }
}
impl FileIn for SaveFile {
    fn u32(&mut self) -> Result<u32, i32> {
        let mut v = Default::default();
        match self.read_ulong(&mut v) {
            0 => Ok(v),
            error => Err(error),
        }
    }
    fn i32(&mut self) -> Result<i32, i32> {
        let mut v = Default::default();
        match self.read_long(&mut v) {
            0 => Ok(v),
            error => Err(error),
        }
    }
    fn u16(&mut self) -> Result<u16, i32> {
        unreachable!("not in a request's record")
    }
    fn bool(&mut self) -> Result<bool, i32> {
        let mut v = Default::default();
        match self.read_bool(&mut v) {
            0 => Ok(v),
            error => Err(error),
        }
    }
    fn f32(&mut self) -> Result<f32, i32> {
        unreachable!("not in a request's record")
    }
    fn bytes(&mut self, _len: usize) -> Result<Vec<u8>, i32> {
        unreachable!("not in a request's record")
    }
}

impl SavedPaths for SaveFile {
    fn save_path(&mut self, path: u64) {
        // `EESaveAutoPathRequest`: every field (save 0.277)
        // SAFETY: the group's live request
        let rr = { request::record(path) };
        rr.write(self);
    }
    fn load_path(&mut self) -> (i32, u64) {
        // `EELoadAutoPathRequest`: a new request (one reference, the caller's), none on an error
        match RequestRecord::read(self) {
            Ok(rr) => (0, request::from_record(&rr)),
            Err(e) => (e, 0),
        }
    }
}

// ---- the entry points (the C++ names' members; `g` the group)

/// `GetNumUnits()`.
///
/// # Safety
/// `g` is a live group (as for every entry point below).
pub fn ee_units_group_len(g: *mut EeUnitsGroup) -> u32 {
    go::len(g) as u32
}

/// `GetUnit(i)`.
///
/// # Safety
/// As [`ee_units_group_reference`].
pub fn ee_units_group_unit(g: *mut EeUnitsGroup, i: i32) -> *mut c_void {
    go::unit_at(g, i as usize) as usize as *mut c_void
}

/// `Contains(unit)`.
///
/// # Safety
/// As [`ee_units_group_reference`].
pub fn ee_units_group_contains(g: *mut EeUnitsGroup, unit: *mut c_void) -> bool {
    go::contains(g, unit as u64)
}

/// `SetFormation(formation)`.
///
/// # Safety
/// As [`ee_units_group_reference`]; `formation` 0 or a live formation.
pub fn ee_units_group_set_formation(g: *mut EeUnitsGroup, formation: *mut c_void) {
    go::set_formation(&mut GameGroups, g, formation as u64)
}

/// `GetBounds(out)`: `out` the rectangle's bottom, left, right, top.
pub fn ee_units_group_bounds(g: *mut EeUnitsGroup, out: &mut [f32; 4]) {
    go::bounds(&mut GameGroups, g, out)
}

/// `GetFlags()`'s 17 flags.
pub fn ee_units_group_flags(g: *mut EeUnitsGroup) -> [u8; 17] {
    go::flags(&mut GameGroups, g)
}

/// `Load(major, minor, file)` / `Save(major, minor, file)` (`save`) using the active save file.
pub fn ee_units_group_file(g: *mut EeUnitsGroup, save: bool, file: *mut c_void) -> i32 {
    let mut s = SaveFile { file };
    if save {
        go::save(&mut GameGroups, g, &mut s)
    } else {
        go::load(&mut GameGroups, g, &mut s)
    }
}

/// `SetGoal(goal, queued)`.
pub fn ee_units_group_set_goal(g: *mut EeUnitsGroup, goal: u64, queued: bool) {
    go::set_goal(&mut GameGroups, g, goal, queued)
}

/// `TellGroup(unit, location)`.
pub fn ee_units_group_tell(g: *mut EeUnitsGroup, unit: *mut c_void, location: [f32; 3]) {
    go::tell_group(&mut GameGroups, g, unit as u64, location)
}

/// Record a reserved destination only while the unit belongs to an active group.
pub(crate) fn notify_group(unit: u64, point: [f32; 3]) {
    if let Some(group) = crate::units::rec::with_unit(unit, |u| u.complex.mActiveGroup).flatten() {
        go::tell_group(&mut GameGroups, group.to_raw() as G, unit, point);
    }
}

/// `EESaveActiveGroups(file)` using the active save file.
///
/// # Safety
/// `file` the primitive's open file.
pub fn ee_units_groups_save_active(file: *mut c_void) {
    go::save_all(&mut GameGroups, &mut SaveFile { file })
}

/// `EELoadActiveGroups(file)`: the first read error; the groups come back at the loaded game's first tick.
///
/// # Safety
/// As [`ee_units_groups_save_active`].
pub fn ee_units_groups_load_active(file: *mut c_void) -> i32 {
    match go::load_all(&mut GameGroups, &mut SaveFile { file }) {
        Err(e) => e as i32,
        Ok(lists) => {
            // at the first tick (the units are back), before the graph searches are resolved (EEAfterLoadLast)
            crate::world::game_hooks::after_load(
                crate::world::game_hooks::LoadPhase::Restore,
                Box::new(move || go::restore_all(&mut GameGroups, &mut { lists })),
            );
            0
        }
    }
}

/// The registered continent manager's record (`gContinentManager`).
pub(crate) fn cm() -> &'static crate::astar::cm::EeAStarCmRecord {
    crate::astar::world_view::registered()
}

/// `gContinentManager.GetPathAreaIDAt(EETileLocation(x, y))`: the path area's id at the tile, 0 if none (was
/// EEGroup.cpp's C++; units round 20).
pub(crate) fn path_area_id_at(x: i32, y: i32) -> u16 {
    let area = cm().area_at(crate::astar::cm_queries::CmArea::PathArea, x, y);
    if area == 0 {
        return 0;
    }
    crate::astar::objects::with_path_area(area, |pa| pa.id).unwrap_or(0)
}

/// `gMapWidth`, `gMapHeight` (the continent manager's record's: ee_game global_objects.rs)
pub(crate) fn map_dimensions() -> (i64, i64) {
    let r = cm();
    (r.width as i64, r.height as i64)
}
