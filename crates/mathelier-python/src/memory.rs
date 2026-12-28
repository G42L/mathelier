//! A limit on the memory of the Python process. Without one, a runaway script
//! can use up the phone's memory, and Android may then close the app itself.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Whether memory was ever refused.
pub static REFUSED: AtomicBool = AtomicBool::new(false);

/// The system's allocator, which refuses to give out more than `limit` bytes.
/// Rust ends the process when an allocation it can't do without is refused.
pub struct Limited {
    used: AtomicUsize,
    limit: usize,
}

impl Limited {
    pub const fn new(limit: usize) -> Self {
        Self { used: AtomicUsize::new(0), limit }
    }

    /// In bytes.
    pub fn used(&self) -> usize {
        self.used.load(Relaxed)
    }

    fn take(&self, size: usize) -> bool {
        let before = self.used.fetch_add(size, Relaxed);
        let ok = before.checked_add(size).is_some_and(|total| total <= self.limit);
        if !ok {
            self.used.fetch_sub(size, Relaxed);
            REFUSED.store(true, Relaxed);
        }
        ok
    }
}

// SAFETY: everything is passed on to the system's allocator; a refusal is null.
unsafe impl GlobalAlloc for Limited {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !self.take(layout.size()) {
            return std::ptr::null_mut();
        }
        let p = System.alloc(layout);
        if p.is_null() {
            self.used.fetch_sub(layout.size(), Relaxed);
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !self.take(layout.size()) {
            return std::ptr::null_mut();
        }
        let p = System.alloc_zeroed(layout);
        if p.is_null() {
            self.used.fetch_sub(layout.size(), Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout);
        self.used.fetch_sub(layout.size(), Relaxed);
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // Both exist while the contents are moved.
        if !self.take(size) {
            return std::ptr::null_mut();
        }
        let new = System.realloc(p, layout, size);
        self.used.fetch_sub(if new.is_null() { size } else { layout.size() }, Relaxed);
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_beyond_the_limit_and_counts_what_is_returned() {
        let memory = Limited::new(1000);
        let bytes = |n| Layout::from_size_align(n, 8).unwrap();
        // SAFETY: each pointer is used with the layout that it came with.
        unsafe {
            let a = memory.alloc(bytes(600));
            assert!(!a.is_null());
            assert!(memory.alloc(bytes(600)).is_null());
            assert!(memory.alloc_zeroed(bytes(401)).is_null());
            assert!(memory.realloc(a, bytes(600), 700).is_null(), "would need 1300 for a moment");
            let b = memory.alloc_zeroed(bytes(100));
            let b = memory.realloc(b, bytes(100), 200);
            assert_eq!(memory.used.load(Relaxed), 800);
            memory.dealloc(a, bytes(600));
            memory.dealloc(b, bytes(200));
            assert_eq!(memory.used.load(Relaxed), 0);
            assert!(memory.alloc(bytes(usize::MAX / 4)).is_null());
            assert_eq!(memory.used.load(Relaxed), 0);
        }
    }
}
