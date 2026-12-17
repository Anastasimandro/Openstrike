// Copyright (c) 2026 OpenStrike Project
// counting_alloc.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Counting global allocator backing the `no_alloc` test.
//!
//! Allocated counters are **per thread**, so tests of one binary can run in
//! parallel: only the allocations made by the thread that called
//! [`measure_allocations`] are counted.
//!
//! This module lives in `tests/`, outside the library, because the library
//! forbids `unsafe` (`#![forbid(unsafe_code)]`); implementing `GlobalAlloc`
//! requires it (`04_REFERENCIA_C99.md` §3).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    /// Heap allocations made by this thread while counting was enabled.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    /// Whether this thread is counting allocations right now.
    static ENABLED: Cell<bool> = const { Cell::new(false) };
}

/// Global allocator that forwards to the system allocator and counts the
/// allocations made while counting is enabled.
pub struct CountingAlloc;

fn count() {
    // `try_with` keeps the allocator usable during thread teardown, when the
    // thread-local values are already gone.
    let counting = ENABLED.try_with(|enabled| enabled.get()).unwrap_or(false);
    if counting {
        let _ = ALLOCATIONS.try_with(|allocations| allocations.set(allocations.get() + 1));
    }
}

// SAFETY: every method forwards its arguments unchanged to `System`, which
// upholds the `GlobalAlloc` contract. Counting is a side effect that never
// touches the returned memory.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: `layout` is forwarded unchanged to the system allocator.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` and `layout` come from the caller and are forwarded
        // unchanged, so the original allocation contract still holds.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        // SAFETY: forwarded unchanged; the caller guarantees that `ptr` is the
        // live allocation described by `layout`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: `layout` is forwarded unchanged to the system allocator.
        unsafe { System.alloc_zeroed(layout) }
    }
}

/// Turns counting off when it goes out of scope, even if `body` panics.
struct DisableCounting;

impl Drop for DisableCounting {
    fn drop(&mut self) {
        let _ = ENABLED.try_with(|enabled| enabled.set(false));
    }
}

/// Runs `body` and returns how many heap allocations it made on this thread.
pub fn measure_allocations<F: FnOnce()>(body: F) -> usize {
    let _ = ALLOCATIONS.try_with(|allocations| allocations.set(0));
    let _ = ENABLED.try_with(|enabled| enabled.set(true));
    {
        let _guard = DisableCounting;
        body();
    }
    ALLOCATIONS
        .try_with(|allocations| allocations.get())
        .unwrap_or(0)
}

/// Panics when `body` allocates on the heap.
#[track_caller]
pub fn assert_no_alloc<F: FnOnce()>(body: F) {
    let allocations = measure_allocations(body);
    assert_eq!(
        allocations, 0,
        "body made {allocations} heap allocation(s); the game loop must not allocate"
    );
}
