//! The input cursor follows save order, including batches that do not advance physics.
use ee_sim::message_ids::GameMessageKind as Kind;
use ee_sim::netmsg::{batch::TickHeader, bodies::replay::Message};
use ee_sim::units::tick_driver::offline::{Batch, InputTape, Turn};

fn batch(ticks: u8, order: Kind) -> Vec<u8> {
    let mut messages =
        [Message { slot: 1, target: 0xff, kind: order.into(), fast: 0, fields: [0; 64], list: b"record" }];
    Batch {
        header: TickHeader { inputs: 1, ticks, speed_divisor: 1 },
        messages: &mut messages,
        ticks_per_second: 16,
        cheats_enabled: false,
    }
    .checkpoint(&Turn::default())
    .unwrap()
}

fn tape(entries: &[(u32, &[u8])]) -> Vec<u8> {
    let mut bytes = b"EEIT\x01".to_vec();
    for &(tick, section) in entries {
        bytes.extend(tick.to_le_bytes());
        bytes.extend((section.len() as u32).to_le_bytes());
        bytes.extend_from_slice(section);
    }
    bytes
}

#[test]
fn resume_preserves_all_batches_after_the_first_matching_marker() {
    let bytes = tape(&[
        (1, &[]),
        (4, &batch(0, Kind::KillUnit)),
        (4, &[]),
        (4, &batch(0, Kind::Patrol)),
        (4, &[]),
        (4, &batch(2, Kind::Explore)),
        (6, &[]),
        (6, &batch(1, Kind::Resign)),
    ]);
    let mut tape = InputTape::at_save(&bytes, 4).unwrap();
    for (tick, ticks, kind) in [(4, 0, Kind::Patrol), (4, 2, Kind::Explore), (6, 1, Kind::Resign)] {
        assert!(tape.next_batch(tick + 1).is_err());
        let mut saved = tape.next_batch(tick).unwrap();
        let (batch, _) = saved.resume(Turn::default());
        assert_eq!((batch.header.ticks, batch.messages[0].kind), (ticks, kind.into()));
        assert_eq!(batch.messages[0].list, b"record");
    }
    assert!(tape.next_batch(7).is_err());
    tape.finish(7).unwrap();
}

#[test]
fn a_complete_trace_cannot_leave_paused_commands_or_future_markers() {
    let bytes = tape(&[(1, &[]), (1, &batch(0, Kind::Explore)), (1, &[])]);
    let resume = || InputTape::at_save(&bytes, 1).unwrap();
    assert!(resume().finish(1).is_err());
    let mut recorded = resume();
    recorded.next_batch(1).unwrap();
    assert!(recorded.next_batch_or_end(1).unwrap().is_none());
    recorded.finish(1).unwrap();
    let future = tape(&[(1, &[]), (2, &[])]);
    assert!(InputTape::at_save(&future, 1).unwrap().next_batch_or_end(1).is_err());
    assert!(InputTape::at_save(&future, 1).unwrap().finish(1).is_err());
}

#[test]
fn reject_missing_save_bad_framing_and_reversed_ticks_before_replay() {
    let complete = tape(&[(5, &batch(0, Kind::Patrol)), (5, &[])]);
    for n in 0..complete.len() {
        assert!(InputTape::at_save(&complete[..n], 5).is_err());
    }
    assert!(InputTape::at_save(&complete, 5).unwrap().next_batch(5).is_err());
    assert!(InputTape::at_save(&complete, 6).is_err());
    let mut version = complete;
    version[4] = 2;
    assert!(InputTape::at_save(&version, 5).is_err());
    for bytes in [
        tape(&[(5, b"bad"), (5, &[])]),
        tape(&[(5, &[]), (5, b"bad")]),
        tape(&[(6, &batch(0, Kind::KillUnit)), (5, &[])]),
        tape(&[(5, &[]), (7, &batch(0, Kind::KillUnit)), (6, &batch(0, Kind::Patrol))]),
        tape(&[(5, &[]), (5, &batch(0, Kind::KillUnit)), (4, &[])]),
    ] {
        assert!(InputTape::at_save(&bytes, 5).is_err());
    }
    let mut truncated = tape(&[(5, &[]), (5, &batch(0, Kind::KillUnit))]);
    truncated.pop();
    assert!(InputTape::at_save(&truncated, 5).is_err());
}
