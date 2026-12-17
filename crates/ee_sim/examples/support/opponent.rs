//! A fixed second seat for the one-second offline match. The round owns
//! its wood grant. The AI reads that grant on its next strategy turn.
//! Save only mutable state here. The caller restores the clock and roster.
use ee_sim::{
    ai::{
        llm::{ClientConfig, ReplyCheckpoint, ReplyReplay},
        manifest::Entry,
        next_game::{self, schedule},
        next_save, units_bind, units_save, CpHandle, LuaModules,
    },
    cp::placement::EeCpPlacementObj,
    ids::PlayerId,
    tech::civ_file::Civilization,
    units::{
        kinds::EE_OBJECT_UNIT, player_body::game::PlayerRetirement, player_objects::UnitPtrHandle,
        tick_driver::offline, world_save::SavedSchedule,
    },
    world::{game_hooks::WorldStore, Unit, WorldView},
};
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

const MAGIC: &[u8] = b"EAOP\x01";

fn slot() -> PlayerId {
    PlayerId::new(2).unwrap()
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

fn disconnected() -> ClientConfig {
    ClientConfig {
        url: String::new(),
        key: String::new(),
        model: String::new(),
        enabled: false,
        timeout_s: 20,
        think: false,
        max_tokens: 300,
        temperature: 80,
        extra: String::new(),
    }
}

struct Saved<'a> {
    stock: [i32; 3],
    strategy: &'a [u8],
    units: &'a [u8],
    replies: ReplyCheckpoint,
}

impl<'a> Saved<'a> {
    fn decode(bytes: &'a [u8]) -> io::Result<Self> {
        fn word(bytes: &mut &[u8]) -> io::Result<[u8; 4]> {
            let (value, tail) = bytes.split_first_chunk::<4>().ok_or_else(|| invalid("truncated opponent"))?;
            *bytes = tail;
            Ok(*value)
        }
        fn block<'b>(bytes: &mut &'b [u8]) -> io::Result<&'b [u8]> {
            let len = u32::from_le_bytes(word(bytes)?) as usize;
            let (block, tail) = bytes.split_at_checked(len).ok_or_else(|| invalid("truncated opponent block"))?;
            if block.is_empty() {
                return Err(invalid("missing opponent block"));
            }
            *bytes = tail;
            Ok(block)
        }
        let mut input = bytes.strip_prefix(MAGIC).ok_or_else(|| invalid("unsupported opponent snapshot"))?;
        let mut stock = [0; 3];
        for amount in &mut stock {
            *amount = i32::from_le_bytes(word(&mut input)?);
        }
        let strategy = block(&mut input)?;
        let units = block(&mut input)?;
        let replies = ReplyCheckpoint::decode(block(&mut input)?).map_err(invalid)?;
        if !input.is_empty() {
            return Err(invalid("trailing opponent bytes"));
        }
        let state = next_save::decode(strategy, 0).ok_or_else(|| invalid("bad opponent script state"))?;
        if state.script != b"merchant" || !state.started || state.failed || state.memory.is_empty() {
            return Err(invalid("unexpected opponent script"));
        }
        Ok(Self { stock, strategy, units, replies })
    }
}

pub(super) struct Opponent {
    store: Arc<WorldStore>,
    player: u64,
    catalog: [Entry; 1],
    civilizations: BTreeMap<Vec<u8>, Civilization>,
    replies: ReplyReplay,
}

impl Opponent {
    pub(super) fn install(store: &Arc<WorldStore>, bytes: Option<&[u8]>) -> io::Result<Self> {
        let saved = bytes.map(Saved::decode).transpose()?;
        let player = store.update(|world| {
            let seat = world.player(slot()).ok_or_else(|| invalid("missing opponent"))?;
            if WorldView::from_world(world).is_some() || seat.computer().is_none() || seat.rts.mPlayerID != 2 {
                return Err(invalid("expected an installed computer in slot two"));
            }
            let player = seat.as_handle();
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
            // One ordinary, non-complex unit keeps the seat active without
            // adding another physics timer or changing active-list order.
            let mut unit = Box::new(Unit::new(false));
            unit.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
            unit.rts.mUnitID = 0x0200_0001;
            unit.rts.mPlayer = Some(slot());
            unit.unit.mHitPoints = 10;
            let (_, head) = world.units_mut().insert(unit, false);
            let seat = world.player_mut(slot()).unwrap();
            seat.objects.mFirstUnit = UnitPtrHandle::from_raw(head as usize);
            seat.objects.mLastUnit = seat.objects.mFirstUnit;
            seat.buckets[1].first = head as usize;
            seat.buckets[1].count = 1;
            seat.objects.mTechnologies = Some(tree);
            let [food, gold, trade] = saved.as_ref().map_or([0, 1_000_000, 0], |s| s.stock);
            seat.saved.mResourceCaps[2] = food;
            seat.saved.mResourceCaps[5] = gold;
            seat.saved.mResourceTrade[0] = trade;
            let cp = seat.computer_mut().unwrap();
            cp.fields.mIsStarted = true;
            cp.fields.mActive = true;
            cp.fields.mLists = Some(Box::default());
            cp.fields.mPopulationCap = 31;
            cp.fields.mNextPopulationTime = i32::MAX;
            cp.objects.placement = Some(Arc::new(EeCpPlacementObj::new(player)));
            // Exactly one strategy seat at 1 Hz. A completed turn schedules
            // the next game second, including at a checkpoint boundary.
            let next_time = if saved.is_some() { world.shared.clock.saved().mGameTime as u32 + 1000 } else { 0 };
            schedule::restore_installed_players(world, SavedSchedule { next_player: 0, next_time }).map_err(invalid)?;
            Ok::<_, io::Error>(player)
        })?;
        let opponent = Self {
            store: store.clone(),
            player,
            catalog: [Entry { id: b"merchant".to_vec(), script: b"merchant".to_vec(), ..Default::default() }],
            civilizations: BTreeMap::new(),
            replies: ReplyReplay::default(),
        };
        let cp = CpHandle::from(player);
        next_game::next_state_set_ai(store.as_ref(), cp, b"merchant");
        if let Some(saved) = saved {
            if !next_game::next_load(store.as_ref(), cp, saved.strategy) {
                return Err(invalid("invalid opponent strategy"));
            }
            store.update(|world| {
                if !units_bind::checkpoint::restore(world, slot(), saved.units) {
                    return Err(invalid("invalid opponent units"));
                }
                saved.replies.restore(world, disconnected()).map_err(invalid)
            })?;
        } else {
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
        let replies = self.store.inspect(ReplyCheckpoint::save).map_err(invalid)?.encode().map_err(invalid)?;
        let mut out = MAGIC.to_vec();
        self.store.inspect(|world| {
            let seat = world.player(slot()).unwrap();
            for value in [seat.saved.mResourceCaps[2], seat.saved.mResourceCaps[5], seat.saved.mResourceTrade[0]] {
                out.extend(value.to_le_bytes());
            }
        });
        let mut strategy = Vec::new();
        let cp = CpHandle::from(self.player);
        if !next_game::next_save(self.store.as_ref(), cp, &mut strategy) {
            return Err(invalid("opponent save failed"));
        }
        let units = self
            .store
            .inspect(|world| units_bind::checkpoint::save(world, slot()))
            .ok_or_else(|| invalid("opponent units save failed"))?;
        for block in [strategy, units, replies] {
            let len = u32::try_from(block.len()).map_err(|_| invalid("opponent block too large"))?;
            out.extend(len.to_le_bytes());
            out.extend(block);
        }
        Ok(out)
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
        let mut step = Some(PlayerRetirement::reset_scripts(self.player));
        while let Some(current) = step {
            step = self.store.update(|w| current.advance(w)).continue_value().unwrap().resume(self.store.as_ref());
        }
    }
}
