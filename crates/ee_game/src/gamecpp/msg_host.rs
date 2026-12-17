//! Game effects for network messages, invoked between simulation reads.
use super::mrecord::Framing;
use ee_sim::netmsg::bodies::*;
use ee_sim::netmsg::decisions::DecisionKind;
use ee_sim::netmsg::execute as decide;
use std::panic::Location;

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
        super::records::with_player(player as P, |p| p.objects.mActiveGroup).raw() as u64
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
            super::records::edit_lobby_options(|o| option(o, key, value));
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
        let local = if framing == Framing::Selection {
            let current = self.current();
            Some(self.inspect(|v| v.player_id(sender) == v.player_id(current)))
        } else {
            None
        };
        fast_selection(self, frame, sender, server, local);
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

/// Fast selection IDs and locking belong to the live client or server.
/// A local client temporarily redirects the selected group during playback.
trait FastSelection {
    fn lock_selection(&mut self, lock: bool);
    fn run(&mut self, frame: Frame<'_>, mark_local: bool);
    fn selection_id(&mut self) -> u8;
    fn last_selection_id(&mut self, player: u64) -> u8;
    fn set_last_selection_id(&mut self, player: u64, id: u8);
    fn copy_selection(&mut self, player: u64);
    fn reset_selection(&mut self, player: u64);
    fn disable_jit(&mut self, player: u64);
    fn record(&mut self, kind: DecisionKind, values: &[i64]);
}

impl FastSelection for Network<'_> {
    fn record(&mut self, kind: DecisionKind, values: &[i64]) {
        self.decision(kind, values);
    }
    fn lock_selection(&mut self, lock: bool) {
        super::msg_direct::fast_selection_lock(lock);
    }
    fn run(&mut self, frame: Frame<'_>, mark_local: bool) {
        if mark_local {
            let mut groups = ee_sim::units::group_host::GameGroups::for_owner(self.owner);
            ee_sim::units::player_body::LocalSelection::Client.execute(&mut groups, || self.apply(frame));
        } else {
            self.apply(frame);
        }
    }
    fn selection_id(&mut self) -> u8 {
        with_selection_ids(|current, _| current)
    }
    fn last_selection_id(&mut self, player: u64) -> u8 {
        let index = super::records::player_id(player as P) as u8 as usize;
        with_selection_ids(|_, ids| ids[index])
    }
    fn set_last_selection_id(&mut self, player: u64, id: u8) {
        let index = super::records::player_id(player as P) as u8 as usize;
        with_selection_ids(|_, ids| ids[index] = id);
    }
    fn copy_selection(&mut self, player: u64) {
        copy_local_selection(self.owner, player as P);
    }
    fn reset_selection(&mut self, player: u64) {
        reset_local_selection(self.owner, player as P);
    }
    fn disable_jit(&mut self, player: u64) {
        disable_player_jit(player as P);
    }
}

/// A selection frame supplies its locality. Commands check the sender's
/// most recent selection ID while holding the same lock.
fn fast_selection(h: &mut impl FastSelection, frame: Frame<'_>, sender: u64, server: bool, selection: Option<bool>) {
    let Frame { fast, kind, .. } = frame;
    h.lock_selection(true);
    if let Some(local) = selection {
        let marks = decide::selection_marks_local(server, local);
        h.record(DecisionKind::SelectionMarksLocal, &[server as i64, local as i64, marks as i64]);
        h.run(frame, marks);
        let current = h.selection_id();
        let copies = decide::selection_copies(local, fast, current);
        h.record(DecisionKind::SelectionCopies, &[local as i64, fast as i64, current as i64, copies as i64]);
        if copies {
            h.copy_selection(sender);
        }
        h.set_last_selection_id(sender, fast);
        h.lock_selection(false);
        h.disable_jit(sender);
    } else {
        let last = h.last_selection_id(sender);
        let runs = decide::command_runs(server, kind, fast, last);
        h.record(DecisionKind::CommandRuns, &[server as i64, kind as i64, fast as i64, last as i64, runs as i64]);
        if !runs {
            h.reset_selection(sender);
        } else {
            h.run(frame, false);
        }
        h.lock_selection(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Trace {
        events: Vec<&'static str>,
        decisions: Vec<(DecisionKind, Vec<i64>)>,
    }
    impl FastSelection for Trace {
        fn lock_selection(&mut self, lock: bool) {
            self.events.push(if lock { "lock" } else { "unlock" });
        }
        fn run(&mut self, _: Frame<'_>, mark_local: bool) {
            self.events.push(if mark_local { "local" } else { "run" });
        }
        fn selection_id(&mut self) -> u8 {
            self.events.push("current");
            9
        }
        fn last_selection_id(&mut self, _: u64) -> u8 {
            self.events.push("last");
            4
        }
        fn set_last_selection_id(&mut self, _: u64, id: u8) {
            assert_eq!(id, 9);
            self.events.push("set");
        }
        fn copy_selection(&mut self, _: u64) {
            self.events.push("copy");
        }
        fn reset_selection(&mut self, _: u64) {
            self.events.push("reset");
        }
        fn disable_jit(&mut self, _: u64) {
            self.events.push("jit off");
        }
        fn record(&mut self, kind: DecisionKind, values: &[i64]) {
            self.decisions.push((kind, values.to_vec()));
        }
    }

    fn trace(fast: u8, server: bool, selection: Option<bool>) -> Trace {
        let mut trace = Trace::default();
        let frame = Frame { message: 1, kind: 0x48, slot: 0, fast, fields: &mut [], list: &[] };
        fast_selection(&mut trace, frame, 0x50, server, selection);
        trace
    }

    #[test]
    fn commands_run_or_reset_under_the_selection_lock() {
        let command = trace(4, false, None);
        assert_eq!(command.events, ["lock", "last", "run", "unlock"]);
        assert_eq!(command.decisions, [(DecisionKind::CommandRuns, vec![0, 0x48, 4, 4, 1])]);
        assert_eq!(trace(5, false, None).events, ["lock", "last", "reset", "unlock"]);
    }

    #[test]
    fn local_client_selection_runs_in_the_local_group_then_copies_before_unlocking() {
        let client = trace(9, false, Some(true));
        assert_eq!(client.events, ["lock", "local", "current", "copy", "set", "unlock", "jit off"]);
        assert_eq!(
            client.decisions,
            [(DecisionKind::SelectionMarksLocal, vec![0, 1, 1]), (DecisionKind::SelectionCopies, vec![1, 9, 9, 1]),]
        );
        assert_eq!(trace(9, true, Some(true)).events, ["lock", "run", "current", "copy", "set", "unlock", "jit off"]);
        assert_eq!(trace(9, false, Some(false)).events, ["lock", "run", "current", "set", "unlock", "jit off"]);
    }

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
