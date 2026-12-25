use super::*;
use crate::units::unit_save::stream::{Field::*, Tape};

#[test]
fn valid_citizens_are_counted_then_reread_in_order() {
    let mut tape = Tape::default();
    let mut world = crate::World::new();
    let queue = [(70, true), (71, false), (72, true)].map(|(id, valid)| {
        let mut u = Box::new(crate::world::unit::Unit::new(true));
        u.rts.is_valid = valid;
        u.rts.unit_id = id;
        Some(world.units_mut().insert(u, false).0)
    });
    let counts = citizen_count(&world, &queue);
    let mut reads = vec![];
    assert_eq!(
        citizens(&mut tape, counts, |file, i| {
            assert_eq!(file.log[0], I32(2));
            reads.push(i);
            if i == 0 {
                world.units_mut().get_mut(queue[0].unwrap()).unwrap().rts.unit_id = 90;
            }
            citizen_id(&world, queue[i])
        }),
        Ok(())
    );
    assert_eq!(reads, [0, 1, 2]);
    assert_eq!(tape.log, [I32(2), U32(90), U32(72)]);
}

#[test]
fn waypoint_writes_stop_at_the_first_location_failure() {
    let mut tape = Tape::default();
    let status = waypoints(&mut tape, 3, |_, i| {
        assert!(i < 2);
        if i == 1 {
            return Err(fs::Error::Failed);
        }
        Ok(EeUnitsWaypoint { distance: 1.5, start_distance: 2.5, ..Default::default() })
    });
    assert_eq!(status, Err(fs::Error::Failed));
    assert_eq!(tape.log, [I32(3), F32(1.5), F32(2.5)]);
}

#[test]
fn turrets_goal_queues_and_ignored_targets() {
    let mut tape = Tape::default();
    assert_eq!(turrets(&mut tape, 2, |i| [0.25, 0.5][i]), Ok(()));
    assert_eq!(tape.log, [I32(2), F32(0.25), F32(0.5)]);
    tape.log.clear();
    assert!(queues(&mut tape, 3).is_ok());
    assert_eq!(tape.log, [U32(3)]);
    tape.log.clear();
    assert_eq!(
        ignored(&mut tape, 1, |_| EeUnitsIgnoredTarget {
            tile_x: -3,
            tile_y: 2,
            from_x: 3,
            from_y: -4,
            unit_id: u32::MAX,
            time: 6
        }),
        Ok(())
    );
    assert_eq!(tape.log, [U32(1), I32(-3), I32(2), I32(3), I32(-4), U32(u32::MAX), U32(6)]);
}
