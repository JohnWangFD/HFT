# HFT (Learning Project)

A minimal, deterministic, single-host HFT-style system in Rust for learning core
low-latency trading-system principles and implementation patterns.

> Status: learning/experimental. Not production trading software.

## Goals

- Learn core HFT principles: mechanical sympathy, determinism, and tail-latency control.
- Build a small end-to-end pipeline with real code:
  `feed handler -> book builder -> strategy -> risk -> gateway`.
- Keep the hot path measurable and mechanically constrained (no alloc/locks/blocking).

## Design constraints

- **Pipeline:** one single-purpose thread per stage, connected by SPSC ring buffers.
- **Hot path:** zero allocation (preallocate; allocator panics/aborts on violation),
  no locks, no blocking syscalls, no async runtime.
- **Data model:** integer price ticks (`i64`) and integer quantities; no floats,
  no `Decimal`, no `String`/`format!` on the hot path.
- **Data structures:** preallocated/indexed structures, fast integer-key lookups
  (FxHash/nohash where needed), cache-line padding to avoid false sharing.
- **Separation of concerns:** raw capture/logging and I/O off the hot path.

## Workspace layout

```text
crates/
  core/      # primitives, SPSC ring, cache padding, clock/histogram, affinity, alloc guard
  md-feed/   # normalized market-data events, replay/synthetic sources, feed handler
  book/      # L2/L3 order book (planned)
  strategy/  # signal -> order intent (planned)
  risk/      # pre-trade risk checks (planned)
  gateway/   # order entry / confirmations (planned)
  sim/       # synthetic exchange simulator (planned)
  backtest/  # deterministic replay through hot-path crates (planned)
```

## Current status (step-by-step)

- [x] **Step 1 / MR-1 (`core`)**: domain primitives (`PriceTick`/`Qty`/`Side`/IDs/timestamps),
  fixed-size messages (`MdEvent`, `OrderIntent`, `ExecReport`), bounded lock-free SPSC ring,
  cache-line padding, monotonic clock + preallocated latency histogram, Linux CPU pinning,
  panic/abort-on-allocation guard/allocator wrapper.
- [x] **Step 2 / MR-2 minimal (`md-feed`)**: `EventSource` (`peek`/`advance`, lossless on
  backpressure), deterministic `SliceReplay`/`ReplayBuffer`, deterministic `SyntheticL2Feed`,
  `FeedHandler::pump()` into SPSC ring.
- [ ] **Step 3 / MR-3 (`book`)**: preallocated L2 book, best bid/ask/depth, invariants.
- [ ] **Step 4 (`strategy` + `sim` minimal)**: simple strategy emits intents; sim acks/fills.
- [ ] **Step 5 / MR-5 (`risk`)**: inline pre-trade checks, reason codes, kill switch.
- [ ] **Step 6 / MR-7 (integration)**: wire full multi-thread pipeline end-to-end.
- [ ] **Step 7 (adapters)**: real feed/gateway adapters behind same interfaces (I/O off hot path).
- [ ] **Step 8 / MR-8 (hardening)**: backtest runner, invariant/fuzz tests, latency reporting.

## Quick start

```sh
# format check
cargo fmt --check

# lint (warnings denied)
cargo clippy --workspace -- -D warnings

# tests
cargo test --workspace
```

## Core concepts demonstrated

- **SPSC ring buffer:** single producer/consumer handoff with preallocated storage and atomics.
- **Lossless replay pump:** source advances only after a successful ring push.
- **Integer market data:** ticks/qty/ids/timestamps as fixed-size integers.
- **Zero-alloc discipline:** `PanicAllocator`/alloc guard to catch hot-path allocations.
- **Measurement:** monotonic clock and fixed-bucket latency histogram (no runtime allocation).

## Learning roadmap

The detailed requirements breakdown (MR-1..MR-8, subrequirements, and step order) is
maintained in the plan document used during development:

- `/home/dc/.opencode/plan/hft-learning-plan.md`

## Non-goals (initial phase)

- Production exchange connectivity, authentication/key management, or colocation tuning.
- Multi-venue/multi-symbol routing and complex execution algorithms.
- Floating-point PnL/alpha models on the hot path.
- Lock-based shared state or async runtime on the hot path.

## License

MIT (workspace default).
