//! Read-only projection extension traits, fused iterators ([`FusedIterator`]), and explicit structural comparison for composite extensions and complete language tags.

use core::cmp::Ordering;
use core::iter::FusedIterator;

use fy_refine::pure::ty::HasBase;
use fy_refine::subset::Subset;

use crate::parse::DiagnosticOrigin;
use crate::parse::scanner::{
    next_segment, scan_language_id_prefix, scan_language_tag, scan_tag_tail,
    scan_transform_extension, scan_unicode_extension, slice_str,
};
use crate::subtag::{
    CoreTag, ExtensionExt, ExtensionStr, ExtensionValueSubtagStr, HasRawExtensionSingleton,
    HasRawExtensionValueSubtag, HasRawTransformKey, HasRawUnicodeKey, LanguageStr,
    PrivateExtensionStr, RawExtensionStr, RawExtensionValueSubtagStr, RawTransformFieldListStr,
    RawTransformKeyStr, RawUnicodeKeyStr, RefinedStrExt, RegionStr, ScriptStr,
    TransformFieldListStr, TransformKeyStr, UnicodeKeyStr, VariantListStr, parse_language,
    parse_region, parse_script,
};

use super::markers::{
    HasCanonicalExtensionList, HasCanonicalLanguageHeader, HasCanonicalLanguageId,
    HasCanonicalLanguageTag, HasCanonicalTagTail, HasCanonicalTransformExtension,
    HasCanonicalUnicodeExtension, HasRawExtensionList, HasRawLanguageId, HasRawLanguageTag,
    HasRawTagTail, HasRawTransformExtension, HasRawUnicodeExtension,
};
use super::types::{
    ExtensionListStr, LanguageIdStr, LanguageTagStr, RawExtensionListStr, RawLanguageIdStr,
    RawLanguageTagStr, RawTagTailStr, RawTransformExtensionStr, RawUnicodeExtensionStr, TagTailStr,
    TransformExtensionStr, UnicodeExtensionStr,
};

// ============================================================================
// Fused iterators
// ============================================================================

/// Iterator over well-formed raw Unicode `-u-` extension keywords, yielding `(RawUnicodeKeyStr, Option<&str>)` (full hyphenated value).
#[derive(Debug, Clone)]
pub struct RawUnicodeKeywordsIter<'a> {
    src: &'a str,
    pos: usize,
    end: usize,
}

impl<'a> RawUnicodeKeywordsIter<'a> {
    const fn empty() -> Self {
        Self {
            src: "",
            pos: 0,
            end: 0,
        }
    }

    const fn new(src: &'a str, start: usize, end: usize) -> Self {
        Self {
            src,
            pos: start,
            end,
        }
    }
}

impl<'a> Iterator for RawUnicodeKeywordsIter<'a> {
    type Item = (&'a RawUnicodeKeyStr, Option<&'a str>);

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.end {
            return None;
        }
        let bytes = self.src.as_bytes();
        let (key_end, has_more) = next_segment(bytes, self.pos);
        let key_str = slice_str(self.src, self.pos, key_end);
        // SAFETY: Constructed solely from the keyword section of a `HasRawUnicodeExtension`; `key_str` is guaranteed `IsRawUnicodeKey`.
        let key = unsafe { Subset::from_ref_unchecked(key_str) };

        if !has_more || key_end >= self.end {
            self.pos = self.end;
            return Some((key, None));
        }

        let mut scan = key_end.saturating_add(1);
        let val_start = scan;
        let mut val_end = key_end;
        while scan < self.end {
            let (seg_end, has_next) = next_segment(bytes, scan);
            if seg_end.saturating_sub(scan) == 2 {
                self.pos = scan;
                let value = if val_end >= val_start {
                    Some(slice_str(self.src, val_start, val_end))
                } else {
                    None
                };
                return Some((key, value));
            }
            val_end = seg_end;
            if !has_next {
                break;
            }
            scan = seg_end.saturating_add(1);
        }
        self.pos = self.end;
        let value = if val_end >= val_start {
            Some(slice_str(self.src, val_start, val_end))
        } else {
            None
        };
        Some((key, value))
    }
}

impl FusedIterator for RawUnicodeKeywordsIter<'_> {}

/// Iterator over canonical Unicode `-u-` extension keywords in alphabetical order, yielding `(UnicodeKeyStr, Option<&str>)` (full hyphenated value).
#[derive(Debug, Clone)]
pub struct UnicodeKeywordsIter<'a>(RawUnicodeKeywordsIter<'a>);

impl<'a> Iterator for UnicodeKeywordsIter<'a> {
    type Item = (&'a UnicodeKeyStr, Option<&'a str>);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(raw_k, val)| {
            // SAFETY: Constructed solely from `HasCanonicalUnicodeExtension`; keys are proven `IsCanonicalUnicodeKey`.
            let k = unsafe { Subset::from_ref_unchecked(raw_k.as_str()) };
            (k, val)
        })
    }
}

impl FusedIterator for UnicodeKeywordsIter<'_> {}

/// Iterator over well-formed raw Transform `-t-` extension fields, yielding `(RawTransformKeyStr, &str)` (full non-empty hyphenated value).
#[derive(Debug, Clone)]
pub struct RawTransformFieldsIter<'a> {
    src: &'a str,
    pos: usize,
    end: usize,
}

impl<'a> RawTransformFieldsIter<'a> {
    const fn empty() -> Self {
        Self {
            src: "",
            pos: 0,
            end: 0,
        }
    }

    const fn new(src: &'a str, start: usize, end: usize) -> Self {
        Self {
            src,
            pos: start,
            end,
        }
    }
}

impl<'a> Iterator for RawTransformFieldsIter<'a> {
    type Item = (&'a RawTransformKeyStr, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.end {
            return None;
        }
        let bytes = self.src.as_bytes();
        let (key_end, _) = next_segment(bytes, self.pos);
        let key_str = slice_str(self.src, self.pos, key_end);
        // SAFETY: Constructed solely from the field section of a `HasRawTransformExtension`; `key_str` is guaranteed `IsRawTransformKey`.
        let key = unsafe { Subset::from_ref_unchecked(key_str) };

        let mut scan = key_end.saturating_add(1);
        let val_start = scan;
        let mut val_end = val_start;
        while scan < self.end {
            let (seg_end, has_next) = next_segment(bytes, scan);
            if seg_end.saturating_sub(scan) == 2 {
                self.pos = scan;
                return Some((key, slice_str(self.src, val_start, val_end)));
            }
            val_end = seg_end;
            if !has_next {
                break;
            }
            scan = seg_end.saturating_add(1);
        }
        self.pos = self.end;
        Some((key, slice_str(self.src, val_start, val_end)))
    }
}

impl FusedIterator for RawTransformFieldsIter<'_> {}

/// Iterator over canonical Transform `-t-` extension fields in alphabetical order, yielding `(TransformKeyStr, &str)`.
#[derive(Debug, Clone)]
pub struct TransformFieldsIter<'a>(RawTransformFieldsIter<'a>);

impl<'a> Iterator for TransformFieldsIter<'a> {
    type Item = (&'a TransformKeyStr, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(raw_k, val)| {
            // SAFETY: Constructed solely from `HasCanonicalTransformExtension`; keys are proven `IsCanonicalTransformKey`.
            let k = unsafe { Subset::from_ref_unchecked(raw_k.as_str()) };
            (k, val)
        })
    }
}

impl FusedIterator for TransformFieldsIter<'_> {}

/// Iterator over well-formed raw standard extension blocks in physical order, yielding `&RawExtensionStr`.
#[derive(Debug, Clone)]
pub struct RawExtensionsIter<'a> {
    src: &'a str,
    pos: usize,
    end: usize,
}

impl<'a> RawExtensionsIter<'a> {
    const fn empty() -> Self {
        Self {
            src: "",
            pos: 0,
            end: 0,
        }
    }

    const fn new(src: &'a str, start: usize, end: usize) -> Self {
        Self {
            src,
            pos: start,
            end,
        }
    }
}

impl<'a> Iterator for RawExtensionsIter<'a> {
    type Item = &'a RawExtensionStr;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.end {
            return None;
        }
        let bytes = self.src.as_bytes();
        let block_start = self.pos;
        let (s_end, _) = next_segment(bytes, block_start);
        let mut scan = s_end.saturating_add(1);
        let mut block_end = s_end;
        while scan < self.end {
            let (seg_end, has_next) = next_segment(bytes, scan);
            if seg_end.saturating_sub(scan) == 1 {
                self.pos = scan;
                let block = slice_str(self.src, block_start, block_end);
                // SAFETY: Constructed solely from the standard extension region of `HasRawExtensionList` / `HasRawLanguageTag`.
                return Some(unsafe { Subset::from_ref_unchecked(block) });
            }
            block_end = seg_end;
            if !has_next {
                break;
            }
            scan = seg_end.saturating_add(1);
        }
        self.pos = self.end;
        let block = slice_str(self.src, block_start, block_end);
        // SAFETY: As above, the trailing block is guaranteed to satisfy `IsRawExtension`.
        Some(unsafe { Subset::from_ref_unchecked(block) })
    }
}

impl FusedIterator for RawExtensionsIter<'_> {}

/// Iterator over canonical standard extension blocks in ascending singleton order, yielding `&ExtensionStr`.
#[derive(Debug, Clone)]
pub struct ExtensionsIter<'a>(RawExtensionsIter<'a>);

impl ExtensionsIter<'_> {
    const fn empty() -> Self {
        Self(RawExtensionsIter::empty())
    }
}

impl<'a> Iterator for ExtensionsIter<'a> {
    type Item = &'a ExtensionStr;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|raw| {
            // SAFETY: Constructed solely from `HasCanonicalExtensionList` / `HasCanonicalLanguageTag`; every block satisfies `IsCanonicalExtension`.
            unsafe { Subset::from_ref_unchecked(raw.as_str()) }
        })
    }
}

impl FusedIterator for ExtensionsIter<'_> {}

/// Iterator over canonical non-`u`/non-`t` standard extension blocks in ascending singleton order, yielding `&ExtensionStr`.
#[derive(Debug, Clone)]
pub struct OtherExtensionsIter<'a>(ExtensionsIter<'a>);

impl<'a> Iterator for OtherExtensionsIter<'a> {
    type Item = &'a ExtensionStr;

    fn next(&mut self) -> Option<Self::Item> {
        for ext in self.0.by_ref() {
            let b = ext.as_bytes()[0];
            if b != b'u' && b != b't' {
                return Some(ext);
            }
        }
        None
    }
}

impl FusedIterator for OtherExtensionsIter<'_> {}

// ============================================================================
// 1. UnicodeExtensionExt
// ============================================================================

/// Read-only query extension trait for Unicode `-u-` extensions (supports both raw and canonical tiers, unlocking strongly typed canonical methods where applicable).
pub trait UnicodeExtensionExt: HasRawUnicodeExtension {
    /// Zero-cost projection to a well-formed raw `-u-` extension view.
    #[must_use]
    #[inline]
    fn as_raw_unicode_extension(&self) -> &RawUnicodeExtensionStr {
        // SAFETY: `HasRawUnicodeExtension` statically proves the underlying `str` satisfies `IsRawUnicodeExtension`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical `-u-` extension view.
    #[must_use]
    #[inline]
    fn as_canonical_unicode_extension(&self) -> &UnicodeExtensionStr
    where
        Self: HasCanonicalUnicodeExtension,
    {
        // SAFETY: `HasCanonicalUnicodeExtension` statically proves the underlying `str` satisfies `IsCanonicalUnicodeExtension`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Iterates over well-formed raw `-u-` attributes in physical order.
    fn raw_unicode_attributes(
        &self,
    ) -> impl DoubleEndedIterator<Item = &RawExtensionValueSubtagStr> + FusedIterator {
        let s = self.view().as_base();
        let attrs =
            match scan_unicode_extension(s.as_bytes(), DiagnosticOrigin::UnicodeExtension, false) {
                Ok(parsed) => parsed.attributes.map(|sp| sp.slice_str(s)),
                Err(_) => unreachable!("HasRawUnicodeExtension guarantees valid u extension"),
            };
        attrs.into_iter().flat_map(|a| a.split('-')).map(|seg| {
            // SAFETY: Every segment in the attribute region satisfies `IsRawExtensionValueSubtag`.
            unsafe { Subset::from_ref_unchecked(seg) }
        })
    }

    /// Iterates over canonical `-u-` attributes in canonical alphabetical order.
    fn unicode_attributes(
        &self,
    ) -> impl DoubleEndedIterator<Item = &ExtensionValueSubtagStr> + FusedIterator
    where
        Self: HasCanonicalUnicodeExtension,
    {
        self.raw_unicode_attributes().map(|raw| {
            // SAFETY: `HasCanonicalUnicodeExtension` guarantees every attribute satisfies `IsCanonicalExtensionValueSubtag`.
            unsafe { Subset::from_ref_unchecked(raw.as_str()) }
        })
    }

    /// Checks whether the given attribute is present (ASCII case-insensitive; accepts any well-formed or canonical extension value subtag carrier).
    #[must_use]
    fn has_unicode_attribute(&self, attr: &(impl ?Sized + HasRawExtensionValueSubtag)) -> bool {
        let target = attr.view().as_base();
        self.raw_unicode_attributes()
            .any(|a| a.as_str().eq_ignore_ascii_case(target))
    }

    /// Iterates over well-formed raw keywords `(RawUnicodeKeyStr, Option<&str>)` in physical order (returning full hyphenated values).
    #[must_use]
    fn raw_unicode_keywords(&self) -> RawUnicodeKeywordsIter<'_> {
        let s = self.view().as_base();
        match scan_unicode_extension(s.as_bytes(), DiagnosticOrigin::UnicodeExtension, false) {
            Ok(parsed) => match parsed.keywords {
                Some(sp) => RawUnicodeKeywordsIter::new(s, sp.start, sp.end),
                None => RawUnicodeKeywordsIter::empty(),
            },
            Err(_) => unreachable!("HasRawUnicodeExtension guarantees valid u extension"),
        }
    }

    /// Iterates over canonical keywords `(UnicodeKeyStr, Option<&str>)` in canonical alphabetical order (returning full hyphenated values).
    #[must_use]
    fn unicode_keywords(&self) -> UnicodeKeywordsIter<'_>
    where
        Self: HasCanonicalUnicodeExtension,
    {
        UnicodeKeywordsIter(self.raw_unicode_keywords())
    }

    /// Checks whether the given `-u-` key is present (ASCII case-insensitive; accepts any well-formed or canonical `-u-` key carrier).
    #[must_use]
    fn has_unicode_key(&self, key: &(impl ?Sized + HasRawUnicodeKey)) -> bool {
        let target = key.view().as_base();
        self.raw_unicode_keywords()
            .any(|(k, _)| k.as_str().eq_ignore_ascii_case(target))
    }

    /// Looks up the full hyphenated value of a `-u-` key (accepts any well-formed or canonical `-u-` key carrier):
    /// - Key absent -> `None`;
    /// - Key present with no value (e.g. canonical `u-kn`, where boolean `"true"` is elided per UTS #35) -> `Some(None)`;
    /// - Key present with a value (e.g. `u-ca-islamic-civil`) -> `Some(Some("islamic-civil"))`.
    ///   Note: on an uncanonicalized `RawUnicodeExtension`, `"u-kn-true"` still returns `Some(Some("true"))` verbatim.
    #[must_use]
    fn unicode_keyword_value(
        &self,
        key: &(impl ?Sized + HasRawUnicodeKey),
    ) -> Option<Option<&str>> {
        let target = key.view().as_base();
        self.raw_unicode_keywords()
            .find(|(k, _)| k.as_str().eq_ignore_ascii_case(target))
            .map(|(_, val)| val)
    }

    /// Iterates subtag-by-subtag over the value of a `-u-` key (yields an empty iterator if the key is absent or valueless).
    fn unicode_keyword_value_subtags(
        &self,
        key: &(impl ?Sized + HasRawUnicodeKey),
    ) -> impl DoubleEndedIterator<Item = &ExtensionValueSubtagStr> + FusedIterator
    where
        Self: HasCanonicalUnicodeExtension,
    {
        self.unicode_keyword_value(key)
            .flatten()
            .into_iter()
            .flat_map(|v| v.split('-'))
            .map(|seg| {
                // SAFETY: Every value subtag in a canonical `-u-` extension satisfies `IsCanonicalExtensionValueSubtag`.
                unsafe { Subset::from_ref_unchecked(seg) }
            })
    }
}

impl<T: ?Sized + HasRawUnicodeExtension> UnicodeExtensionExt for T {}

// ============================================================================
// 2. TransformExtensionExt
// ============================================================================

/// Read-only query extension trait for Transform `-t-` extensions.
pub trait TransformExtensionExt: HasRawTransformExtension {
    /// Zero-cost projection to a well-formed raw `-t-` extension view.
    #[must_use]
    #[inline]
    fn as_raw_transform_extension(&self) -> &RawTransformExtensionStr {
        // SAFETY: `HasRawTransformExtension` statically proves the underlying `str` satisfies `IsRawTransformExtension`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical `-t-` extension view.
    #[must_use]
    #[inline]
    fn as_canonical_transform_extension(&self) -> &TransformExtensionStr
    where
        Self: HasCanonicalTransformExtension,
    {
        // SAFETY: `HasCanonicalTransformExtension` statically proves the underlying `str` satisfies `IsCanonicalTransformExtension`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Returns the source language identifier `tlang` inside `-t-`.
    ///
    /// UTS #35 requires `tlang` to be all-lowercase inside `-t-`, so it is projected as `&RawLanguageIdStr` to preserve canonical casing contracts.
    #[must_use]
    fn transform_source_language(&self) -> Option<&RawLanguageIdStr> {
        let s = self.view().as_base();
        match scan_transform_extension(s.as_bytes(), DiagnosticOrigin::TransformExtension, false) {
            Ok(parsed) => parsed.tlang.map(|tl| {
                let slice = tl.span.slice_str(s);
                // SAFETY: `tlang` was validated by `scan_language_id_prefix` and strictly satisfies `IsRawLanguageId`.
                unsafe { Subset::from_ref_unchecked(slice) }
            }),
            Err(_) => unreachable!("HasRawTransformExtension guarantees valid t extension"),
        }
    }

    /// Extracts and normalizes the source language core (language/script/region) inside `-t-` into a compact [`CoreTag`].
    #[must_use]
    fn transform_source_core_tag(&self) -> Option<CoreTag> {
        let s = self.view().as_base();
        match scan_transform_extension(s.as_bytes(), DiagnosticOrigin::TransformExtension, false) {
            Ok(parsed) => parsed.tlang.map(|tl| {
                let Ok(lang) = parse_language(tl.language.slice_str(s)) else {
                    unreachable!("tlang language is guaranteed well-formed");
                };
                let script = tl.script.map(|sp| match parse_script(sp.slice_str(s)) {
                    Ok(v) => v,
                    Err(_) => unreachable!("tlang script is guaranteed well-formed"),
                });
                let region = tl.region.map(|sp| match parse_region(sp.slice_str(s)) {
                    Ok(v) => v,
                    Err(_) => unreachable!("tlang region is guaranteed well-formed"),
                });
                CoreTag::new(lang, script, region)
            }),
            Err(_) => unreachable!("HasRawTransformExtension guarantees valid t extension"),
        }
    }

    /// Returns a view of the well-formed raw `tfield` list inside `-t-`, if present.
    #[must_use]
    fn raw_transform_field_list(&self) -> Option<&RawTransformFieldListStr> {
        let s = self.view().as_base();
        match scan_transform_extension(s.as_bytes(), DiagnosticOrigin::TransformExtension, false) {
            Ok(parsed) => parsed.tfields.map(|sp| {
                // SAFETY: `tfields` was validated by `scan_transform_extension` and strictly satisfies `IsRawTransformFieldList`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasRawTransformExtension guarantees valid t extension"),
        }
    }

    /// Returns a view of the canonical `tfield` list inside `-t-`, if present.
    #[must_use]
    fn transform_field_list(&self) -> Option<&TransformFieldListStr>
    where
        Self: HasCanonicalTransformExtension,
    {
        self.raw_transform_field_list().map(|raw| {
            // SAFETY: `HasCanonicalTransformExtension` statically guarantees `tfields` satisfies `IsCanonicalTransformFieldList`.
            unsafe { Subset::from_ref_unchecked(raw.as_str()) }
        })
    }

    /// Iterates over well-formed raw `tfield` key-value pairs `(RawTransformKeyStr, &str)` in physical order.
    #[must_use]
    fn raw_transform_fields(&self) -> RawTransformFieldsIter<'_> {
        let s = self.view().as_base();
        match scan_transform_extension(s.as_bytes(), DiagnosticOrigin::TransformExtension, false) {
            Ok(parsed) => match parsed.tfields {
                Some(sp) => RawTransformFieldsIter::new(s, sp.start, sp.end),
                None => RawTransformFieldsIter::empty(),
            },
            Err(_) => unreachable!("HasRawTransformExtension guarantees valid t extension"),
        }
    }

    /// Iterates over canonical `tfield` key-value pairs `(TransformKeyStr, &str)` in canonical alphabetical order.
    #[must_use]
    fn transform_fields(&self) -> TransformFieldsIter<'_>
    where
        Self: HasCanonicalTransformExtension,
    {
        TransformFieldsIter(self.raw_transform_fields())
    }

    /// Checks whether the given `-t-` field key is present (ASCII case-insensitive; accepts any well-formed or canonical `-t-` key carrier).
    #[must_use]
    fn has_transform_key(&self, key: &(impl ?Sized + HasRawTransformKey)) -> bool {
        let target = key.view().as_base();
        self.raw_transform_fields()
            .any(|(k, _)| k.as_str().eq_ignore_ascii_case(target))
    }

    /// Looks up the full hyphenated value of a `-t-` field key (accepts any well-formed or canonical `-t-` key carrier).
    #[must_use]
    fn transform_field_value(&self, key: &(impl ?Sized + HasRawTransformKey)) -> Option<&str> {
        let target = key.view().as_base();
        self.raw_transform_fields()
            .find(|(k, _)| k.as_str().eq_ignore_ascii_case(target))
            .map(|(_, val)| val)
    }

    /// Iterates subtag-by-subtag over the value of a `-t-` field key.
    fn transform_field_value_subtags(
        &self,
        key: &(impl ?Sized + HasRawTransformKey),
    ) -> impl DoubleEndedIterator<Item = &ExtensionValueSubtagStr> + FusedIterator
    where
        Self: HasCanonicalTransformExtension,
    {
        self.transform_field_value(key)
            .into_iter()
            .flat_map(|v| v.split('-'))
            .map(|seg| {
                // SAFETY: Every value subtag in a canonical `-t-` extension satisfies `IsCanonicalExtensionValueSubtag`.
                unsafe { Subset::from_ref_unchecked(seg) }
            })
    }
}

impl<T: ?Sized + HasRawTransformExtension> TransformExtensionExt for T {}

// ============================================================================
// 3. ExtensionListExt
// ============================================================================

/// Read-only query and iteration extension trait for standard extension lists.
pub trait ExtensionListExt: HasRawExtensionList {
    /// Zero-cost projection to a well-formed raw standard extension list view.
    #[must_use]
    #[inline]
    fn as_raw_extension_list(&self) -> &RawExtensionListStr {
        // SAFETY: `HasRawExtensionList` statically proves the underlying `str` satisfies `IsRawExtensionList`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical standard extension list view.
    #[must_use]
    #[inline]
    fn as_canonical_extension_list(&self) -> &ExtensionListStr
    where
        Self: HasCanonicalExtensionList,
    {
        // SAFETY: `HasCanonicalExtensionList` statically proves the underlying `str` satisfies `IsCanonicalExtensionList`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Iterates over all well-formed raw standard extension blocks in physical order.
    #[must_use]
    #[inline]
    fn raw_extension_blocks(&self) -> RawExtensionsIter<'_> {
        let s = self.view().as_base();
        RawExtensionsIter::new(s, 0, s.len())
    }

    /// Iterates over all canonical standard extension blocks in ascending singleton order.
    #[must_use]
    #[inline]
    fn extension_blocks(&self) -> ExtensionsIter<'_>
    where
        Self: HasCanonicalExtensionList,
    {
        ExtensionsIter(self.raw_extension_blocks())
    }

    /// Iterates over all canonical non-`u`/non-`t` standard extension blocks in ascending singleton order.
    #[must_use]
    #[inline]
    fn other_extension_blocks(&self) -> OtherExtensionsIter<'_>
    where
        Self: HasCanonicalExtensionList,
    {
        OtherExtensionsIter(self.extension_blocks())
    }

    /// Finds the canonical extension block matching `singleton` (ASCII case-insensitive; includes `u` and `t`, accepts any well-formed or canonical singleton carrier).
    #[must_use]
    fn find_extension_block(
        &self,
        singleton: &(impl ?Sized + HasRawExtensionSingleton),
    ) -> Option<&ExtensionStr>
    where
        Self: HasCanonicalExtensionList,
    {
        let target = singleton.view().as_base().as_bytes()[0].to_ascii_lowercase();
        self.extension_blocks()
            .find(|ext| ext.as_bytes()[0] == target)
    }

    /// Extracts the canonical `-u-` extension view, if present.
    #[must_use]
    fn find_unicode_extension(&self) -> Option<&UnicodeExtensionStr>
    where
        Self: HasCanonicalExtensionList,
    {
        self.extension_blocks()
            .find(|ext| ext.as_bytes()[0] == b'u')
            .map(|ext| {
                // SAFETY: `HasCanonicalExtensionList` statically guarantees the `u` block satisfies `IsCanonicalUnicodeExtension`.
                unsafe { Subset::from_ref_unchecked(ext.as_str()) }
            })
    }

    /// Extracts the canonical `-t-` extension view, if present.
    #[must_use]
    fn find_transform_extension(&self) -> Option<&TransformExtensionStr>
    where
        Self: HasCanonicalExtensionList,
    {
        self.extension_blocks()
            .find(|ext| ext.as_bytes()[0] == b't')
            .map(|ext| {
                // SAFETY: `HasCanonicalExtensionList` statically guarantees the `t` block satisfies `IsCanonicalTransformExtension`.
                unsafe { Subset::from_ref_unchecked(ext.as_str()) }
            })
    }
}

impl<T: ?Sized + HasRawExtensionList> ExtensionListExt for T {}

// ============================================================================
// 4. TagTailExt
// ============================================================================

/// Read-only section access extension trait for non-empty tag tails (methods are `tail_`-prefixed to avoid conflicts with `LanguageTagExt`).
pub trait TagTailExt: HasRawTagTail {
    /// Zero-cost projection to a well-formed raw tag tail view.
    #[must_use]
    #[inline]
    fn as_raw_tag_tail(&self) -> &RawTagTailStr {
        // SAFETY: `HasRawTagTail` statically proves the underlying `str` satisfies `IsRawTagTail`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical tag tail view.
    #[must_use]
    #[inline]
    fn as_canonical_tag_tail(&self) -> &TagTailStr
    where
        Self: HasCanonicalTagTail,
    {
        // SAFETY: `HasCanonicalTagTail` statically proves the underlying `str` satisfies `IsCanonicalTagTail`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Returns the canonical variant sequence in the tail, if present.
    #[must_use]
    fn tail_variant_list(&self) -> Option<&VariantListStr>
    where
        Self: HasCanonicalTagTail,
    {
        let s = self.view().as_base();
        match scan_tag_tail(s.as_bytes(), DiagnosticOrigin::TagTail, false) {
            Ok(parsed) => parsed.variants.map(|sp| {
                // SAFETY: `HasCanonicalTagTail` guarantees the variant segment satisfies `IsCanonicalVariantList`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalTagTail guarantees valid tail"),
        }
    }

    /// Returns the canonical standard extension list in the tail, if present.
    #[must_use]
    fn tail_extension_list(&self) -> Option<&ExtensionListStr>
    where
        Self: HasCanonicalTagTail,
    {
        let s = self.view().as_base();
        match scan_tag_tail(s.as_bytes(), DiagnosticOrigin::TagTail, false) {
            Ok(parsed) => parsed.extensions.map(|sp| {
                // SAFETY: `HasCanonicalTagTail` guarantees the standard extension segment satisfies `IsCanonicalExtensionList`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalTagTail guarantees valid tail"),
        }
    }

    /// Returns the canonical private-use extension segment in the tail, if present.
    #[must_use]
    fn tail_private_extension(&self) -> Option<&PrivateExtensionStr>
    where
        Self: HasCanonicalTagTail,
    {
        let s = self.view().as_base();
        match scan_tag_tail(s.as_bytes(), DiagnosticOrigin::TagTail, false) {
            Ok(parsed) => parsed.private_ext.map(|sp| {
                // SAFETY: `HasCanonicalTagTail` guarantees the private-use segment satisfies `IsCanonicalPrivateExtension`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalTagTail guarantees valid tail"),
        }
    }
}

impl<T: ?Sized + HasRawTagTail> TagTailExt for T {}

// ============================================================================
// 5. LanguageHeaderExt (conflict-free shared core field access for `LanguageId` and `LanguageTag`)
// ============================================================================

/// Shared read-only projection trait for canonical language headers (`language[-script][-region]*(-variant)`),
/// covering canonical [`LanguageId`](super::LanguageId), [`LanguageTag`](super::LanguageTag), and all outer refined types.
pub trait LanguageHeaderExt: HasCanonicalLanguageHeader {
    /// Returns the canonical lowercase primary language subtag view.
    #[must_use]
    #[inline]
    fn language(&self) -> &LanguageStr {
        let s = self.view().as_base();
        let (end, _) = next_segment(s.as_bytes(), 0);
        let seg = slice_str(s, 0, end);
        // SAFETY: `HasCanonicalLanguageHeader` statically guarantees the first segment satisfies `IsCanonicalLanguage`.
        unsafe { Subset::from_ref_unchecked(seg) }
    }

    /// Returns the canonical Titlecase explicit script subtag view, if present.
    #[must_use]
    fn script(&self) -> Option<&ScriptStr> {
        let s = self.view().as_base();
        match scan_language_id_prefix(s.as_bytes(), 0, DiagnosticOrigin::Input, true, false, false)
        {
            Ok((parsed, _)) => parsed.script.map(|sp| {
                // SAFETY: `HasCanonicalLanguageHeader` statically guarantees the script segment satisfies `IsCanonicalScript`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageHeader guarantees valid header"),
        }
    }

    /// Returns the canonical uppercase/numeric explicit region subtag view, if present.
    #[must_use]
    fn region(&self) -> Option<&RegionStr> {
        let s = self.view().as_base();
        match scan_language_id_prefix(s.as_bytes(), 0, DiagnosticOrigin::Input, true, false, false)
        {
            Ok((parsed, _)) => parsed.region.map(|sp| {
                // SAFETY: `HasCanonicalLanguageHeader` statically guarantees the region segment satisfies `IsCanonicalRegion`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageHeader guarantees valid header"),
        }
    }

    /// Extracts the compact structured core triplet [`CoreTag`] (17-byte `Copy`).
    #[must_use]
    fn core_tag(&self) -> CoreTag {
        let s = self.view().as_base();
        match scan_language_id_prefix(s.as_bytes(), 0, DiagnosticOrigin::Input, true, false, false)
        {
            Ok((parsed, _)) => {
                let Ok(lang) = parse_language(parsed.language.slice_str(s)) else {
                    unreachable!("HasCanonicalLanguageHeader guarantees valid language");
                };
                let script = parsed.script.map(|sp| match parse_script(sp.slice_str(s)) {
                    Ok(v) => v,
                    Err(_) => {
                        unreachable!("HasCanonicalLanguageHeader guarantees valid script")
                    }
                });
                let region = parsed.region.map(|sp| match parse_region(sp.slice_str(s)) {
                    Ok(v) => v,
                    Err(_) => {
                        unreachable!("HasCanonicalLanguageHeader guarantees valid region")
                    }
                });
                CoreTag::new(lang, script, region)
            }
            Err(_) => unreachable!("HasCanonicalLanguageHeader guarantees valid header"),
        }
    }

    /// Returns the canonical variant sequence view, if present.
    #[must_use]
    fn variant_list(&self) -> Option<&VariantListStr> {
        let s = self.view().as_base();
        match scan_language_id_prefix(s.as_bytes(), 0, DiagnosticOrigin::Input, true, false, false)
        {
            Ok((parsed, _)) => parsed.variants.map(|sp| {
                // SAFETY: `HasCanonicalLanguageHeader` statically guarantees the variant segment satisfies `IsCanonicalVariantList`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageHeader guarantees valid header"),
        }
    }
}

impl<T: ?Sized + HasCanonicalLanguageHeader> LanguageHeaderExt for T {}

// ============================================================================
// 6. LanguageIdExt
// ============================================================================

/// Projection and structural comparison extension trait specific to modern language identifiers (`LanguageId`).
pub trait LanguageIdExt: HasRawLanguageId {
    /// Zero-cost projection to a well-formed raw `LanguageId` view.
    #[must_use]
    #[inline]
    fn as_raw_language_id(&self) -> &RawLanguageIdStr {
        // SAFETY: `HasRawLanguageId` statically proves the underlying `str` satisfies `IsRawLanguageId`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical `LanguageId` view.
    #[must_use]
    #[inline]
    fn as_canonical_language_id(&self) -> &LanguageIdStr
    where
        Self: HasCanonicalLanguageId,
    {
        // SAFETY: `HasCanonicalLanguageId` statically proves the underlying `str` satisfies `IsCanonicalLanguageId`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Compares two canonical `LanguageId`s structurally by `(CoreTag, variants)` subtag-by-subtag.
    #[must_use]
    fn structural_cmp_language_id<R: ?Sized + HasCanonicalLanguageId>(&self, other: &R) -> Ordering
    where
        Self: HasCanonicalLanguageId,
    {
        self.core_tag().cmp(&other.core_tag()).then_with(|| {
            let lv = self.variant_list().map(|v| v.as_str().split('-'));
            let rv = other.variant_list().map(|v| v.as_str().split('-'));
            match (lv, rv) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Less,
                (Some(_), None) => Ordering::Greater,
                (Some(li), Some(ri)) => li.cmp(ri),
            }
        })
    }
}

impl<T: ?Sized + HasRawLanguageId> LanguageIdExt for T {}

// ============================================================================
// 7. LanguageTagExt
// ============================================================================

/// Read-only projection, iteration, and explicit structural comparison extension trait for complete modern language tags (`LanguageTag`).
pub trait LanguageTagExt: HasRawLanguageTag {
    /// Zero-cost projection to a well-formed raw `LanguageTag` view.
    #[must_use]
    #[inline]
    fn as_raw_language_tag(&self) -> &RawLanguageTagStr {
        // SAFETY: `HasRawLanguageTag` statically proves the underlying `str` satisfies `IsRawLanguageTag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical `LanguageTag` view.
    #[must_use]
    #[inline]
    fn as_canonical_language_tag(&self) -> &LanguageTagStr
    where
        Self: HasCanonicalLanguageTag,
    {
        // SAFETY: `HasCanonicalLanguageTag` statically proves the underlying `str` satisfies `IsCanonicalLanguageTag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-copy slice of the canonical language identifier prefix (`language[-script][-region]*(-variant)`, excluding extensions).
    #[must_use]
    fn language_id(&self) -> &LanguageIdStr
    where
        Self: HasCanonicalLanguageTag,
    {
        let s = self.view().as_base();
        match scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, false) {
            Ok(parsed) => {
                // SAFETY: `HasCanonicalLanguageTag` statically guarantees the `language_id` prefix satisfies `IsCanonicalLanguageId`.
                unsafe { Subset::from_ref_unchecked(parsed.language_id.span.slice_str(s)) }
            }
            Err(_) => unreachable!("HasCanonicalLanguageTag guarantees valid tag"),
        }
    }

    /// Zero-copy slice of the non-empty canonical tail (`variants? + extensions? + private?`), or `None` if absent.
    #[must_use]
    fn tag_tail(&self) -> Option<&TagTailStr>
    where
        Self: HasCanonicalLanguageTag,
    {
        let s = self.view().as_base();
        match scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, false) {
            Ok(parsed) => parsed.tail.map(|sp| {
                // SAFETY: `HasCanonicalLanguageTag` statically guarantees the `tail` slice satisfies `IsCanonicalTagTail`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageTag guarantees valid tag"),
        }
    }

    /// Returns whether this tag carries any tail (variants, standard extensions, or private-use extension).
    #[must_use]
    fn has_tag_tail(&self) -> bool
    where
        Self: HasCanonicalLanguageTag,
    {
        self.tag_tail().is_some()
    }

    /// Returns the canonical standard extension list (excluding `-x-` private-use), or `None` if absent.
    #[must_use]
    fn extension_list(&self) -> Option<&ExtensionListStr>
    where
        Self: HasCanonicalLanguageTag,
    {
        let s = self.view().as_base();
        match scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, false) {
            Ok(parsed) => parsed.extensions.map(|sp| {
                // SAFETY: `HasCanonicalLanguageTag` statically guarantees the standard extension region satisfies `IsCanonicalExtensionList`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageTag guarantees valid tag"),
        }
    }

    /// Returns the canonical Unicode `-u-` extension view, if present.
    #[must_use]
    fn unicode_extension(&self) -> Option<&UnicodeExtensionStr>
    where
        Self: HasCanonicalLanguageTag,
    {
        let s = self.view().as_base();
        match scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, false) {
            Ok(parsed) => parsed.unicode_ext.map(|sp| {
                // SAFETY: `HasCanonicalLanguageTag` statically guarantees the `-u-` block satisfies `IsCanonicalUnicodeExtension`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageTag guarantees valid tag"),
        }
    }

    /// Returns the canonical Transform `-t-` extension view, if present.
    #[must_use]
    fn transform_extension(&self) -> Option<&TransformExtensionStr>
    where
        Self: HasCanonicalLanguageTag,
    {
        let s = self.view().as_base();
        match scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, false) {
            Ok(parsed) => parsed.transform_ext.map(|sp| {
                // SAFETY: `HasCanonicalLanguageTag` statically guarantees the `-t-` block satisfies `IsCanonicalTransformExtension`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageTag guarantees valid tag"),
        }
    }

    /// Looks up a canonical standard extension block by singleton (ASCII case-insensitive; includes `u` and `t`, accepts any well-formed or canonical singleton carrier).
    #[must_use]
    fn extension_by_singleton(
        &self,
        singleton: &(impl ?Sized + HasRawExtensionSingleton),
    ) -> Option<&ExtensionStr>
    where
        Self: HasCanonicalLanguageTag,
    {
        self.extension_list()
            .and_then(|exts| exts.find_extension_block(singleton))
    }

    /// Iterates over all canonical standard extension blocks in ascending singleton order.
    #[must_use]
    fn extensions(&self) -> ExtensionsIter<'_>
    where
        Self: HasCanonicalLanguageTag,
    {
        match self.extension_list() {
            Some(exts) => exts.extension_blocks(),
            None => ExtensionsIter::empty(),
        }
    }

    /// Iterates over all canonical non-`u`/non-`t` standard extension blocks in ascending singleton order.
    #[must_use]
    fn other_extensions(&self) -> OtherExtensionsIter<'_>
    where
        Self: HasCanonicalLanguageTag,
    {
        OtherExtensionsIter(self.extensions())
    }

    /// Returns the canonical private-use extension segment (`x-...`), if present.
    #[must_use]
    fn private_extension(&self) -> Option<&PrivateExtensionStr>
    where
        Self: HasCanonicalLanguageTag,
    {
        let s = self.view().as_base();
        match scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, false) {
            Ok(parsed) => parsed.private_ext.map(|sp| {
                // SAFETY: `HasCanonicalLanguageTag` statically guarantees the private-use segment satisfies `IsCanonicalPrivateExtension`.
                unsafe { Subset::from_ref_unchecked(sp.slice_str(s)) }
            }),
            Err(_) => unreachable!("HasCanonicalLanguageTag guarantees valid tag"),
        }
    }

    /// Compares two canonical tags structurally by `(CoreTag, variants, extensions, private_extension)` block-by-block and subtag-by-subtag.
    ///
    /// - Variant lists are compared subtag-by-subtag.
    /// - Standard extension lists are compared block-by-block (singleton first, then payload subtags),
    ///   avoiding cross-block string-order distortion from flattened hyphen concatenation.
    /// - Private-use extensions are compared subtag-by-subtag.
    ///
    /// Default `Ord` uses canonical UTF-8 lexicographical order (consistent with `Borrow<str>` on slices and heap carriers);
    /// call this method when ordering by language tag structural hierarchy.
    #[must_use]
    fn structural_cmp<R: ?Sized + HasCanonicalLanguageTag>(&self, other: &R) -> Ordering
    where
        Self: HasCanonicalLanguageTag,
    {
        let ls = self.view().as_base();
        let rs = other.view().as_base();
        let Ok(lp) = scan_language_tag(ls.as_bytes(), DiagnosticOrigin::Input, false) else {
            unreachable!("HasCanonicalLanguageTag guarantees valid tag");
        };
        let Ok(rp) = scan_language_tag(rs.as_bytes(), DiagnosticOrigin::Input, false) else {
            unreachable!("HasCanonicalLanguageTag guarantees valid tag");
        };

        self.core_tag()
            .cmp(&other.core_tag())
            .then_with(
                || match (lp.language_id.variants, rp.language_id.variants) {
                    (None, None) => Ordering::Equal,
                    (None, Some(_)) => Ordering::Less,
                    (Some(_), None) => Ordering::Greater,
                    (Some(lv), Some(rv)) => {
                        lv.slice_str(ls).split('-').cmp(rv.slice_str(rs).split('-'))
                    }
                },
            )
            .then_with(|| {
                let mut l_iter = self.extensions();
                let mut r_iter = other.extensions();
                loop {
                    match (l_iter.next(), r_iter.next()) {
                        (None, None) => return Ordering::Equal,
                        (None, Some(_)) => return Ordering::Less,
                        (Some(_), None) => return Ordering::Greater,
                        (Some(le), Some(re)) => {
                            let ord = le.as_bytes()[0].cmp(&re.as_bytes()[0]).then_with(|| {
                                le.extension_payload()
                                    .split('-')
                                    .cmp(re.extension_payload().split('-'))
                            });
                            if ord != Ordering::Equal {
                                return ord;
                            }
                        }
                    }
                }
            })
            .then_with(|| match (lp.private_ext, rp.private_ext) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Less,
                (Some(_), None) => Ordering::Greater,
                (Some(lpv), Some(rpv)) => lpv
                    .slice_str(ls)
                    .split('-')
                    .cmp(rpv.slice_str(rs).split('-')),
            })
    }
}

impl<T: ?Sized + HasRawLanguageTag> LanguageTagExt for T {}
