use super::*;

fn with_herd_fields<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    h: HerdHandle,
    f: impl FnOnce(&EeHerdFields) -> R,
) -> Option<R> {
    owner.inspect(|world| world.areas().herd_fields(h).map(f))
}

fn with_town_fields<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    h: TownHandle,
    f: impl FnOnce(&EeTownFields) -> R,
) -> Option<R> {
    owner.inspect(|w| w.towns().get(h).map(|obj| f(&obj.town)))
}

#[test]
fn no_local_changes_keep_nested_updates_but_deletion_still_retires_the_object() {
    let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
    let town = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
    owner.update(|sim_world| {
        AreaEdit::<EeTownFields>::Update(Some(town)).run_in(
            owner,
            |_, _, _, sim_world| {
                AreaEdit::<EeTownFields>::Update(Some(town)).run_in(
                    owner,
                    |_, inner, _, _sim_world| inner.value = 42,
                    sim_world,
                );
            },
            sim_world,
        )
    });
    assert_eq!(with_town_fields(owner, town, |t| t.value), Some(42));
    owner.update(|sim_world| delete_town_storage(owner, town, sim_world));
    assert_eq!(with_town_fields(owner, town, |t| t.value), None);
}

#[test]
fn companion_town_can_be_retired_during_the_edit() {
    let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
    let source = owner.update(|sim_world| {
        AreaEdit::<EeTownFields>::Create(None).run_in(
            owner,
            |h, fields, _, _sim_world| {
                fields.value = 23;
                h.expect("a new town")
            },
            sim_world,
        )
    });
    let dest = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
    owner.update(|sim_world| {
        AreaEdit::<EeTownFields>::Update(Some(dest)).run_with_in(
            owner,
            |world| world.towns().get(source).map(|obj| obj.town),
            |_, fields, _, before, sim_world| {
                delete_town_storage(owner, source, sim_world);
                fields.value = before.unwrap().value;
            },
            sim_world,
        )
    });
    assert_eq!(with_town_fields(owner, dest, |t| t.value), Some(23));
    assert!(with_town_fields(owner, source, |_| ()).is_none());
    owner.update(|sim_world| delete_town_storage(owner, dest, sim_world));
}

const ALL: [EeAStarCmTable; 8] = [
    EeAStarCmTable::Continents,
    EeAStarCmTable::PathSectors,
    EeAStarCmTable::PathSubSectors,
    EeAStarCmTable::Forests,
    EeAStarCmTable::PathAreas,
    EeAStarCmTable::Hills,
    EeAStarCmTable::ChokePoints,
    EeAStarCmTable::RectangleAreas,
];

#[test]
fn objects_are_made_as_the_constructors_made_them_and_freed() {
    let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
    for t in ALL {
        let h = owner.update(|sim_world| new_object(owner, t, sim_world));
        let id = owner.inspect(|world| {
            let table = world.areas();
            let id = table.id_of(h).expect("allocated handle has AreaId");
            assert_eq!(table.handle_of(id), Some(h));
            id
        });
        if !matches!(t, EeAStarCmTable::PathSectors | EeAStarCmTable::PathSubSectors) {
            let area_type = owner.inspect(|world| inspect_area_in(world, h, |a, _| a.area_type)).expect("area record");
            assert_eq!(area_type, None);
        }
        if t == EeAStarCmTable::PathAreas {
            assert_eq!(owner.inspect(|world| inspect_path_area_in(world, h, |r| r.unit_id)), Some(-1));
        }
        free_object(owner, h);
        owner.inspect(|world| {
            assert_eq!(world.areas().id_of(h), None);
            assert_eq!(world.areas().handle_of(id), None);
        });
    }
}

#[test]
fn scheduled_herd_uses_the_supplied_owner_and_rejects_recycled_slots() {
    struct Owner(std::sync::Mutex<crate::World>);
    impl crate::world::game_hooks::GameWorld for Owner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            f(&self.0.try_lock().expect("no outstanding herd borrow"));
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            f(&mut self.0.try_lock().expect("no outstanding herd borrow"));
        }
    }
    let cell = Owner(std::sync::Mutex::new(crate::World::new()));
    let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
    let h = owner.update(|world| {
        let (_, h) = world.areas_mut().alloc_herd(AreaType::Herd);
        let herd = world.areas_mut().herd_fields_mut(h).unwrap();
        herd.next_update_time = 15;
        herd.is_active = true;
        h
    });
    let pending = |time| owner.inspect(|w| HerdSnapshot::inspect(w, Some(h), time).unwrap().due);
    assert!(pending(Some(14)).is_none());
    assert!(pending(None).is_none());
    let due = pending(Some(15)).unwrap();
    owner.update(|sim_world| {
        due.run(
            owner,
            |handle, fields, runtime, inputs, world| {
                assert_eq!(handle, Some(h));
                assert_eq!(runtime.time, None);
                fields.birth_timer = 4000;
                {
                    assert!(std::sync::Arc::ptr_eq(&inputs.assets, &world.shared));
                    assert!(std::sync::Arc::ptr_eq(&inputs.data, world.data()));
                    world.areas_mut().herd_fields_mut(h).unwrap().num_young = 1;
                }
            },
            sim_world,
        )
    });
    let read = |handle| {
        owner.inspect(|w| {
            let fields = w.areas().herd_fields(handle).unwrap();
            (fields.birth_timer, fields.num_young)
        })
    };
    assert_eq!(read(h), (4000, 1));
    let missing = owner.inspect(|w| HerdSnapshot::archive(w, None));
    assert_eq!(
        owner.update(|sim_world| missing.run(
            owner,
            |handle, fields, _, _, w| {
                assert_eq!(handle, None);
                fields.birth_timer = 77;
                let old = w.areas().herd_fields(h).unwrap();
                assert_eq!((old.birth_timer, old.num_young), (4000, 1));
                -10
            },
            sim_world
        )),
        -10
    );
    let load = owner.inspect(|w| HerdSnapshot::archive(w, Some(h)));
    assert_eq!(
        owner.update(|sim_world| load.run(
            owner,
            |_, fields, _, _, w| {
                fields.birth_timer = 111;
                let old = w.areas().herd_fields(h).unwrap();
                assert_eq!((old.birth_timer, old.num_young), (4000, 1));
                -1
            },
            sim_world
        )),
        -1
    );
    assert_eq!(read(h), (111, 1));
    let mut replacement = None;
    let due = pending(Some(15)).unwrap();
    owner.update(|sim_world| {
        due.run(
            owner,
            |_, fields, _, _, w| {
                fields.birth_timer = 999;
                replacement = {
                    w.areas_mut().remove_herd(h).unwrap();
                    let (_, next) = w.areas_mut().alloc_herd(AreaType::Herd);
                    w.areas_mut().herd_fields_mut(next).unwrap().birth_timer = 55;
                    Some(next)
                }
            },
            sim_world,
        )
    });
    assert_eq!(read(replacement.unwrap()).0, 55);
}

#[test]
fn timed_herd_update_without_physics_keeps_reentrant_membership_changes() {
    let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
    let h = owner.update(|sim_world| new_herd(owner, AreaType::Herd, sim_world));
    owner.update(|sim_world| {
        AreaEdit::<EeHerdFields>::TimedUpdate(Some(h)).run_in(
            owner,
            |_, fields, runtime, sim_world| {
                assert_eq!(runtime.transition, (false, false));
                assert_eq!(runtime.time, None);
                fields.birth_timer = 4000;
                AreaEdit::<EeHerdFields>::Update(Some(h)).run_in(
                    owner,
                    |_, nested, _, _sim_world| nested.num_young = 1,
                    sim_world,
                );
            },
            sim_world,
        )
    });
    assert_eq!(with_herd_fields(owner, h, |f| (f.birth_timer, f.num_young)), Some((4000, 1)));
    owner.update(|sim_world| delete_herd_storage(owner, h, sim_world));
}

#[test]
fn nested_area_updates_merge_and_a_recycled_slot_rejects_the_outer_edit() {
    let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
    let h = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
    owner.update(|sim_world| {
        AreaEdit::<EeTownFields>::Update(Some(h)).run_in(
            owner,
            |_, outer, _, sim_world| {
                outer.town_id = 42;
                AreaEdit::<EeTownFields>::Update(Some(h)).run_in(
                    owner,
                    |_, inner, _, _sim_world| {
                        inner.value = 9;
                    },
                    sim_world,
                );
            },
            sim_world,
        )
    });
    assert_eq!(with_town_fields(owner, h, |t| (t.town_id, t.value)), Some((42, 9)));
    let replacement = owner.update(|sim_world| {
        AreaEdit::<EeTownFields>::Update(Some(h)).run_in(
            owner,
            |_, outer, _, sim_world| {
                outer.town_id = 99;
                delete_town_storage(owner, h, sim_world);
                AreaEdit::<EeTownFields>::Create(None).run_in(
                    owner,
                    |new, t, _, _sim_world| {
                        t.town_id = 77;
                        new.expect("a new town")
                    },
                    sim_world,
                )
            },
            sim_world,
        )
    });
    assert_eq!(with_town_fields(owner, replacement, |t| t.town_id), Some(77));
    owner.update(|sim_world| delete_town_storage(owner, replacement, sim_world));
}

#[test]
fn shared_area_access_rejects_cross_kind_and_released_handles() {
    let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
    let town = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
    let herd = owner.update(|sim_world| new_herd(owner, AreaType::Herd, sim_world));
    for (h, serial) in [(AreaRef::Town(town), 17), (AreaRef::Herd(herd), 23)] {
        owner.update(|w| with_area_in(w, h, |a, _| a.serial = serial)).expect("area base");
        assert!(owner
            .inspect(|w| inspect_continent_in(w, AreaHandle::from_raw(h.raw_u64()).unwrap(), |_| ()))
            .is_none());
        assert_eq!(owner.inspect(|w| inspect_area_in(w, h, |a, _| a.serial)), Some(serial));
    }
    assert!(owner.inspect(|w| w.towns().get(TownHandle::from_raw(herd.raw()).unwrap()).is_none()));
    assert!(owner.inspect(|w| w.areas().herd_fields(HerdHandle::from_raw(town.raw()).unwrap()).is_none()));
    owner.update(|sim_world| delete_town_storage(owner, town, sim_world));
    owner.update(|sim_world| delete_herd_storage(owner, herd, sim_world));
    for h in [town.raw(), herd.raw()] {
        let (town, herd) = (TownHandle::from_raw(h).unwrap(), HerdHandle::from_raw(h).unwrap());
        for area in [AreaRef::Town(town), AreaRef::Herd(herd), AreaRef::Pathing(AreaHandle::from_raw(h).unwrap())] {
            assert!(owner.inspect(|w| inspect_area_in(w, area, |_, _| ())).is_none());
        }
        assert!(owner.inspect(|w| w.towns().get(town).is_none()));
        assert!(owner.inspect(|w| w.areas().herd_fields(herd).is_none()));
    }
}

#[test]
fn a_sector_frees_its_sub_sectors() {
    let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
    let s = owner.update(|sim_world| new_object(owner, EeAStarCmTable::PathSectors, sim_world));
    let mut child = Box::<EeAStarSubSectorObj>::default();
    child.rec.sector = Some(s);
    child.rec.id = 3;
    let sub = owner.update(|sim_world| {
        publish(crate::astar::cm_passes::RegionOwner(owner), AreaPayload::SubSector(child), sim_world)
    });
    let sub_id = owner
        .inspect(|world| {
            assert_eq!(inspect_sector_in(world, s, |sec| sec.lists.sub_sectors[0].sub), Some(Some(sub)));
            world.areas().id_of(sub)
        })
        .unwrap();
    free_object(owner, s);
    assert_eq!(owner.inspect(|world| world.areas().handle_of(sub_id)), None);
}

#[test]
fn area_table_assigns_deterministic_slot_order() {
    let mut table = AreaTable::new();
    let (a, ha) = table.alloc(EeAStarCmTable::PathAreas);
    let (b, hb) = table.alloc(EeAStarCmTable::PathAreas);
    let (c, hc) = table.alloc(EeAStarCmTable::PathAreas);
    assert!(a < b && b < c);
    assert_eq!(table.id_of(ha), Some(a));
    assert_eq!(table.id_of(hb), Some(b));
    assert_eq!(table.id_of(hc), Some(c));
    assert!(table.free(b));
    let (d, _) = table.alloc(EeAStarCmTable::PathAreas);
    assert_eq!(d.index(), b.index());
    assert_ne!(d.gen(), b.gen());
    table.clear();
    assert!(table.is_empty());
}

#[test]
fn area_table_tracks_herds_and_towns_without_affecting_cm_slot_order() {
    let mut world = crate::world::World::new();
    let (cm0, h_cm0) = world.areas_mut().alloc(EeAStarCmTable::PathAreas);
    let (_, h_herd) = world.areas_mut().alloc_herd(AreaType::Herd);
    let (_, h_town) = world.towns_mut().alloc_town(PlayerHandle::fixture(0x1234));
    let (cm1, _) = world.areas_mut().alloc(EeAStarCmTable::PathAreas);

    assert_eq!(cm0.index() + 1, cm1.index());
    assert_eq!(world.areas().table_of(h_cm0), Some(EeAStarCmTable::PathAreas));
    assert!(world.areas().herd_fields(h_herd).is_some());
    assert!(world.towns().contains(h_town));
    world.areas_mut().herd_fields_mut(h_herd).unwrap().id = 432;
    let fields = world.areas().herd_fields(h_herd).unwrap();
    assert_eq!(fields.id, 432);
    assert!(world.areas().herd_fields(HerdHandle::from_raw(h_town.raw()).unwrap()).is_none());
    assert!(world.towns().get(h_town).is_some());
    assert!(area_ref_in(world.areas(), world.towns(), h_herd).is_some());
    assert!(area_ref_in(world.areas(), world.towns(), h_town).is_some());

    let herd = world.areas_mut().remove_herd(h_herd).expect("herd removed");
    assert!(world.areas().herd_fields(h_herd).is_none());
    drop(herd);

    let town = world.towns_mut().remove_town(h_town).expect("town removed");
    assert!(!world.towns().contains(h_town));
    assert!(world.areas().herd_fields(h_herd).is_none());
    drop(town);
}

#[test]
fn area_edits_isolate_equal_handles_across_worlds_and_handle_reentrant_deletion() {
    struct Owner(std::sync::Mutex<crate::World>);
    impl crate::world::game_hooks::GameWorld for Owner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            f(&self.0.try_lock().expect("no outstanding area borrow"));
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            f(&mut self.0.try_lock().expect("no outstanding area borrow"));
        }
    }
    const TOWN: TownHandle = TownHandle::issued(0x7100);
    const COMPANION: TownHandle = TownHandle::issued(0x7101);
    const HERD: HerdHandle = HerdHandle::issued(0x8100);
    let make_owner = |town_id: i32, value: u32, birth_timer: u32| {
        let cell = Owner(std::sync::Mutex::new(crate::World::new()));
        let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
        owner.update(|w| {
            let tid = w.towns_mut().insert_town_for_test(TOWN, None::<crate::ids::PlayerHandle>);
            let cid = w.towns_mut().insert_town_for_test(COMPANION, None::<crate::ids::PlayerHandle>);
            let hid = w.areas_mut().insert_herd_for_test(HERD, AreaType::Herd);
            assert_eq!((tid.index(), cid.index(), hid.index()), (0, 1, 0));
            let main = w.towns_mut().get_mut(TOWN).unwrap();
            main.town.town_id = town_id;
            main.town.value = value;
            w.towns_mut().get_mut(COMPANION).unwrap().town.value = value + 5;
            w.areas_mut().herd_fields_mut(HERD).unwrap().birth_timer = birth_timer;
        });
        cell
    };
    let first_cell = make_owner(1, 10, 100);
    let second_cell = make_owner(2, 90, 900);
    let first: &dyn crate::world::game_hooks::GameWorld = &first_cell;
    let second: &dyn crate::world::game_hooks::GameWorld = &second_cell;

    // Nested re-entrant town updates merge only into `first`, leaving `second` untouched.
    first.update(|sim_world| {
        AreaEdit::<EeTownFields>::Update(Some(TOWN)).run_in(
            first,
            |_, outer, _, sim_world| {
                outer.town_id = 11;
                AreaEdit::<EeTownFields>::Update(Some(TOWN)).run_in(
                    first,
                    |_, inner, _, _sim_world| {
                        inner.value = 42;
                    },
                    sim_world,
                );
            },
            sim_world,
        )
    });
    assert_eq!(first.inspect(|w| w.towns().get(TOWN).map(|t| (t.town.town_id, t.town.value))), Some((11, 42)));
    assert_eq!(second.inspect(|w| w.towns().get(TOWN).map(|t| (t.town.town_id, t.town.value))), Some((2, 90)));

    // Retiring the companion town during `run_with_in` only retires `first`'s companion.
    first.update(|sim_world| {
        AreaEdit::<EeTownFields>::Update(Some(TOWN)).run_with_in(
            first,
            |w| w.towns().get(COMPANION).map(|t| t.town),
            |_, fields, _, companion, sim_world| {
                AreaEdit::<EeTownFields>::Delete(Some(COMPANION)).run_in(first, |_, _, _, _sim_world| (), sim_world);
                fields.value = companion.unwrap().value;
            },
            sim_world,
        )
    });
    assert_eq!(first.inspect(|w| w.towns().get(TOWN).map(|t| t.town.value)), Some(15));
    assert!(first.inspect(|w| w.towns().get(COMPANION).is_none()));
    assert_eq!(second.inspect(|w| w.towns().get(COMPANION).map(|t| t.town.value)), Some(95));

    // Nested deletion + slot recycling on `first`'s herd rejects the outer merge and keeps `second` intact.
    let replacement = first.update(|sim_world| {
        AreaEdit::<EeHerdFields>::TimedUpdate(Some(HERD)).run_in(
            first,
            |_, outer, _, sim_world| {
                outer.birth_timer = 777;
                AreaEdit::<EeHerdFields>::Delete(Some(HERD)).run_in(first, |_, _, _, _sim_world| (), sim_world);
                AreaEdit::<EeHerdFields>::Create(AreaType::Herd).run_in(
                    first,
                    |new_h, inner, _, _sim_world| {
                        inner.birth_timer = 333;
                        new_h
                    },
                    sim_world,
                )
            },
            sim_world,
        )
    });
    assert_eq!(first.inspect(|w| w.areas().herd_fields(replacement).map(|h| h.birth_timer)), Some(333));
    assert_eq!(second.inspect(|w| w.areas().herd_fields(HERD).map(|h| h.birth_timer)), Some(900));
}

#[test]
fn explicit_area_inspectors_and_mutators_isolate_equal_handles_across_worlds() {
    use crate::astar::continent_grid::TilePoint;

    const CONT: AreaHandle = AreaHandle::issued(0x9100);
    const SEC: AreaHandle = AreaHandle::issued(0x9101);
    const TOWN: TownHandle = TownHandle::issued(0x9102);
    const HERD: HerdHandle = HerdHandle::issued(0x9103);

    let make_world = |cont_id: u16, cat: ContinentCategory, sec_id: u16, serial_base: u32| {
        let mut world = crate::World::new();
        let mut cont = Box::<EeAStarContinentObj>::default();
        cont.base.area.serial = serial_base;
        cont.base.area.area_type = Some(AreaType::Continent);
        cont.rec.id = cont_id;
        cont.rec.category = Some(cat);
        world.areas_mut().insert_continent_for_test(CONT, cont);

        let mut sec = Box::<EeAStarSectorObj>::default();
        sec.rec.id = sec_id;
        world.areas_mut().insert_payload_for_test(SEC, AreaPayload::Sector(sec));

        world.towns_mut().insert_town_for_test(TOWN, None::<crate::ids::PlayerHandle>);
        world.areas_mut().insert_herd_for_test(HERD, AreaType::Herd);
        with_area_in(&mut world, TOWN, |a, _| a.serial = serial_base + 1).unwrap();
        with_area_in(&mut world, HERD, |a, _| a.serial = serial_base + 2).unwrap();
        world
    };

    let mut first = make_world(3, ContinentCategory::Land, 10, 100);
    let second = make_world(7, ContinentCategory::Water, 20, 200);

    // Mutate `first` through explicit `&mut World` helpers.
    with_area_in(&mut first, CONT, |a, tiles| {
        a.serial = 150;
        tiles.set.insert(TilePoint { x: 4, y: 5 });
    })
    .unwrap();
    with_area_in(&mut first, TOWN, |a, tiles| {
        a.serial = 151;
        tiles.set.insert(TilePoint { x: 1, y: 2 });
    })
    .unwrap();
    with_area_in(&mut first, HERD, |a, _| a.serial = 152).unwrap();
    with_continent_in(&mut first, CONT, |c| {
        c.id = 33;
        c.category = Some(ContinentCategory::Space);
    })
    .unwrap();
    with_sector_in(&mut first, SEC, |s| s.id = 99).unwrap();

    // `first` observes all updates via `&World` inspectors without global hooks.
    assert_eq!(inspect_area_in(&first, CONT, |a, t| (a.serial, t.set.size())), Some((150, 1)));
    assert_eq!(inspect_area_in(&first, TOWN, |a, t| (a.serial, t.set.size())), Some((151, 1)));
    assert_eq!(inspect_area_in(&first, HERD, |a, t| (a.serial, t.set.size())), Some((152, 0)));
    assert_eq!(inspect_continent_in(&first, CONT, |c| (c.id, c.category)), Some((33, Some(ContinentCategory::Space))));
    assert_eq!(inspect_sector_in(&first, SEC, |s| s.id), Some(99));

    // `second` holds identical handles and remains completely untouched.
    assert_eq!(inspect_area_in(&second, CONT, |a, t| (a.serial, t.set.size())), Some((200, 0)));
    assert_eq!(inspect_area_in(&second, TOWN, |a, t| (a.serial, t.set.size())), Some((201, 0)));
    assert_eq!(inspect_area_in(&second, HERD, |a, t| (a.serial, t.set.size())), Some((202, 0)));
    assert_eq!(inspect_continent_in(&second, CONT, |c| (c.id, c.category)), Some((7, Some(ContinentCategory::Water))));
    assert_eq!(inspect_sector_in(&second, SEC, |s| s.id), Some(20));

    // Cross-kind and zero handles return None in both worlds.
    for w in [&first, &second] {
        assert!(inspect_area_in(w, None::<AreaRef>, |_, _| ()).is_none());
        assert!(inspect_area_in(w, SEC, |_, _| ()).is_none());
        assert!(inspect_continent_in(w, SEC, |_| ()).is_none());
        assert!(inspect_continent_in(w, AreaHandle::from_raw(TOWN.raw()).unwrap(), |_| ()).is_none());
        assert!(inspect_continent_in(w, AreaHandle::from_raw(HERD.raw()).unwrap(), |_| ()).is_none());
        assert!(inspect_sector_in(w, CONT, |_| ()).is_none());
        assert!(inspect_sector_in(w, AreaHandle::from_raw(TOWN.raw()).unwrap(), |_| ()).is_none());
    }
    assert!(with_area_in(&mut first, None::<AreaRef>, |_, _| ()).is_none());
    assert!(with_area_in(&mut first, SEC, |_, _| ()).is_none());
}
