//! The node clock, behind a trait so the tests control time
//! (invisibility, `ttl`, freezing, voting; doc 18, section 17.5).
//!
//! Two kinds of time: `now` is the wall clock (the deadlines written on the messages, the GUID v7), which an
//! operator, NTP or a virtual machine that resumes can move forward or back; `elapsed` is monotonic, only
//! counts time that really passed on this node, and measures the deadlines of the protocol between nodes that
//! nothing outside the node sees (`write.pending.ttl`).

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub trait Clock: Send + Sync + 'static {
    fn now(&self) -> SystemTime;

    /// Milliseconds since the Unix epoch, the basis of the GUID v7 and of absolute deadlines.
    fn now_millis(&self) -> u64 {
        self.now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }

    /// Monotonic time since an arbitrary origin of this process: it does not move when the wall clock is
    /// corrected. Only differences between two readings mean something.
    fn elapsed(&self) -> Duration;
}

/// The system clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn elapsed(&self) -> Duration {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed()
    }
}

/// Manual clock: the wall clock only moves when the test says so. The monotonic one counts the real time since it
/// was created plus what [`advance`](Self::advance) added, so a deadline between nodes also passes on its own, as
/// in production (a register left behind by a lost rollback expires while the test runs).
#[derive(Debug)]
pub struct ManualClock {
    now: Mutex<SystemTime>,
    origin: Instant,
    advanced: Mutex<Duration>,
}

impl ManualClock {
    pub fn new(start: SystemTime) -> Self {
        Self {
            now: Mutex::new(start),
            origin: Instant::now(),
            advanced: Mutex::new(Duration::ZERO),
        }
    }

    /// Starts at `2026-10-06T12:00:00Z`, the instant of the documentation's examples.
    pub fn at_doc_epoch() -> Self {
        Self::new(UNIX_EPOCH + Duration::from_secs(1_791_288_000))
    }

    /// Time passes: the wall clock and the monotonic one move together.
    pub fn advance(&self, by: Duration) {
        self.jump(by);
        let mut advanced = self.advanced.lock().unwrap_or_else(|e| e.into_inner());
        *advanced += by;
    }

    /// The wall clock jumps forward (an NTP correction, a virtual machine that resumes) and the monotonic one
    /// stays: the deadlines of the messages pass, the deadlines of the protocol between nodes do not.
    pub fn jump(&self, by: Duration) {
        let mut now = self.now.lock().unwrap_or_else(|e| e.into_inner());
        *now += by;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> SystemTime {
        *self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn elapsed(&self) -> Duration {
        self.origin.elapsed() + *self.advanced.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests;
