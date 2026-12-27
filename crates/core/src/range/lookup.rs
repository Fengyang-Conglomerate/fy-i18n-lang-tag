//! RFC 4647 §3.4 Lookup step-by-step right-truncation iterator and lookup algorithms (pure `no_std`, zero-copy, zero-allocation).

use core::iter::FusedIterator;

use fy_refine::pure::ty::HasBase;
use fy_refine::subset::Subset;

use crate::tag::HasRawLanguageTag;

use super::markers::{HasCanonicalBasicLanguageRange, HasRawBasicLanguageRange};
use super::types::BasicLanguageRangeStr;

/// Truncates one trailing subtag per RFC 4647 §3.4. If the new trailing subtag is a 1-character singleton,
/// it is stripped as well; if stripping leaves only a leading 1-character singleton (e.g. `"x-private1"` -> `"x"`
/// or `"i-klingon"` -> `"i"`), returns `None` to terminate without ever producing a dangling singleton.
#[inline]
fn truncate_rfc4647_step(s: &str) -> Option<&str> {
    let hyphen = s.rfind('-')?;
    let mut cur = &s[..hyphen];
    while let Some(prev_hyphen) = cur.rfind('-') {
        if cur.len().saturating_sub(prev_hyphen.saturating_add(1)) == 1 {
            cur = &cur[..prev_hyphen];
        } else {
            break;
        }
    }
    if cur.len() == 1 {
        return None;
    }
    Some(cur)
}

/// Step-by-step truncation iterator for RFC 4647 §3.4 Lookup (yields each `&'a BasicLanguageRangeStr` with zero copies).
///
/// For example, `"zh-hant-cn-x-private1-private2"` yields:
/// 1. `"zh-hant-cn-x-private1-private2"`
/// 2. `"zh-hant-cn-x-private1"`
/// 3. `"zh-hant-cn"` (`-x` is stripped alongside the subtag that preceded it)
/// 4. `"zh-hant"`
/// 5. `"zh"`
///
/// Meanwhile, `"x-private1-private2"` yields `["x-private1-private2", "x-private1"]` (never yielding a bare `"x"`).
/// The wildcard range `"*"` is skipped in Lookup per §3.4 and therefore yields an empty sequence.
#[derive(Debug, Clone)]
pub struct BasicLookupStepsIter<'a> {
    current: Option<&'a str>,
}

impl<'a> BasicLookupStepsIter<'a> {
    pub(super) fn new(s: &'a str) -> Self {
        Self {
            current: if s == "*" { None } else { Some(s) },
        }
    }
}

impl<'a> Iterator for BasicLookupStepsIter<'a> {
    type Item = &'a BasicLanguageRangeStr;

    fn next(&mut self) -> Option<Self::Item> {
        let cur = self.current?;
        self.current = truncate_rfc4647_step(cur);
        // SAFETY: `cur` is a non-empty prefix of a canonical `BasicLanguageRangeStr` split on a hyphen boundary
        // (preserving the lowercase `1*8ALPHA` primary subtag), so it still satisfies `IsCanonicalBasicLanguageRange`.
        Some(unsafe { Subset::from_ref_unchecked(cur) })
    }
}

impl FusedIterator for BasicLookupStepsIter<'_> {}

/// Returns the complete step-by-step truncation iterator for a canonical basic language range per RFC 4647 §3.4 Lookup (zero allocation).
#[must_use]
#[inline]
pub fn basic_lookup_steps<R: ?Sized + HasCanonicalBasicLanguageRange>(
    range: &R,
) -> BasicLookupStepsIter<'_> {
    BasicLookupStepsIter::new(range.view().as_base())
}

/// RFC 4647 §3.4 Lookup: walks each basic range in the priority list, testing exact ASCII case-insensitive matches while right-truncating subtags.
///
/// - Wildcard ranges `"*"` are skipped per §3.4.
/// - Returns the first matching available tag reference, or `None` if no range matches (letting the caller choose a default per §3.4.1).
#[must_use]
pub fn basic_lookup<'a, R, T>(priority_list: &[R], available: &'a [T]) -> Option<&'a T>
where
    R: HasRawBasicLanguageRange,
    T: HasRawLanguageTag,
{
    for range in priority_list {
        let s = range.view().as_base();
        if s == "*" {
            continue;
        }
        let mut cur = Some(s);
        while let Some(step) = cur {
            if let Some(found) = available
                .iter()
                .find(|tag| tag.view().as_base().eq_ignore_ascii_case(step))
            {
                return Some(found);
            }
            cur = truncate_rfc4647_step(step);
        }
    }
    None
}

/// Convenience wrapper for RFC 4647 §3.4.1 Lookup with an explicit default fallback.
#[must_use]
#[inline]
pub fn basic_lookup_with_default<'a, R, T>(
    priority_list: &[R],
    available: &'a [T],
    default: &'a T,
) -> &'a T
where
    R: HasRawBasicLanguageRange,
    T: HasRawLanguageTag,
{
    basic_lookup(priority_list, available).unwrap_or(default)
}
