//! Replay accepted input records without network queues. Selection IDs and
//! removal notices belong to the session. Gameplay edits must land in its World.
use ee_sim::ids::PlayerId;
use ee_sim::message_ids::EEMessageID;
use ee_sim::netmsg::batch::{Framing, Removal, Step, TickHeader};
use ee_sim::netmsg::bodies::{AcceptedCommand, Record};
use ee_sim::netmsg::execute::command_runs;
use ee_sim::netmsg::records::{record_member, EE_NETMSG_RECORD_BYTES};
use ee_sim::world::Player;
use ee_sim::World;

const CLEAR: u8 = EEMessageID::kMessageUnselectAllUnits as u8;
const STOCK: u8 = EEMessageID::kMessageAddRemoveResources as u8;
const COLLISION: u8 = EEMessageID::kMessageToggleCollisionDetection as u8;
const REMOVE: u8 = 0x2b;
const BROADCAST: u8 = 0xff;
const WOOD: usize = 3;

type Fields = [u8; EE_NETMSG_RECORD_BYTES];

fn stock(amount: u32, add: bool) -> Fields {
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(STOCK, &mut fields);
    record.set_u32(1, amount);
    record.set_i32(2, 1);
    record.set_i32(3, WOOD as i32);
    fields[record_member(STOCK, 4).offset as usize] = u8::from(add);
    fields
}

fn collision(unit: i32) -> Fields {
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(COLLISION, &mut fields);
    record.set_i32(1, unit);
    record.set_i32(2, -1);
    fields
}

struct Session {
    world: World,
    last_selection: u8,
    counted: i32,
    removed: Option<Removal>,
}

impl Session {
    fn new() -> Self {
        let mut world = World::new();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.rts.mSlot = 1;
        player.saved.mResourceCaps[WOOD] = 5;
        world.set_player(PlayerId::new(1).unwrap(), player);
        Self { world, last_selection: 0, counted: 0, removed: None }
    }

    fn wood(&self) -> i32 {
        self.world.player(PlayerId::new(1).unwrap()).unwrap().saved.mResourceCaps[WOOD]
    }
}

#[test]
fn interleaved_sessions_apply_commands_at_their_own_selection_and_tick() {
    let mut first = Session::new();
    let mut second = Session::new();
    let mut replay = Session::new();
    let empty = [0; EE_NETMSG_RECORD_BYTES];
    let mut removal = empty;
    removal[..4].copy_from_slice(&[2, 1, 0, 1]);
    // The debit initially exceeds stock. Exchanging the order with the
    // credit changes the outcome. The targeted edit still executes.
    let inputs = [
        (CLEAR, BROADCAST, 7, empty),
        (STOCK, BROADCAST, 7, stock(8, false)),
        (STOCK, 1, 7, stock(10, true)),
        (COLLISION, BROADCAST, 6, collision(99)),
        (COLLISION, BROADCAST, 7, collision(16)),
        (REMOVE, BROADCAST, 0, removal),
    ];
    // Select ID 6 in the second session and reverse the two stock edits.
    // The same pair of collision commands now accepts the earlier command.
    let mut alternate = inputs;
    alternate.swap(1, 2);
    for message in &mut alternate[..3] {
        message.2 = 6;
    }
    let streams = [&inputs, &alternate, &inputs];
    let mut traces = [Vec::new(), Vec::new(), Vec::new()];
    let mut batches =
        [(&mut first, 2, 1), (&mut second, 4, 2), (&mut replay, 2, 1)].map(|(session, ticks, speed_divisor)| {
            let clock = &session.world.shared.clock;
            let batch =
                TickHeader { inputs: inputs.len() as u32, ticks, speed_divisor }.begin(clock.saved().mCurrentTick);
            clock.set_rate(2, batch.speed);
            clock.update(|state| batch.install(state));
            (session, batch)
        });
    for (index, _) in inputs.iter().enumerate() {
        for (lane, (session, batch)) in batches.iter_mut().enumerate() {
            let input = batch.next().unwrap();
            assert_eq!(input.index, index as u32);
            let (kind, target, fast, mut fields) = streams[lane][index];
            input.record(target, &mut session.counted);
            for step in input.steps(kind) {
                match step {
                    Step::Log(frame) => traces[lane].push((
                        frame,
                        session.last_selection,
                        session.wood(),
                        session.world.collision_settings.unit(),
                    )),
                    Step::Execute(Framing::Selection) => {
                        assert_eq!(kind, CLEAR);
                        session.last_selection = fast;
                    }
                    Step::Execute(Framing::Command) => {
                        if command_runs(true, kind, fast, session.last_selection) {
                            let command = AcceptedCommand::decode(1, kind, &mut fields).unwrap();
                            command.apply_in(&mut session.world);
                        }
                    }
                    Step::RemovePlayer => {
                        let flags: [u8; 4] = fields[..4].try_into().unwrap();
                        session.removed = Some(Removal::from(flags));
                        assert_eq!(session.world.collision_settings.unit(), if lane == 1 { 99 } else { 16 });
                    }
                    Step::Execute(Framing::Raw) => panic!("unexpected unframed input"),
                }
            }
        }
    }
    for (session, mut batch) in batches {
        assert!(batch.next().is_none());
        assert_eq!(session.counted, 5);
        assert_eq!(session.removed, Some(Removal { player: 2, out_of_sync: true, exiting: false, booted: true }));
        assert!(session.world.take_outputs().is_none());
    }
    assert_eq!((first.wood(), second.wood(), replay.wood()), (15, 7, 15));
    for (session, ticks, ms) in [(&first, 2, 500.), (&second, 4, 250.), (&replay, 2, 500.)] {
        let clock = session.world.shared.clock.saved();
        assert_eq!((clock.mCurrentTick, clock.mTicksToProcess, clock.mTickTime), (ticks, ticks, ms));
    }
    // Selection is logged after applying its ID, commands before their
    // edits. Neither a rejected command nor a targeted command skips logging.
    use Framing::{Command, Selection};
    assert_eq!(
        traces[0],
        [
            (Selection, 7, 5, 2000),
            (Command, 7, 5, 2000),
            (Command, 7, 5, 2000),
            (Command, 7, 15, 2000),
            (Command, 7, 15, 2000),
        ]
    );
    assert_eq!(traces[0], traces[2]);
    assert_eq!(traces[1][2], (Command, 6, 15, 2000));
    assert_eq!(traces[1][3], (Command, 6, 7, 2000));
    assert_eq!(traces[1][4], (Command, 6, 7, 99));
}
