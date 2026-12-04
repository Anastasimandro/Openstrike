// Copyright (c) 2026 OpenStrike Project
// fixed.rs is part of OpenStrike.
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

//! Fixed-capacity containers that never allocate.
//!
//! The simulation loop must not touch the heap (`04_REFERENCIA_C99.md` §4).
//! These types hold their storage inline, reject or overwrite on overflow and
//! never panic.

// Whether an accessor is `const` is not part of the `M-3` contract and varies
// between nightlies; the containers themselves are the deliverable.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;
use core::str;

/// A [`FixedVec`] has no room left for another element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("fixed-capacity container is full")
    }
}

impl std::error::Error for Full {}

/// A vector with a capacity fixed at compile time.
///
/// [`FixedVec::push`] returns [`Full`] instead of growing, so the type is safe
/// to use inside the simulation loop. Elements are `Copy + Default` so the
/// backing array can be created without `unsafe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedVec<T: Copy + Default, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy + Default, const N: usize> FixedVec<T, N> {
    /// Compile-time capacity.
    pub const CAPACITY: usize = N;

    /// Creates an empty vector.
    #[must_use]
    pub fn new() -> Self {
        Self {
            items: [T::default(); N],
            len: 0,
        }
    }

    /// Number of stored elements.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// `true` when no element is stored.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `true` when the capacity is reached.
    #[inline]
    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.len == N
    }

    /// Appends one element, or returns [`Full`] when there is no room.
    pub fn push(&mut self, value: T) -> Result<(), Full> {
        if self.len >= N {
            return Err(Full);
        }
        self.items[self.len] = value;
        self.len += 1;
        Ok(())
    }

    /// Removes and returns the last element.
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(self.items[self.len])
    }

    /// Element at `index`, or `None` when out of range.
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&T> {
        if index < self.len {
            Some(&self.items[index])
        } else {
            None
        }
    }

    /// All elements, in insertion order.
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.items[..self.len]
    }

    /// Removes every element, keeping the capacity.
    pub const fn clear(&mut self) {
        self.len = 0;
    }
}

impl<T: Copy + Default, const N: usize> Default for FixedVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// A ring buffer with a capacity fixed at compile time.
///
/// Once full, every [`Ring::push`] overwrites the oldest element, so a ring
/// never fails and never allocates (useful for histories and per-tick logs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ring<T: Copy + Default, const N: usize> {
    items: [T; N],
    head: usize,
    len: usize,
}

impl<T: Copy + Default, const N: usize> Ring<T, N> {
    /// Compile-time capacity.
    pub const CAPACITY: usize = N;

    /// Creates an empty ring.
    #[must_use]
    pub fn new() -> Self {
        Self {
            items: [T::default(); N],
            head: 0,
            len: 0,
        }
    }

    /// Number of stored elements (never more than the capacity).
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// `true` when no element is stored.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `true` when the oldest elements are being overwritten.
    #[inline]
    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.len == N
    }

    /// Appends one element, overwriting the oldest one when the ring is full.
    pub fn push(&mut self, value: T) {
        if N == 0 {
            return;
        }
        if self.len < N {
            let index = (self.head + self.len) % N;
            self.items[index] = value;
            self.len += 1;
        } else {
            self.items[self.head] = value;
            self.head = (self.head + 1) % N;
        }
    }

    /// Element at `index`, counted from the oldest; `None` when out of range.
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&T> {
        if N == 0 || index >= self.len {
            return None;
        }
        Some(&self.items[(self.head + index) % N])
    }

    /// Removes every element, keeping the capacity.
    pub const fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
}

impl<T: Copy + Default, const N: usize> Default for Ring<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// UTF-8 text with a capacity fixed at compile time.
///
/// Appends silently stop at the first character that does not fit, so the
/// stored text is always valid UTF-8 (a multi-byte character is never split)
/// and no operation allocates or panics.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FixedStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedStr<N> {
    /// Compile-time capacity in bytes.
    pub const CAPACITY: usize = N;

    /// Creates empty text.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    /// Length of the stored text in bytes.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// `true` when no text is stored.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The stored text.
    ///
    /// Only whole characters are ever appended, so the buffer is always valid
    /// UTF-8; the fallback is defensive and cannot be reached.
    #[inline]
    #[must_use]
    pub fn as_str(&self) -> &str {
        str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    /// Appends one character, or returns `false` when it does not fit
    /// (nothing is written in that case).
    #[must_use]
    pub fn push_char(&mut self, ch: char) -> bool {
        let mut scratch = [0_u8; 4];
        let encoded = ch.encode_utf8(&mut scratch);
        let bytes = encoded.as_bytes();
        if self.len + bytes.len() > N {
            return false;
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        true
    }

    /// Appends as much of `text` as fits, dropping whole characters that do
    /// not fit. Returns the number of bytes appended.
    #[must_use]
    pub fn push_str(&mut self, text: &str) -> usize {
        let mut written = 0;
        for ch in text.chars() {
            if !self.push_char(ch) {
                break;
            }
            written += ch.len_utf8();
        }
        written
    }

    /// Removes the text, keeping the capacity.
    pub const fn clear(&mut self) {
        self.len = 0;
    }

    /// Builds text from `text`, truncating at a character boundary.
    #[must_use]
    pub fn from_text(text: &str) -> Self {
        let mut out = Self::new();
        // The byte count is only informational here; the text is the result.
        let _ = out.push_str(text);
        out
    }
}

impl<const N: usize> Default for FixedStr<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> fmt::Debug for FixedStr<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_vec_grows_until_full_then_reports_full() {
        let mut list = FixedVec::<u8, 3>::new();
        assert!(list.is_empty());
        assert_eq!(list.push(1), Ok(()));
        assert_eq!(list.push(2), Ok(()));
        assert_eq!(list.push(3), Ok(()));
        assert!(list.is_full());
        assert_eq!(list.push(4), Err(Full));
        assert_eq!(list.len(), 3);
        assert_eq!(list.as_slice(), &[1, 2, 3]);
    }

    #[test]
    fn fixed_vec_get_and_pop_are_bounds_checked() {
        let mut list = FixedVec::<u8, 4>::new();
        assert_eq!(list.get(0), None);
        assert_eq!(list.pop(), None);
        assert_eq!(list.push(7), Ok(()));
        assert_eq!(list.push(9), Ok(()));
        assert_eq!(list.get(0), Some(&7));
        assert_eq!(list.get(1), Some(&9));
        assert_eq!(list.get(2), None);
        assert_eq!(list.pop(), Some(9));
        list.clear();
        assert!(list.is_empty());
    }

    #[test]
    fn ring_overwrites_the_oldest_element() {
        let mut ring = Ring::<u8, 3>::new();
        for value in 1..=3 {
            ring.push(value);
        }
        assert!(ring.is_full());
        assert_eq!(ring.get(0), Some(&1));
        assert_eq!(ring.get(2), Some(&3));
        ring.push(4);
        assert_eq!(ring.len(), 3);
        assert_eq!(ring.get(0), Some(&2));
        assert_eq!(ring.get(1), Some(&3));
        assert_eq!(ring.get(2), Some(&4));
        assert_eq!(ring.get(3), None);
        ring.clear();
        assert!(ring.is_empty());
        assert_eq!(ring.get(0), None);
    }

    #[test]
    fn fixed_str_appends_until_it_does_not_fit() {
        let mut text = FixedStr::<5>::new();
        assert!(text.is_empty());
        assert_eq!(text.push_str("hola"), 4);
        assert_eq!(text.as_str(), "hola");
        assert_eq!(text.push_str(" mundo"), 1);
        assert_eq!(text.as_str(), "hola ");
        assert_eq!(text.len(), 5);
        text.clear();
        assert!(text.is_empty());
        assert_eq!(text.as_str(), "");
    }

    #[test]
    fn fixed_str_never_splits_a_multibyte_character() {
        // "ñ" is two bytes: it fits in 3, the trailing "b" does not.
        let text = FixedStr::<3>::from_text("añb");
        assert_eq!(text.as_str(), "añ");
        // A one-byte buffer cannot hold a two-byte character at all.
        let tiny = FixedStr::<1>::from_text("ñ");
        assert!(tiny.is_empty());
        assert_eq!(tiny.as_str(), "");
        // Exactly fitting text is kept.
        let exact = FixedStr::<4>::from_text("añb");
        assert_eq!(exact.as_str(), "añb");
    }

    #[test]
    fn ring_of_zero_capacity_is_inert() {
        let mut ring = Ring::<u8, 0>::new();
        ring.push(1);
        assert!(ring.is_empty());
        assert_eq!(ring.get(0), None);
    }
}
