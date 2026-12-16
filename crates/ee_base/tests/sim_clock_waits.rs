//! The waits under the harness clock (platform/PlatSim.h PlatSimSetTimeFactor). A test binary of its own: the factor
//! is process-wide, and the unit tests time real waits.

extern crate ee_base;

use std::time::{Duration, Instant};

use ee_base::ts::Event;

#[test]
fn finite_timeouts_last_one_factor_th_and_events_still_end_them() {
    let (a, b) = (Event::new(false), Event::new(false));
    assert_eq!(ee_base::plat_core::time::PlatSimSetTimeFactor(100, 1), 1);
    let start = Instant::now();
    assert!(!a.wait_timeout(5_000)); // 50 real ms
    let real = start.elapsed();
    assert!(real >= Duration::from_millis(40) && real < Duration::from_millis(2_000), "{real:?}");
    let start = Instant::now();
    assert_eq!(Event::wait_any(&[&a, &b], 3_000), None); // 30 real ms
    assert!(start.elapsed() < Duration::from_millis(2_000));
    b.set();
    assert_eq!(Event::wait_any(&[&a, &b], 100_000), Some(1), "the set event, not the timer");
    a.set();
    assert!(a.wait_timeout(0), "a zero timeout polls as always");
    assert!(!a.wait_timeout(0));
    // a factor below 1 makes timeouts longer
    assert_eq!(ee_base::plat_core::time::PlatSimSetTimeFactor(1, 2), 1);
    let start = Instant::now();
    assert!(!a.wait_timeout(30));
    assert!(start.elapsed() >= Duration::from_millis(50), "{:?}", start.elapsed());
    assert_eq!(ee_base::plat_core::time::PlatSimSetTimeFactor(1, 1), 1);
}
