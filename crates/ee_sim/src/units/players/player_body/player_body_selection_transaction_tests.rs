use super::*;
#[test]
fn reset_binds_the_staged_owner_and_preserves_the_controller() {
    let mut world = crate::World::new();
    let tree = world.tech_mut().new_tree();
    let mut player = Box::new(crate::world::Player::new());
    player.objects.technologies = Some(tree);
    player.rts.player_id = crate::ids::PlayerId::new(5).unwrap();
    player.fields.population_limit_bonus = 22;
    let handle = RegisterPlayer(player).install(&mut world);
    FinishReset { handle, target: ResetTarget::Controller(NewKind::Human), bind_tree: true }.finish(&mut world);
    assert_eq!(world.tech().tree_fields(tree).player_index, 5);
    assert_eq!(world.player_by_handle(handle).unwrap().fields.population_limit_bonus, 22);
    world.tech_mut().tree_fields_mut(tree).player_index = 9;
    FinishReset { handle, target: ResetTarget::Economy, bind_tree: true }.finish(&mut world);
    let player = world.player_by_handle(handle).unwrap();
    assert_eq!(player.objects.human_player, Some(handle));
    assert_eq!(player.fields.population_limit_bonus, 0);
    assert_eq!(player.fields.tribute_fee, crate::units::player::EE_UNITS_PLAYER_TRIBUTE_FEE);
    assert_eq!(world.tech().tree_fields(tree).player_index, 5);
}

#[test]
fn installation_rebinds_the_tree_with_the_player_id_even_when_the_slot_is_unchanged() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let tree = world.tech_mut().new_tree();
    let mut player = Box::new(crate::world::Player::new());
    player.objects.technologies = Some(tree);
    player.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    let handle = RegisterPlayer(player).install(&mut world);
    let install = |slot, binding| InstallPlayer { slot, handle: Some(handle), binding };
    world.tech_mut().tree_fields_mut(tree).player_index = 4;
    install(Some(slot), TreeBinding::Keep).install(&mut world);
    assert_eq!(world.tech().tree_fields(tree).player_index, 4);
    let (old, bound) = install(None, TreeBinding::Bind).install(&mut world);
    assert!(old.is_none());
    assert_eq!(bound, Some(tree));
    let record = world.tech().tree_fields(tree);
    assert_eq!(record.player, Some(handle));
    assert_eq!(record.player_index, 7);
    assert_eq!(world.player_key(slot), Some(handle));
    let clear = InstallPlayer { slot: Some(slot), handle: None, binding: TreeBinding::Keep };
    let (removed, _) = clear.install(&mut world);
    assert_eq!(removed.unwrap().handle(), handle);
    assert_eq!(world.player_key(slot), None);
}

#[test]
fn staging_a_new_player_preserves_the_previous_owner_and_saved_caps() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut old = Box::new(crate::world::Player::new());
    old.civilization.max_points = 101;
    world.set_player(slot, old);
    let mut player = Box::new(crate::world::Player::new());
    player.saved.resource_caps = [10, 20, 0, 0, 0, 0, 0];
    let handle = RegisterPlayer(player).install(&mut world);
    let stage = |world: &mut crate::World, initial| {
        StagePlayer { index: slot.index(), handle, initial }.stage(world);
    };
    stage(&mut world, Some(StartingResources { citizens: 8, civ_points: Some(55), caps: [-1, 2, 3, 4, 5] }));
    assert_eq!(world.player(slot).unwrap().civilization.max_points, 101);
    world.take_player(slot).unwrap();
    stage(&mut world, None);
    assert_eq!(world.player_key(slot), Some(handle));
    let staged = world.player_by_handle(handle).unwrap();
    assert_eq!(staged.civilization.max_points, 55);
    assert_eq!(staged.civilization.available_points, 55);
    assert_eq!(staged.fields.max_starting_citizens, 8);
    assert_eq!(staged.saved.resource_caps, [10, 20, -1, 2, 3, 4, 5]);
}

#[test]
fn replacing_an_installed_player_returns_the_old_allocation_and_keeps_staged_resources() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut old = Box::new(crate::world::Player::new());
    let old_handle = world.name_player(&mut old);
    world.set_player(slot, old);
    let handle = RegisterPlayer(Box::new(crate::world::Player::new())).install(&mut world);
    StagePlayer {
        index: slot.index(),
        handle,
        initial: Some(StartingResources { citizens: 4, civ_points: None, caps: [1, 2, 3, 4, 5] }),
    }
    .stage(&mut world);
    assert_eq!(world.player_key(slot), Some(old_handle));
    let (old, tree) =
        InstallPlayer { slot: Some(slot), handle: Some(handle), binding: TreeBinding::Keep }.install(&mut world);
    assert_eq!(old.unwrap().handle(), old_handle);
    assert!(tree.is_none());
    assert_eq!(world.player_key(slot), Some(handle));
    assert_eq!(world.player(slot).unwrap().saved.resource_caps[2..], [1, 2, 3, 4, 5]);
}

#[test]
fn owners_are_fully_registered_until_their_final_detach() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut old = Box::new(crate::world::Player::new());
    old.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let installed = world.name_player(&mut old);
    world.set_player(slot, old);
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let p = RegisterPlayer(player).install(&mut world);
    let pl = world.player_by_handle_mut(p).unwrap();
    prepare_controller(pl, NewKind::Human);
    assert_eq!(pl.objects.human_player, Some(p));
    prepare_controller(pl, NewKind::Computer);
    assert_eq!(pl.objects.human_player, None);
    pl.group_lists.as_mut().unwrap().running.push(crate::ids::GroupId::from_parts(9, 1));
    pl.lists.as_deref_mut().unwrap().pending.push(UnitHandle::fixture(7));
    let retired = RetirePlayer(p).detach(&mut world).unwrap();
    assert_eq!(retired.handle(), p);
    assert!(world.player_by_handle(p).is_none());
    assert_eq!(world.player_key(slot), Some(installed));
    assert!(retired.group_lists.is_none());
    assert!(retired.lists.is_none());
    use crate::world::outputs::{
        Output::PlayerAlert,
        PlayerAlert::{Close, Open},
    };
    assert!(
        matches!(world.take_outputs().unwrap().as_slice(), [PlayerAlert(Open(a)), PlayerAlert(Close(b))] if a == b)
    );
}

#[test]
fn a_network_selection_holds_the_original_view_and_keeps_the_updated_network_group() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.active_group = Some(crate::ids::GroupId::from_parts(7, 1));
    player.objects.selected_group = Some(crate::ids::GroupId::from_parts(11, 1));
    player.objects.viewed_unit = Some(unit);
    let p = world.register_unplaced_player(player);
    let before = world.units().holders(id).unwrap();
    let (saved, group) = begin_selection(&mut world, p);
    assert_eq!((saved, group), (Some(unit), Some(crate::ids::GroupId::from_parts(7, 1))));
    assert_eq!(world.units().holders(id), Some(before + 1));
    assert!(world.executing_local_selection);
    let live = &mut world.player_by_handle_mut(p).unwrap().objects;
    assert_eq!(live.active_group.unwrap().index(), 11);
    live.active_group = Some(crate::ids::GroupId::from_parts(12, 1));
    live.viewed_unit = None;
    assert_eq!(end_selection(&mut world, p, group), (None, None));
    assert!(!world.executing_local_selection);
    let live = &world.player_by_handle(p).unwrap().objects;
    assert_eq!(live.selected_group.unwrap().index(), 12);
    assert_eq!(live.active_group.unwrap().index(), 7);
    assert_eq!(world.units().holders(id), Some(before + 1));
}

#[test]
fn two_worlds_sharing_player_town_and_herd_handles_stay_isolated() {
    use crate::astar::objects::{with_town_fields_mut_in, AreaEdit};
    use crate::cp::{herd::EeHerdFields, town::EeTownFields};
    use crate::units::town_save::TownHost;
    use crate::units::town_split::{TownSplit, TownSplitHost};
    use crate::world::game_hooks::GameWorld;

    struct Owner(std::sync::Mutex<crate::World>);
    impl GameWorld for Owner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            match self.0.try_lock() {
                Ok(guard) => f(&guard),
                Err(std::sync::TryLockError::Poisoned(e)) => f(&e.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) => panic!("no nested player_body borrow"),
            }
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            match self.0.try_lock() {
                Ok(mut guard) => f(&mut guard),
                Err(std::sync::TryLockError::Poisoned(e)) => f(&mut e.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) => panic!("no nested player_body borrow"),
            }
        }
    }

    const TOWN_A: crate::ids::TownHandle = crate::ids::TownHandle::issued(0x7200);
    const TOWN_B: crate::ids::TownHandle = crate::ids::TownHandle::issued(0x7201);
    const HERD: crate::ids::HerdHandle = crate::ids::HerdHandle::issued(0x8200);

    struct OwnerSplit<'a> {
        owner: &'a dyn GameWorld,
        player: PlayerHandle,
    }
    impl TownSplitHost for OwnerSplit<'_> {
        fn player(&self, _: PlayerId) -> Option<PlayerHandle> {
            Some(self.player)
        }
        fn counter(&self) -> i32 {
            self.owner.inspect(|w| w.area_ids.town)
        }
        fn players(&self) -> u32 {
            1
        }
        fn area(&self, _: TownHandle) -> Vec<u8> {
            Vec::new()
        }
        fn debug(&mut self, _: &str) {}
        fn snapshot(&self, _: PlayerHandle, _: usize) -> crate::units::town_save::SavedTown {
            unreachable!()
        }
        fn edit_fields(&mut self, town: TownHandle, edit: impl FnOnce(&mut EeTownFields)) {
            self.owner.update(|w| {
                with_town_fields_mut_in(w, town, edit).expect("live town");
            });
        }
        fn create(&mut self, player: PlayerHandle, id: i32) -> TownHandle {
            self.owner
                .update(|sim_world| {
                    AreaEdit::<EeTownFields>::Create(Some(player)).run_in(
                        self.owner,
                        |h, t, _, _sim_world| {
                            t.town_id = id;
                            h
                        },
                        sim_world,
                    )
                })
                .expect("a new town")
        }
        fn restore_area(&mut self, _: TownHandle, bytes: &[u8]) -> bool {
            !bytes.is_empty()
        }
        fn delete(&mut self, town: TownHandle) {
            self.owner.update(|sim_world| {
                AreaEdit::<EeTownFields>::Delete(Some(town)).run_in(self.owner, |_, _, _, _sim_world| (), sim_world);
            });
        }
        fn register_area(&mut self, _: TownHandle) {}
        fn file(&mut self) -> impl crate::units::save_prim::FilePrims + crate::units::save_prim::SaveIo {
            struct Unused;
            impl crate::units::save_prim::SaveIo for Unused {
                fn transfer(&mut self, _: crate::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
                    Ok(())
                }
            }
            impl crate::units::save_prim::FilePrims for Unused {
                fn read_bytes(&mut self, _: &mut [u8]) -> ee_base::fs::Result<usize> {
                    Ok(0)
                }
                fn write_bytes(&mut self, _: &[u8]) -> ee_base::fs::Result<usize> {
                    Ok(0)
                }
            }
            Unused
        }
        fn read_towns<R>(&self, player: PlayerHandle, read: impl FnOnce(&[Option<TownHandle>]) -> R) -> R {
            self.owner.inspect(|w| read(&w.player_by_handle(player).unwrap().lists.as_ref().unwrap().towns))
        }
        fn edit_towns(&mut self, player: PlayerHandle, edit: impl FnOnce(&mut Vec<Option<TownHandle>>)) {
            self.owner.update(|w| {
                edit(&mut w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().towns);
            });
        }
    }

    let setup = |town_val: u32, herd_young: i32, allowed: bool| {
        let cell = Owner(std::sync::Mutex::new(crate::World::new()));
        let owner: &dyn GameWorld = &cell;
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let (player, tree, node) = owner.update(|w| {
            let source = w.tech_mut().global_tree();
            w.tech_mut().grow_epochs(source, 1);
            let tree = w.tech_mut().create_player_tree();
            w.tech_mut().grow_epochs(tree, 1);
            let epoch = w.tech().tree_fields(tree).epochs()[0];
            let node = w.tech_mut().new_node(false);
            let data = w.tech_mut().new_data();
            w.tech_mut().data_mut(data).unwrap().fields.id = TechnologyId::new(77);
            w.tech_mut().fields_mut(node).data = Some(data);
            w.tech_mut().fields_mut(node).is_allowed = allowed;
            w.tech_mut().index_database_node(epoch, 0, node);

            let mut pl = Box::new(crate::world::Player::new());
            pl.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            pl.objects.technologies = Some(tree);
            pl.lists = Some(Box::default());
            pl.lists.as_mut().unwrap().towns = vec![Some(TOWN_A), Some(TOWN_B)];
            pl.lists.as_mut().unwrap().herds = vec![Some(HERD)];
            let handle = w.name_player(&mut pl);
            w.set_player(slot, pl);

            w.towns_mut().insert_town_for_test(TOWN_A, handle);
            w.towns_mut().insert_town_for_test(TOWN_B, handle);
            w.towns_mut().get_mut(TOWN_A).unwrap().town.value = town_val;
            w.towns_mut().get_mut(TOWN_B).unwrap().town.value = town_val + 1;
            w.areas_mut().insert_herd_for_test(HERD, crate::astar::kinds::AreaType::Herd);
            w.areas_mut().herd_fields_mut(HERD).unwrap().num_young = herd_young;
            (handle, tree, node)
        });
        (cell, player, tree, node)
    };

    let (first, p1, tree1, node1) = setup(10, 2, false);
    let (second, p2, tree2, node2) = setup(80, 7, true);
    assert_eq!((tree1, node1), (tree2, node2));
    let owner1: &dyn GameWorld = &first;
    let owner2: &dyn GameWorld = &second;
    let groups1 = crate::units::group_host::GameGroups::for_owner(owner1);
    let groups2 = crate::units::group_host::GameGroups::for_owner(owner2);

    // Re-entrant AreaEdit + tech allow/obsolete + TownSplit staging/reorder in `first` never leak into `second`.
    owner1.update(|sim_world| {
        AreaEdit::<EeHerdFields>::TimedUpdate(Some(HERD)).run_in(
            crate::units::group_host::GroupWorld::world_owner(&groups1),
            |_, outer, _, sim_world| {
                outer.birth_timer = 1234;
                // Re-entry during AreaEdit callback succeeds cleanly because the arena borrow was released.
                AreaEdit::<EeTownFields>::Update(Some(TOWN_A)).run_in(
                    crate::units::group_host::GroupWorld::world_owner(&groups1),
                    |_, town, _, _sim_world| town.value = 55,
                    sim_world,
                );
                {
                    let w = sim_world;
                    let resolved = w.tech().tree_get(tree1, TechnologyId::new(77)).unwrap();
                    assert!(!w.tech().is_obsolete(resolved));
                    w.tech_mut().fields_mut(resolved).is_allowed = true;
                }
            },
            sim_world,
        )
    });
    assert_eq!(
        crate::units::group_host::GroupWorld::world_owner(&groups2).inspect(|w| w
            .towns()
            .get(TOWN_A)
            .unwrap()
            .town
            .value),
        80
    );

    let mut split = TownSplit::new(OwnerSplit { owner: owner1, player: p1 });
    split.reorder(PlayerId::GAIA, &[1, 0]);
    let saved = crate::units::town_save::SavedTown {
        id: 99,
        hull: Vec::new(),
        counters: [300, 1, 0, 0, 0, 0, 4, 256],
        near_water: true,
        near_map_edge: false,
        continent: 3,
        area: vec![1],
    };
    assert!(split.stage(PlayerId::GAIA, &saved));
    split.commit(PlayerId::GAIA);

    // Illegal nested borrow inside an active `inspect` still traps and releases cleanly.
    let nested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        owner1.inspect(|_| owner1.update(crate::World::note_tick));
    }));
    assert!(nested.is_err());

    assert_eq!(
        owner1.inspect(|w| (
            w.towns().get(TOWN_A).unwrap().town.value,
            w.areas().herd_fields(HERD).unwrap().birth_timer,
            w.areas().herd_fields(HERD).unwrap().num_young,
            w.tech().fields(node1).is_allowed,
            w.player_by_handle(p1).unwrap().lists.as_ref().unwrap().towns.len(),
        )),
        (55, 1234, 2, true, 3)
    );
    assert_eq!(
        owner2.inspect(|w| (
            w.towns().get(TOWN_A).unwrap().town.value,
            w.areas().herd_fields(HERD).unwrap().birth_timer,
            w.areas().herd_fields(HERD).unwrap().num_young,
            w.tech().fields(node2).is_allowed,
            w.player_by_handle(p2).unwrap().lists.as_ref().unwrap().towns.clone(),
        )),
        (80, 0, 7, true, vec![Some(TOWN_A), Some(TOWN_B)])
    );
}
