/// Integer price tick. No floats on the hot path.
pub type PriceTick = i64;

/// Integer quantity/lot count. Positive values represent size.
pub type Qty = u64;

/// Monotonic nanosecond timestamp.
pub type TimestampNs = u64;

/// Stable order identifier (venue or client-assigned).
pub type OrderId = u64;

/// Instrument/symbol identifier. Use a compact integer on the hot path.
pub type SymbolId = u32;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Buy = 0,
    Sell = 1,
}

impl Side {
    #[inline(always)]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    Add = 0,
    Modify = 1,
    Delete = 2,
    Trade = 3,
    Snapshot = 4,
    Heartbeat = 5,
}

/// A fixed-size, copyable market-data event for hot-path handoff.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MdEvent {
    pub ts_ns: TimestampNs,
    pub symbol: SymbolId,
    pub kind: EventKind,
    pub side: Side,
    pub price_tick: PriceTick,
    pub qty: Qty,
    pub order_id: OrderId,
    pub seq: u64,
}

impl MdEvent {
    #[inline(always)]
    pub const fn heartbeat(ts_ns: TimestampNs, seq: u64) -> Self {
        Self {
            ts_ns,
            symbol: 0,
            kind: EventKind::Heartbeat,
            side: Side::Buy,
            price_tick: 0,
            qty: 0,
            order_id: 0,
            seq,
        }
    }
}

/// A fixed-size order intent produced by strategy and consumed by risk/gateway.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderIntent {
    pub ts_ns: TimestampNs,
    pub symbol: SymbolId,
    pub side: Side,
    pub price_tick: PriceTick,
    pub qty: Qty,
    pub client_order_id: OrderId,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExecKind {
    Ack = 0,
    Reject = 1,
    Fill = 2,
    PartialFill = 3,
    Canceled = 4,
}

/// A fixed-size execution report from gateway/sim.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecReport {
    pub ts_ns: TimestampNs,
    pub symbol: SymbolId,
    pub kind: ExecKind,
    pub side: Side,
    pub price_tick: PriceTick,
    pub qty: Qty,
    pub client_order_id: OrderId,
    pub reason: u16,
    pub _pad: u16,
}
