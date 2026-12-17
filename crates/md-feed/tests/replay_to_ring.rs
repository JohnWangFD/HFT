use hft_core::spsc;
use hft_core::types::{EventKind, MdEvent, Side};
use md_feed::replay::{ReplayBuffer, SliceReplay};
use md_feed::source::{EventSource, FeedHandler, PumpStatus};
use md_feed::synthetic::SyntheticL2Feed;

#[test]
fn synthetic_feed_pumps_into_spsc_ring() {
    let (prod, cons) = spsc::channel::<MdEvent>(128);
    let mut src = SyntheticL2Feed::new(1, 10_000, 2, 5, 100);

    let (status, stats) = FeedHandler::pump(&mut src, &prod);
    assert_eq!(status, PumpStatus::Exhausted);
    assert_eq!(stats.pushed, 100);

    let mut seen = 0u64;
    let mut last_seq = 0u64;
    while let Some(ev) = cons.pop() {
        seen += 1;
        assert_eq!(ev.symbol, 1);
        assert_eq!(ev.kind, EventKind::Add);
        assert_eq!(ev.qty, 5);
        assert!(ev.seq > last_seq);
        last_seq = ev.seq;
        let expected_side = if (ev.seq - 1).is_multiple_of(2) {
            Side::Buy
        } else {
            Side::Sell
        };
        assert_eq!(ev.side, expected_side);
    }
    assert_eq!(seen, 100);
    assert_eq!(last_seq, 100);
}

#[test]
fn replay_slice_is_deterministic_and_lossless_on_backpressure() {
    let mut buf = ReplayBuffer::with_capacity(4);
    for i in 0..4u64 {
        buf.push(MdEvent::heartbeat(1_000 + i, i + 1));
    }

    let (prod, cons) = spsc::channel::<MdEvent>(2);
    let mut src = buf.as_source();

    let (status, stats) = FeedHandler::pump(&mut src, &prod);
    assert_eq!(status, PumpStatus::Backpressured);
    assert_eq!(stats.pushed, 2);
    assert_eq!(src.remaining(), 2); // no loss: pending events remain

    // Drain consumer, then resume.
    assert_eq!(cons.pop().unwrap().seq, 1);
    assert_eq!(cons.pop().unwrap().seq, 2);

    let (status2, stats2) = FeedHandler::pump(&mut src, &prod);
    assert_eq!(status2, PumpStatus::Exhausted);
    assert_eq!(stats2.pushed, 2);
    assert!(src.is_exhausted());

    assert_eq!(cons.pop().unwrap().seq, 3);
    assert_eq!(cons.pop().unwrap().seq, 4);
    assert!(cons.pop().is_none());
}

#[test]
fn slice_replay_peek_does_not_advance() {
    let events = [MdEvent::heartbeat(10, 1), MdEvent::heartbeat(20, 2)];
    let mut src = SliceReplay::new(&events);
    assert_eq!(src.peek().unwrap().seq, 1);
    assert_eq!(src.peek().unwrap().seq, 1);
    src.advance();
    assert_eq!(src.peek().unwrap().seq, 2);
    src.advance();
    assert!(src.peek().is_none());
    assert!(src.is_exhausted());
}
