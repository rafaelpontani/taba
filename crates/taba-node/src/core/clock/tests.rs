use super::*;

#[test]
fn manual_clock_only_moves_when_advanced() {
    let clock = ManualClock::at_doc_epoch();
    let t0 = clock.now();
    assert_eq!(clock.now(), t0);
    clock.advance(Duration::from_secs(120));
    assert_eq!(clock.now(), t0 + Duration::from_secs(120));
    assert_eq!(clock.now_millis(), 1_791_288_120_000);
}

#[test]
fn a_jump_moves_the_wall_clock_and_leaves_the_monotonic_one() {
    let clock = ManualClock::at_doc_epoch();
    let (t0, e0) = (clock.now(), clock.elapsed());
    clock.jump(Duration::from_secs(40));
    assert_eq!(clock.now(), t0 + Duration::from_secs(40));
    // Only the real time of the test passed on the monotonic clock, far from the 40 s of the jump.
    assert!(clock.elapsed() - e0 < Duration::from_secs(5));
    clock.advance(Duration::from_secs(5));
    assert_eq!(clock.now(), t0 + Duration::from_secs(45));
    assert!(clock.elapsed() - e0 >= Duration::from_secs(5));
    assert!(clock.elapsed() - e0 < Duration::from_secs(10));
}

#[test]
fn the_manual_monotonic_clock_also_follows_real_time() {
    let clock = ManualClock::at_doc_epoch();
    let first = clock.elapsed();
    std::thread::sleep(Duration::from_millis(20));
    assert!(clock.elapsed() >= first + Duration::from_millis(20));
    assert_eq!(
        clock.now(),
        ManualClock::at_doc_epoch().now(),
        "the wall clock did not move"
    );
}

#[test]
fn the_system_monotonic_clock_never_goes_back() {
    let first = SystemClock.elapsed();
    assert!(SystemClock.elapsed() >= first);
}

#[test]
fn system_clock_is_after_2026() {
    assert!(SystemClock.now_millis() > 1_767_225_600_000);
}
