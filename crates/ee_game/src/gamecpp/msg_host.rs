//! Game effects for network messages, invoked between simulation reads.
use super::mrecord::Framing;
use ee_sim::netmsg::batch::{FastSelection, SelectionStep};
use ee_sim::netmsg::bodies::*;

use super::message::*;
use super::P;
use crate::app::game_options::EeAppOptionsFields;

/// Borrow only the live role's fast-selection IDs. The edit must not re-enter the session table.
fn with_selection_ids<R>(edit: impl FnOnce(u8, &mut [u8; 16]) -> R) -> R {
    let server = super::net::global().is_server();
    let comms = super::globals::get!(gCommunications) as P;
    if server {
        super::session_objs::with_server_tail(comms, |t| edit(t.mFastSelectionID, &mut t.mFastSelection))
    } else {
        super::session_objs::with_client_tail(comms, |t| edit(t.mFastSelectionID, &mut t.mFastSelection))
    }
}

/// Option `which` of the lobby's game options set from the message's value (2 the map type,
/// the message's string).
fn option(o: &mut EeAppOptionsFields, which: i64, v: i64) -> bool {
    match which {
        0 => o.mLoadType = v as u32,
        1 => o.mMapSize = v as u32,
        3 => o.mResources = v as u32,
        4 => o.mEpochStart = v as i32,
        5 => o.mEpochEnd = v as i32,
        6 => o.mUnitLimit = v as u32,
        7 => o.mWondersForVictory = v as u32,
        8 => o.mVariant = v as u32,
        9 => o.mDifficulty = v as u32,
        10 => o.mGameSpeed = v as u32,
        11 => o.mRecordGames = v != 0,
        12 => o.mAllowCustomCivs = v != 0,
        13 => o.mRevealMap = v != 0,
        14 => o.mLockTeams = v != 0,
        15 => o.mLockSpeed = v != 0,
        16 => o.mCheatCodes = v != 0,
        17 => o.mVictory = v != 0,
        18 => o.mLockDifficulty = v != 0, // port: EEMFullGameOptions' last member
        _ => return false,
    }
    true
}

pub struct Network<'a> {
    pub(super) owner: &'static crate::sim_world::WorldCell,
    pub(super) shared: &'a ee_sim::world::game_hooks::SharedWorld,
}
impl MsgHost for Network<'_> {
    type Server = P;
    fn inspect<R>(&mut self, read: impl FnOnce(&mut dyn Simulation) -> R, sim_world: &ee_sim::World) -> R {
        {
            let world = &*sim_world;
            read(&mut View(world))
        }
    }
    fn decision(&mut self, kind: ee_sim::netmsg::decisions::DecisionKind, values: &[i64]) {
        ee_sim::netmsg::decisions::capture_decision(&self.shared.recording, kind, values);
    }
    fn loading_server(&mut self) -> P {
        super::globals::get!(gCommunications) as P
    }
    fn with_replies<R>(&mut self, server: P, edit: impl FnOnce(&mut LoadingReplies) -> R) -> Option<R> {
        super::session_objs::with_replies(server, edit)
    }

    fn executing_selection(&mut self) -> bool {
        let comms = super::net::global();
        let object = super::globals::get!(gCommunications) as P;
        (comms.is_client() && super::session_objs::with_client_tail(object, |t| t.mIsExecutingSelection))
            || (comms.is_server() && super::session_objs::with_server_tail(object, |t| t.mIsExecutingSelection))
    }
    fn is_server(&mut self) -> bool {
        super::net::global().is_server()
    }
    fn is_playback(&mut self) -> bool {
        let comms = super::net::global();
        let playing = 3;
        comms.client.is_some_and(|c| c.record_playback_mode() == Some(playing))
            || comms.server.is_some_and(|s| s.record_playback_mode() == Some(playing))
    }
    fn collision_mode(&mut self) -> i32 {
        super::globals::get!(gCollisionSphereMode)
    }
    fn loaded_humans(&mut self) -> i16 {
        let object = super::globals::get!(gCommunications) as P;
        i16::from(self.humans()) - i16::from(super::session_objs::with_server_tail(object, |t| t.mNumDroppedLoaders))
    }
    fn load_responses(&mut self) -> u8 {
        super::session_objs::with_server_tail(super::globals::get!(gCommunications) as P, |t| t.mNumLoadResponses)
    }
    fn humans(&mut self) -> u8 {
        super::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::NumHumanPlayers) as u8
    }
    fn sender(&mut self, message: u64, sim_world: &ee_sim::World) -> u64 {
        player_by_slot(i64::from(crate::lle::nemsg::originating_slot(message as P)), sim_world) as u64
    }
    fn player(&mut self, index: i64) -> u64 {
        crate::gamecpp::records::player_at(self.shared, index as usize) as u64
    }
    fn current(&mut self, sim_world: &ee_sim::World) -> u64 {
        crate::gamecpp::map::local_player(sim_world) as u64
    }
    fn group(&mut self, player: u64, sim_world: &ee_sim::World) -> u64 {
        super::records::with_player(player as P, |p| p.objects.mActiveGroup, sim_world)
            .map_or(0, ee_sim::ids::GroupId::to_raw)
    }
    fn chat_text(&mut self, text: ChatText, unless_empty: bool) {
        msg_chat_text(text, unless_empty);
    }
    fn sound(&mut self, sound: MessageSound) {
        msg_sound(sound);
    }
    fn game_message(&mut self, message: u64, body: GameMessage, sim_world: &mut ee_sim::World) {
        msg_body(self.owner, body, message as P, self.shared, sim_world);
    }
    fn player_command(&mut self, player: u64, command: PlayerCommand, sim_world: &mut ee_sim::World) {
        msg_player_act(self.owner, command, player as P, sim_world);
    }
    fn world_command(&mut self, message: u64, command: WorldCommand, sim_world: &mut ee_sim::World) {
        msg_world_act(message as P, command, self.shared, self.owner, sim_world);
    }
    fn option(&mut self, message: u64, key: i64, value: i64) {
        if key == 2 {
            let map_type = super::records::lobby_options_ptr(self.shared) + super::global_objects::OPT_MAP_TYPE;
            super::wstr::assign(map_type, &super::mrecord::string(message as P));
        } else {
            super::records::edit_lobby_options(self.shared, |o| option(o, key, value));
        }
    }
}

pub(super) struct Frame<'a> {
    pub message: u64,
    pub kind: u8,
    pub slot: u8,
    pub fast: u8,
    pub fields: &'a mut [u8],
    pub list: &'a [u8],
}

impl Network<'_> {
    pub(super) fn execute(&mut self, frame: Frame<'_>, framing: Framing, sim_world: &mut ee_sim::World) {
        if framing == Framing::Raw {
            return self.apply(frame, sim_world);
        }
        let sender = self.sender(frame.message, sim_world);
        if sender == 0 {
            return;
        }
        let server = self.is_server();
        let local = framing == Framing::Selection && {
            let current = self.current(sim_world);
            self.inspect(|v| v.player_id(sender) == v.player_id(current), sim_world)
        };
        let mut sequence = FastSelection::new(framing, frame.kind, frame.fast, server, local);
        let mut frame = Some(frame);
        let mut selection = None;
        while let Some(step) = sequence.next_step() {
            match step {
                SelectionStep::Lock => selection = Some(super::msg_direct::fast_selection_lock()),
                SelectionStep::Unlock => drop(selection.take().expect("selection sequence holds its lock")),
                SelectionStep::Decision(decision) => decision.record(&self.shared.recording),
                SelectionStep::CurrentId => sequence.provide_id(with_selection_ids(|current, _| current)),
                SelectionStep::LastId => {
                    let index = super::records::player_id(sender as P, sim_world) as u8 as usize;
                    sequence.provide_id(with_selection_ids(|_, ids| ids[index]));
                }
                SelectionStep::Remember(id) => {
                    let index = super::records::player_id(sender as P, sim_world) as u8 as usize;
                    with_selection_ids(|_, ids| ids[index] = id);
                }
                SelectionStep::Run { mark_local } => {
                    let frame = frame.take().expect("one execution per frame");
                    if mark_local {
                        let mut groups = ee_sim::units::group_host::GameGroups::for_owner(self.owner);
                        ee_sim::units::player_body::LocalSelection::Client.execute(
                            &mut groups,
                            |sim_world| self.apply(frame, sim_world),
                            sim_world,
                        );
                    } else {
                        self.apply(frame, sim_world);
                    }
                }
                SelectionStep::Copy => FastSelection::copy_local(self.owner, sender, sim_world),
                SelectionStep::Reset => FastSelection::reset(self.owner, sender, sim_world),
                SelectionStep::DisableJit => {
                    if let Some(notice) = {
                        let world = &mut *sim_world;
                        FastSelection::disable_jit(world, sender)
                    } {
                        notice.deliver(self, sim_world);
                    }
                }
            }
        }
    }

    /// Stay inside both selection scopes through the player edit and its
    /// notifications, releasing the simulation before resolving chat recipients.
    fn apply(&mut self, frame: Frame<'_>, sim_world: &mut ee_sim::World) {
        let Frame { message, kind, slot, fields, list, .. } = frame;
        let owner = self.owner;
        match execute(owner, self, message, kind, slot, fields, list, sim_world) {
            Some(AcceptedEdit::Player(edit)) => {
                let next = {
                    let world = &mut *sim_world;
                    edit.apply_in(world)
                };
                match next {
                    Some(PlayerStep::Notice(notice)) => notice.deliver(self, sim_world),
                    Some(PlayerStep::Stance(order)) => {
                        let sender = order.sender;
                        order.finish(
                            self.owner,
                            |_, world| super::minimap::ee_gamecpp_minimap_redraw(world),
                            sim_world,
                        );
                        announce_stance(sender as P, message as P, sim_world);
                    }
                    Some(PlayerStep::Epoch(epoch)) => epoch.finish(self.owner, sim_world),
                    None => {}
                }
            }
            Some(AcceptedEdit::Unload(input)) => input.apply(self.owner, sim_world),
            Some(AcceptedEdit::Replant(input)) => input.apply(self.owner, sim_world),
            Some(AcceptedEdit::Selection(input)) => apply_selection(self.owner, input, self.shared, sim_world),
            Some(AcceptedEdit::Daylight(input)) => self.owner.physics().post_daylight(input),
            Some(AcceptedEdit::Speed(input)) => {
                super::app_direct::set_game_speed(self.owner, self.shared, input, sim_world)
            }
            Some(AcceptedEdit::Cheat(input)) => {
                if let Some(plan) = {
                    let world = &*sim_world;
                    input.resolve(world, false)
                } {
                    super::cheats::apply(self.owner, plan, &self.shared.recording, sim_world);
                }
            }
            Some(AcceptedEdit::EndCinematic) => super::world::direct::end_cinematic(owner, sim_world),
            Some(AcceptedEdit::Resign(input)) => {
                if let Some(result) = {
                    let world = &mut *sim_world;
                    input.begin(world)
                } {
                    if let Some((id, player)) = result.departed {
                        super::world::publish_departure(owner, id, player, sim_world);
                    }
                    let (player, loss) = result.result();
                    super::world::finish_result(self.owner, loss, sim_world);
                    if player != self.current(sim_world) {
                        self.world_command(message, WorldCommand::ResignText { player }, sim_world);
                    }
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_are_set_as_the_cpp_set_them() {
        let mut o = EeAppOptionsFields::default();
        assert!(option(&mut o, 4, -1));
        assert_eq!(o.mEpochStart, -1);
        assert!(option(&mut o, 13, 5));
        assert!(o.mRevealMap);
        assert!(option(&mut o, 0, 2));
        assert_eq!(o.mLoadType, 2);
        assert!(!option(&mut o, 2, 1));
        // port: 18 is EEMFullGameOptions' Lock Difficulty; nothing past it
        assert!(option(&mut o, 18, 1));
        assert!(o.mLockDifficulty);
        assert!(!option(&mut o, 19, 1));
    }
}
