use hft_core::types::{EventKind, MdEvent, PriceTick, Qty, Side, SymbolId, TimestampNs};

use crate::source::EventSource;

/// Deterministic synthetic L2 feed generator.
///
/// Produces a fixed sequence of book events (alternating buy/sell adds around a
/// mid price). No allocation, no I/O, fully reproducible from parameters.
#[derive(Debug, Clone)]
pub struct SyntheticL2Feed {
    symbol: SymbolId,
    mid_tick: PriceTick,
    spread_ticks: PriceTick,
    qty: Qty,
    ts_ns: TimestampNs,
    ts_step_ns: u64,
    seq: u64,
    remaining: u64,
    current: Option<MdEvent>,
}

impl SyntheticL2Feed {
    pub fn new(
        symbol: SymbolId,
        mid_tick: PriceTick,
        spread_ticks: PriceTick,
        qty: Qty,
        count: u64,
    ) -> Self {
        let mut s = Self {
            symbol,
            mid_tick,
            spread_ticks: spread_ticks.max(1),
            qty,
            ts_ns: 1_000_000_000,
            ts_step_ns: 100,
            seq: 0,
            remaining: count,
            current: None,
        };
        s.current = s.compute_next();
        s
    }

    pub fn with_timing(mut self, start_ts_ns: TimestampNs, step_ns: u64) -> Self {
        self.ts_ns = start_ts_ns;
        self.ts_step_ns = step_ns.max(1);
        // Recompute current with new timing if we haven't advanced.
        if self.seq == 0 && self.remaining > 0 {
            self.current = self.compute_next();
        }
        self
    }

    #[inline]
    fn compute_next(&self) -> Option<MdEvent> {
        if self.remaining == 0 {
            return None;
        }
        let side = if self.seq.is_multiple_of(2) {
            Side::Buy
        } else {
            Side::Sell
        };
        let offset = (self.seq as PriceTick % 5) + 1; // 1..5 ticks from mid
        let price_tick = match side {
            Side::Buy => self.mid_tick - (self.spread_ticks / 2) - offset,
            Side::Sell => self.mid_tick + (self.spread_ticks / 2) + offset,
        };
        Some(MdEvent {
            ts_ns: self.ts_ns,
            symbol: self.symbol,
            kind: EventKind::Add,
            side,
            price_tick,
            qty: self.qty,
            order_id: self.seq + 1,
            seq: self.seq + 1,
        })
    }
}

impl EventSource for SyntheticL2Feed {
    #[inline(always)]
    fn peek(&self) -> Option<MdEvent> {
        self.current
    }

    #[inline(always)]
    fn advance(&mut self) {
        if self.remaining == 0 {
            self.current = None;
            return;
        }
        self.remaining -= 1;
        self.seq += 1;
        self.ts_ns = self.ts_ns.saturating_add(self.ts_step_ns);
        self.current = self.compute_next();
    }
}
