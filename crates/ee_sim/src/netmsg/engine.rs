//! The engine's messages (`NEMessage.cpp`, 26 types): their layouts on the wire, the members in wire order after the
//! 4-byte header, and what each type is beyond that. The two communications ticks end with the players' inputs
//! (`schema::Kind::Inputs`: a u8 count, then each nested message, game or engine, in its own layout). Written from the
//! original `ExportMessage`/`ImportMessage` bodies (RUST_PLAN R5b.4); every fixed class's sum is its `ExportSize`
//! constant.
//!
//! A message is one data class (`NEMRecord`, lle/NEMessage.h): its fixed members packed in a byte record in wire order,
//! then the members that never travel; beside the record its strings and the ticks' inputs.

use crate::message_ids::EngineMessageKind as Kind;
use crate::netmsg::records::{self, FieldKind, RecordField, Response};
use crate::netmsg::schema::{Field, Kind::*, MsgClass};

/// What a type of engine message is.
#[derive(Debug)]
pub struct EngineMessageType {
    pub class: MsgClass,
    /// `GetCountsTowardsPlayerInputThrottle`
    pub throttled: bool,
    /// `GetCanSendWhilePaused`
    pub while_paused: bool,
    /// `GetMessageLabel`
    pub label: &'static str,
    /// The members after the wire's (never exported or imported).
    locals: &'static [Field],
    /// The member that holds the send-to-all-and-wait id.
    pub wait_field: Option<u32>,
    pub response: Option<Response<Kind>>,
}

const fn engine(name: &'static str, fields: &'static [Field], label: &'static str) -> EngineMessageType {
    EngineMessageType {
        class: MsgClass { name, fields, import_fields: fields.len() },
        throttled: false,
        while_paused: false,
        label,
        locals: &[],
        wait_field: None,
        response: None,
    }
}

pub fn info(kind: Kind) -> &'static EngineMessageType {
    match kind {
        Kind::AddPlayer => {
            const {
                &EngineMessageType {
                    throttled: true,
                    ..engine(
                        "NEMAddPlayer",
                        &[Field::new("mPlayerIndex", U8), Field::new("mPlayerName", WStr)],
                        "Add Player",
                    )
                }
            }
        }
        Kind::AddPlayerResponse => const { &engine("NEMAddPlayerResponse", &[], "Add Player Response") },
        Kind::ClientConnectionRequest => {
            const {
                &EngineMessageType {
                    throttled: true,
                    ..engine(
                        "NEMClientConnectionRequest",
                        &[
                            Field::new("mIsBehindFirewall", Bool),
                            Field::new("mVersion", WStr),
                            Field::new("mPlayerName", WStr),
                            Field::new("mBinaryChecksum", U32),
                        ],
                        "Client Connection Request",
                    )
                }
            }
        }
        Kind::ClientConnectionRequestResponse => {
            const {
                &engine(
                    "NEMClientConnectionRequestResponse",
                    &[
                        Field::new("mError", I32),
                        Field::new("mUISlotNumber", U8),
                        Field::new("mSendToSlot", U8),
                        Field::new("mCurrentCT", U32),
                        Field::new("mVersion", WStr),
                    ],
                    "Client Connection Request Response",
                )
            }
        }
        Kind::ClientDisconnectionNotification => {
            const {
                &EngineMessageType {
                    throttled: true,
                    ..engine(
                        "NEMClientDisconnectionNotification",
                        &[Field::new("mIsExiting", Bool)],
                        "Client Disconnection Notification",
                    )
                }
            }
        }
        Kind::ClientDisconnectionNotificationResponse => {
            const {
                &engine(
                    "NEMClientDisconnectionNotificationResponse",
                    &[Field::new("mError", I32)],
                    "Client Disconnection Notification Response",
                )
            }
        }
        // answered by the response whose servers' tick is this tick
        Kind::CommunicationsTick => {
            const {
                &EngineMessageType {
                    response: Some(Response { kind: Kind::CommunicationsTickResponse, mine: 0, theirs: 1 }),
                    ..engine(
                        "NEMCommunicationsTick",
                        &[
                            Field::new("mCurrentCommunicationsTick", U32),
                            Field::new("mPhysicsTicksToPerform", U8),
                            Field::new("mPhysicsTicksPerSecond", U8),
                            Field::new("mGenerateChecksum", Bool),
                            Field::new("mDumpTheWorld", Bool),
                            Field::new("mPlayerInputs", Inputs),
                        ],
                        "Communications Tick",
                    )
                }
            }
        }
        Kind::CommunicationsTickResponse => {
            const {
                &engine(
                    "NEMCommunicationsTickResponse",
                    &[
                        Field::new("mLastCommunicationsTickProcessed", U32),
                        Field::new("mServersCommunicationTick", U32),
                        Field::new("mAveragePhysicsTickTime", U16),
                        Field::new("mPlayerInputs", Inputs),
                    ],
                    "Communications Tick Response",
                )
            }
        }
        // the physics tick's rate is never on the wire: only the local physics thread reads it
        Kind::PhysicsTick => {
            const {
                &EngineMessageType {
                    locals: &[Field::new("mPhysicsTicksPerSecond", U8)],
                    ..engine(
                        "NEMPhysicsTick",
                        &[
                            Field::new("mNumberOfPlayerInputs", U32),
                            Field::new("mPhysicsTicksToPerform", U8),
                            Field::new("mGenerateChecksum", Bool),
                            Field::new("mDumpTheWorld", Bool),
                        ],
                        "Physics Tick",
                    )
                }
            }
        }
        Kind::PlayerConnectionCheck => {
            const { &engine("NEMPlayerConnectionCheck", &[Field::new("mPingTimeStart", U32)], "Player Connection Check") }
        }
        Kind::PlayerConnectionCheckResponse => {
            const {
                &engine(
                    "NEMPlayerConnectionCheckResponse",
                    &[Field::new("mPingTimeStart", U32)],
                    "Player Connection Check Response",
                )
            }
        }
        Kind::RemovePlayer => {
            const {
                &EngineMessageType {
                    while_paused: true,
                    ..engine(
                        "NEMRemovePlayer",
                        &[
                            Field::new("mPlayerIndex", U8),
                            Field::new("mPlayerIsOOS", Bool),
                            Field::new("mGameIsExiting", Bool),
                            Field::new("mWasBooted", Bool),
                        ],
                        "Remove Player",
                    )
                }
            }
        }
        Kind::StartGame => const { &engine("NEMStartGame", &[Field::new("mOffsetStartTime", U32)], "Start Game") },
        Kind::StartGameResponse => {
            const { &engine("NEMStartGameResponse", &[Field::new("mApplicationTimeAtStart", U32)], "Start Game Response") }
        }
        Kind::StopGame => const { &EngineMessageType { throttled: true, ..engine("NEMStopGame", &[], "Stop Game") } },
        Kind::StopGameResponse => const { &engine("NEMStopGameResponse", &[], "Stop Game Response") },
        Kind::WorldDatabaseChecksum => {
            const {
                &engine(
                    "NEMWorldDatabaseChecksum",
                    &[Field::new("mPhysicsTickTrigger", U32), Field::new("mDumpWorld", Bool)],
                    "World Database Checksum",
                )
            }
        }
        Kind::WorldDatabaseChecksumResponse => {
            const {
                &EngineMessageType {
                    throttled: true,
                    ..engine(
                        "NEMWorldDatabaseChecksumResponse",
                        &[Field::new("mCommunicationsTick", U32), Field::new("mWorldDatabaseChecksum", U32)],
                        "World Database Checksum Response",
                    )
                }
            }
        }
        // pause and unpause: their unique id first, the send-to-all-and-wait id second; answered by the response with
        // the same unique id
        Kind::PauseGame => {
            const {
                &EngineMessageType {
                    throttled: true,
                    wait_field: Some(1),
                    response: Some(Response { kind: Kind::PauseGameResponse, mine: 0, theirs: 0 }),
                    ..engine(
                        "NEMPauseGame",
                        &[Field::new("mUniqueID", U32), Field::new("mSendToAllAndWaitMessageID", U32)],
                        "Pause Game",
                    )
                }
            }
        }
        Kind::PauseGameResponse => {
            const { &engine("NEMPauseGameResponse", &[Field::new("mUniqueID", U32)], "Pause Game Response") }
        }
        Kind::UnpauseGame => {
            const {
                &EngineMessageType {
                    throttled: true,
                    wait_field: Some(1),
                    response: Some(Response { kind: Kind::UnpauseGameResponse, mine: 0, theirs: 0 }),
                    ..engine(
                        "NEMUnPauseGame",
                        &[Field::new("mUniqueID", U32), Field::new("mSendToAllAndWaitMessageID", U32)],
                        "Un-Pause Game",
                    )
                }
            }
        }
        Kind::UnpauseGameResponse => {
            const { &engine("NEMUnPauseGameResponse", &[Field::new("mUniqueID", U32)], "Un-Pause Game Response") }
        }
        Kind::ClientReconnectionRequest => {
            const {
                &engine(
                    "NEMClientReconnectionRequest",
                    &[Field::new("mCurrentCT", U32), Field::new("mPlayerNumber", U32)],
                    "Client Reconnection Request",
                )
            }
        }
        Kind::ClientReconnectionRequestResponse => {
            const {
                &engine(
                    "NEMClientReconnectionRequestResponse",
                    &[Field::new("mError", I32), Field::new("mNewSendToSlot", U8), Field::new("mCurrentCT", U32)],
                    "Client Reconnection Request Response",
                )
            }
        }
        Kind::ClientRequestPause => {
            const { &EngineMessageType { throttled: true, ..engine("NEMClientRequestPause", &[], "Client Request Pause") } }
        }
        Kind::ServerIsAlive => const { &engine("NEMServerIsAlive", &[], "Server Is Alive") },
    }
}

/// The record's members of a type: the wire's, then the local ones.
fn members(kind: Kind) -> impl Iterator<Item = &'static Field> {
    let info = info(kind);
    info.class.fields.iter().chain(info.locals)
}

/// How many members a type's record has.
pub fn member_count(kind: Kind) -> u32 {
    members(kind).count() as u32
}

/// The bytes of a type's record: its fixed members'.
pub fn record_size(kind: Kind) -> usize {
    members(kind).filter_map(|field| field.kind.fixed_size()).sum()
}

/// Member `index` (0 = the first after the header) of a type's record, `None` past the last. A string's offset is its
/// number among the type's strings, the inputs' is 0.
pub fn field(kind: Kind, index: u32) -> Option<RecordField> {
    let field = records::member(members(kind), index as usize)?;
    let offset = match field.kind {
        FieldKind::Text => members(kind).take(index as usize).filter(|before| before.kind == WStr).count(),
        FieldKind::Inputs => 0,
        _ => field.offset,
    };
    Some(RecordField { offset, ..field })
}

/// A type's shape for the capture's sweep (NMNE): the fixed bytes after the header before its strings or its players'
/// inputs, its strings, whether it carries the inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SweepShape {
    pub fixed: u32,
    pub strings: usize,
    pub inputs: bool,
}

pub(super) fn sweep_shape(kind: Kind) -> SweepShape {
    let fields = info(kind).class.fields;
    let fixed = fields.iter().map_while(|field| field.kind.fixed_size()).sum::<usize>() as u32;
    let strings = fields.iter().filter(|field| field.kind == WStr).count();
    SweepShape { fixed, strings, inputs: fields.iter().any(|field| field.kind == Inputs) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(name: &str) -> &'static MsgClass {
        Kind::ALL.map(|kind| &info(kind).class).into_iter().find(|class| class.name == name).unwrap()
    }

    fn size(name: &str) -> Option<usize> {
        class(name).fixed_size()
    }

    #[test]
    fn the_original_export_sizes() {
        // the ExportSize constants of NEMessage.cpp
        for (name, n) in [
            ("NEMAddPlayerResponse", 4),
            ("NEMClientDisconnectionNotification", 5),
            ("NEMClientDisconnectionNotificationResponse", 8),
            ("NEMClientReconnectionRequest", 12),
            ("NEMClientReconnectionRequestResponse", 13),
            ("NEMClientRequestPause", 4),
            ("NEMPauseGame", 12),
            ("NEMPauseGameResponse", 8),
            ("NEMPhysicsTick", 11),
            ("NEMPlayerConnectionCheck", 8),
            ("NEMPlayerConnectionCheckResponse", 8),
            ("NEMRemovePlayer", 8),
            ("NEMServerIsAlive", 4),
            ("NEMStartGame", 8),
            ("NEMStartGameResponse", 8),
            ("NEMStopGame", 4),
            ("NEMStopGameResponse", 4),
            ("NEMUnPauseGame", 12),
            ("NEMUnPauseGameResponse", 8),
            ("NEMWorldDatabaseChecksum", 9),
            ("NEMWorldDatabaseChecksumResponse", 12),
        ] {
            assert_eq!(size(name), Some(n), "{name}");
        }
        for name in [
            "NEMAddPlayer",
            "NEMClientConnectionRequest",
            "NEMClientConnectionRequestResponse",
            "NEMCommunicationsTick",
            "NEMCommunicationsTickResponse",
        ] {
            assert_eq!(size(name), None, "{name}");
        }
    }

    #[test]
    fn the_variable_classes_fixed_parts() {
        // the constants their ExportSize adds to the strings' and inputs' sizes
        let fixed = |name: &str| -> usize {
            let c = class(name);
            4 + c.fields.iter().filter_map(|f| f.kind.fixed_size()).sum::<usize>()
        };
        assert_eq!(fixed("NEMAddPlayer"), 5);
        assert_eq!(fixed("NEMClientConnectionRequest"), 9);
        assert_eq!(fixed("NEMClientConnectionRequestResponse"), 14);
        assert_eq!(fixed("NEMCommunicationsTick"), 4 + 8);
        assert_eq!(fixed("NEMCommunicationsTickResponse"), 4 + 10);
    }

    #[test]
    fn every_type_has_its_info() {
        for kind in Kind::ALL {
            let info = info(kind);
            assert!(!info.label.is_empty());
            // the inputs, where a class has them, come last
            let fields = info.class.fields;
            assert!(!fields[..fields.len().saturating_sub(1)].iter().any(|field| field.kind == Inputs), "{kind:?}");
            for i in 0..member_count(kind) {
                assert!(field(kind, i).is_some(), "{kind:?} {i}");
            }
            assert_eq!(field(kind, member_count(kind)), None);
        }
    }

    #[test]
    fn layouts() {
        let at = |kind, offset, size| Some(RecordField { kind, offset, size });
        use FieldKind::{Integer, Text};
        // error, UI slot, send-to slot, tick, version
        let kind = Kind::ClientConnectionRequestResponse;
        let wanted = [at(Integer, 0, 4), at(Integer, 4, 1), at(Integer, 5, 1), at(Integer, 6, 4), at(Text, 0, 0)];
        assert_eq!([0, 1, 2, 3, 4].map(|i| field(kind, i)), wanted);
        assert_eq!(record_size(kind), 10);
        // firewall, version (string 0), name (string 1), checksum
        let kind = Kind::ClientConnectionRequest;
        assert_eq!(field(kind, 0).unwrap().kind, FieldKind::Bool);
        assert_eq!((field(kind, 2), field(kind, 3)), (at(Text, 1, 0), at(Integer, 1, 4)));
        // the physics tick: four on the wire, the rate after them
        let tick = Kind::PhysicsTick;
        assert_eq!((info(tick).class.fields.len(), member_count(tick), record_size(tick)), (4, 5, 8));
        assert_eq!(field(tick, 4), at(Integer, 7, 1));
        // the ticks' inputs
        assert_eq!(field(Kind::CommunicationsTick, 5), at(FieldKind::Inputs, 0, 0));
        assert_eq!(field(Kind::CommunicationsTickResponse, 3), at(FieldKind::Inputs, 0, 0));
        assert_eq!(record_size(Kind::CommunicationsTickResponse), 10);
        // a header-only type
        assert_eq!((member_count(Kind::ServerIsAlive), record_size(Kind::ServerIsAlive)), (0, 0));
    }

    #[test]
    fn flags_responses_labels() {
        use Kind::*;
        let of = |flag: fn(&EngineMessageType) -> bool| -> Vec<Kind> {
            Kind::ALL.into_iter().filter(|&kind| flag(info(kind))).collect()
        };
        let throttled = [
            AddPlayer,
            ClientConnectionRequest,
            ClientDisconnectionNotification,
            StopGame,
            WorldDatabaseChecksumResponse,
            PauseGame,
            UnpauseGame,
            ClientRequestPause,
        ];
        assert_eq!(of(|info| info.throttled), throttled);
        assert_eq!(of(|info| info.while_paused), [RemovePlayer]);
        assert_eq!(of(|info| info.wait_field.is_some()), [PauseGame, UnpauseGame]);
        assert_eq!(of(|info| info.response.is_some()), [CommunicationsTick, PauseGame, UnpauseGame]);
        let answer = Response { kind: CommunicationsTickResponse, mine: 0, theirs: 1 };
        assert_eq!(info(CommunicationsTick).response, Some(answer));
        assert_eq!(info(UnpauseGame).response.unwrap().kind, UnpauseGameResponse);
        assert_eq!((info(PauseGame).wait_field, info(UnpauseGame).label), (Some(1), "Un-Pause Game"));
    }

    #[test]
    fn the_sweep_shapes_are_the_capture_table() {
        // the capture's table before round 5 (type, fixed, strings, inputs), in type order
        let table = [
            (Kind::AddPlayer, 1, 1, false),
            (Kind::AddPlayerResponse, 0, 0, false),
            (Kind::ClientConnectionRequest, 1, 2, false),
            (Kind::ClientConnectionRequestResponse, 10, 1, false),
            (Kind::ClientDisconnectionNotification, 1, 0, false),
            (Kind::ClientDisconnectionNotificationResponse, 4, 0, false),
            (Kind::CommunicationsTick, 8, 0, true),
            (Kind::CommunicationsTickResponse, 10, 0, true),
            (Kind::PhysicsTick, 7, 0, false),
            (Kind::PlayerConnectionCheck, 4, 0, false),
            (Kind::PlayerConnectionCheckResponse, 4, 0, false),
            (Kind::RemovePlayer, 4, 0, false),
            (Kind::StartGame, 4, 0, false),
            (Kind::StartGameResponse, 4, 0, false),
            (Kind::StopGame, 0, 0, false),
            (Kind::StopGameResponse, 0, 0, false),
            (Kind::WorldDatabaseChecksum, 5, 0, false),
            (Kind::WorldDatabaseChecksumResponse, 8, 0, false),
            (Kind::PauseGame, 8, 0, false),
            (Kind::PauseGameResponse, 4, 0, false),
            (Kind::UnpauseGame, 8, 0, false),
            (Kind::UnpauseGameResponse, 4, 0, false),
            (Kind::ClientReconnectionRequest, 8, 0, false),
            (Kind::ClientReconnectionRequestResponse, 9, 0, false),
            (Kind::ClientRequestPause, 0, 0, false),
            (Kind::ServerIsAlive, 0, 0, false),
        ];
        for (kind, fixed, strings, inputs) in table {
            assert_eq!(sweep_shape(kind), SweepShape { fixed, strings, inputs }, "{kind:?}");
        }
    }
}
