//! PHP array functions the port needs, on slices.
//!
//! Upstream: none

use std::iter;

/// The `[start, end)` range `array_slice($a, $offset, $length)` takes
/// from an array of `len` elements (also `array_splice()`'s range).
pub fn slice_range(len: usize, offset: i64, length: Option<i64>) -> (usize, usize) {
    let len_i = i64::try_from(len).unwrap_or(i64::MAX);
    let start = if offset > len_i {
        len_i
    } else if offset < 0 {
        (len_i + offset).max(0)
    } else {
        offset
    };
    let end = match length {
        None => len_i,
        Some(length) if length < 0 => (len_i + length).max(start),
        Some(length) => start.saturating_add(length).min(len_i),
    };
    (to_usize(start), to_usize(end.max(start)))
}

/// `array_slice($a, $offset, $length)` of a list.
pub fn array_slice<T: Clone>(a: &[T], offset: i64, length: Option<i64>) -> Vec<T> {
    let (start, end) = slice_range(a.len(), offset, length);
    a[start..end].to_vec()
}

/// `array_splice($a, $offset, $length, $replacement)` of a list.
pub fn array_splice<T: Clone>(a: &mut Vec<T>, offset: i64, length: Option<i64>, replacement: &[T]) {
    let (start, end) = slice_range(a.len(), offset, length);
    a.splice(start..end, replacement.iter().cloned());
}

/// `array_pad($a, $size, $value)`: a negative size pads on the left.
pub fn array_pad<T: Clone>(a: &[T], size: i64, value: &T) -> Vec<T> {
    let wanted = usize::try_from(size.unsigned_abs()).unwrap_or(usize::MAX);
    if wanted <= a.len() {
        return a.to_vec();
    }
    let fill = iter::repeat_n(value.clone(), wanted - a.len());
    if size < 0 {
        fill.chain(a.iter().cloned()).collect()
    } else {
        a.iter().cloned().chain(fill).collect()
    }
}

/// `chr($code)`: the byte `$code` modulo 256.
pub fn chr(code: i64) -> u8 {
    u8::try_from(code.rem_euclid(256)).unwrap_or(0)
}

/// A non-negative PHP integer as an index.
pub fn to_usize(n: i64) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// An index as a PHP integer.
pub fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}
