//! The simulation loop: fixed 20 ticks-per-second (50 ms per tick), matching
//! vanilla's `Minecraft.runGameLoop` tick scheduling with accumulator drift
//! correction.

use std::time::{Duration, Instant};

/// Vanilla tick rate: 20 ticks per second.
pub const TPS: u32 = 20;
/// Duration of one tick (50 ms).
pub const TICK_TIME: Duration = Duration::from_millis(1000 / TPS as u64);

/// Accumulator-based fixed-timestep scheduler.
///
/// `step` is called 0..n times per frame to catch up, preserving the 20 TPS
/// cadence regardless of render rate (vanilla behavior).
pub struct TickScheduler {
    last: Instant,
    accumulator: Duration,
    /// Max catch-up ticks per frame to avoid death spirals.
    pub max_catchup: u32,
    pub total_ticks: u64,
}

impl TickScheduler {
    pub fn new() -> Self {
        TickScheduler {
            last: Instant::now(),
            accumulator: Duration::ZERO,
            max_catchup: 5,
            total_ticks: 0,
        }
    }

    /// Run any due ticks via `step`. Returns how many ticks ran.
    pub fn advance(&mut self, mut step: impl FnMut(u64)) -> u32 {
        let now = Instant::now();
        self.accumulator += now - self.last;
        self.last = now;
        let mut ran = 0;
        while self.accumulator >= TICK_TIME && ran < self.max_catchup {
            self.accumulator -= TICK_TIME;
            self.total_ticks += 1;
            step(self.total_ticks);
            ran += 1;
        }
        if ran == self.max_catchup {
            // Drop accumulated backlog; the game re-syncs to real time.
            self.accumulator = Duration::ZERO;
        }
        ran
    }
}

impl Default for TickScheduler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_advance_runs_zero_or_catchup_ticks() {
        let mut s = TickScheduler::new();
        let n = s.advance(|_| {});
        // On a slow CI the first call can catch up several ticks; never > max.
        assert!(n <= 5);
        assert_eq!(s.total_ticks, n as u64);
    }
}
