//! Advisory variant `Prefix` diagnostics based on the IANA Language Subtag Registry (zero allocation, non-blocking).
//!
//! Under modern UTS #35, variants are sorted alphabetically in canonical form and `Prefix` is an advisory hint
//! that does not block [`ValidLanguageTag`](super::ValidLanguageTag) proofs; this module provides an optional check for linters and validators.

#![forbid(unsafe_code)]

use core::cmp::Ordering;
use core::iter::FusedIterator;

use fy_i18n_lang_tag_core::tag::HasCanonicalLanguageHeader;
use fy_i18n_lang_tag_core::{LanguageHeaderExt, RefinedStrExt};

use crate::generated::validity::VARIANT_PREFIXES;

use super::status::cmp_bytes;

/// Advisory diagnostic entry reporting a variant missing its IANA recommended `Prefix`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VariantPrefixIssue<'a> {
    /// Canonical lowercase variant subtag that triggered the advisory.
    pub variant: &'a str,
    /// All recommended prefixes registered in IANA for this variant (satisfying any one suffices).
    pub recommended_prefixes: &'static [&'static str],
}

#[inline]
fn lookup_variant_prefixes(variant: &str) -> Option<&'static [&'static str]> {
    let target = variant.as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = VARIANT_PREFIXES.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(VARIANT_PREFIXES[mid].0.as_bytes(), target) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(VARIANT_PREFIXES[mid].1),
        }
    }
    None
}

/// Checks whether a canonical language header satisfies an IANA `Prefix` (e.g. `"sl-rozaj-biske"` or `"ja-Latn"`):
/// requires matching primary language, matching script/region when present in the prefix, and all preceding prefix variants in the tag's variant set.
fn prefix_satisfied(
    lang: &str,
    script: Option<&str>,
    region: Option<&str>,
    variants_str: &str,
    current_variant: &str,
    prefix: &str,
) -> bool {
    let mut parts = prefix.split('-');
    let Some(p_lang) = parts.next() else {
        return false;
    };
    if p_lang != lang {
        return false;
    }

    let mut phase: u8 = 0;
    for seg in parts {
        if phase == 0 && seg.len() == 4 && seg.as_bytes()[0].is_ascii_alphabetic() {
            if script != Some(seg) {
                return false;
            }
            phase = 1;
        } else if phase <= 1
            && ((seg.len() == 2 && seg.as_bytes()[0].is_ascii_alphabetic())
                || (seg.len() == 3 && seg.as_bytes()[0].is_ascii_digit()))
        {
            if region != Some(seg) {
                return false;
            }
            phase = 2;
        } else {
            // Prerequisite variant must exist in the tag's variant list (and cannot match `current_variant` itself).
            if seg == current_variant || !variants_str.split('-').any(|v| v == seg) {
                return false;
            }
            phase = 2;
        }
    }
    true
}

/// Zero-allocation iterator over advisory variant `Prefix` diagnostics.
#[derive(Debug, Clone)]
pub struct VariantPrefixIssuesIter<'a> {
    lang: &'a str,
    script: Option<&'a str>,
    region: Option<&'a str>,
    all_variants: &'a str,
    remaining: core::str::Split<'a, char>,
    done: bool,
}

impl<'a> Iterator for VariantPrefixIssuesIter<'a> {
    type Item = VariantPrefixIssue<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        for var in self.remaining.by_ref() {
            let Some(prefixes) = lookup_variant_prefixes(var) else {
                continue;
            };
            let ok = prefixes.iter().any(|&p| {
                prefix_satisfied(
                    self.lang,
                    self.script,
                    self.region,
                    self.all_variants,
                    var,
                    p,
                )
            });
            if !ok {
                return Some(VariantPrefixIssue {
                    variant: var,
                    recommended_prefixes: prefixes,
                });
            }
        }
        self.done = true;
        None
    }
}

impl FusedIterator for VariantPrefixIssuesIter<'_> {}

/// Inspects advisory variant prefixes on a canonical tag against IANA Language Subtag Registry `Prefix` records (zero allocation, non-blocking).
#[must_use]
pub fn inspect_variant_prefixes<T: ?Sized + HasCanonicalLanguageHeader>(
    tag: &T,
) -> VariantPrefixIssuesIter<'_> {
    let lang = tag.language().as_str();
    let script = tag.script().map(RefinedStrExt::as_str);
    let region = tag.region().map(RefinedStrExt::as_str);
    match tag.variant_list() {
        Some(vars) => {
            let s = vars.as_str();
            VariantPrefixIssuesIter {
                lang,
                script,
                region,
                all_variants: s,
                remaining: s.split('-'),
                done: false,
            }
        }
        None => VariantPrefixIssuesIter {
            lang,
            script,
            region,
            all_variants: "",
            remaining: "".split('-'),
            done: true,
        },
    }
}
