//! Knowledge-free structural fallback chain iterators [`StructuralFallbackIter`] and [`StructuralCoreFallbackIter`] (pure `no_std`, zero-copy, zero heap allocation).

use core::iter::FusedIterator;

use fy_refine::pure::ty::HasBase;
use fy_refine::subset::Subset;

use crate::parse::DiagnosticOrigin;
use crate::parse::scanner::{scan_language_tag, slice_str};
use crate::subtag::{CoreTag, RefinedStrExt};
use crate::tag::{HasCanonicalLanguageTag, LanguageTagStr, const_parse_language_tag};

const UND_TAG_STR: &LanguageTagStr = match const_parse_language_tag("und") {
    Ok(v) => v,
    Err(_) => panic!("und is a canonical language tag"),
};

/// Knowledge-free structural fallback chain iterator that strips canonical [`LanguageTagStr`] prefixes from finest to coarsest with zero copying.
///
/// Fallback order is fixed:
/// 1. Full tag (including private-use and standard extensions).
/// 2. If a private-use extension (`-x-...`) is present: strip the entire private-use extension.
/// 3. If a standard extension list is present: strip all standard extensions back to `LanguageId`.
/// 4. If variants are present: strip variant subtags one by one from right to left.
/// 5. If a region subtag is present: strip the region.
/// 6. If a script subtag is present: strip the script, leaving only the primary language.
/// 7. If [`with_und_fallback(true)`](Self::with_und_fallback) is enabled and the primary language is not `und`: yield `"und"` last.
#[derive(Debug, Clone)]
pub struct StructuralFallbackIter<'a> {
    src: &'a str,
    lang_end: usize,
    lang_id_end: usize,
    /// Start byte offsets below use `0` to indicate absence (the primary language is at least 2 bytes, so any subsequent subtag starts at `>= 3`).
    script_start: usize,
    region_start: usize,
    variants_start: usize,
    extensions_start: usize,
    private_start: usize,
    /// End byte offset of the next prefix to yield (`None` once structural prefixes are exhausted).
    current_end: Option<usize>,
    /// Whether to yield `"und"` after structural prefixes are exhausted (only takes effect if the original primary language is not `"und"`).
    emit_und: bool,
}

impl<'a> StructuralFallbackIter<'a> {
    fn new(src: &'a str) -> Self {
        let Ok(parsed) = scan_language_tag(src.as_bytes(), DiagnosticOrigin::Input, false) else {
            unreachable!("HasCanonicalLanguageTag guarantees valid tag");
        };
        Self {
            src,
            lang_end: parsed.language_id.language.end,
            lang_id_end: parsed.language_id.span.end,
            script_start: parsed.language_id.script.map_or(0, |sp| sp.start),
            region_start: parsed.language_id.region.map_or(0, |sp| sp.start),
            variants_start: parsed.language_id.variants.map_or(0, |sp| sp.start),
            extensions_start: parsed.extensions.map_or(0, |sp| sp.start),
            private_start: parsed.private_ext.map_or(0, |sp| sp.start),
            current_end: Some(src.len()),
            emit_und: false,
        }
    }

    /// Configures whether to append the root fallback `"und"` after the primary language prefix (default `false`; never duplicated when the primary language is already `"und"`).
    #[must_use]
    #[inline]
    pub const fn with_und_fallback(mut self, include_und: bool) -> Self {
        self.emit_und = include_und;
        self
    }

    /// Computes the end byte offset of the next coarser structural prefix from `cur_end`.
    fn next_shorter_end(&self, cur_end: usize) -> Option<usize> {
        if cur_end <= self.lang_end {
            return None;
        }

        // 1. Private-use extension is present: strip the entire `-x-...` segment.
        if self.private_start != 0 && cur_end > self.private_start {
            return Some(self.private_start.saturating_sub(1));
        }

        // 2. Standard extension list is present: strip standard extensions back to the end of `LanguageId`.
        if self.extensions_start != 0 && cur_end > self.extensions_start {
            return Some(self.lang_id_end);
        }

        // 3. Inside the variant list: strip trailing variants one by one from right to left.
        if self.variants_start != 0 && cur_end > self.variants_start {
            let prefix = &self.src.as_bytes()[..cur_end];
            if let Some(hyphen_pos) = rfind_hyphen(prefix) {
                return Some(hyphen_pos);
            }
        }

        // 4. At the region subtag: fall back to script or primary language.
        if self.region_start != 0 && cur_end > self.region_start {
            return Some(self.region_start.saturating_sub(1));
        }

        // 5. At the script subtag: fall back to the primary language.
        if self.script_start != 0 && cur_end > self.script_start {
            return Some(self.script_start.saturating_sub(1));
        }

        None
    }
}

#[inline]
fn rfind_hyphen(bytes: &[u8]) -> Option<usize> {
    let mut i = bytes.len();
    while i > 0 {
        i = i.saturating_sub(1);
        if bytes[i] == b'-' {
            return Some(i);
        }
    }
    None
}

impl<'a> Iterator for StructuralFallbackIter<'a> {
    type Item = &'a LanguageTagStr;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(end) = self.current_end {
            let slice = slice_str(self.src, 0, end);
            self.current_end = self.next_shorter_end(end);
            // SAFETY: Each truncation lands strictly on a structural boundary of a canonical `LanguageTagStr`
            // (before private-use, before standard extensions, on a variant boundary, before region, or before script),
            // so the resulting non-empty prefix is guaranteed to satisfy `IsCanonicalLanguageTag`.
            return Some(unsafe { Subset::from_ref_unchecked(slice) });
        }
        if self.emit_und {
            self.emit_und = false;
            let lang = &self.src.as_bytes()[..self.lang_end];
            if lang != b"und" {
                return Some(UND_TAG_STR);
            }
        }
        None
    }
}

impl FusedIterator for StructuralFallbackIter<'_> {}

/// Constructs a zero-copy, knowledge-free structural fallback chain iterator from any canonical language tag (including [`LanguageId`](crate::tag::LanguageId)).
#[must_use]
#[inline]
pub fn structural_fallback_chain<T: ?Sized + HasCanonicalLanguageTag>(
    tag: &T,
) -> StructuralFallbackIter<'_> {
    StructuralFallbackIter::new(tag.view().as_base())
}

/// Knowledge-free structural fallback chain iterator for [`CoreTag`] (zero heap allocation, yields `CoreTag`).
///
/// Fallback order is fixed: `language-script-region` -> `language-script` -> `language` (-> optional `und`).
#[derive(Debug, Clone)]
pub struct StructuralCoreFallbackIter {
    current: Option<CoreTag>,
    emit_und: bool,
}

impl StructuralCoreFallbackIter {
    #[inline]
    const fn new(core: CoreTag) -> Self {
        Self {
            current: Some(core),
            emit_und: false,
        }
    }

    /// Configures whether to append the root fallback [`CoreTag::UND`] after the primary language (default `false`; never duplicated when the primary language is already `"und"`).
    #[must_use]
    #[inline]
    pub const fn with_und_fallback(mut self, include_und: bool) -> Self {
        self.emit_und = include_und;
        self
    }
}

impl Iterator for StructuralCoreFallbackIter {
    type Item = CoreTag;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(cur) = self.current {
            self.current = if cur.region().is_some() {
                Some(cur.with_region(None))
            } else if cur.script().is_some() {
                Some(cur.with_script(None))
            } else {
                None
            };
            if self.current.is_none() && cur.language().as_str() == "und" {
                self.emit_und = false;
            }
            return Some(cur);
        }
        if self.emit_und {
            self.emit_und = false;
            return Some(CoreTag::UND);
        }
        None
    }
}

impl FusedIterator for StructuralCoreFallbackIter {}

/// Constructs a knowledge-free structural fallback chain iterator from a compact [`CoreTag`] triple (zero heap allocation).
#[must_use]
#[inline]
pub const fn structural_fallback_chain_core_tag(core: CoreTag) -> StructuralCoreFallbackIter {
    StructuralCoreFallbackIter::new(core)
}
