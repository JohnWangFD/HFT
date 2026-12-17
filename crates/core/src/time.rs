use std::time::Instant;

use crate::types::TimestampNs;

/// Monotonic clock for latency measurement and event timestamping.
///
/// `Instant` is monotonic on supported platforms. We convert to nanoseconds
/// relative to a fixed epoch captured at construction.
#[derive(Debug, Clone)]
pub struct MonotonicClock {
    epoch: Instant,
}

impl MonotonicClock {
    /// Captures the clock epoch. Call once during setup (not hot path).
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
        }
    }

    /// Returns nanoseconds since this clock's epoch.
    #[inline(always)]
    pub fn now_ns(&self) -> TimestampNs {
        self.epoch.elapsed().as_nanos() as TimestampNs
    }

    /// Returns the raw epoch for manual delta measurement.
    #[inline(always)]
    pub fn epoch(&self) -> Instant {
        self.epoch
    }
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

/// Minimal preallocated latency histogram with fixed logarithmic buckets.
/// No allocation on record.
#[derive(Debug, Clone)]
pub struct LatencyHistogram {
    // buckets: 0-15 store exact ns buckets for 0..16,
    // remaining store log2 buckets up to 2^63.
    buckets: [u64; 80],
    count: u64,
    total_ns: u64,
    min_ns: u64,
    max_ns: u64,
}

impl LatencyHistogram {
    pub const fn new() -> Self {
        Self {
            buckets: [0; 80],
            count: 0,
            total_ns: 0,
            min_ns: u64::MAX,
            max_ns: 0,
        }
    }

    #[inline(always)]
    pub fn record(&mut self, ns: u64) {
        let idx = bucket_index(ns);
        self.buckets[idx] += 1;
        self.count += 1;
        self.total_ns = self.total_ns.wrapping_add(ns);
        if ns < self.min_ns {
            self.min_ns = ns;
        }
        if ns > self.max_ns {
            self.max_ns = ns;
        }
    }

    #[inline(always)]
    pub const fn count(&self) -> u64 {
        self.count
    }

    #[inline(always)]
    pub const fn total_ns(&self) -> u64 {
        self.total_ns
    }

    #[inline(always)]
    pub const fn min_ns(&self) -> u64 {
        if self.count == 0 { 0 } else { self.min_ns }
    }

    #[inline(always)]
    pub const fn max_ns(&self) -> u64 {
        self.max_ns
    }

    pub fn percentile_ns(&self, pct: f64) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let target = ((self.count as f64) * pct.clamp(0.0, 1.0)).ceil() as u64;
        let target = target.max(1);
        let mut seen = 0u64;
        for (idx, &n) in self.buckets.iter().enumerate() {
            seen += n;
            if seen >= target {
                return bucket_representative(idx);
            }
        }
        self.max_ns
    }

    pub fn summary(&self) -> LatencySummary {
        LatencySummary {
            count: self.count,
            min_ns: self.min_ns(),
            p50_ns: self.percentile_ns(0.50),
            p99_ns: self.percentile_ns(0.99),
            p999_ns: self.percentile_ns(0.999),
            max_ns: self.max_ns,
            total_ns: self.total_ns,
        }
    }
}

impl Default for LatencyHistogram {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencySummary {
    pub count: u64,
    pub min_ns: u64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub p999_ns: u64,
    pub max_ns: u64,
    pub total_ns: u64,
}

#[inline(always)]
fn bucket_index(ns: u64) -> usize {
    if ns < 16 {
        return ns as usize;
    }
    // 16 + floor(log2(ns)) grouped roughly; keeps 80 buckets total.
    let log2 = 63u32 - ns.leading_zeros();
    let idx = 16 + (log2 as usize - 4);
    idx.min(79)
}

#[inline(always)]
fn bucket_representative(idx: usize) -> u64 {
    if idx < 16 {
        return idx as u64;
    }
    let log2 = (idx - 16 + 4) as u32;
    1u64 << log2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_records_basic_stats() {
        let mut h = LatencyHistogram::new();
        for ns in [10u64, 20, 30, 40, 1000] {
            h.record(ns);
        }
        assert_eq!(h.count(), 5);
        assert_eq!(h.min_ns(), 10);
        assert_eq!(h.max_ns(), 1000);
        let s = h.summary();
        assert_eq!(s.count, 5);
        assert!(s.p50_ns >= 10);
        assert!(s.p99_ns >= s.p50_ns);
    }

    #[test]
    fn clock_is_monotonic() {
        let c = MonotonicClock::new();
        let a = c.now_ns();
        let b = c.now_ns();
        assert!(b >= a);
    }
}
