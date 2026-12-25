//! The goal's host for loading and unloading.

use super::*;

/// Recover saved transport links. A held unit can exist without a complex
/// unit, which the save format treats differently from a missing unit.
pub(in crate::units) fn saved_complex(world: &crate::World, id: u32) -> Option<UnitHandle> {
    let unit = super::super::ffi::UnitLookup::Held.resolve_in(world, id)?;
    crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").complex_key_in(world)
}

pub(in crate::units) fn carrier_in(world: &crate::World, unit: UnitHandle, u: &crate::world::UnitView<'_>) -> Carrier {
    let class = u.class_in(world);
    let (x, y) = u.tile_or_far();
    Carrier {
        unit,
        class: class.as_ref().map(|c| c.handle()),
        kind: transport_kind(class.as_ref()),
        unloading: super::super::ucx_transports::UnloadPlan::read(u, class.as_ref()),
        teleporter: class
            .as_ref()
            .is_some_and(|c| c.unit_class().fields.has_role(ee_data::unit_roles::Role::UnloadsAnywhere)),
        range: class.as_ref().map_or(0.0, |c| c.unload_range()),
        tile: (x as i32, y as i32),
        count: u.cargo_len() as u32,
        first: u.cargo_id(0).and_then(|id| world.units().key_of(id)),
    }
}

pub(in crate::units) fn restore_carrier_in(world: &mut crate::World, id: u32) -> Option<Carrier> {
    let unit = saved_complex(world, id)?;
    if let Some(key) = world.units().id_of_handle(unit) {
        world.units_mut().add_holder(key);
    }
    let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
    Some(carrier_in(world, unit, &view))
}

impl UnloadHost for OpHost<'_> {
    fn carrier(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Carrier {
        read_unit_for(self.owner, unit, |w, u| carrier_in(w, unit, u), sim_world)
    }
    fn departure(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Departure {
        read_unit_for(
            self.owner,
            unit,
            |world, u| {
                if u.cargo_len() == 0 {
                    return Departure::Empty;
                }
                Departure::loaded((!player_human_in(world, u)).then(|| {
                    let cargo = u.cargo_in(world, 0).expect("a transport's first cargo");
                    cargo.class_in(world).expect("a unit's class").category()
                }))
            },
            sim_world,
        )
    }
    fn can_unload_at(&mut self, unit: Option<UnitHandle>, tile: (i32, i32), sim_world: &crate::World) -> bool {
        #[cfg(not(test))]
        return match unit.and_then(|unit| self.transport_class(unit, sim_world)) {
            Some(class) => super::super::ucn_noted::can_unload_at(
                self.owner,
                crate::units::unit_queries::UnitQueries { class: Some(class), unit },
                tile.into(),
                sim_world,
            ),
            None => super::super::uc_rest::tile_free(
                &mut super::super::uc_body::game::Game::for_owner(self.owner),
                tile.0 as u32,
                tile.1 as u32,
                sim_world,
            ),
        };
        #[cfg(test)]
        {
            let _ = (unit, tile);
            false
        }
    }
    fn find_unload_tiles(
        &mut self,
        unit: Option<UnitHandle>,
        tiles: &mut [(i32, i32); 4],
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        {
            let [destination, unload, first, stop] = tiles.map(<[i32; 2]>::from);
            let class = super::super::cu_fwd_view::class_for(self.owner, unit, sim_world);
            let [unload, first, stop] = super::super::ucn_noted::unload_tiles(
                self.owner,
                crate::units::unit_queries::UnitQueries { class, unit },
                destination,
                [unload, first, stop],
                sim_world,
            );
            *tiles = [destination, unload, first, stop].map(Into::into);
        }
        #[cfg(test)]
        let _ = (unit, tiles);
    }
    fn can_unload_near(&mut self, carrier: Carrier, tiles: &mut [(i32, i32); 3], sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        return super::super::ucn_noted::can_unload_near(
            self.owner,
            crate::units::unit_queries::UnitQueries { class: carrier.class, unit: Some(carrier.unit) },
            carrier.first,
            tiles.map(Into::into),
            sim_world,
        );
        #[cfg(test)]
        {
            let _ = (carrier, tiles);
            false
        }
    }
    fn same_player(&mut self, unit: UnitHandle, other: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(self.owner, unit, |w, u| same_player_in(w, u, Some(other)), sim_world)
    }
    fn hit_points(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i32 {
        read_unit_for(self.owner, unit, |_, u| u.hit_points() as i32, sim_world)
    }
    fn start_action_only(&mut self, unit: UnitHandle, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.begin_action(unit, action, sim_world);
    }
    fn fire_cargo(&mut self, carrier: Carrier, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::super::ucn_noted::fire_shot(
            self.owner,
            crate::units::unit_queries::UnitQueries { class: carrier.class, unit: Some(carrier.unit) },
            sim_world,
        );
        #[cfg(test)]
        let _ = carrier;
    }
    fn unload_at(&mut self, carrier: Carrier, tile: (i32, i32), sim_world: &mut crate::World) -> Carrier {
        #[cfg(not(test))]
        {
            use super::super::eu_more::UnitRecords;
            let mut host = super::super::uc_body::game::Game::for_owner(self.owner);
            if let Some(charge) = carrier.unloading.run(&mut host, Some(carrier.unit), [tile.0, tile.1], sim_world) {
                return host.records.records(
                    |world| {
                        charge.apply_in(world);
                        let view =
                            crate::world::UnitView::from_world_handle(world, carrier.unit).expect("a unit handle");
                        carrier_in(world, carrier.unit, &view)
                    },
                    sim_world,
                );
            }
        }
        #[cfg(test)]
        let _ = tile;
        self.carrier(carrier.unit, sim_world)
    }
    fn unload_sound(&mut self, unit: UnitHandle, space: bool, sim_world: &mut crate::World) {
        LoadHost::play_sound(self, unit, super::super::unload::sound_id(space), sim_world);
    }
}

pub(in crate::units) fn load_class_in(world: &crate::World, u: &crate::world::UnitView) -> LoadClass {
    let Some(c) = u.class_in(world) else { return LoadClass::default() };
    let f = &c.unit_class().fields;
    LoadClass {
        garrison_capacity: f.garrison_capacity as i32,
        transport_capacity: f.transport_capacity as i32,
        weight: f.weight as i32,
        garrison_technology: f.garrison_technology,
        unit_type: c.unit_type(),
        can_garrison: f.can_garrison,
        tile_size: c.tile_size() as i32,
        load_range: f.load_range,
        inner_sphere: f.inner_collision_sphere,
    }
}

impl LoadHost for OpHost<'_> {
    fn load_class(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> LoadClass {
        let Some(unit) = unit else { return LoadClass::default() };
        read_unit_for(self.owner, unit, load_class_in, sim_world)
    }
    fn load_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> LoadUnit {
        let Some(unit) = unit else { return LoadUnit::default() };
        read_unit_for(
            self.owner,
            unit,
            |world, view| {
                let c = view.complex_fields();
                let no_waypoints = world
                    .units()
                    .get_by_handle(unit)
                    .expect("a unit handle")
                    .waypoints
                    .as_deref()
                    .is_none_or(|w| w.is_empty());
                LoadUnit {
                    garrison_count: c.garrison_count,
                    cargo_room: c.cargo_room,
                    hit_points: view.hit_points() as i32,
                    disabled: c.is_disabled,
                    no_waypoints,
                }
            },
            sim_world,
        )
    }
    fn unit_location(&mut self, unit: UnitHandle, sim_world: &crate::World) -> [f32; 3] {
        read_unit_for(self.owner, unit, |world, u| u.location_in(world), sim_world)
    }
    fn line_blocked(&mut self, from: (i32, i32), to: (i32, i32), sim_world: &crate::World) -> bool {
        crate::units::uu_direct::line_blocked(self.owner, from.0, from.1, to.0, to.1, sim_world)
    }
    fn transport_kind(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64 {
        read_unit_for(self.owner, unit, |world, u| transport_kind(u.class_in(world).as_ref()), sim_world)
    }
    fn can_load(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        return self.transport_class(container, sim_world).is_some_and(|class| {
            super::super::ucn_noted::can_load(
                self.owner,
                crate::units::unit_queries::UnitQueries { class: Some(class), unit: Some(container) },
                Some(unit),
                sim_world,
            )
        });
        #[cfg(test)]
        {
            let _ = (container, unit);
            false
        }
    }
    fn boarding_location(
        &mut self,
        unit: UnitHandle,
        container: UnitHandle,
        location: [f32; 3],
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) {
        #[cfg(not(test))]
        {
            *out = super::super::ucn_noted::boarding_location(
                self.owner,
                Some(unit),
                Some(container),
                location,
                *out,
                sim_world,
            );
        }
        #[cfg(test)]
        let _ = (unit, container, location, out);
    }
    fn pick_tile_near(
        &mut self,
        unit: UnitHandle,
        container: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_direct::pick_adjacent(self.owner, (Some(unit), Some(container)), out, sim_world)
    }
    fn rendezvous_tiles(
        &mut self,
        container: Option<UnitHandle>,
        units: &[UnitHandle],
        base: bool,
        tiles: &mut [(i32, i32); 2],
        sim_world: &crate::World,
    ) {
        if base {
            let Some(container) = container else { return };
            let (x, y) = self.unit_tile(container, sim_world);
            *tiles = [(x as i32, y as i32); 2];
            return;
        }
        #[cfg(not(test))]
        {
            use super::super::kinds::{class_kinds_of, ClassKinds};
            let class = super::super::rec::with_unit_and_class_in(
                self.owner,
                container,
                |_, _, class| {
                    class.filter(|c| class_kinds_of(c.fields.category).is(ClassKinds::TRANSPORT)).map(|c| c.as_handle())
                },
                sim_world,
            )
            .unwrap_or_default();
            let [transport, passenger] = super::super::ucn_noted::rendezvous_tiles(
                self.owner,
                crate::units::unit_queries::UnitQueries { class, unit: container },
                units,
                tiles.map(Into::into),
                sim_world,
            );
            *tiles = [transport.into(), passenger.into()];
        }
        #[cfg(test)]
        let _ = units;
    }
    fn center_offset(&mut self, container: UnitHandle, point: &mut [f32; 2], sim_world: &mut crate::World) {
        let (x, y) = crate::units::uu_direct::with_game(self.owner, |g| {
            g.center_offset(Some(container), point[0], point[1], sim_world)
        });
        *point = [x, y];
    }
    fn garrison_plan(
        &mut self,
        container: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> (LoadClass, Option<(Option<ClassId>, bool)>) {
        let Some(container) = container else { return Default::default() };
        read_unit_for(
            self.owner,
            container,
            |world, u| {
                let class = load_class_in(world, u);
                let upgrade = super::super::tech_cases::garrison_upgrade(world, container, class.garrison_technology);
                (class, upgrade)
            },
            sim_world,
        )
    }
    fn contains_passenger(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(
            self.owner,
            container,
            |world, u| crate::units::load::contains_in(world, u.active_goal_id(), unit),
            sim_world,
        )
    }
    fn remove_passenger(
        &mut self,
        container: UnitHandle,
        unit: UnitHandle,
        current_kind: Option<EEUnitGoalKind>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::dop_records::RecordUpdate;
        let removal = crate::units::load::RemovePassenger { unit, current_kind };
        let effect = removal.commit_in(self.owner, container, sim_world);
        crate::units::load::apply_references(effect, self, sim_world);
    }
    fn replacement(
        &mut self,
        old: UnitHandle,
        new: Option<UnitHandle>,
        check_queue: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> super::super::load::Replacement {
        use super::super::load::Replacement;
        read_unit_for(
            self.owner,
            old,
            |world, old| {
                let same = same_player_in(world, old, new);
                let queued = check_queue
                    .and_then(|owner| world.units().get_by_handle(owner))
                    .and_then(|u| u.owned_goal_queue(1))
                    .and_then(|queue| queue.goal(0))
                    .and_then(|goal| world.goals().get(goal));
                if queued.is_some_and(|goal| goal.kind == EEUnitGoalKind::kGoalLoadGarrison) {
                    Replacement::ClearGarrison
                } else if same {
                    Replacement::SamePlayer
                } else {
                    Replacement::OtherPlayer
                }
            },
            sim_world,
        )
    }
    fn clear_goals(&mut self, unit: UnitHandle, index: i64, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::super::cu_life::clear_goals(
            &mut super::super::cu_body::game::Game::for_owner(self.owner),
            unit.into(),
            index as i32 as i64,
            sim_world,
        );
        #[cfg(test)]
        let _ = (unit, index);
    }
    fn holder(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle> {
        read_unit_for(self.owner, unit, |world, u| u.container_id().and_then(|id| world.units().key_of(id)), sim_world)
    }
    fn deposit(&mut self, unit: UnitHandle, container: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        if super::super::goal_split::deposit_allowed(self.owner, unit, container, sim_world) {
            super::super::uu_direct::deposit_load(self.owner, Some(unit), container, sim_world);
        }
        #[cfg(test)]
        let _ = (unit, container);
    }
    fn garrison_unit(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        {
            super::super::cu_cargo::garrison_unit(
                &mut super::super::cu_body::game::Game::for_owner(self.owner),
                container.into(),
                unit.into(),
                sim_world,
            )
        }
        #[cfg(test)]
        {
            let _ = (container, unit);
            false
        }
    }
    fn load_cargo(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> i64 {
        #[cfg(not(test))]
        {
            super::super::cu_cargo::load_cargo(
                &mut super::super::cu_body::game::Game::for_owner(self.owner),
                container.into(),
                unit.into(),
                false,
                false,
                sim_world,
            ) as i32 as i64
        }
        #[cfg(test)]
        {
            let _ = (container, unit);
            0
        }
    }
    fn carried(&mut self, container: UnitHandle, unit: UnitHandle, garrison: bool, sim_world: &crate::World) -> bool {
        read_unit_for(
            self.owner,
            container,
            |world, carrier| {
                if carrier.hit_points() <= 0 {
                    return false;
                }
                if garrison {
                    crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").hit_points() <= 0
                } else {
                    carrier
                        .complex_fields()
                        .cargo
                        .iter()
                        .any(|&cargo| cargo.and_then(|id| world.units().key_of(id)) == Some(unit))
                }
            },
            sim_world,
        )
    }
    fn play_sound(&mut self, unit: UnitHandle, sound: i64, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            GoalPhase::Sound(sound).run(self.owner, unit, sim_world);
        }
        #[cfg(test)]
        {
            let _ = (unit, sound);
        }
    }
    fn loading_action(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<super::super::load::LoadingAction> {
        super::super::load::LoadingAction::begin(self.owner, goal, unit, sim_world)
    }
    fn replace_class(&mut self, replacement: super::super::uu_body::Replacement, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::super::uu_body::game::replace_for_owner(self.owner, replacement, sim_world);
        #[cfg(test)]
        let _ = replacement;
    }
    fn hit_points(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i32 {
        read_unit_for(self.owner, unit, |_, u| u.hit_points() as i32, sim_world)
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}
