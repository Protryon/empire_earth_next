//! Game effects for network messages, invoked between simulation reads.
use super::mrecord::Framing;
use ee_sim::netmsg::batch::{FastSelection, SelectionStep};
use ee_sim::netmsg::bodies::*;
use std::panic::Location;

use super::message::*;
use super::{pobj, P};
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
        _ => return false,
    }
    true
}

pub struct Network<'a> {
    pub(super) owner: &'a crate::sim_world::WorldCell,
    pub(super) shared: &'a ee_sim::world::game_hooks::SharedWorld,
}
impl MsgHost for Network<'_> {
    type Server = P;
    fn inspect<R>(&mut self, read: impl FnOnce(&mut dyn Simulation) -> R) -> R {
        self.owner.inspect(Location::caller(), |world| read(&mut View(world)))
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
    fn sender(&mut self, message: u64) -> u64 {
        player_by_slot(i64::from(crate::lle::nemsg::originating_slot(message as P))) as u64
    }
    fn player(&mut self, index: i64) -> u64 {
        crate::gamecpp::records::g_player(index as usize) as u64
    }
    fn current(&mut self) -> u64 {
        crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as u64
    }
    fn group(&mut self, player: u64) -> u64 {
        pobj(player as P).mActiveGroup.raw() as u64
    }
    fn saved_group(&mut self, player: u64, index: i64) -> u64 {
        super::msg_direct::saved_group(player as P, index) as u64
    }
    fn group_add(&mut self, handle: u64, unit: u64) {
        ee_sim::units::group_obj::add(
            &mut ee_sim::units::group_host::GameGroups::for_owner(self.owner),
            group(handle as P),
            unit,
        );
    }
    fn group_clear(&mut self, handle: u64) {
        ee_sim::units::group_obj::clear(
            &mut ee_sim::units::group_host::GameGroups::for_owner(self.owner),
            group(handle as P),
        );
    }
    fn kill(&mut self, unit: u64) {
        crate::gamecpp::gameops_direct::un_kill(unit as P, &[1, 0, 0], &[]);
    }
    fn chat_text(&mut self, text: ChatText, unless_empty: bool) {
        msg_chat_text(text, unless_empty);
    }
    fn sound(&mut self, sound: MessageSound) {
        msg_sound(sound);
    }
    fn game_message(&mut self, message: u64, body: GameMessage) {
        msg_body(self.owner, body, message as P, self.shared);
    }
    fn select_list(&mut self, player: u64, how: SelectionList, ids: &[i32]) {
        msg_select_list(self.owner, player as P, how, ids);
    }
    fn select(&mut self, player: u64, how: SingleSelection, id: i64) {
        msg_select(self.owner, player as P, how, id);
    }
    fn disband(&mut self, player: u64, unit: u64, fraction: f32) {
        msg_disband(self.owner, player as P, unit as P, fraction, self.shared);
    }
    fn refund(&mut self, quote: DeleteRefund) {
        super::msg_direct::refund_technology(
            self.owner,
            quote.player as P,
            quote.node.to_raw() as P,
            0x20,
            quote.factor,
        );
    }
    fn unit_command(&mut self, unit: u64, command: UnitCommand) {
        msg_unit_act(self.owner, command, unit as P);
    }
    fn player_command(&mut self, player: u64, command: PlayerCommand) {
        msg_player_act(self.owner, command, player as P, &self.shared.recording);
    }
    fn world_command(&mut self, message: u64, command: WorldCommand) {
        msg_world_act(message as P, command, self.shared, self.owner);
    }
    fn option(&mut self, message: u64, key: i64, value: i64) {
        if key == 2 {
            let map_type = super::records::lobby_options_ptr() + super::global_objects::OPT_MAP_TYPE;
            super::wstr::assign(map_type, &super::mrecord::string(message as P));
        } else {
            option(super::records::lobby_options(), key, value);
        }
    }
    fn can_place(&mut self, player: u64, kind: i64, at: [i64; 2], tile: [i64; 2]) -> bool {
        self.owner.inspect(Location::caller(), |world| {
            let Some(view) = ee_sim::world::WorldView::from_world(world) else {
                return false;
            };
            if view.map().and_then(|m| m.tile(i64::from(tile[0] as u32), i64::from(tile[1] as u32))).is_none() {
                return false;
            }
            let free_camera = self.shared.camera.free();
            ee_sim::units::uu_adapt::can_place_at(
                world,
                free_camera,
                (player, kind as i32),
                [at[0] as f32, at[1] as f32, 0.0],
                [tile[0] as i32, tile[1] as i32],
                false,
                0,
            )
        })
    }
    fn order(&mut self, player: u64, group: u64, order: Order) -> OrderResult {
        unit_order(self.owner, player, group, order)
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
    pub(super) fn execute(&mut self, frame: Frame<'_>, framing: Framing) {
        if framing == Framing::Raw {
            return self.apply(frame);
        }
        let sender = self.sender(frame.message);
        if sender == 0 {
            return;
        }
        let server = self.is_server();
        let local = framing == Framing::Selection && {
            let current = self.current();
            self.inspect(|v| v.player_id(sender) == v.player_id(current))
        };
        let mut sequence = FastSelection::new(framing, frame.kind, frame.fast, server, local);
        let mut frame = Some(frame);
        while let Some(step) = sequence.next_step() {
            match step {
                SelectionStep::Lock => super::msg_direct::fast_selection_lock(true),
                SelectionStep::Unlock => super::msg_direct::fast_selection_lock(false),
                SelectionStep::Decision(decision) => decision.record(&self.shared.recording),
                SelectionStep::CurrentId => sequence.provide_id(with_selection_ids(|current, _| current)),
                SelectionStep::LastId => {
                    let index = prts(sender as P).mPlayerID as u8 as usize;
                    sequence.provide_id(with_selection_ids(|_, ids| ids[index]));
                }
                SelectionStep::Remember(id) => {
                    let index = prts(sender as P).mPlayerID as u8 as usize;
                    with_selection_ids(|_, ids| ids[index] = id);
                }
                SelectionStep::Run { mark_local } => {
                    let frame = frame.take().expect("one execution per frame");
                    if mark_local {
                        let mut groups = ee_sim::units::group_host::GameGroups::for_owner(self.owner);
                        ee_sim::units::player_body::LocalSelection::Client.execute(&mut groups, || self.apply(frame));
                    } else {
                        self.apply(frame);
                    }
                }
                SelectionStep::Copy => copy_local_selection(self.owner, sender as P),
                SelectionStep::Reset => reset_local_selection(self.owner, sender as P),
                SelectionStep::DisableJit => disable_player_jit(sender as P),
            }
        }
    }

    /// Stay inside both selection scopes through the player edit and its
    /// notifications, releasing the simulation before resolving chat recipients.
    fn apply(&mut self, frame: Frame<'_>) {
        let Frame { message, kind, slot, fields, list, .. } = frame;
        match execute(self, message, kind, slot, fields, list) {
            Some(AcceptedEdit::Player(edit)) => {
                let notice = self.owner.update(Location::caller(), |world| edit.apply_in(world));
                if let Some(notice) = notice {
                    notice.deliver(self);
                }
            }
            Some(AcceptedEdit::Replant(input)) => input.apply(self.owner),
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
        assert!(!option(&mut o, 18, 1));
    }
}
