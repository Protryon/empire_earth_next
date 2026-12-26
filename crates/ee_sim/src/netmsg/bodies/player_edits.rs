//! What a message changes in a player, once it is accepted.

use super::*;

/// A validated message is already in its accepted position in the command stream.
/// Finish this edit and any resulting callbacks before consuming the next one.
pub enum AcceptedEdit<'r> {
    EndCinematic,
    Player(PlayerEdit<'r>),
    Replant(AcceptedReplant),
    Unload(AcceptedUnload),
    Selection(AcceptedSelection),
    Speed(GameSpeed),
    Daylight(DaylightCommand),
    Resign(AcceptedResignation),
    Cheat(AcceptedCheat),
    /// port: a mod's command, for the mods' handlers
    Mod(AcceptedModCommand),
    Voices(Vec<Voice>),
}

/// A mod's command. The slot is the one the message came from; what the bytes say is checked when it runs.
pub struct AcceptedModCommand {
    pub slot: u8,
    pub bytes: Vec<u8>,
}

impl AcceptedModCommand {
    pub fn apply(&self, world: &mut crate::World) {
        let player = accepted::sender(world, self.slot).map(crate::world::Player::raw_id);
        world.run_mod_command(player.and_then(|id| crate::ids::PlayerId::new(u8::try_from(id).ok()?)), &self.bytes);
    }
}

/// The transport already accepted this frame. Check the sender and
/// cheat setting at execution time, including during standalone replay.
pub struct AcceptedCheat {
    pub slot: u8,
    pub code: i32,
    pub parameter: i32,
}

impl AcceptedCheat {
    pub fn resolve(self, world: &crate::World, standalone_enabled: bool) -> Option<crate::app::cheats::CheatPlan> {
        use crate::app::cheats::{CheatCall, CheatPlan};
        let sender = accepted::sender(world, self.slot)?;
        let (player, enabled, count) = if let Some(view) = crate::world::WorldView::from_world(world) {
            (sender.player_id(), view.cheats_enabled(), view.num_players() as u32)
        } else {
            let player = world.player_id_of_addr(sender.handle())?;
            let count = world.players().map(|(id, _)| u32::from(id.raw()) + 1).max()?;
            (player, standalone_enabled, count)
        };
        CheatPlan::decode(CheatCall { code: self.code, player, parameter: self.parameter }, enabled, count)
    }
}

/// An admitted resignation addresses the network slot. The simulation
/// resolves the seat only when it reaches this command.
pub struct AcceptedResignation {
    pub slot: u8,
}

impl AcceptedResignation {
    pub fn begin(self, world: &mut crate::World) -> Option<crate::units::game_over::Resignation> {
        let sender = accepted::sender(world, self.slot)?.handle();
        let view = crate::world::WorldView::header_of(world)?;
        let input = crate::units::game_over::VictoryInput::from(view);
        crate::units::game_over::Resignation::begin(world, sender, input)
    }

    pub fn apply_offline(self, world: &mut crate::World, input: crate::units::game_over::VictoryInput) {
        let Some(sender) = accepted::sender(world, self.slot).map(|p| p.handle()) else { return };
        if let Some(pending) = crate::units::game_over::Resignation::begin(world, sender, input) {
            pending.finish_offline(world);
        }
    }
}

/// A speed change uses the driver's current tick rate. Reconstructing that
/// input from the old rounded tick interval would lose precision.
pub struct GameSpeed(pub f32);

impl GameSpeed {
    pub fn decode(record: &Record<'_>) -> Option<Self> {
        (record.message_type == Kind::GameSpeed).then(|| Self(record.f32(1)))
    }

    /// The rate driving the clock, including a changed rate in an offline game.
    pub fn current(world: &crate::World) -> f32 {
        world.standalone_speed().unwrap_or(world.rts_record.game_speed)
    }

    /// Both HUDs step toward the corresponding end of the installed speed table.
    pub fn step(current: f32, faster: bool, step: f32, limit: f32) -> f32 {
        if faster && current + step <= limit {
            current + step
        } else if !faster && current - step >= limit {
            current - step
        } else {
            current
        }
    }

    pub fn key(world: &crate::World, current: f32, faster: bool) -> f32 {
        use ee_data::world_constants::EEWorldConstant::kWorldGameSpeedStep;
        let step = world.data.entry(kWorldGameSpeedStep as u32).float_value;
        Self::step(current, faster, step, Self::range(&world.data)[usize::from(faster)])
    }

    pub fn notice(speed: f32) -> String {
        format!("Game speed: {speed:.1}x")
    }

    /// The lowest and the highest speed of the players' speed keys: the world table's range, whose end is the rules'
    /// last speed when they have any.
    pub fn range(data: &ee_data::tables::SimulationData) -> [f32; 2] {
        let range = data.entry(ee_data::world_constants::EEWorldConstant::kWorldGameSpeedRange as u32);
        let fastest = data.rules.game_options.speeds.last();
        [range.float_value, fastest.map_or(range.float_value2, |speed| data.rule_float(&speed.factor))]
    }

    /// Whether the speed keys can send this speed. They step from the `current` one, which a scenario may have set
    /// outside the range.
    fn is_offered(&self, world: &crate::World, current: Option<f32>) -> bool {
        let [lowest, highest] = Self::range(&world.data);
        // (false when it is no number)
        self.0 > 0.0
            && self.0 >= current.map_or(lowest, |speed| speed.min(lowest))
            && self.0 <= current.map_or(highest, |speed| speed.max(highest))
    }

    pub(in crate::netmsg) fn apply_in(self, world: &mut crate::World, ticks_per_second: u32) {
        if !self.is_offered(world, world.standalone_speed()) {
            return;
        }
        world.set_standalone_rate(ticks_per_second, self.0);
    }

    pub fn apply_live(
        self,
        world: &mut crate::World,
        receiver: &crate::world::game_hooks::SharedWorld,
        ticks_per_second: u32,
    ) {
        if !std::ptr::eq(receiver, world.shared.as_ref()) {
            return;
        }
        if !self.is_offered(world, Some(world.rts_record.game_speed)) {
            return;
        }
        world.rts_record.game_speed = self.0;
        world.set_physics_rate(ticks_per_second, self.0);
    }
}

/// EEMIncrementEpic (0x4c0150). Bind the sender's live tree before
/// releasing the roster. Research and its notifications can reenter.
pub struct AcceptedEpoch {
    pub slot: u8,
}

impl AcceptedEpoch {
    pub(super) fn prepare(self, world: &crate::World) -> Option<crate::tech::nodes::EpochAdvance> {
        use crate::units::player::PlayerQuery;
        let sender = accepted::sender(world, self.slot)?;
        let tree = crate::tech::nodes::ActiveTree.read(world, Some(sender.handle()))?;
        Some(tree.prepare_advance(world))
    }
}

/// These orders start under the same edit that resolves the player.
/// Only payment, research, visibility callbacks and local notices escape.
pub enum PlayerEdit<'r> {
    Record(PlayerRecord<'r>),
    Stance(AcceptedStance),
    Epoch(AcceptedEpoch),
    Improve(AcceptedImprovement),
}

#[cfg(not(test))]
#[must_use]
pub enum PlayerStep {
    Notice(PlayerNotice),
    Stance(crate::units::player_diplomacy::PendingStance),
    Epoch(crate::tech::nodes::EpochAdvance),
}

#[cfg(not(test))]
impl PlayerEdit<'_> {
    pub fn apply_in(self, world: &mut crate::World) -> Option<PlayerStep> {
        match self {
            Self::Record(edit) => edit.apply_in(world).map(PlayerStep::Notice),
            Self::Stance(input) => input.begin(world).map(PlayerStep::Stance),
            Self::Epoch(input) => input.prepare(world).map(PlayerStep::Epoch),
            Self::Improve(input) => {
                input.apply_in(world)?;
                None
            }
        }
    }
}

pub struct PlayerRecord<'r> {
    pub(super) order: PlayerOrder,
    pub(super) record: Record<'r>,
}

pub enum PlayerNotice {
    ShiftMode { sender: PlayerHandle, enabled: bool },
    Visibility { sender: PlayerHandle },
    Jit { sender: PlayerHandle },
    Tribute { from: Option<PlayerHandle>, to: Option<PlayerHandle>, amounts: [u32; 7] },
}

impl PlayerRecord<'_> {
    #[must_use = "deliver player notifications after releasing the world"]
    pub fn apply_in(self, world: &mut crate::World) -> Option<PlayerNotice> {
        self.order.apply_in(world, &self.record)
    }
}

impl PlayerNotice {
    /// Resolve the local viewer only after the simulation edit completes.
    pub fn deliver(self, h: &mut impl MsgHost, sim_world: &mut crate::World) {
        let (from, to, amounts) = match self {
            Self::ShiftMode { sender, enabled } => {
                return h.player_command(Some(sender), PlayerCommand::ShowShiftMode { enabled }, sim_world)
            }
            Self::Visibility { sender } => {
                return h.player_command(Some(sender), PlayerCommand::RedrawMinimap, sim_world)
            }
            Self::Jit { sender } => return h.player_command(Some(sender), PlayerCommand::UpdateJit, sim_world),
            Self::Tribute { from, to, amounts } => (from, to, amounts),
        };
        let local = h.current(sim_world);
        let viewer = decide::netmsg_tribute_viewer((local == from) as u8, (local == to) as u8);
        h.decision(DecisionKind::TributeViewer, &[(local == from) as i64, (local == to) as i64, viewer as i64]);
        if viewer == 1 || viewer == 2 {
            let order = tribute_order(h, &amounts, true);
            h.world_command(
                WorldCommand::TributeText { from, to_player: to, viewer: viewer as i64, order, amounts },
                sim_world,
            );
        }
    }
}
