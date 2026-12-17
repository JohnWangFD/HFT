use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local! {
    static ALLOC_FORBIDDEN: Cell<bool> = const { Cell::new(false) };
    static ALLOC_VIOLATIONS: Cell<u64> = const { Cell::new(0) };
}

/// Global allocator wrapper that panics on any allocation/deallocation while
/// allocation is forbidden on the current thread.
///
/// Binaries can install it with:
/// `#[global_allocator] static A: hft_core::alloc::PanicAllocator = hft_core::alloc::PanicAllocator;`
///
/// Use `assert_no_alloc` / `forbid_alloc` in tests to enforce the zero-allocation rule.
pub struct PanicAllocator;

unsafe impl GlobalAlloc for PanicAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        check_alloc("alloc", layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        check_alloc("dealloc", layout.size());
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        check_alloc("realloc", new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        check_alloc("alloc_zeroed", layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[inline(always)]
fn check_alloc(_op: &'static str, _size: usize) {
    let forbidden = ALLOC_FORBIDDEN.with(|f| f.get());
    if forbidden {
        ALLOC_VIOLATIONS.with(|v| v.set(v.get().saturating_add(1)));
        // Do not format-allocate here: abort is the safest signal.
        std::process::abort();
    }
}

/// Runs `f` and panics if it performs any heap allocation on this thread.
///
/// Note: this detects allocations only when `PanicAllocator` is installed as
/// the global allocator. Without it, this is a no-op guard useful for API shape.
pub fn assert_no_alloc<R>(f: impl FnOnce() -> R) -> R {
    let prev = ALLOC_FORBIDDEN.with(|f| f.get());
    ALLOC_FORBIDDEN.with(|f| f.set(true));
    let result = catch_unwind(AssertUnwindSafe(f));
    ALLOC_FORBIDDEN.with(|f| f.set(prev));
    match result {
        Ok(v) => v,
        Err(p) => std::panic::resume_unwind(p),
    }
}

/// Returns number of allocation violations observed on this thread since last reset.
pub fn allocation_violations() -> u64 {
    ALLOC_VIOLATIONS.with(|v| v.get())
}

/// Resets the per-thread violation counter.
pub fn reset_allocation_violations() {
    ALLOC_VIOLATIONS.with(|v| v.set(0));
}

/// RAII guard that forbids allocations on the current thread while held.
pub struct AllocGuard {
    prev: bool,
}

impl AllocGuard {
    pub fn new() -> Self {
        let prev = ALLOC_FORBIDDEN.with(|f| f.get());
        ALLOC_FORBIDDEN.with(|f| f.set(true));
        Self { prev }
    }
}

impl Default for AllocGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AllocGuard {
    fn drop(&mut self) {
        ALLOC_FORBIDDEN.with(|f| f.set(self.prev));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_toggles_flag() {
        assert!(!ALLOC_FORBIDDEN.with(|f| f.get()));
        {
            let _g = AllocGuard::new();
            assert!(ALLOC_FORBIDDEN.with(|f| f.get()));
        }
        assert!(!ALLOC_FORBIDDEN.with(|f| f.get()));
    }
}
