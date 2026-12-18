//! Group operations on live game records. World borrows end before a game callback
//! can inspect the same player or unit again.
#![allow(clippy::unnecessary_cast)] // `c_long` is 32 bits on Windows and 64 elsewhere

pub type GameGroups<'a> = OwnedGroups<'a>;

/// Groups and player operations bound to an explicit simulation [`GameWorld`](crate::world::game_hooks::GameWorld).
#[derive(Clone, Copy)]
pub struct OwnedGroups<'a>(&'a dyn crate::world::game_hooks::GameWorld);

impl OwnedGroups<'_> {
    pub fn for_owner(owner: &dyn crate::world::game_hooks::GameWorld) -> OwnedGroups<'_> {
        OwnedGroups(owner)
    }
}

pub trait GroupWorld {
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
}

impl GroupWorld for OwnedGroups<'_> {
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.0
    }
}

mod live {
    #[cfg(not(test))]
    use super::GameGroups;
    use super::{GroupWorld, OwnedGroups};
    #[cfg(not(test))]
    use crate::astar::pm::{FileIn, FileOut, Item, RequestRecord};
    use crate::astar::request;
    #[cfg(not(test))]
    use crate::units::group_obj::SavedPaths;
    use crate::units::group_obj::{self as go, group_lists_mut as lists_mut, GroupHost, GroupUnit, G};
    #[cfg(not(test))]
    use crate::units::save_prim::{Primitive, SaveIo};
    use crate::world::{UnitView, WorldView};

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

    impl go::GroupRecords for crate::World {
        fn player_id(&self, player: u64) -> u32 {
            self.player_by_handle(player).map_or(0, crate::world::Player::raw_id)
        }
        fn fill_members(&self, player: u64, ids: &[u32], slot: i64) -> crate::units::ffi::SelectedMembers {
            crate::units::ffi::Selection::Fill { player: Some(player), slot }.read(self, ids)
        }
        type Layout<'a> = crate::formations::units::PathFormation<'a>;
        fn path_layout<'a>(&self, formation: u64, units: &'a [u64]) -> Self::Layout<'a> {
            crate::formations::units::PathFormation::new(self, formation, units)
        }

        fn member_by_id(&self, id: u32) -> u64 {
            crate::units::uu_cases::saved_order_unit(self, id)
        }

        fn player_unit(&self, player: u64, id: u32) -> u64 {
            crate::units::player_units::player_unit_in(self, player, id).map_or(0, |unit| unit.as_handle())
        }

        fn is_complex(&self, unit: u64) -> bool {
            self.units()
                .get_by_handle(unit)
                .is_some_and(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
        }

        fn path_member(&self, id: u32) -> Option<u64> {
            let handle = self.member_by_id(id);
            let unit = UnitView::from_world_handle(self, handle)?;
            (unit.is_complex()
                && unit.hit_points() > 0
                && !unit.complex_fields().mIsDisabled
                && unit.tile_in(self).is_some())
            .then_some(handle)
        }

        fn keeps(&self, test: u32, unit: u64) -> bool {
            use crate::units::group::{keeps_citizen, keeps_ground_attacker, keeps_non_citizen};
            let id = UnitView::from_world_handle(self, unit).map_or(0, |u| u.id());
            let record = self.unit_record(id);
            match test {
                0 => keeps_non_citizen(record.as_ref()),
                1 => keeps_ground_attacker(record.as_ref()),
                _ => keeps_citizen(record.as_ref()),
            }
        }
        fn snapshot(&self, unit: u64) -> GroupUnit {
            UnitView::from_world_handle(self, unit).map_or_else(GroupUnit::default, |view| unit_of(self, &view))
        }

        fn player_group_slots(&self, player: u64) -> go::PlayerGroupSlots {
            self.player_by_handle(player)
                .map(|pl| go::PlayerGroupSlots {
                    active: pl.objects.mActiveGroup.raw() as u64,
                    selected: pl.objects.mSelectedGroup.raw() as u64,
                    hot_keys: pl.objects.mGroups.map(|g| g.raw() as u64),
                })
                .unwrap_or_default()
        }
        fn world_players(&self) -> Vec<u64> {
            if crate::units::rec::standalone_orders(self) {
                let mut slots = Vec::new();
                for (seat, player) in self.players() {
                    slots.resize(seat.index() + 1, 0);
                    slots[seat.index()] = player.as_handle();
                }
                return slots;
            }
            let Some(view) = WorldView::from_world(self) else { return Vec::new() };
            let header = view.rts().get();
            // During reload the published slots can differ from the installed
            // arena. Keep empty slots, which also have two saved list lengths.
            (0..header.mNumPlayers as usize).map(|i| header.mPlayers.get(i).map_or(0, |&p| p as usize as u64)).collect()
        }
        fn player_groups(&self, player: u64, list: go::GroupList) -> &[u64] {
            self.player_by_handle(player)
                .and_then(|p| p.group_lists.as_ref())
                .expect("live player for group lists")
                .get(list)
        }
        fn terrain_flags(&self, unit: u64) -> [u8; 17] {
            #[cfg(not(test))]
            {
                crate::units::gather_spot::unit_terrain_flags_in(self, unit).map(u8::from)
            }
            #[cfg(test)]
            {
                let _ = unit;
                [1; 17]
            }
        }
        fn continent_of(&self, unit: u64) -> u16 {
            let (_, x, y) = crate::astar::cm_queries::unit_facts_in(self, unit);
            crate::units::rec::order_terrain(self)
                .map_or(0, |r| r.continent_id_at_in(self, crate::astar::continent_grid::TilePoint { x, y }))
        }
        fn continent_at(&self, x: i64, y: i64) -> u16 {
            let point = crate::astar::continent_grid::TilePoint { x: x as i32, y: y as i32 };
            crate::units::rec::order_terrain(self).map_or(0, |r| r.region_id_in(self, point, 4))
        }
        fn subsector_at(&self, x: i64, y: i64) -> (i64, i64) {
            let point = crate::astar::continent_grid::TilePoint { x: x as i32, y: y as i32 };
            let sub = crate::astar::world_view::search_terrain(self).map_or(0, |r| r.sub_sector_at_in(self, point));
            self.areas().sub(sub).map_or((0, 0), |s| (s.location.x as i64, s.location.y as i64))
        }
        fn path_area_at(&self, x: i64, y: i64) -> u16 {
            let point = crate::astar::continent_grid::TilePoint { x: x as i32, y: y as i32 };
            let area = crate::astar::world_view::search_terrain(self)
                .map_or(0, |r| r.area_at_in(self, crate::astar::cm_queries::CmArea::PathArea, point));
            self.areas().path_area(area).map_or(0, |pa| pa.rec.id)
        }
        fn slot_area_at(&self, x: i64, y: i64) -> Option<u16> {
            let map = crate::astar::world_view::search_terrain(self)?;
            ((x as u32) < map.width as u32 && (y as u32) < map.height as u32).then(|| self.path_area_at(x, y))
        }
        fn player_units(&self, player: u64) -> Vec<u64> {
            crate::units::player_units::Roster::Player(player).handles_in(self, false)
        }
        fn viewed_unit(&self, player: u64) -> u64 {
            self.player_by_handle(player).map_or(0, |p| p.objects.mViewedUnit.raw() as u64)
        }
        fn selection_pair(&self, player: u64) -> go::SelectionPair {
            crate::units::player::with_player_in(self, player, |pl| go::SelectionPair {
                active: pl.objects.mActiveGroup.raw() as u64,
                selected: pl.objects.mSelectedGroup.raw() as u64,
            })
            .unwrap_or_default()
        }
        fn saved_group_at(&self, player: u64, index: i64) -> u64 {
            let Ok(index) = usize::try_from(index) else { return 0 };
            crate::units::player::with_player_in(self, player, |pl| {
                pl.objects.mGroups.get(index).map_or(0, |group| group.raw() as u64)
            })
            .unwrap_or(0)
        }
        fn area_effect_radius(&self, template: i64) -> f32 {
            self.area_template(template as u32).expect("live area template").fields.mRadius
        }
        fn current_selection(&self) -> Option<(u64, u64)> {
            let p = WorldView::from_world(self)?.current_player()?;
            Some((p.handle(), p.selected_group_handle()))
        }
    }

    impl GroupHost for OwnedGroups<'_> {
        type Records = crate::World;
        fn records<'a>(&'a self, world: &'a crate::World) -> &'a Self::Records {
            world
        }
        fn remove_member(
            &mut self,
            group: G,
            source: go::RemovalSource<'_>,
            sim_world: &mut crate::World,
        ) -> Option<usize> {
            go::RemovePass::new(group, source).run(self, sim_world)
        }
        fn transfer_selection(&mut self, source: go::SelectionSource, sim_world: &mut crate::World) -> u64 {
            let mut pending = None;
            loop {
                let release = {
                    let world = &mut *sim_world;
                    let (copy, _) = pending.get_or_insert_with(|| source.prepare(world, world));
                    copy.advance(world)
                };
                let Some(last) = release else {
                    return pending.expect("prepared selection").1;
                };
                #[cfg(not(test))]
                last.finish(self.world_owner(), sim_world);
                #[cfg(test)]
                let _ = last;
            }
        }
        fn reference_unit(&mut self, unit: u64, sim_world: &mut crate::World) {
            #[cfg(not(test))]
            crate::units::cu_fwd_view::add_unit_ref_in(self.world_owner(), unit, sim_world);
            #[cfg(test)]
            crate::units::step::UnitStep::for_tick(sim_world, unit).retain();
        }
        fn dereference_unit(&mut self, unit: u64, sim_world: &mut crate::World) {
            #[cfg(not(test))]
            crate::units::cu_fwd_view::release_unit_ref_in(self.world_owner(), unit, sim_world);
            #[cfg(test)]
            let _ = crate::units::step::UnitStep::for_tick(sim_world, unit).release(|_, _| ());
        }
        fn request_cluster(
            &mut self,
            g: G,
            cluster: go::ClusterRequest,
            to: (i64, i64),
            batch: &mut go::ClusterBatch,
            sim_world: &mut crate::World,
        ) -> Option<go::PathDelivery> {
            let call = cluster.call(to);
            crate::astar::pm::call_then(
                self.world_owner(),
                |_| (call, ()),
                |world, reply| {
                    let path = reply.map_or(0, |(reply, ())| reply.request());
                    let ready = cluster.reply(path).take(world, g);
                    go::next_path(world, world, g, ready, Some(batch))
                },
                sim_world,
            )
        }
        fn cancel_and_release(&mut self, path: u64, sim_world: &mut crate::World) {
            request::cancel_and_release(self.world_owner(), path, sim_world);
        }
        fn set_group_path(&mut self, unit: u64, points: &[[f32; 3]], sim_world: &mut crate::World) {
            // `unit->SetGroupPathGoals(points)` (waypoints.rs)
            #[cfg(not(test))]
            crate::units::waypoints::group_path_goals(self.world_owner(), unit, points, sim_world);
            #[cfg(test)]
            let _ = (unit, points);
        }
        fn post_selection(&mut self, owner: &crate::world::ui_posts::UiTarget) {
            if let Some(ui) = owner.current() {
                ui.icon_bar_once();
            }
        }
        fn post_saved_group(
            &mut self,
            owner: &crate::world::ui_posts::UiTarget,
            index: i32,
            _sim_world: &mut crate::World,
        ) {
            // (the C++ tests `gUserInterface != NULL` first)
            if let Some(ui) = owner.current() {
                ui.saved_group(i64::from(index));
            }
        }
        fn release_groups(&mut self, player: u64, which: go::GroupTeardown, sim_world: &mut crate::World) {
            let mut release = None;
            while let Some(callback) = {
                let world = &mut *sim_world;
                let pass = release.get_or_insert_with(|| which.begin(world, player));
                let callback = pass.advance(world);
                if callback.is_none() && matches!(which, go::GroupTeardown::Running) {
                    lists_mut(world, player).running.clear();
                }
                callback
            } {
                callback.deliver(self, sim_world);
            }
        }
        fn end_order(&mut self, group: u64, end: go::OrderEnd, sim_world: &mut crate::World) {
            let mut released = None;
            while let Some(pending) = end.retire(sim_world, group, released) {
                released = Some(pending.release(self.world_owner(), sim_world));
            }
        }
        fn goal_location(&mut self, target: go::PathTarget, sim_world: &mut crate::World) -> [f32; 3] {
            target.0.point_for_owner(self.world_owner(), [0.; 3], sim_world)
        }
        fn delete_goal(&mut self, goal: u64, sim_world: &mut crate::World) {
            crate::units::goal_obj::delete_goal_in(self.world_owner(), goal, sim_world);
        }
        fn goal_moves_together(world: &crate::World, goal: u64) -> bool {
            world.goals().get_raw(goal).is_some_and(|g| {
                g.kind == GOAL_LOCATION
                    && matches!(&g.state,crate::world::goal::GoalKind::Location(l) if l.group_movement)
            })
        }
    }

    pub(crate) fn refresh_outlines_in(world: &mut crate::World, group: G, changed: Option<u64>) {
        use crate::units::rec::{MapSource, MapWrite};
        let (areas, continents) = match go::selection_outlines(world, world, group, changed) {
            go::Outlines::Keep => return,
            go::Outlines::Clear => {
                MapWrite::ClearOutlines.edit_in(world, |m| m.tile_runs.clear());
                return;
            }
            go::Outlines::Draw { areas, continents } => (areas, continents),
        };
        let Some((handle, space, mut runs)) = MapWrite::Plain(MapSource::Published)
            .edit_in(world, |map| (map.as_handle(), map.terrain.is_space_map(), std::mem::take(&mut map.tile_runs)))
        else {
            MapWrite::ShowOutlines(None).edit_in(world, |_| ());
            return;
        };
        crate::terrain::raise::selection_runs(
            &areas,
            &continents,
            space,
            &mut |x, y| {
                crate::units::rec::order_terrain(world).expect("continent terrain must be installed").region_id_in(
                    world,
                    crate::astar::continent_grid::TilePoint { x, y },
                    4,
                )
            },
            &mut runs,
        );
        MapWrite::ShowOutlines(Some(handle)).edit_in(world, |map| map.tile_runs = runs);
    }

    #[cfg(not(test))]
    impl crate::units::selection::SelectionRecords for crate::World {
        fn selection_candidate(&self, unit: u64) -> Option<GroupUnit> {
            if let Some(class) = crate::units::rec::unit_in(self, unit).and_then(|u| self.class(u.unit.mUnitClass?)) {
                let f = &class.fields;
                if !crate::units::cls_dispatch::selectable(f.mCategory as usize, f.mUnitType, f.mIsFlare) {
                    return None;
                }
            }
            Some(go::GroupRecords::snapshot(self, unit))
        }
        fn has_doppelganger(&self, player: u64, unit: u64) -> bool {
            let position = self.units().get_by_handle(unit).and_then(|u| u.rts.mTile);
            let tile = crate::units::rec::tile_handle_in(self, position);
            let id = self.player_by_handle(player).map_or(0, |p| p.raw_id());
            tile != 0 && crate::units::dm_body::get_doppelganger(self, tile, unit, i64::from(id)).is_some()
        }
        fn sees_all(&self, player: u64) -> bool {
            self.player_by_handle(player).is_some_and(|p| p.rts.mSeesAll)
        }
    }

    #[cfg(not(test))]
    impl crate::units::selection::SelectionHost for OwnedGroups<'_> {
        fn replace_view(&mut self, player: u64, unit: u64, sim_world: &mut crate::World) -> G {
            let mut change = crate::units::selection::ViewReplacement::new(player, unit);
            loop {
                match change.advance(sim_world) {
                    Ok(group) => return group,
                    Err(last) => last.finish(self.world_owner(), sim_world),
                }
            }
        }
        fn play_sound(
            &mut self,
            player: u64,
            speaker: crate::units::selection::Speaker,
            cue: crate::units::selection::Sound,
            sim_world: &mut crate::World,
        ) {
            speaker.queue(sim_world, player, cue)
        }
    }

    /// `kGoalLocation`
    const GOAL_LOCATION: u8 = 1;

    #[cfg(not(test))]
    mod entry_points {
        use super::*;

        /// The saved game's file (the player save's primitives, `EESaveFilePrimitive` over the `FSFile`) and its path
        /// requests.
        struct SaveFile {
            file: ee_base::fs::FileHandle,
        }
        impl SaveIo for SaveFile {
            fn transfer(&mut self, field: Primitive<'_>) -> i32 {
                crate::units::player_save::SaveCtx::of(self.file).transfer(field)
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
            fn save_path(&mut self, path: &RequestRecord) {
                path.write(self);
            }
            fn load_path(&mut self) -> Result<RequestRecord, i32> {
                RequestRecord::read(self)
            }
        }

        // ---- the entry points (the C++ names' members; `g` the group)

        /// `EESaveActiveGroups(file)` using the active save file.
        pub fn ee_units_groups_save_active(
            owner: &dyn crate::world::game_hooks::GameWorld,
            file: ee_base::fs::FileHandle,
            sim_world: &mut crate::World,
        ) {
            go::save_all(&mut GameGroups::for_owner(owner), &mut SaveFile { file }, sim_world)
        }

        /// Decode a complete active-group section before touching the destination.
        pub fn read_active_groups(file: ee_base::fs::FileHandle) -> Result<Vec<Vec<go::SavedGroup>>, i32> {
            go::load_all(&mut SaveFile { file })
        }

        impl crate::world::game_hooks::LoadQueue {
            /// Resolve after units return and before graph searches.
            pub fn restore_groups(&mut self, lists: Vec<Vec<go::SavedGroup>>) {
                self.queue(crate::world::game_hooks::WorldFixup::Groups(go::GroupRestore::new(lists)));
            }
        }
    }

    #[cfg(not(test))]
    pub use entry_points::*;
}

#[cfg(test)]
pub(super) use live::refresh_outlines_in;
#[cfg(not(test))]
pub use live::*;

#[cfg(test)]
mod tests {
    use super::GameGroups;
    use crate::ids::{ClassId, GroupId, PlayerId};
    use crate::units::group_obj;
    use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    use crate::world::game_hooks::GameWorld;
    use crate::world::goal::GoalKind;
    use crate::world::group::GroupKind;
    use crate::world::{Player, Unit, UnitClass, World};

    struct IsolatedOwner(std::sync::Mutex<World>, std::sync::atomic::AtomicUsize);

    impl IsolatedOwner {
        fn new() -> Self {
            Self(std::sync::Mutex::new(World::new()), 0.into())
        }
    }

    impl GameWorld for IsolatedOwner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
            self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            match self.0.try_lock() {
                Ok(guard) => f(&guard),
                Err(std::sync::TryLockError::Poisoned(e)) => f(&e.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) => panic!("no nested group_host world borrow"),
            }
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
            self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            match self.0.try_lock() {
                Ok(mut guard) => f(&mut guard),
                Err(std::sync::TryLockError::Poisoned(e)) => f(&mut e.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) => panic!("no nested group_host world borrow"),
            }
        }
    }

    #[test]
    fn remote_selection_copies_and_remembers_a_slot_in_one_membership_edit() {
        let cell = IsolatedOwner::new();
        let owner: &dyn GameWorld = &cell;
        let (slot, selection, expected) = owner.update(|world| {
            let player = world.register_unplaced_player(Box::new(Player::new()));
            let slot = group_obj::new_in(world, GroupKind::Saved, player, 4);
            let selection = group_obj::new_in(world, GroupKind::Selected, player, 0);
            let expected = [1, 2, 3].map(|id| {
                let mut unit = Box::new(Unit::new(true));
                unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
                unit.rts.mIsValid = true;
                unit.rts.mUnitID = id;
                unit.rts.mTileX = 2;
                unit.rts.mTileY = 3;
                world.units_mut().insert(unit, true).1
            });
            world.groups_mut().get_raw_mut(slot as u64).unwrap().units.extend(expected);
            (slot, selection, expected)
        });
        let mut groups = GameGroups::for_owner(owner);
        let accesses = || cell.1.load(std::sync::atomic::Ordering::Relaxed);
        let start = accesses();
        owner.update(|sim_world| group_obj::select_saved_group(&mut groups, selection, slot, true, sim_world));
        // Clear and outline cleanup precede the batch of three additions.
        assert_eq!(accesses() - start, 1);
        owner.inspect(|world| {
            assert_eq!(group_obj::units(world, selection), expected);
            assert_eq!(group_obj::saved_group_of(world, selection as u64), slot as u64);
        });
    }

    #[test]
    fn empty_slots_release_but_whole_selection_orders_survive() {
        use super::super::host::Formation;
        let cell = IsolatedOwner::new();
        let owner: &dyn GameWorld = &cell;
        let (player, selection) = owner.update(|world| {
            let mut pl = Box::new(Player::new());
            pl.rts.mPlayerID = 1;
            pl.group_lists = Some(Default::default());
            let player = pl.as_handle();
            world.set_player(PlayerId::new(1).unwrap(), pl);
            (player, group_obj::new_in(world, GroupKind::Selected, player, 0))
        });
        let mut host = GameGroups::for_owner(owner);
        let slot = Formation::Slot { slot: 1, by_speed: true };
        assert_eq!(
            owner.update(|sim_world| group_obj::form_group(&mut host, player, selection, slot, sim_world)),
            None
        );
        owner.inspect(|w| assert_eq!(w.groups().len(), 1));
        let attack = Formation::Attack { slot: 1, queued: true };
        assert_eq!(
            owner.update(|sim_world| group_obj::form_group(&mut host, player, selection, attack, sim_world)),
            None
        );
        let accesses = || cell.1.load(std::sync::atomic::Ordering::Relaxed);
        let start = accesses();
        let (detached, _) = owner
            .update(|sim_world| group_obj::form_group(&mut host, player, selection, Formation::Whole, sim_world))
            .unwrap();
        assert_eq!(accesses() - start, 1);
        let (pending, _) = owner
            .update(|sim_world| group_obj::form_group(&mut host, player, selection, Formation::Pending, sim_world))
            .unwrap();
        assert_eq!(accesses() - start, 2, "membership and publication share the allocation borrow");
        owner.inspect(|w| {
            let lists = w.player_by_handle(player).unwrap().group_lists.as_ref().unwrap();
            assert_eq!(lists.pending, [pending as u64]);
            assert_eq!(group_obj::references(w, detached), 1);
            assert_eq!(group_obj::references(w, pending), 1);
        });
    }

    #[test]
    fn reset_paths_keeps_the_original_builders_but_resumes_the_current_queue() {
        use crate::units::group_obj::ResetPaths;
        let mut world = World::new();
        let (a, first) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (b, second) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (c, late) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (target, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (held, _) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        world.units_mut().set_holders(held, 3);
        for key in [a, b, c] {
            let cx = &mut world.units_mut().get_mut(key).unwrap().complex;
            cx.mHasShiftQueuedBuild = true;
            cx.mCitizenBuildQueue.push(Some(held));
        }
        world.units_mut().get_mut(a).unwrap().complex.mCitizenBuildQueue.insert(0, Some(target));
        let group = group_obj::new_in(&mut world, GroupKind::Active, 0, 0);
        world.groups_mut().get_raw_mut(group as u64).unwrap().units = vec![first, 0, second];
        let mut reset = ResetPaths::begin(&world, group);
        let last = reset.advance(&mut world).unwrap();
        assert_eq!(last.unit, handle);
        assert_eq!(world.units().get(a).unwrap().complex.mCitizenBuildQueue[0], Some(target));
        // Simulate a destructor replacing the group roster and the live queue tail.
        world.groups_mut().get_raw_mut(group as u64).unwrap().units = vec![late];
        world.units_mut().get_mut(a).unwrap().complex.mCitizenBuildQueue.push(None);
        assert!(reset.advance(&mut world).is_none());
        for key in [a, b] {
            let cx = &world.units().get(key).unwrap().complex;
            assert!(!cx.mHasShiftQueuedBuild);
            assert!(cx.mCitizenBuildQueue.is_empty());
        }
        assert!(world.units().get(c).unwrap().complex.mHasShiftQueuedBuild);
        assert_eq!(world.units().get(held).unwrap().reference_count, 1);
    }

    #[test]
    fn attack_resolves_the_first_command_id_after_goal_retirement() {
        use crate::units::{
            gather::{Gather, GOAL_GATHER},
            group_obj::{command_id, first_unit, OrderEnd},
        };
        let cell = IsolatedOwner::new();
        let owner: &dyn GameWorld = &cell;
        let (group, goal, pending) = owner.update(|world| {
            let group = group_obj::new_in(world, GroupKind::Active, 0, 0);
            world.goals_mut().enable_fixture_orders();
            let goal = world.goals_mut().alloc(GOAL_GATHER, true, 0).to_raw();
            world.goals_mut().set_kind_state(goal, GoalKind::Gather(Gather::empty()));
            world.groups_mut().get_raw_mut(group as u64).unwrap().goal = goal;
            let pending = OrderEnd::Clear.retire(world, group as u64, None).unwrap();
            assert_eq!(group_obj::goal_of(world, group as u64), goal);
            assert_eq!(command_id(world, first_unit(world, group)), u32::MAX);
            (group, goal, pending)
        });
        let released = owner.update(|sim_world| pending.release(owner, sim_world));
        owner.update(|world| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mUnitID = 117;
            let (_, handle) = world.units_mut().insert(unit, true);
            world.groups_mut().get_raw_mut(group as u64).unwrap().units = vec![handle];
            assert!(OrderEnd::Clear.retire(world, group as u64, Some(released)).is_none());
            assert!(world.goals().get_raw(goal).is_none());
            assert_eq!(group_obj::goal_of(world, group as u64), 0);
            assert_eq!(command_id(world, first_unit(world, group)), 117);
        });
    }

    #[test]
    fn smart_farmers_queue_and_finish_a_fresh_group_in_one_edit() {
        use group_obj::{GroupHost, OrderEnd};
        use std::sync::atomic::Ordering;
        let cell = IsolatedOwner::new();
        let owner: &dyn GameWorld = &cell;
        let (player, group) = owner.update(|world| {
            let mut pl = Box::new(Player::new());
            pl.rts.mPlayerID = 1;
            pl.group_lists = Some(Default::default());
            let player = pl.as_handle();
            world.set_player(PlayerId::new(1).unwrap(), pl);
            (player, group_obj::new_in(world, GroupKind::Active, player, 0))
        });
        let before = cell.1.load(Ordering::Relaxed);
        owner.update(|sim_world| {
            GameGroups::for_owner(owner).end_order(group as u64, OrderEnd::FinishPending(player), sim_world)
        });
        assert_eq!(cell.1.load(Ordering::Relaxed), before + 1);
        owner.inspect(|world| {
            let lists = world.player_by_handle(player).unwrap().group_lists.as_ref().unwrap();
            assert_eq!(lists.pending, [group as u64]);
            assert_eq!(lists.finished, [group as u64]);
            assert_eq!(group_obj::references(world, group), 2);
        });
    }

    #[test]
    fn finish_releases_detached_goal_before_publishing_the_group() {
        use crate::units::gather::{Gather, GOAL_GATHER};
        let cell = IsolatedOwner::new();
        let owner: &dyn GameWorld = &cell;
        let (player, group, goal) = owner.update(|world| {
            let mut pl = Box::new(Player::new());
            pl.rts.mPlayerID = 1;
            pl.group_lists = Some(Default::default());
            let player = pl.as_handle();
            world.set_player(PlayerId::new(1).unwrap(), pl);
            let group = group_obj::new_in(world, GroupKind::Active, player, 0);
            world.goals_mut().enable_fixture_orders();
            let goal = world.goals_mut().alloc(GOAL_GATHER, true, 0).to_raw();
            world.goals_mut().set_kind_state(goal, GoalKind::Gather(Gather::empty()));
            world.groups_mut().get_raw_mut(group as u64).unwrap().goal = goal;
            (player, group, goal)
        });
        owner.update(|sim_world| group_obj::finish(&mut GameGroups::for_owner(owner), group, sim_world));
        owner.inspect(|w| {
            assert!(w.goals().get_raw(goal).is_none());
            assert_eq!(group_obj::goal_of(w, group as u64), 0);
            assert_eq!(group_obj::references(w, group), 2);
            let lists = w.player_by_handle(player).unwrap().group_lists.as_ref().unwrap();
            assert_eq!(lists.finished, [group as u64]);
        });
    }

    #[test]
    fn split_admission_creates_before_validation_and_releases_the_previous_group() {
        let cell = IsolatedOwner::new();
        let owner: &dyn GameWorld = &cell;
        let (parent, unit, id) = owner.update(|world| {
            let class = ClassId::new(1);
            let mut cls = UnitClass::new();
            cls.fields.mUnitType = 10;
            world.unit_classes_mut().insert(class, cls);
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mIsValid = true;
            unit.unit.mHitPoints = 0;
            unit.unit.mUnitClass = Some(class);
            let (id, unit) = world.units_mut().insert(unit, true);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            let parent = group_obj::new_in(world, GroupKind::Active, 0, 0);
            (parent, unit, id)
        });
        let join = |split| {
            let (group, pending) = owner.update(|world| group_obj::join_split(world, (parent as u64, split), unit));
            owner.update(|sim_world| {
                group_obj::finish_admission(&mut GameGroups::for_owner(owner), group, unit, pending, sim_world)
            });
            group
        };
        let split = join(0);
        owner.update(|world| {
            assert!(world.groups().get_raw(split).unwrap().units.is_empty());
            world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 10;
            crate::units::step::UnitStep::for_tick(world, unit)
                .change_membership(group_obj::Membership::Join(parent as u64));
        });
        assert_eq!(join(split), split);
        owner.inspect(|world| {
            assert_eq!(group_obj::references(world, parent), 1);
            let group = world.groups().get_raw(split).unwrap();
            assert_eq!(group.references, 2);
            assert_eq!(group.units, [unit]);
            assert_eq!(world.units().get(id).unwrap().complex.mActiveGroup, GroupId::from_raw(split));
        });
        // Repeating AddMember appends and retains the unit, but must not
        // take another reference to a group it already belongs to.
        owner.update(|sim_world| {
            group_obj::add_member(&mut GameGroups::for_owner(owner), split as group_obj::G, unit, false, sim_world)
        });
        owner.inspect(|world| {
            let group = world.groups().get_raw(split).unwrap();
            assert_eq!(group.references, 2);
            assert_eq!(group.units, [unit, unit]);
            assert_eq!(world.units().holders(id), Some(3));
        });
    }

    #[test]
    fn two_worlds_isolate_group_new_add_order_remove_and_clear_without_global_world() {
        let cell_a = IsolatedOwner::new();
        let cell_b = IsolatedOwner::new();
        let owner_a: &dyn GameWorld = &cell_a;
        let owner_b: &dyn GameWorld = &cell_b;

        let setup = |owner: &dyn GameWorld, (unit_type, kind_flags): (u32, i32), group_movement: bool| {
            owner.update(|w| {
                let cid = ClassId::new(1);
                let mut cls = UnitClass::new();
                cls.fields.mUnitType = unit_type;
                cls.fields.mKindFlags = kind_flags;
                w.unit_classes_mut().insert(cid, cls);

                let slot = PlayerId::new(1).unwrap();
                let mut pl = Box::new(Player::new());
                pl.rts.mPlayerID = 1;
                pl.group_lists = Some(Default::default());
                let player = pl.as_handle();
                w.set_player(slot, pl);

                let mut make_unit = |uid: u32| {
                    let mut u = Box::new(Unit::new(true));
                    u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
                    u.rts.mIsValid = true;
                    u.rts.mUnitID = uid;
                    u.rts.mPlayer = Some(slot);
                    u.unit.mHitPoints = 50;
                    u.unit.mUnitClass = Some(cid);
                    let (id, handle) = w.units_mut().insert(u, true);
                    w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
                    (id, handle)
                };
                let (id1, u1) = make_unit(101);
                let (id2, u2) = make_unit(102);

                let goal = w.goals_mut().alloc(1, true, 0).to_raw();
                w.goals_mut().set_kind_state(
                    goal,
                    GoalKind::Location(crate::units::location::EeUnitsLocationGoal {
                        group_movement,
                        ..Default::default()
                    }),
                );
                (player, (id1, u1), (id2, u2), goal)
            })
        };

        let (player_a, (id1_a, u1_a), (id2_a, u2_a), goal_a) = setup(owner_a, (10, 0x4), true);
        let (player_b, (id1_b, u1_b), (_, u2_b), goal_b) = setup(owner_b, (20, 0x8), false);

        let mut host_a = GameGroups::for_owner(owner_a);
        let mut host_b = GameGroups::for_owner(owner_b);

        let sel_a =
            owner_a.update(|sim_world| group_obj::new(&mut host_a, GroupKind::Selected, player_a, 0, sim_world));
        let sel_b =
            owner_b.update(|sim_world| group_obj::new(&mut host_b, GroupKind::Selected, player_b, 0, sim_world));
        let act_a = owner_a.update(|sim_world| group_obj::new(&mut host_a, GroupKind::Active, player_a, 0, sim_world));
        let act_b = owner_b.update(|sim_world| group_obj::new(&mut host_b, GroupKind::Active, player_b, 0, sim_world));
        let saved_a = owner_a.update(|sim_world| group_obj::new(&mut host_a, GroupKind::Saved, player_a, 1, sim_world));
        let saved_b = owner_b.update(|sim_world| group_obj::new(&mut host_b, GroupKind::Saved, player_b, 1, sim_world));
        assert_eq!(sel_a as usize, sel_b as usize);
        assert_eq!(act_a as usize, act_b as usize);
        assert_eq!(saved_a as usize, saved_b as usize);

        owner_a.update(|sim_world| {
            group_obj::set_saved_group_in(&host_a, sel_a as usize as u64, saved_a as usize as u64, sim_world)
        });
        owner_a.update(|sim_world| group_obj::add(&mut host_a, sel_a, u1_a, sim_world));
        owner_b.update(|sim_world| group_obj::add(&mut host_b, sel_b, u1_b, sim_world));
        owner_b.update(|sim_world| group_obj::add(&mut host_b, sel_b, u2_b, sim_world));
        owner_a.update(|sim_world| group_obj::add(&mut host_a, saved_a, u1_a, sim_world));
        owner_b.update(|sim_world| group_obj::add(&mut host_b, saved_b, u2_b, sim_world));

        assert_eq!(owner_a.inspect(|w| group_obj::units(w, sel_a)), vec![u1_a]);
        assert_eq!(owner_a.inspect(|w| group_obj::saved_group_of(w, sel_a as usize as u64)), 0);
        assert_eq!(owner_b.inspect(|w| group_obj::units(w, sel_b)), vec![u1_b, u2_b]);
        assert_eq!(owner_a.inspect(|w| group_obj::type_counts(w, sel_a)), vec![(10, 1)]);
        assert_eq!(owner_b.inspect(|w| group_obj::type_counts(w, sel_b)), vec![(20, 2)]);
        assert_eq!(owner_a.inspect(|w| group_obj::kind_flags_of(w, sel_a as usize as u64)), 0x4);
        assert_eq!(owner_b.inspect(|w| group_obj::kind_flags_of(w, sel_b as usize as u64)), 0x8);

        let holders = || owner_a.inspect(|world| world.units().holders(id1_a).unwrap());
        let before = holders();
        let copy = owner_a.update(|sim_world| group_obj::new(&mut host_a, GroupKind::Selected, player_a, 0, sim_world));
        owner_a.update(|sim_world| group_obj::copy_selection(&mut host_a, copy, sel_a, sim_world));
        assert_eq!(holders(), before + 1);
        let accesses = || cell_a.1.load(std::sync::atomic::Ordering::Relaxed);
        let start = accesses();
        owner_a.update(|sim_world| group_obj::copy_selection(&mut host_a, copy, sel_a, sim_world));
        assert_eq!(accesses() - start, 1, "retained units can be replaced in one world edit");
        assert_eq!(holders(), before + 1);
        owner_a.update(|sim_world| group_obj::dereference(&mut host_a, copy, sim_world));
        assert_eq!(holders(), before);

        owner_a.update(|sim_world| group_obj::add(&mut host_a, act_a, u1_a, sim_world));
        owner_a.update(|sim_world| group_obj::add(&mut host_a, act_a, u2_a, sim_world));
        owner_b.update(|sim_world| group_obj::add(&mut host_b, act_b, u1_b, sim_world));
        assert_eq!(
            owner_a.inspect(|w| w.units().get(id2_a).unwrap().complex.mActiveGroup),
            GroupId::from_raw(act_a as usize as u64)
        );
        assert_eq!(
            owner_b.inspect(|w| w.units().get(id1_b).unwrap().complex.mActiveGroup),
            GroupId::from_raw(act_b as usize as u64)
        );

        owner_a.update(|sim_world| group_obj::order_goal(&mut host_a, act_a, goal_a, true, Some(77), sim_world));
        owner_b.update(|sim_world| group_obj::order_goal(&mut host_b, act_b, goal_b, false, Some(88), sim_world));
        assert_eq!(
            owner_a.inspect(|w| {
                let f = group_obj::active_group_fields(w, act_a as usize as u64);
                (group_obj::goal_of(w, act_a as usize as u64), f.mAction, f.mIsQueued, f.mMovesTogether)
            }),
            (goal_a, 77, true, true)
        );
        assert_eq!(
            owner_b.inspect(|w| {
                let f = group_obj::active_group_fields(w, act_b as usize as u64);
                (group_obj::goal_of(w, act_b as usize as u64), f.mAction, f.mIsQueued, f.mMovesTogether)
            }),
            (goal_b, 88, false, false)
        );

        owner_a.update(|sim_world| group_obj::remove_unit(&mut host_a, act_a, u1_a, sim_world));
        assert_eq!(owner_a.inspect(|w| group_obj::units(w, act_a)), vec![u2_a]);
        assert_eq!(owner_a.inspect(|w| w.units().get(id1_a).unwrap().complex.mActiveGroup), None);
        assert_eq!(owner_b.inspect(|w| group_obj::units(w, act_b)), vec![u1_b]);

        owner_a.update(|sim_world| group_obj::clear(&mut host_a, sel_a, sim_world));
        owner_a.update(|sim_world| group_obj::clear(&mut host_a, act_a, sim_world));
        owner_a.update(|sim_world| group_obj::clear(&mut host_a, saved_a, sim_world));
        assert_eq!(owner_a.inspect(|w| group_obj::len(w, sel_a)), 0);
        assert_eq!(owner_a.inspect(|w| group_obj::len(w, act_a)), 0);
        assert_eq!(owner_a.inspect(|w| group_obj::len(w, saved_a)), 0);
        assert_eq!(owner_b.inspect(|w| group_obj::len(w, sel_b)), 2);
        assert_eq!(owner_b.inspect(|w| group_obj::len(w, act_b)), 1);
        assert_eq!(owner_b.inspect(|w| group_obj::len(w, saved_b)), 1);

        owner_b.update(|sim_world| group_obj::clear(&mut host_b, sel_b, sim_world));
        owner_b.update(|sim_world| group_obj::clear(&mut host_b, act_b, sim_world));
        owner_b.update(|sim_world| group_obj::clear(&mut host_b, saved_b, sim_world));
        for g in [sel_a, act_a, saved_a] {
            owner_a.update(|sim_world| group_obj::dereference(&mut host_a, g, sim_world));
        }
        for g in [sel_b, act_b, saved_b] {
            owner_b.update(|sim_world| group_obj::dereference(&mut host_b, g, sim_world));
        }
        assert!(owner_a.inspect(|w| w.groups().is_empty()));
        assert!(owner_b.inspect(|w| w.groups().is_empty()));
        assert!(crate::world::game_hooks::with_world(|w| w.groups().is_empty()));
    }
}
