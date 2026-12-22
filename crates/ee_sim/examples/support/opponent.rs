//! A fixed second seat for the one-second offline match. The round owns
//! its wood grant. The AI reads that grant on its next strategy turn.
//! Save only mutable state here. The caller restores the clock and roster.
use ee_sim::{
    ai::{
        llm::ReplyReplay,
        manifest::Entry,
        next_game::{self, schedule},
        units_bind, units_save, CpHandle, LuaModules,
    },
    ids::PlayerId,
    tech::civ_file::Civilization,
    units::{
        kinds::EE_OBJECT_UNIT, player_body::game::PlayerRetirement, player_objects::UnitPtrHandle,
        tick_driver::offline, world_save::SavedSchedule,
    },
    world::{game_hooks::WorldStore, Unit, WorldView},
};
use std::rc::Rc;
use std::{collections::BTreeMap, io, sync::Arc};

const SCRIPT: &[u8] = br#"
return {
    step = function(view, memory)
        memory.turn = (memory.turn or 0) + 1
        memory.wood = view.stock.wood
        if memory.wood >= 17 and memory.turn >= (memory.next_buy or 0) then
            local result = ai.trade("food", "buy", 1)
            if result == "ok" then
                memory.next_buy = memory.turn + 256
                memory.bought = (memory.bought or 0) + 1
            end
        end
        ai.reflex({danger = memory.wood >= 17, memory_ms = 30000 + ai.random(1000)})
        return {}
    end
}
"#;

fn slot() -> PlayerId {
    PlayerId::new(2).unwrap()
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

pub(super) struct Opponent {
    store: Rc<WorldStore>,
    player: ee_sim::ids::PlayerHandle,
    catalog: [Entry; 1],
    civilizations: BTreeMap<Vec<u8>, Civilization>,
    replies: ReplyReplay,
}

fn install_unit(world: &mut ee_sim::World) {
    // One ordinary, non-complex unit keeps the seat active without
    // adding another physics timer or changing active-list order.
    let mut unit = Box::new(Unit::new(false));
    unit.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    unit.rts.mUnitID = 0x0200_0001;
    unit.rts.mPlayer = Some(slot());
    unit.unit.mHitPoints = 10;
    let (_, head) = world.units_mut().insert(unit, false);
    let seat = world.player_mut(slot()).unwrap();
    seat.rts.mUnitCount = 1;
    seat.rts.mNextUniqueID = 2;
    seat.objects.mFirstUnit = UnitPtrHandle::from_raw(head as usize);
    seat.objects.mLastUnit = seat.objects.mFirstUnit;
    seat.buckets[1].first = head as usize;
    seat.buckets[1].count = 1;
}

impl Opponent {
    pub(super) fn install(store: &Rc<WorldStore>, saved: Option<&offline::AiCheckpoint<'_>>) -> io::Result<Self> {
        if saved.is_some_and(|ai| ai.engine(slot()) != Some(b"merchant".as_slice())) {
            return Err(invalid("unexpected opponent engine"));
        }
        let player = store.update(|world| {
            let seat = world.player(slot()).ok_or_else(|| invalid("missing opponent"))?;
            if WorldView::from_world(world).is_some() || seat.computer().is_none() || seat.rts.mPlayerID != 2 {
                return Err(invalid("expected an installed computer in slot two"));
            }
            let player = seat.handle();
            let mut modules = LuaModules::default();
            modules.insert(r"ai\merchant.lua".into(), Some(SCRIPT.to_vec()));
            world.ai_session().configure_modules(modules);
            if world.data().variants.is_empty() {
                let mut data = world.data().as_ref().clone();
                data.variants.push(ee_data::tables::EeDataGameVariantFields {
                    mEpochCostFactor: 1.,
                    mFirstEpochCostFactor: 1.,
                    mSecondEpochCostFactor: 1.,
                    ..Default::default()
                });
                world.install_data(Arc::new(data));
            }
            let tree = world.tech_mut().new_tree();
            world.tech_mut().prepare_epoch(tree, 0);
            world.tech_mut().finish_database(tree, 1);
            if world.player(slot()).unwrap().objects.mFirstUnit.raw() == 0 {
                install_unit(world);
            }
            let seat = world.player_mut(slot()).unwrap();
            seat.objects.mTechnologies = Some(tree);
            if saved.is_none() {
                schedule::restore_installed_players(world, SavedSchedule::default()).map_err(invalid)?;
            }
            Ok::<_, io::Error>(player)
        })?;
        let opponent = Self {
            store: store.clone(),
            player,
            catalog: [Entry { id: b"merchant".to_vec(), script: b"merchant".to_vec(), ..Default::default() }],
            civilizations: BTreeMap::new(),
            replies: ReplyReplay::default(),
        };
        if saved.is_none() {
            let cp = CpHandle::from(player);
            store.update(|sim_world| next_game::next_state_set_ai(store.as_ref(), cp, b"merchant", sim_world));
            let block = units_save::encode(&units_save::UnitsSave::default());
            if !store.update(|w| units_bind::units_load(w, cp, &block)) {
                return Err(invalid("initial opponent units"));
            }
        }
        Ok(opponent)
    }

    pub(super) fn scripts(&mut self) -> offline::Scripts<'_> {
        offline::Scripts { catalog: &self.catalog, civilizations: &self.civilizations, replies: &mut self.replies }
    }

    pub(super) fn save(&self) -> io::Result<Vec<u8>> {
        offline::AiCheckpoint::save(&self.store).map_err(invalid)
    }

    pub(super) fn observe(&self, mut emit: impl FnMut(u32)) {
        let bytes = self.save().expect("drained AI tick");
        emit(bytes.len() as u32);
        for chunk in bytes.chunks(4) {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            emit(u32::from_le_bytes(word));
        }
    }

    pub(super) fn check_tick(&self, tick: u32) {
        // The scenario runs after AI. The tick-16 grant first affects tick 17.
        let food = if tick < 17 { 0 } else { 100 * (1 + (tick - 17) / 256) as i32 };
        self.store.inspect(|world| {
            let seat = world.player(slot()).unwrap();
            assert_eq!(seat.saved.mResourceCaps[2], food, "opponent food on tick {tick}");
            assert_eq!(seat.saved.mResourceTrade[0], food, "opponent trade on tick {tick}");
            assert_eq!(seat.rts.mSlot, 2, "opponent slot on tick {tick}");
        });
    }
}

impl Drop for Opponent {
    fn drop(&mut self) {
        let mut step = Some(PlayerRetirement::reset_scripts(self.player.raw_u64()));
        while let Some(current) = step {
            step = self.store.update(|sim_world| {
                current.advance(sim_world).continue_value().unwrap().resume(self.store.as_ref(), sim_world)
            });
        }
    }
}
