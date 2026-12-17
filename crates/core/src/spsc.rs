use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::cache::CachePadded;

/// Bounded single-producer/single-consumer ring buffer.
///
/// Hot-path contract:
/// - preallocated at construction (no allocation after `new`)
/// - no locks, no blocking
/// - exactly one producer thread may call `push`
/// - exactly one consumer thread may call `pop`
pub struct SpscRing<T> {
    head: CachePadded<AtomicUsize>,
    tail: CachePadded<AtomicUsize>,
    buf: Box<[UnsafeCell<MaybeUninit<T>>]>,
    mask: usize,
}

unsafe impl<T: Send> Send for SpscRing<T> {}
unsafe impl<T: Send> Sync for SpscRing<T> {}

impl<T> SpscRing<T> {
    /// Creates a ring with capacity rounded up to the next power of two (min 2).
    ///
    /// This allocates once; do not call on the hot path.
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(2).next_power_of_two();
        let mut buf = Vec::with_capacity(cap);
        for _ in 0..cap {
            buf.push(UnsafeCell::new(MaybeUninit::uninit()));
        }
        Self {
            head: CachePadded::new(AtomicUsize::new(0)),
            tail: CachePadded::new(AtomicUsize::new(0)),
            buf: buf.into_boxed_slice(),
            mask: cap - 1,
        }
    }

    #[inline(always)]
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Producer side: push a value. Returns `Err(value)` if full.
    #[inline(always)]
    pub fn push(&self, value: T) -> Result<(), T> {
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) == self.capacity() {
            return Err(value);
        }
        let slot = head & self.mask;
        // SAFETY: producer owns this slot (not yet visible to consumer).
        unsafe {
            (*self.buf[slot].get()).write(value);
        }
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    /// Consumer side: pop a value. Returns `None` if empty.
    #[inline(always)]
    pub fn pop(&self) -> Option<T> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        if head == tail {
            return None;
        }
        let slot = tail & self.mask;
        // SAFETY: consumer owns this slot (producer has published it).
        let value = unsafe { (*self.buf[slot].get()).assume_init_read() };
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(value)
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        head == tail
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        head.wrapping_sub(tail)
    }
}

impl<T> Drop for SpscRing<T> {
    fn drop(&mut self) {
        // Drain remaining initialized elements to avoid leaks.
        while self.pop().is_some() {}
    }
}

/// Producer handle. Only `push` is exposed.
pub struct Producer<T> {
    ring: std::sync::Arc<SpscRing<T>>,
}

/// Consumer handle. Only `pop` is exposed.
pub struct Consumer<T> {
    ring: std::sync::Arc<SpscRing<T>>,
}

unsafe impl<T: Send> Send for Producer<T> {}
unsafe impl<T: Send> Send for Consumer<T> {}

/// Creates a preallocated SPSC channel as (producer, consumer).
///
/// This allocates once; do not call on the hot path.
pub fn channel<T>(capacity: usize) -> (Producer<T>, Consumer<T>) {
    let ring = std::sync::Arc::new(SpscRing::new(capacity));
    (
        Producer {
            ring: std::sync::Arc::clone(&ring),
        },
        Consumer { ring },
    )
}

impl<T> Producer<T> {
    #[inline(always)]
    pub fn push(&self, value: T) -> Result<(), T> {
        self.ring.push(value)
    }

    #[inline(always)]
    pub fn is_full(&self) -> bool {
        self.ring.len() == self.ring.capacity()
    }
}

impl<T> Consumer<T> {
    #[inline(always)]
    pub fn pop(&self) -> Option<T> {
        self.ring.pop()
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.ring.is_empty()
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.ring.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn push_pop_roundtrip() {
        let r = SpscRing::new(4);
        assert!(r.push(10u64).is_ok());
        assert!(r.push(20u64).is_ok());
        assert_eq!(r.pop(), Some(10));
        assert_eq!(r.pop(), Some(20));
        assert_eq!(r.pop(), None);
    }

    #[test]
    fn returns_err_when_full() {
        let r = SpscRing::new(2); // rounds to 2
        assert!(r.push(1u32).is_ok());
        assert!(r.push(2u32).is_ok());
        assert_eq!(r.push(3u32), Err(3u32));
        assert_eq!(r.pop(), Some(1));
        assert!(r.push(3u32).is_ok());
    }

    #[test]
    fn spsc_threaded_no_loss() {
        let (p, c) = channel::<u64>(1024);
        let n: u64 = 100_000;
        let prod = thread::spawn(move || {
            let mut i = 0u64;
            while i < n {
                if p.push(i).is_ok() {
                    i += 1;
                } else {
                    std::hint::spin_loop();
                }
            }
        });
        let cons = thread::spawn(move || {
            let mut next = 0u64;
            let mut got = 0u64;
            while got < n {
                if let Some(v) = c.pop() {
                    assert_eq!(v, next);
                    next += 1;
                    got += 1;
                } else {
                    std::hint::spin_loop();
                }
            }
            got
        });
        prod.join().unwrap();
        let got = cons.join().unwrap();
        assert_eq!(got, n);
    }

    #[test]
    fn drops_remaining_elements() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static DROPS: AtomicUsize = AtomicUsize::new(0);
        struct D(u64);
        impl Drop for D {
            fn drop(&mut self) {
                DROPS.fetch_add(1, Ordering::Relaxed);
            }
        }
        DROPS.store(0, Ordering::Relaxed);
        {
            let r = SpscRing::new(8);
            r.push(D(1)).ok().unwrap();
            r.push(D(2)).ok().unwrap();
            r.push(D(3)).ok().unwrap();
            assert_eq!(r.pop().unwrap().0, 1);
        }
        assert_eq!(DROPS.load(Ordering::Relaxed), 3);
    }
}
