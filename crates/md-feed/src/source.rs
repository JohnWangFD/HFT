use hft_core::spsc::Producer;
use hft_core::types::MdEvent;

/// Source of normalized market-data events.
///
/// Hot-path contract: `peek`/`advance` must not allocate.
/// The peek/advance split allows lossless backpressure handling: advance only
/// after a successful push.
pub trait EventSource {
    /// Returns the current event without consuming it.
    fn peek(&self) -> Option<MdEvent>;
    /// Advances past the current event. Must be called only when `peek()` is Some.
    fn advance(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PumpStatus {
    /// Source exhausted.
    Exhausted,
    /// Ring was full; source is positioned at the pending event (not lost).
    Backpressured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PumpStats {
    pub pushed: u64,
}

/// Feed handler that pumps events from a source into an SPSC ring.
///
/// Hot-path contract: no allocation, no locks, no blocking.
#[derive(Debug, Default)]
pub struct FeedHandler;

impl FeedHandler {
    /// Drains source into `out` until source is exhausted or the ring is full.
    /// On backpressure, the pending event remains in the source (no loss).
    pub fn pump<S: EventSource>(src: &mut S, out: &Producer<MdEvent>) -> (PumpStatus, PumpStats) {
        let mut stats = PumpStats::default();
        loop {
            let Some(event) = src.peek() else {
                return (PumpStatus::Exhausted, stats);
            };
            match out.push(event) {
                Ok(()) => {
                    src.advance();
                    stats.pushed += 1;
                }
                Err(_) => return (PumpStatus::Backpressured, stats),
            }
        }
    }

    /// Pushes at most one event. Useful for explicit pacing.
    pub fn pump_one<S: EventSource>(
        src: &mut S,
        out: &Producer<MdEvent>,
    ) -> (PumpStatus, PumpStats) {
        let mut stats = PumpStats::default();
        let Some(event) = src.peek() else {
            return (PumpStatus::Exhausted, stats);
        };
        match out.push(event) {
            Ok(()) => {
                src.advance();
                stats.pushed = 1;
                // If source is now exhausted, report exhausted; otherwise backpressured
                // would be misleading. We signal exhausted only when peek is None.
                if src.peek().is_none() {
                    (PumpStatus::Exhausted, stats)
                } else {
                    // There is more data, but we only pushed one by design.
                    (PumpStatus::Backpressured, stats)
                }
            }
            Err(_) => (PumpStatus::Backpressured, stats),
        }
    }
}
