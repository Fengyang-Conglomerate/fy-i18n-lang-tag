//! Allocation-free normalization workspace slot [`NormalizationSlot`] and `O(k log k)` non-recursive in-place heapsort.
//!
//! Slot fields are private; callers can only initialize arrays via [`NormalizationSlot::EMPTY`] or [`Default`]
//! and cannot forge span indices. Comparisons order keys lexicographically ignoring ASCII case, breaking ties
//! by original start offset so duplicate detection deterministically locates the earliest second occurrence
//! in the input.

use core::cmp::Ordering;

use super::scanner::cmp_bytes_ignore_ascii_case;

/// Private index slot for a normalization workspace (stores only half-open byte spans into the input, with no heap allocation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NormalizationSlot {
    pub(crate) key_start: usize,
    pub(crate) key_end: usize,
    pub(crate) val_end: usize,
}

impl NormalizationSlot {
    /// Empty slot constant for zero-initializing stack arrays (e.g. `[NormalizationSlot::EMPTY; 16]`).
    pub const EMPTY: Self = Self {
        key_start: 0,
        key_end: 0,
        val_end: 0,
    };

    #[must_use]
    #[inline]
    pub(crate) const fn new(key_start: usize, key_end: usize, val_end: usize) -> Self {
        Self {
            key_start,
            key_end,
            val_end,
        }
    }
}

/// Compares two slots: first lexicographically by `bytes[key_start..key_end]` ignoring ASCII case,
/// then by original start offset ascending on ties.
#[inline]
fn cmp_slots(bytes: &[u8], a: NormalizationSlot, b: NormalizationSlot) -> Ordering {
    let ka = &bytes[a.key_start..a.key_end];
    let kb = &bytes[b.key_start..b.key_end];
    match cmp_bytes_ignore_ascii_case(ka, kb) {
        Ordering::Equal => a.key_start.cmp(&b.key_start),
        ord => ord,
    }
}

/// In-place non-recursive heapsort (`O(k log k)` worst-case time, `O(1)` extra stack space, no recursion).
///
/// Performs a single linear pre-scan and returns immediately if the slice is already sorted, avoiding unnecessary swaps.
pub(crate) fn sort_slots(bytes: &[u8], slots: &mut [NormalizationSlot]) {
    let n = slots.len();
    if n <= 1 {
        return;
    }

    // Fast path for already-sorted inputs: single-pass scan to verify ascending order.
    let mut sorted = true;
    let mut i = 1;
    while i < n {
        if cmp_slots(bytes, slots[i.saturating_sub(1)], slots[i]) == Ordering::Greater {
            sorted = false;
            break;
        }
        i = i.saturating_add(1);
    }
    if sorted {
        return;
    }

    // Build max-heap (Floyd's heapify from `n / 2` down to `0`).
    let mut start = n / 2;
    while start > 0 {
        start = start.saturating_sub(1);
        sift_down(bytes, slots, start, n);
    }

    // Repeatedly extract the heap maximum to the end.
    let mut end = n;
    while end > 1 {
        end = end.saturating_sub(1);
        slots.swap(0, end);
        sift_down(bytes, slots, 0, end);
    }
}

fn sift_down(bytes: &[u8], slots: &mut [NormalizationSlot], mut root: usize, end: usize) {
    loop {
        let Some(left) = root.checked_mul(2).and_then(|v| v.checked_add(1)) else {
            return;
        };
        if left >= end {
            return;
        }
        let mut largest = root;
        if cmp_slots(bytes, slots[largest], slots[left]) == Ordering::Less {
            largest = left;
        }
        if let Some(right) = left.checked_add(1)
            && right < end
            && cmp_slots(bytes, slots[largest], slots[right]) == Ordering::Less
        {
            largest = right;
        }
        if largest == root {
            return;
        }
        slots.swap(root, largest);
        root = largest;
    }
}

/// Scans slots sorted by `(key_ignore_case, key_start)` for duplicate keys and returns
/// the slot (span) of the **earliest second occurrence** in the original input.
pub(crate) fn find_earliest_duplicate(
    bytes: &[u8],
    sorted_slots: &[NormalizationSlot],
) -> Option<NormalizationSlot> {
    let mut earliest: Option<NormalizationSlot> = None;
    let mut i = 1;
    while i < sorted_slots.len() {
        let prev = sorted_slots[i.saturating_sub(1)];
        let cur = sorted_slots[i];
        let pk = &bytes[prev.key_start..prev.key_end];
        let ck = &bytes[cur.key_start..cur.key_end];
        if cmp_bytes_ignore_ascii_case(pk, ck) == Ordering::Equal {
            earliest = match earliest {
                Some(best) if best.key_start <= cur.key_start => Some(best),
                _ => Some(cur),
            };
        }
        i = i.saturating_add(1);
    }
    earliest
}
