//! RFC 4647 §3.3.1 Basic Filtering and §3.3.2 Extended Filtering (zero-allocation lazy iterators + read-only extension traits).

#[cfg(feature = "alloc")]
use alloc::string::String;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use core::iter::FusedIterator;

use fy_refine::pure::ty::HasBase;
use fy_refine::subset::Subset;

use crate::carrier::{CapacityError, FixedAsciiStr};
use crate::tag::HasRawLanguageTag;

use super::lookup::{BasicLookupStepsIter, basic_lookup_steps};
use super::markers::{
    HasCanonicalBasicLanguageRange, HasCanonicalExtendedLanguageRange, HasRawBasicLanguageRange,
    HasRawExtendedLanguageRange,
};
#[cfg(feature = "alloc")]
use super::parse::extended_range_to_basic_range_string;
use super::parse::{extended_range_to_basic_range, extended_range_to_basic_range_fixed};
use super::types::{
    BasicLanguageRange, BasicLanguageRangeStr, ExtendedLanguageRangeStr, RawBasicLanguageRangeStr,
    RawExtendedLanguageRangeStr,
};

// ============================================================================
// 1. Single-range matching primitives (RFC 4647 §3.3.1 & §3.3.2)
// ============================================================================

/// RFC 4647 §3.3.1 Basic Filtering single-pair match (ASCII case-insensitive).
///
/// - The wildcard range `"*"` matches any language tag.
/// - Otherwise returns `true` iff the range equals the tag or matches an exact subtag-boundary prefix
///   (immediately followed by `'-'`).
#[must_use]
pub fn basic_range_matches<R, T>(range: &R, tag: &T) -> bool
where
    R: ?Sized + HasRawBasicLanguageRange,
    T: ?Sized + HasRawLanguageTag,
{
    let rb = range.view().as_base().as_bytes();
    if rb == b"*" {
        return true;
    }
    let tb = tag.view().as_base().as_bytes();
    if tb.len() < rb.len() {
        return false;
    }
    if !tb[..rb.len()].eq_ignore_ascii_case(rb) {
        return false;
    }
    tb.len() == rb.len() || tb[rb.len()] == b'-'
}

/// RFC 4647 §3.3.2 Extended Filtering single-pair match (strictly following Steps 1–4, ASCII case-insensitive).
///
/// - The first subtag must match the tag's primary language subtag or be `"*"`.
/// - Wildcards `"*"` in non-initial positions are skipped.
/// - While skipping unmatched intermediate tag subtags, encountering a 1-character singleton
///   (such as `'x'`, `'u'`, `'t'`, or any other extension header) fails immediately, ensuring ranges like
///   `de-*-DE` never cross extension boundaries to match `de-x-DE`.
#[must_use]
pub fn extended_range_matches<R, T>(range: &R, tag: &T) -> bool
where
    R: ?Sized + HasRawExtendedLanguageRange,
    T: ?Sized + HasRawLanguageTag,
{
    let mut r_iter = range.view().as_base().split('-');
    let mut t_iter = tag.view().as_base().split('-');

    let Some(r0) = r_iter.next() else {
        return false;
    };
    let Some(t0) = t_iter.next() else {
        return false;
    };
    if r0 != "*" && !r0.eq_ignore_ascii_case(t0) {
        return false;
    }

    for r_sub in r_iter {
        if r_sub == "*" {
            continue;
        }
        loop {
            let Some(t_sub) = t_iter.next() else {
                return false;
            };
            if r_sub.eq_ignore_ascii_case(t_sub) {
                break;
            }
            if t_sub.len() == 1 {
                return false;
            }
        }
    }

    true
}

#[inline]
fn is_all_wildcard_extended(range: &str) -> bool {
    range.split('-').all(|seg| seg == "*")
}

// ============================================================================
// 2. Read-only extension traits (no name conflicts: `is_wildcard_range` is provided once on the parent trait)
// ============================================================================

/// Read-only projection, matching, and RFC 4647 §3.2 downgrade trait for extended language ranges.
///
/// Because basic ranges monotonically inherit extended range invariants, both share these methods without ambiguity.
pub trait ExtendedLanguageRangeExt: HasRawExtendedLanguageRange {
    /// Zero-cost projection to a well-formed raw extended language range view.
    #[must_use]
    #[inline]
    fn as_raw_extended_language_range(&self) -> &RawExtendedLanguageRangeStr {
        // SAFETY: `HasRawExtendedLanguageRange` statically proves the underlying `str` satisfies `IsRawExtendedLanguageRange`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical lowercase extended language range view.
    #[must_use]
    #[inline]
    fn as_canonical_extended_language_range(&self) -> &ExtendedLanguageRangeStr
    where
        Self: HasCanonicalExtendedLanguageRange,
    {
        // SAFETY: `HasCanonicalExtendedLanguageRange` statically proves the underlying `str` satisfies `IsCanonicalExtendedLanguageRange`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Returns whether this range is the single wildcard `"*"` (the special wildcard range skipped
    /// by RFC 4647 §3.4 Lookup; note that extended ranges such as `"*-*"` also match all tags under
    /// Extended Filtering, but are not literally `"*"`).
    #[must_use]
    #[inline]
    fn is_wildcard_range(&self) -> bool {
        self.view().as_base() == "*"
    }

    /// Checks whether this range matches the given language tag under RFC 4647 §3.3.2 Extended Filtering.
    #[must_use]
    #[inline]
    fn matches_extended<T: ?Sized + HasRawLanguageTag>(&self, tag: &T) -> bool {
        extended_range_matches(self, tag)
    }

    /// Downgrades this extended language range to a canonical basic language range in the default 32-byte stack carrier per RFC 4647 §3.2.
    ///
    /// # Errors
    ///
    /// Returns [`CapacityError`] if the mapped byte length exceeds 32.
    #[inline]
    fn to_basic_range(&self) -> Result<BasicLanguageRange, CapacityError> {
        extended_range_to_basic_range(self)
    }

    /// Downgrades this extended language range to a canonical basic language range in a custom-capacity stack carrier per RFC 4647 §3.2.
    ///
    /// # Errors
    ///
    /// Returns [`CapacityError`] if the mapped byte length exceeds `N`.
    #[inline]
    fn to_basic_range_fixed<const N: usize>(
        &self,
    ) -> Result<BasicLanguageRange<FixedAsciiStr<N>>, CapacityError> {
        extended_range_to_basic_range_fixed::<N>(self)
    }

    /// Infallibly maps this extended language range to a heap-allocated `BasicLanguageRange<String>` per RFC 4647 §3.2.
    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    #[must_use]
    #[inline]
    fn to_basic_range_string(&self) -> BasicLanguageRange<String> {
        extended_range_to_basic_range_string(self)
    }
}

impl<T: ?Sized + HasRawExtendedLanguageRange> ExtendedLanguageRangeExt for T {}

/// Read-only projection, basic matching, and RFC 4647 §3.4 Lookup stepping trait for basic language ranges.
pub trait BasicLanguageRangeExt: HasRawBasicLanguageRange {
    /// Zero-cost projection to a well-formed raw basic language range view.
    #[must_use]
    #[inline]
    fn as_raw_basic_language_range(&self) -> &RawBasicLanguageRangeStr {
        // SAFETY: `HasRawBasicLanguageRange` statically proves the underlying `str` satisfies `IsRawBasicLanguageRange`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical lowercase basic language range view.
    #[must_use]
    #[inline]
    fn as_canonical_basic_language_range(&self) -> &BasicLanguageRangeStr
    where
        Self: HasCanonicalBasicLanguageRange,
    {
        // SAFETY: `HasCanonicalBasicLanguageRange` statically proves the underlying `str` satisfies `IsCanonicalBasicLanguageRange`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Checks whether this range matches the given language tag under RFC 4647 §3.3.1 Basic Filtering.
    #[must_use]
    #[inline]
    fn matches_basic<T: ?Sized + HasRawLanguageTag>(&self, tag: &T) -> bool {
        basic_range_matches(self, tag)
    }

    /// Returns a step-by-step truncation iterator for this canonical basic range per RFC 4647 §3.4 Lookup.
    #[must_use]
    #[inline]
    fn lookup_steps(&self) -> BasicLookupStepsIter<'_>
    where
        Self: HasCanonicalBasicLanguageRange,
    {
        basic_lookup_steps(self)
    }
}

impl<T: ?Sized + HasRawBasicLanguageRange> BasicLanguageRangeExt for T {}

// ============================================================================
// 3. Zero-allocation deduplicating lazy filters for priority lists (Basic & Extended)
// ============================================================================

/// Zero-allocation deduplicating iterator for RFC 4647 §3.3.1 Basic Filtering.
///
/// Yields matching tags ordered by descending range priority and original tag order within each priority level,
/// deduplicating by input slice index so each slot in `tags` is yielded at most once.
#[derive(Debug)]
pub struct BasicFilterIter<'r, 't, R, T> {
    priority_list: &'r [R],
    tags: &'t [T],
    range_idx: usize,
    tag_idx: usize,
}

impl<R, T> Clone for BasicFilterIter<'_, '_, R, T> {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            priority_list: self.priority_list,
            tags: self.tags,
            range_idx: self.range_idx,
            tag_idx: self.tag_idx,
        }
    }
}

impl<'t, R, T> Iterator for BasicFilterIter<'_, 't, R, T>
where
    R: HasRawBasicLanguageRange,
    T: HasRawLanguageTag,
{
    type Item = &'t T;

    fn next(&mut self) -> Option<Self::Item> {
        while self.range_idx < self.priority_list.len() {
            let range = &self.priority_list[self.range_idx];
            while self.tag_idx < self.tags.len() {
                let idx = self.tag_idx;
                self.tag_idx = self.tag_idx.saturating_add(1);
                let tag = &self.tags[idx];
                if !basic_range_matches(range, tag) {
                    continue;
                }
                // Stateless deduplication: yield only if no higher-priority range matched this tag.
                let matched_earlier = self.priority_list[..self.range_idx]
                    .iter()
                    .any(|prev| basic_range_matches(prev, tag));
                if !matched_earlier {
                    return Some(tag);
                }
            }
            // Once the wildcard `"*"` range has finished, every tag has been yielded; stop scanning remaining ranges.
            if range.view().as_base() == "*" {
                self.range_idx = self.priority_list.len();
                self.tag_idx = 0;
                break;
            }
            self.range_idx = self.range_idx.saturating_add(1);
            self.tag_idx = 0;
        }
        None
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.range_idx >= self.priority_list.len() || self.tags.is_empty() {
            (0, Some(0))
        } else {
            (0, Some(self.tags.len()))
        }
    }
}

impl<R, T> FusedIterator for BasicFilterIter<'_, '_, R, T>
where
    R: HasRawBasicLanguageRange,
    T: HasRawLanguageTag,
{
}

/// Returns a zero-allocation iterator of matching tags ordered by priority list and deduplicated by slice index per RFC 4647 §3.3.1 Basic Filtering.
#[must_use]
#[inline]
pub fn basic_filter<'r, 't, R, T>(
    priority_list: &'r [R],
    tags: &'t [T],
) -> BasicFilterIter<'r, 't, R, T>
where
    R: HasRawBasicLanguageRange,
    T: HasRawLanguageTag,
{
    BasicFilterIter {
        priority_list,
        tags,
        range_idx: 0,
        tag_idx: 0,
    }
}

/// Collects matching tag references ordered by priority list and deduplicated by slice index per RFC 4647 §3.3.1 Basic Filtering.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn basic_filter_vec<'t, R, T>(priority_list: &[R], tags: &'t [T]) -> Vec<&'t T>
where
    R: HasRawBasicLanguageRange,
    T: HasRawLanguageTag,
{
    basic_filter(priority_list, tags).collect()
}

/// Zero-allocation deduplicating iterator for RFC 4647 §3.3.2 Extended Filtering.
///
/// Yields matching tags ordered by descending range priority and original tag order within each priority level,
/// deduplicating by input slice index so each slot in `tags` is yielded at most once.
#[derive(Debug)]
pub struct ExtendedFilterIter<'r, 't, R, T> {
    priority_list: &'r [R],
    tags: &'t [T],
    range_idx: usize,
    tag_idx: usize,
}

impl<R, T> Clone for ExtendedFilterIter<'_, '_, R, T> {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            priority_list: self.priority_list,
            tags: self.tags,
            range_idx: self.range_idx,
            tag_idx: self.tag_idx,
        }
    }
}

impl<'t, R, T> Iterator for ExtendedFilterIter<'_, 't, R, T>
where
    R: HasRawExtendedLanguageRange,
    T: HasRawLanguageTag,
{
    type Item = &'t T;

    fn next(&mut self) -> Option<Self::Item> {
        while self.range_idx < self.priority_list.len() {
            let range = &self.priority_list[self.range_idx];
            while self.tag_idx < self.tags.len() {
                let idx = self.tag_idx;
                self.tag_idx = self.tag_idx.saturating_add(1);
                let tag = &self.tags[idx];
                if !extended_range_matches(range, tag) {
                    continue;
                }
                let matched_earlier = self.priority_list[..self.range_idx]
                    .iter()
                    .any(|prev| extended_range_matches(prev, tag));
                if !matched_earlier {
                    return Some(tag);
                }
            }
            // If the current range consists solely of `"*"` segments (e.g. `"*"` or `"*-*"`), all tags have matched; stop early.
            if is_all_wildcard_extended(range.view().as_base()) {
                self.range_idx = self.priority_list.len();
                self.tag_idx = 0;
                break;
            }
            self.range_idx = self.range_idx.saturating_add(1);
            self.tag_idx = 0;
        }
        None
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.range_idx >= self.priority_list.len() || self.tags.is_empty() {
            (0, Some(0))
        } else {
            (0, Some(self.tags.len()))
        }
    }
}

impl<R, T> FusedIterator for ExtendedFilterIter<'_, '_, R, T>
where
    R: HasRawExtendedLanguageRange,
    T: HasRawLanguageTag,
{
}

/// Returns a zero-allocation iterator of matching tags ordered by priority list and deduplicated by slice index per RFC 4647 §3.3.2 Extended Filtering.
#[must_use]
#[inline]
pub fn extended_filter<'r, 't, R, T>(
    priority_list: &'r [R],
    tags: &'t [T],
) -> ExtendedFilterIter<'r, 't, R, T>
where
    R: HasRawExtendedLanguageRange,
    T: HasRawLanguageTag,
{
    ExtendedFilterIter {
        priority_list,
        tags,
        range_idx: 0,
        tag_idx: 0,
    }
}

/// Collects matching tag references ordered by priority list and deduplicated by slice index per RFC 4647 §3.3.2 Extended Filtering.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn extended_filter_vec<'t, R, T>(priority_list: &[R], tags: &'t [T]) -> Vec<&'t T>
where
    R: HasRawExtendedLanguageRange,
    T: HasRawLanguageTag,
{
    extended_filter(priority_list, tags).collect()
}
