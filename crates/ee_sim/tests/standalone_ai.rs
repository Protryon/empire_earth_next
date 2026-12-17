//! An actual restored micro script, before the first strategy turn. The
//! simulator receives all Lua and reply bytes from memory.
use ee_sim::{
    ai::{
        llm::{LlmRequestId, ReplyReplay},
        lua_value::{self, OwnedKey, Value},
        manifest::Entry,
        next_game, next_save, units_bind, units_save, CpHandle, Inputs, LuaModules,
    },
    app::options_fields::EeAppOptionsFields,
    ids::PlayerId,
    records::{EeRtsWorldFields, EeWorldFields},
    units::{
        player_body::game::PlayerRetirement,
        player_objects::{ComputerPlayerHandle, GroupHandle, SelectedGroupHandle},
        tick_driver::{ai::AiTick, CivilizationInputs, TickCompletion, TickDriver},
    },
    world::{
        game_hooks::{GameSession, WorldStore},
        group::{Group, GroupKind},
        outputs::Output,
        view::{PublishedWorld, WorldRecords},
        Player,
    },
    World,
};
use std::sync::Arc;

#[derive(Default)]
struct Header {
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: EeAppOptionsFields,
    lobby: EeAppOptionsFields,
}

fn address<T>(value: &T) -> usize {
    std::ptr::from_ref(value).expose_provenance()
}

fn session(header: &mut Header) -> (Arc<WorldStore>, u64, PublishedWorld) {
    let mut world = World::new();
    world.ai_session().configure(Inputs { llm_available: true, ..Default::default() });
    let mut modules = LuaModules::default();
    modules.insert(
        r"ai\probe.lua".into(),
        Some(
            br#"
        return {
            step = function() return {} end,
            micro = function(info, memory)
                if memory.seq then
                    memory.answer = ai.llm(memory.seq)
                else
                    ai.llm({enabled=true, url="offline"})
                end
                memory.seq = ai.llm("test")
            end
        }
    "#
            .to_vec(),
        ),
    );
    world.ai_session().configure_modules(modules);
    let mut seat = Box::new(Player::new_computer());
    let player = seat.as_handle();
    seat.computer_mut().unwrap().fields.mActive = true;
    seat.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(player as usize);
    let mut group = |kind| world.groups_mut().alloc(Group { player, kind, ..Default::default() }).to_raw() as usize;
    seat.objects.mActiveGroup = SelectedGroupHandle::from_raw(group(GroupKind::Selected));
    seat.objects.mSelectedGroup = SelectedGroupHandle::from_raw(group(GroupKind::Selected));
    seat.objects.mGroups = std::array::from_fn(|_| GroupHandle::from_raw(group(GroupKind::Saved)));
    seat.group_lists = Some(Default::default());
    seat.lists = Some(Box::default());
    seat.rts.mPlayerID = 1;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = std::ptr::from_mut(seat.as_mut()).cast();
    let publication = PublishedWorld {
        records: WorldRecords {
            object: address(header),
            rts: address(&header.rts),
            fields: address(&header.fields),
            game_options: address(&header.options),
            lobby_options: address(&header.lobby),
        },
        clock: world.shared.clock.clone(),
    };
    GameSession::publish(&mut world, publication.clone());
    world.set_player(PlayerId::new(1).unwrap(), seat);
    let cp = CpHandle::from(player);
    let units = units_save::UnitsSave { memory_next: i32::MAX, micro_next: 0, ..Default::default() };
    assert!(units_bind::units_load(&mut world, cp, &units_save::encode(&units)));
    let store = Arc::new(WorldStore::new(world));
    store.shared().clock.set_rate(2, 1.);
    next_game::next_state_set_ai(store.as_ref(), cp, b"probe");
    let mut memory = b"EELM\x01".to_vec();
    memory.extend(17u64.to_le_bytes());
    lua_value::encode(&Value::Map(vec![]), &mut memory);
    let save = next_save::NextSave { started: true, script: b"probe".to_vec(), memory, ..Default::default() };
    assert!(next_game::next_load(store.as_ref(), cp, &next_save::encode(&save)));
    (store, player, publication)
}

fn turn(store: &WorldStore, start: u32) -> (TickCompletion<'_>, AiTick<'_>) {
    store.shared().clock.update(|clock| clock.mTicksToProcess = 1);
    let (tick, capture) = TickDriver::begin(store, start)
        .unwrap()
        .civilization(CivilizationInputs::default())
        .0
        .after_civilization()
        .weather(0., 0., None)
        .0
        .advance_storms()
        .0
        .after_weather()
        .after_area()
        .update_units(None);
    capture.unwrap();
    let (end, ai) = tick.after_effects().after_calamities().after_log(false, &0);
    (end, ai.unwrap())
}

fn request(store: &WorldStore) -> LlmRequestId {
    store
        .update(World::take_outputs)
        .unwrap()
        .into_iter()
        .find_map(|output| if let Output::Llm(request) = output { Some(request.id) } else { None })
        .expect("Lua submitted a request without a network worker")
}

fn answer(store: &WorldStore, id: LlmRequestId) -> ReplyReplay {
    let mut bytes = id.generation.to_le_bytes().to_vec();
    bytes.extend(store.inspect(World::tick_count).to_le_bytes());
    bytes.extend(id.player.to_le_bytes());
    bytes.extend(id.seq.to_le_bytes());
    bytes.extend(b"ready");
    ReplyReplay::from_capture(&ee_sim::app::capture::record_bytes(u32::from_le_bytes(*b"AIRE"), &bytes)).unwrap()
}

#[test]
fn restored_micro_consumes_only_the_admitted_turns_reply() {
    let mut header = Box::<Header>::default();
    let (store, player, mut publication) = session(&mut header);
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    let files = Default::default();
    let (end, ai) = turn(&store, 1000);
    ai.replay(&store, &catalog, &files, &mut ReplyReplay::default()).unwrap();
    end.finish(1001);
    let first = request(&store);
    assert_eq!(first.player, 1);

    let (end, ai) = turn(&store, 2000);
    let mut replies = answer(&store, first);
    ai.replay(&store, &catalog, &files, &mut replies).unwrap();
    replies.finish().unwrap();
    end.finish(2001);
    let pending = request(&store);
    assert_eq!(pending.seq, first.seq + 1);
    let mut bytes = Vec::new();
    assert!(next_game::next_save(store.as_ref(), CpHandle::from(player), &mut bytes));
    let save = next_save::decode(&bytes, 0).unwrap();
    // EELM contains a magic, version, and RNG state before the memory table.
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&save.memory, &mut at).unwrap() else { panic!("missing memory") };
    assert!(values.contains(&(OwnedKey::Str(b"answer".to_vec()), Value::Str(b"ready".to_vec()))));

    for (time, error) in [
        (3000, "AI replay catalog changed"),
        (4000, "stale AI replay turn"),
        (5000, "AI replay publication replaced"),
        (6000, "AI replay interpreter replaced"),
    ] {
        let (end, ai) = turn(&store, time);
        let slot = ai.input_tick();
        let mut replies = answer(&store, pending);
        let mut supplied = catalog.clone();
        match time {
            3000 => supplied[0].sees_all = true,
            4000 => store.update(World::note_tick),
            5000 => {
                publication.records.lobby_options = address(&header.options);
                store.update(|world| GameSession::publish(world, publication.clone()));
            }
            _ => {}
        }
        assert_eq!(ai.replay(&store, &supplied, &files, &mut replies), Err(error));
        assert!(replies.take(slot).unwrap().is_some());
        end.finish(time + 1);
    }

    let mut retire = Some(PlayerRetirement::reset_scripts(player));
    while let Some(step) = retire {
        retire = store.update(|world| step.advance(world)).continue_value().unwrap().resume(store.as_ref());
    }
}
