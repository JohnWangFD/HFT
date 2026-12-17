use hft_core::types::MdEvent;

use crate::source::EventSource;

/// Deterministic replay source over a preloaded event slice.
///
/// Hot path: no allocation, no I/O. The slice is provided by the caller
/// (loaded at setup time).
#[derive(Debug)]
pub struct SliceReplay<'a> {
    events: &'a [MdEvent],
    pos: usize,
}

impl<'a> SliceReplay<'a> {
    #[inline]
    pub const fn new(events: &'a [MdEvent]) -> Self {
        Self { events, pos: 0 }
    }

    #[inline]
    pub const fn remaining(&self) -> usize {
        self.events.len().saturating_sub(self.pos)
    }

    #[inline]
    pub const fn is_exhausted(&self) -> bool {
        self.pos >= self.events.len()
    }
}

impl EventSource for SliceReplay<'_> {
    #[inline(always)]
    fn peek(&self) -> Option<MdEvent> {
        if self.pos < self.events.len() {
            Some(self.events[self.pos])
        } else {
            None
        }
    }

    #[inline(always)]
    fn advance(&mut self) {
        if self.pos < self.events.len() {
            self.pos += 1;
        }
    }
}

/// Owned replay buffer loaded at setup time. Hot-path iteration uses `as_source()`.
#[derive(Debug, Clone, Default)]
pub struct ReplayBuffer {
    events: Vec<MdEvent>,
}

impl ReplayBuffer {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            events: Vec::with_capacity(capacity),
        }
    }

    /// Setup-time: append an event.
    pub fn push(&mut self, event: MdEvent) {
        self.events.push(event);
    }

    /// Setup-time: load from any iterator.
    pub fn extend<I: IntoIterator<Item = MdEvent>>(&mut self, iter: I) {
        self.events.extend(iter);
    }

    #[inline]
    pub fn as_slice(&self) -> &[MdEvent] {
        &self.events
    }

    #[inline]
    pub fn as_source(&self) -> SliceReplay<'_> {
        SliceReplay::new(&self.events)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}
