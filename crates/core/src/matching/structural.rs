//! Knowledge-free structural matcher [`StructuralMatcher`] and strongly typed tiered score [`StructuralScore`].

#![forbid(unsafe_code)]

use core::cmp::Ordering;

use fy_refine::pure::ty::HasBase;

use crate::parse::DiagnosticOrigin;
use crate::parse::scanner::scan_language_tag;
use crate::subtag::{CoreTag, RefinedStrExt, VariantListStr};
use crate::tag::{HasCanonicalLanguageTag, LanguageTagExt, UnicodeExtensionExt};

use super::matcher::LanguageMatcher;

/// Structural match level for an optional subtag slot (script or region), ordered strictly from worst to best.
///
/// Both-unspecified and both-equal share the top tier [`Match`](Self::Match) so that under
/// [`PreferenceStrategy::BestOverallScore`](super::PreferenceStrategy::BestOverallScore), a lower-priority
/// preference with a mismatched field can never outrank a concise exact top preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubtagMatchLevel {
    /// Both sides specify this subtag explicitly with different values (e.g., `Hans` vs `Hant`, or `US` vs `GB`).
    Mismatch = 0,
    /// One side specifies this subtag while the other omits it (the knowledge-free layer cannot infer omitted defaults).
    OneSideUnspecified = 1,
    /// Both sides agree at this position (either explicitly equal or both unspecified).
    Match = 2,
}

/// Structural match score for canonical variant lists (computed in `O(k1 + k2)` with zero allocation via two-pointer merge over sorted [`VariantListStr`]).
///
/// All identical variant sets share the unique top score [`Exact`](Self::Exact), preventing a lower-priority
/// exact match with variants from inflating its score above a variant-free top preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariantMatchScore {
    /// The two variant sets differ: prefers more shared variants, then fewer unmatched variants.
    Partial {
        /// Number of variants shared by both sides.
        shared_count: usize,
        /// Total number of variants present on only one side (fewer is better).
        unmatched_count: usize,
    },
    /// Both sides have the exact same variant set (including both having none).
    Exact,
}

impl VariantMatchScore {
    /// Returns `true` if both sides have identical variant sets.
    #[must_use]
    #[inline]
    pub const fn is_exact(&self) -> bool {
        matches!(self, Self::Exact)
    }

    /// Compares two optional canonical variant lists in `O(k1 + k2)` with zero heap allocation (shared by `core` and `valid`).
    #[must_use]
    #[inline]
    pub fn compare(left: Option<&VariantListStr>, right: Option<&VariantListStr>) -> Self {
        compare_variant_slices(
            left.map(RefinedStrExt::as_str),
            right.map(RefinedStrExt::as_str),
        )
    }
}

impl PartialOrd for VariantMatchScore {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for VariantMatchScore {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        match (*self, *other) {
            (Self::Exact, Self::Exact) => Ordering::Equal,
            (Self::Exact, Self::Partial { .. }) => Ordering::Greater,
            (Self::Partial { .. }, Self::Exact) => Ordering::Less,
            (
                Self::Partial {
                    shared_count: ls,
                    unmatched_count: lu,
                },
                Self::Partial {
                    shared_count: rs,
                    unmatched_count: ru,
                },
            ) => ls.cmp(&rs).then_with(|| ru.cmp(&lu)),
        }
    }
}

/// Structural match score for standard and private-use extensions (zero heap allocation).
///
/// All identical extension sets (including both having none, or when ignoring extensions) share the unique top score [`Exact`](Self::Exact).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExtensionMatchScore {
    /// Standard or private-use extensions differ: ordered by shared `-u-` keywords, then shared standard extension blocks, then matching private-use extension, then fewer unmatched extension blocks.
    Partial {
        /// Number of `-u-` extension keywords whose key and value both match identically.
        shared_unicode_keywords: usize,
        /// Number of standard extension blocks that match identically.
        shared_extension_blocks: usize,
        /// Whether both sides carry identical private-use extensions.
        shared_private_extension: bool,
        /// Total number of unmatched extension blocks (standard and private-use combined; fewer is better).
        unmatched_extension_blocks: usize,
    },
    /// Standard and private-use extensions match identically (including both having none, or neutral top score when ignoring extensions).
    Exact,
}

impl ExtensionMatchScore {
    /// Returns `true` if both sides have identical extensions.
    #[must_use]
    #[inline]
    pub const fn is_exact(&self) -> bool {
        matches!(self, Self::Exact)
    }

    /// Compares standard and private-use extensions of two canonical language tags with zero heap allocation (shared by `core` and `valid`).
    #[must_use]
    pub fn compare<R, A>(requested: &R, available: &A) -> Self
    where
        R: ?Sized + HasCanonicalLanguageTag,
        A: ?Sized + HasCanonicalLanguageTag,
    {
        let req_exts = requested.extension_list().map(RefinedStrExt::as_str);
        let avail_exts = available.extension_list().map(RefinedStrExt::as_str);
        let req_priv = requested.private_extension().map(RefinedStrExt::as_str);
        let avail_priv = available.private_extension().map(RefinedStrExt::as_str);
        if req_exts == avail_exts && req_priv == avail_priv {
            return Self::Exact;
        }

        // 1. Two-pointer `O(k1 + k2)` intersection of `-u-` keywords (matching both key and value).
        let mut shared_unicode_keywords: usize = 0;
        if let (Some(ru), Some(au)) = (requested.unicode_extension(), available.unicode_extension())
        {
            let mut ri = ru.unicode_keywords();
            let mut ai = au.unicode_keywords();
            let mut cur_r = ri.next();
            let mut cur_a = ai.next();
            while let (Some((rk, rv)), Some((ak, av))) = (cur_r, cur_a) {
                match rk.as_str().cmp(ak.as_str()) {
                    Ordering::Equal => {
                        if rv == av {
                            shared_unicode_keywords = shared_unicode_keywords.saturating_add(1);
                        }
                        cur_r = ri.next();
                        cur_a = ai.next();
                    }
                    Ordering::Less => cur_r = ri.next(),
                    Ordering::Greater => cur_a = ai.next(),
                }
            }
        }

        // 2. Two-pointer merge over standard extension blocks sorted by singleton to count identical and unmatched blocks.
        let mut shared_blocks: usize = 0;
        let mut unmatched_blocks: usize = 0;
        let mut ri = requested.extensions();
        let mut ai = available.extensions();
        let mut cur_r = ri.next();
        let mut cur_a = ai.next();
        while let (Some(rb), Some(ab)) = (cur_r, cur_a) {
            let rs = rb.as_bytes()[0];
            let as_ = ab.as_bytes()[0];
            match rs.cmp(&as_) {
                Ordering::Equal => {
                    if rb.as_str() == ab.as_str() {
                        shared_blocks = shared_blocks.saturating_add(1);
                    } else {
                        unmatched_blocks = unmatched_blocks.saturating_add(2);
                    }
                    cur_r = ri.next();
                    cur_a = ai.next();
                }
                Ordering::Less => {
                    unmatched_blocks = unmatched_blocks.saturating_add(1);
                    cur_r = ri.next();
                }
                Ordering::Greater => {
                    unmatched_blocks = unmatched_blocks.saturating_add(1);
                    cur_a = ai.next();
                }
            }
        }
        if cur_r.is_some() {
            unmatched_blocks = unmatched_blocks
                .saturating_add(1)
                .saturating_add(ri.count());
        }
        if cur_a.is_some() {
            unmatched_blocks = unmatched_blocks
                .saturating_add(1)
                .saturating_add(ai.count());
        }

        // 3. Identical private-use extensions earn a bonus; differences add to unmatched extension blocks.
        let shared_private_extension = match (req_priv, avail_priv) {
            (Some(rp), Some(ap)) if rp == ap => true,
            (Some(_), Some(_)) => {
                unmatched_blocks = unmatched_blocks.saturating_add(2);
                false
            }
            (Some(_), None) | (None, Some(_)) => {
                unmatched_blocks = unmatched_blocks.saturating_add(1);
                false
            }
            (None, None) => false,
        };

        Self::Partial {
            shared_unicode_keywords,
            shared_extension_blocks: shared_blocks,
            shared_private_extension,
            unmatched_extension_blocks: unmatched_blocks,
        }
    }
}

impl PartialOrd for ExtensionMatchScore {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ExtensionMatchScore {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        match (*self, *other) {
            (Self::Exact, Self::Exact) => Ordering::Equal,
            (Self::Exact, Self::Partial { .. }) => Ordering::Greater,
            (Self::Partial { .. }, Self::Exact) => Ordering::Less,
            (
                Self::Partial {
                    shared_unicode_keywords: lu,
                    shared_extension_blocks: lb,
                    shared_private_extension: lp,
                    unmatched_extension_blocks: l_unmatched,
                },
                Self::Partial {
                    shared_unicode_keywords: ru,
                    shared_extension_blocks: rb,
                    shared_private_extension: rp,
                    unmatched_extension_blocks: r_unmatched,
                },
            ) => lu
                .cmp(&ru)
                .then_with(|| lb.cmp(&rb))
                .then_with(|| lp.cmp(&rp))
                .then_with(|| r_unmatched.cmp(&l_unmatched)),
        }
    }
}

/// Knowledge-free structural match score compared strictly in `script -> region -> variants -> extensions` priority order (never inverted across tiers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StructuralScore {
    /// Match level for the script subtag (highest priority).
    pub script: SubtagMatchLevel,
    /// Match level for the region subtag.
    pub region: SubtagMatchLevel,
    /// Match score for the variant subtag set.
    pub variants: VariantMatchScore,
    /// Match score for standard and private-use extensions.
    pub extensions: ExtensionMatchScore,
}

/// Knowledge-free structural matcher (`no_std`, zero heap allocation, no CLDR or IANA data).
///
/// Default policy:
/// - Primary language subtags must match strictly.
/// - Explicit script mismatches (e.g., `zh-Hans` vs `zh-Hant`, `sr-Latn` vs `sr-Cyrl`) are rejected by default (returns `None`).
/// - Region mismatches (e.g., `en-GB` vs `en-US`) are allowed as degraded [`SubtagMatchLevel::Mismatch`] matches by default.
/// - Variants and extensions act as secondary scoring tiers in structural priority order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructuralMatcher {
    allow_script_mismatch: bool,
    allow_region_mismatch: bool,
    ignore_extensions: bool,
}

impl StructuralMatcher {
    /// Constructs the default knowledge-free structural matcher (rejects explicit script mismatches, allows region fallback, scores extensions).
    #[must_use]
    #[inline]
    pub const fn new() -> Self {
        Self {
            allow_script_mismatch: false,
            allow_region_mismatch: true,
            ignore_extensions: false,
        }
    }

    /// Configures whether tags with explicit script mismatches may still match at a degraded score (default `false`).
    #[must_use]
    #[inline]
    pub const fn with_allow_script_mismatch(mut self, allow: bool) -> Self {
        self.allow_script_mismatch = allow;
        self
    }

    /// Configures whether tags with explicit region mismatches may still match at a degraded score (default `true`).
    #[must_use]
    #[inline]
    pub const fn with_allow_region_mismatch(mut self, allow: bool) -> Self {
        self.allow_region_mismatch = allow;
        self
    }

    /// Configures whether standard and private-use extension differences are ignored during scoring (default `false`).
    #[must_use]
    #[inline]
    pub const fn with_ignore_extensions(mut self, ignore: bool) -> Self {
        self.ignore_extensions = ignore;
        self
    }

    /// Returns whether explicit script mismatches are allowed to match.
    #[must_use]
    #[inline]
    pub const fn allows_script_mismatch(&self) -> bool {
        self.allow_script_mismatch
    }

    /// Returns whether explicit region mismatches are allowed to match.
    #[must_use]
    #[inline]
    pub const fn allows_region_mismatch(&self) -> bool {
        self.allow_region_mismatch
    }

    /// Returns whether extension differences are ignored.
    #[must_use]
    #[inline]
    pub const fn ignores_extensions(&self) -> bool {
        self.ignore_extensions
    }
}

impl Default for StructuralMatcher {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn match_opt_subtag(left: Option<&str>, right: Option<&str>) -> SubtagMatchLevel {
    match (left, right) {
        (Some(a), Some(b)) if a == b => SubtagMatchLevel::Match,
        (None, None) => SubtagMatchLevel::Match,
        (Some(_), Some(_)) => SubtagMatchLevel::Mismatch,
        (Some(_), None) | (None, Some(_)) => SubtagMatchLevel::OneSideUnspecified,
    }
}

fn compare_variant_slices(left: Option<&str>, right: Option<&str>) -> VariantMatchScore {
    match (left, right) {
        (None, None) => VariantMatchScore::Exact,
        (Some(l), None) => VariantMatchScore::Partial {
            shared_count: 0,
            unmatched_count: l.split('-').count(),
        },
        (None, Some(r)) => VariantMatchScore::Partial {
            shared_count: 0,
            unmatched_count: r.split('-').count(),
        },
        (Some(l), Some(r)) => {
            if l == r {
                return VariantMatchScore::Exact;
            }
            // Both lists are strictly sorted in ascending ASCII order; use an `O(k1 + k2)` two-pointer merge to compute intersection and symmetric difference.
            let mut li = l.split('-');
            let mut ri = r.split('-');
            let mut cur_l = li.next();
            let mut cur_r = ri.next();
            let mut shared: usize = 0;
            let mut unmatched: usize = 0;

            while let (Some(lv), Some(rv)) = (cur_l, cur_r) {
                match lv.cmp(rv) {
                    Ordering::Equal => {
                        shared = shared.saturating_add(1);
                        cur_l = li.next();
                        cur_r = ri.next();
                    }
                    Ordering::Less => {
                        unmatched = unmatched.saturating_add(1);
                        cur_l = li.next();
                    }
                    Ordering::Greater => {
                        unmatched = unmatched.saturating_add(1);
                        cur_r = ri.next();
                    }
                }
            }
            if cur_l.is_some() {
                unmatched = unmatched.saturating_add(1).saturating_add(li.count());
            }
            if cur_r.is_some() {
                unmatched = unmatched.saturating_add(1).saturating_add(ri.count());
            }
            VariantMatchScore::Partial {
                shared_count: shared,
                unmatched_count: unmatched,
            }
        }
    }
}

impl<R, A> LanguageMatcher<R, A> for StructuralMatcher
where
    R: ?Sized + HasCanonicalLanguageTag,
    A: ?Sized + HasCanonicalLanguageTag,
{
    type Score = StructuralScore;

    fn score(&self, requested: &R, available: &A) -> Option<Self::Score> {
        let ls = requested.view().as_base();
        let rs = available.view().as_base();
        let Ok(lp) = scan_language_tag(ls.as_bytes(), DiagnosticOrigin::Input, false) else {
            unreachable!("HasCanonicalLanguageTag guarantees valid tag");
        };
        let Ok(rp) = scan_language_tag(rs.as_bytes(), DiagnosticOrigin::Input, false) else {
            unreachable!("HasCanonicalLanguageTag guarantees valid tag");
        };

        if lp.language_id.language.slice_str(ls) != rp.language_id.language.slice_str(rs) {
            return None;
        }
        let script = match_opt_subtag(
            lp.language_id.script.map(|sp| sp.slice_str(ls)),
            rp.language_id.script.map(|sp| sp.slice_str(rs)),
        );
        if script == SubtagMatchLevel::Mismatch && !self.allow_script_mismatch {
            return None;
        }
        let region = match_opt_subtag(
            lp.language_id.region.map(|sp| sp.slice_str(ls)),
            rp.language_id.region.map(|sp| sp.slice_str(rs)),
        );
        if region == SubtagMatchLevel::Mismatch && !self.allow_region_mismatch {
            return None;
        }
        let variants = compare_variant_slices(
            lp.language_id.variants.map(|sp| sp.slice_str(ls)),
            rp.language_id.variants.map(|sp| sp.slice_str(rs)),
        );
        let extensions = if self.ignore_extensions
            || (lp.extensions.map(|sp| sp.slice_str(ls))
                == rp.extensions.map(|sp| sp.slice_str(rs))
                && lp.private_ext.map(|sp| sp.slice_str(ls))
                    == rp.private_ext.map(|sp| sp.slice_str(rs)))
        {
            ExtensionMatchScore::Exact
        } else {
            ExtensionMatchScore::compare(requested, available)
        };
        Some(StructuralScore {
            script,
            region,
            variants,
            extensions,
        })
    }
}

impl LanguageMatcher<CoreTag, CoreTag> for StructuralMatcher {
    type Score = StructuralScore;

    fn score(&self, requested: &CoreTag, available: &CoreTag) -> Option<Self::Score> {
        if requested.language().as_str() != available.language().as_str() {
            return None;
        }
        let script = match_opt_subtag(
            requested.script().as_ref().map(RefinedStrExt::as_str),
            available.script().as_ref().map(RefinedStrExt::as_str),
        );
        if script == SubtagMatchLevel::Mismatch && !self.allow_script_mismatch {
            return None;
        }
        let region = match_opt_subtag(
            requested.region().as_ref().map(RefinedStrExt::as_str),
            available.region().as_ref().map(RefinedStrExt::as_str),
        );
        if region == SubtagMatchLevel::Mismatch && !self.allow_region_mismatch {
            return None;
        }
        Some(StructuralScore {
            script,
            region,
            variants: VariantMatchScore::Exact,
            extensions: ExtensionMatchScore::Exact,
        })
    }
}
