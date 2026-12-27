//! Conflict-free read-only extension traits over monotonic inheritance markers.
//!
//! - [`RefinedStrExt`] provides `as_str` / `as_bytes` / `len` / `is_empty` in one place, avoiding method-name
//!   ambiguity across multiple domain traits on nested `Subset` types.
//! - Each domain extension trait defines only unambiguous, domain-prefixed projections, canonicalizing copies,
//!   and iteration methods.

use core::iter::FusedIterator;

use fy_refine::pure::ty::HasBase;
use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

use super::markers::{
    HasCanonicalExtension, HasCanonicalExtensionSingleton, HasCanonicalExtensionSubtag,
    HasCanonicalExtensionValueSubtag, HasCanonicalLanguage, HasCanonicalPrivateExtension,
    HasCanonicalRegion, HasCanonicalScript, HasCanonicalSubtag, HasCanonicalSubtagList,
    HasCanonicalTransformKey, HasCanonicalUnicodeKey, HasCanonicalVariant, HasCanonicalVariantList,
    HasRawExtension, HasRawExtensionSingleton, HasRawExtensionSubtag, HasRawExtensionValueSubtag,
    HasRawLanguage, HasRawPrivateExtension, HasRawRegion, HasRawScript, HasRawSubtag,
    HasRawSubtagList, HasRawTransformKey, HasRawUnicodeKey, HasRawVariant, HasRawVariantList,
};
use super::parse::{
    parse_extension_singleton, parse_extension_subtag, parse_extension_value_subtag,
    parse_language, parse_region, parse_script, parse_subtag, parse_transform_key,
    parse_unicode_key, parse_variant,
};
use super::types::{
    ExtensionSingleton, ExtensionSingletonStr, ExtensionSubtag, ExtensionSubtagStr,
    ExtensionValueSubtag, ExtensionValueSubtagStr, Language, LanguageStr, RawExtensionSingletonStr,
    RawExtensionSubtagStr, RawExtensionValueSubtagStr, RawLanguageStr, RawRegionStr, RawScriptStr,
    RawSubtagListStr, RawSubtagStr, RawTransformKeyStr, RawUnicodeKeyStr, RawVariantStr, Region,
    RegionStr, Script, ScriptStr, Subtag, SubtagListStr, SubtagStr, TransformKey, TransformKeyStr,
    UnicodeKey, UnicodeKeyStr, Variant, VariantStr,
};

/// Generic read-only string access trait for any refined carrier whose root view is `str`.
pub trait RefinedStrExt: HasView<View: HasBase<Base = str>> {
    /// Returns the underlying UTF-8 string slice (zero-copy).
    #[must_use]
    #[inline]
    fn as_str(&self) -> &str {
        self.view().as_base()
    }

    /// Returns the underlying byte slice (zero-copy).
    #[must_use]
    #[inline]
    fn as_bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }

    /// Returns the length in bytes.
    #[must_use]
    #[inline]
    fn len(&self) -> usize {
        self.as_str().len()
    }

    /// Returns whether the string is empty.
    #[must_use]
    #[inline]
    fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }
}

impl<T: ?Sized + HasView> RefinedStrExt for T where T::View: HasBase<Base = str> {}

/// Read-only projection and canonicalization extension trait for primary language subtags.
pub trait LanguageExt: HasRawLanguage {
    /// Zero-cost projection to a well-formed raw primary language slice view.
    #[must_use]
    #[inline]
    fn as_raw_language(&self) -> &RawLanguageStr {
        // SAFETY: `HasRawLanguage` statically proves the underlying `str` satisfies `IsRawLanguage`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical primary language slice view (available at canonical and stronger refinement tiers).
    #[must_use]
    #[inline]
    fn as_canonical_language(&self) -> &LanguageStr
    where
        Self: HasCanonicalLanguage,
    {
        // SAFETY: `HasCanonicalLanguage` statically proves the underlying `str` satisfies `IsCanonicalLanguage`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 8-byte stack carrier [`Language`].
    #[must_use]
    #[inline]
    fn to_canonical_language(&self) -> Language {
        match parse_language(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawLanguage guarantees valid language syntax"),
        }
    }
}

impl<T: ?Sized + HasRawLanguage> LanguageExt for T {}

/// Read-only projection and canonicalization extension trait for script subtags.
pub trait ScriptExt: HasRawScript {
    /// Zero-cost projection to a well-formed raw script slice view.
    #[must_use]
    #[inline]
    fn as_raw_script(&self) -> &RawScriptStr {
        // SAFETY: `HasRawScript` statically proves the underlying `str` satisfies `IsRawScript`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical script slice view.
    #[must_use]
    #[inline]
    fn as_canonical_script(&self) -> &ScriptStr
    where
        Self: HasCanonicalScript,
    {
        // SAFETY: `HasCanonicalScript` statically proves the underlying `str` satisfies `IsCanonicalScript`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 4-byte stack carrier [`Script`].
    #[must_use]
    #[inline]
    fn to_canonical_script(&self) -> Script {
        match parse_script(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawScript guarantees valid script syntax"),
        }
    }
}

impl<T: ?Sized + HasRawScript> ScriptExt for T {}

/// Read-only projection, classification, and canonicalization extension trait for region subtags.
pub trait RegionExt: HasRawRegion {
    /// Zero-cost projection to a well-formed raw region slice view.
    #[must_use]
    #[inline]
    fn as_raw_region(&self) -> &RawRegionStr {
        // SAFETY: `HasRawRegion` statically proves the underlying `str` satisfies `IsRawRegion`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical region slice view.
    #[must_use]
    #[inline]
    fn as_canonical_region(&self) -> &RegionStr
    where
        Self: HasCanonicalRegion,
    {
        // SAFETY: `HasCanonicalRegion` statically proves the underlying `str` satisfies `IsCanonicalRegion`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Returns whether this is a 3-digit UN M.49 numeric region code (`false` indicates a 2-letter ISO 3166 code).
    #[must_use]
    #[inline]
    fn is_numeric_region(&self) -> bool {
        self.view().as_base().len() == 3
    }

    /// Canonicalizes and copies into the compact 3-byte stack carrier [`Region`].
    #[must_use]
    #[inline]
    fn to_canonical_region(&self) -> Region {
        match parse_region(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawRegion guarantees valid region syntax"),
        }
    }
}

impl<T: ?Sized + HasRawRegion> RegionExt for T {}

/// Read-only projection and canonicalization extension trait for single variant subtags.
pub trait VariantExt: HasRawVariant {
    /// Zero-cost projection to a well-formed raw variant slice view.
    #[must_use]
    #[inline]
    fn as_raw_variant(&self) -> &RawVariantStr {
        // SAFETY: `HasRawVariant` statically proves the underlying `str` satisfies `IsRawVariant`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical variant slice view.
    #[must_use]
    #[inline]
    fn as_canonical_variant(&self) -> &VariantStr
    where
        Self: HasCanonicalVariant,
    {
        // SAFETY: `HasCanonicalVariant` statically proves the underlying `str` satisfies `IsCanonicalVariant`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 8-byte stack carrier [`Variant`].
    #[must_use]
    #[inline]
    fn to_canonical_variant(&self) -> Variant {
        match parse_variant(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawVariant guarantees valid variant syntax"),
        }
    }
}

impl<T: ?Sized + HasRawVariant> VariantExt for T {}

/// Read-only projection and canonicalization extension trait for generic subtags.
pub trait SubtagExt: HasRawSubtag {
    /// Zero-cost projection to a well-formed raw generic subtag slice view.
    #[must_use]
    #[inline]
    fn as_raw_subtag(&self) -> &RawSubtagStr {
        // SAFETY: `HasRawSubtag` statically proves the underlying `str` satisfies `IsRawSubtag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical generic subtag slice view.
    #[must_use]
    #[inline]
    fn as_canonical_subtag(&self) -> &SubtagStr
    where
        Self: HasCanonicalSubtag,
    {
        // SAFETY: `HasCanonicalSubtag` statically proves the underlying `str` satisfies `IsCanonicalSubtag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 8-byte stack carrier [`Subtag`].
    #[must_use]
    #[inline]
    fn to_canonical_subtag(&self) -> Subtag {
        match parse_subtag(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawSubtag guarantees valid subtag syntax"),
        }
    }
}

impl<T: ?Sized + HasRawSubtag> SubtagExt for T {}

/// Read-only projection and byte-access extension trait for standard extension singletons.
pub trait ExtensionSingletonExt: HasRawExtensionSingleton {
    /// Zero-cost projection to a well-formed raw singleton slice view.
    #[must_use]
    #[inline]
    fn as_raw_extension_singleton(&self) -> &RawExtensionSingletonStr {
        // SAFETY: `HasRawExtensionSingleton` statically proves the underlying `str` satisfies `IsRawExtensionSingleton`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical singleton slice view.
    #[must_use]
    #[inline]
    fn as_canonical_extension_singleton(&self) -> &ExtensionSingletonStr
    where
        Self: HasCanonicalExtensionSingleton,
    {
        // SAFETY: `HasCanonicalExtensionSingleton` statically proves the underlying `str` satisfies `IsCanonicalExtensionSingleton`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Returns the ASCII byte value of this singleton (preserving raw or canonical casing).
    #[must_use]
    #[inline]
    fn singleton_byte(&self) -> u8 {
        self.view().as_base().as_bytes()[0]
    }

    /// Returns the canonical lowercase ASCII byte value of this singleton.
    #[must_use]
    #[inline]
    fn canonical_singleton_byte(&self) -> u8 {
        self.singleton_byte().to_ascii_lowercase()
    }

    /// Returns the `char` value of this singleton.
    #[must_use]
    #[inline]
    fn singleton_char(&self) -> char {
        char::from(self.singleton_byte())
    }

    /// Canonicalizes and copies into the compact 1-byte stack carrier [`ExtensionSingleton`].
    #[must_use]
    #[inline]
    fn to_canonical_extension_singleton(&self) -> ExtensionSingleton {
        match parse_extension_singleton(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawExtensionSingleton guarantees valid singleton syntax"),
        }
    }
}

impl<T: ?Sized + HasRawExtensionSingleton> ExtensionSingletonExt for T {}

/// Read-only projection and canonicalization extension trait for generic extension payload subtags (`2*8alphanum`).
pub trait ExtensionSubtagExt: HasRawExtensionSubtag {
    /// Zero-cost projection to a well-formed raw extension payload subtag slice view.
    #[must_use]
    #[inline]
    fn as_raw_extension_subtag(&self) -> &RawExtensionSubtagStr {
        // SAFETY: `HasRawExtensionSubtag` statically proves the underlying `str` satisfies `IsRawExtensionSubtag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical extension payload subtag slice view.
    #[must_use]
    #[inline]
    fn as_canonical_extension_subtag(&self) -> &ExtensionSubtagStr
    where
        Self: HasCanonicalExtensionSubtag,
    {
        // SAFETY: `HasCanonicalExtensionSubtag` statically proves the underlying `str` satisfies `IsCanonicalExtensionSubtag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 8-byte stack carrier [`ExtensionSubtag`].
    #[must_use]
    #[inline]
    fn to_canonical_extension_subtag(&self) -> ExtensionSubtag {
        match parse_extension_subtag(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => {
                unreachable!("HasRawExtensionSubtag guarantees valid extension subtag syntax")
            }
        }
    }
}

impl<T: ?Sized + HasRawExtensionSubtag> ExtensionSubtagExt for T {}

/// Read-only projection and canonicalization extension trait for extension attribute/value subtags (`3*8alphanum`).
pub trait ExtensionValueSubtagExt: HasRawExtensionValueSubtag {
    /// Zero-cost projection to a well-formed raw extension value subtag slice view.
    #[must_use]
    #[inline]
    fn as_raw_extension_value_subtag(&self) -> &RawExtensionValueSubtagStr {
        // SAFETY: `HasRawExtensionValueSubtag` statically proves the underlying `str` satisfies `IsRawExtensionValueSubtag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical extension value subtag slice view.
    #[must_use]
    #[inline]
    fn as_canonical_extension_value_subtag(&self) -> &ExtensionValueSubtagStr
    where
        Self: HasCanonicalExtensionValueSubtag,
    {
        // SAFETY: `HasCanonicalExtensionValueSubtag` statically proves the underlying `str` satisfies `IsCanonicalExtensionValueSubtag`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 8-byte stack carrier [`ExtensionValueSubtag`].
    #[must_use]
    #[inline]
    fn to_canonical_extension_value_subtag(&self) -> ExtensionValueSubtag {
        match parse_extension_value_subtag(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!(
                "HasRawExtensionValueSubtag guarantees valid extension value subtag syntax"
            ),
        }
    }
}

impl<T: ?Sized + HasRawExtensionValueSubtag> ExtensionValueSubtagExt for T {}

/// Read-only projection and canonicalization extension trait for Unicode `-u-` extension keys.
pub trait UnicodeKeyExt: HasRawUnicodeKey {
    /// Zero-cost projection to a well-formed raw `-u-` key slice view.
    #[must_use]
    #[inline]
    fn as_raw_unicode_key(&self) -> &RawUnicodeKeyStr {
        // SAFETY: `HasRawUnicodeKey` statically proves the underlying `str` satisfies `IsRawUnicodeKey`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical `-u-` key slice view.
    #[must_use]
    #[inline]
    fn as_canonical_unicode_key(&self) -> &UnicodeKeyStr
    where
        Self: HasCanonicalUnicodeKey,
    {
        // SAFETY: `HasCanonicalUnicodeKey` statically proves the underlying `str` satisfies `IsCanonicalUnicodeKey`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 2-byte stack carrier [`UnicodeKey`].
    #[must_use]
    #[inline]
    fn to_canonical_unicode_key(&self) -> UnicodeKey {
        match parse_unicode_key(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawUnicodeKey guarantees valid unicode key syntax"),
        }
    }
}

impl<T: ?Sized + HasRawUnicodeKey> UnicodeKeyExt for T {}

/// Read-only projection and canonicalization extension trait for Transform `-t-` extension keys.
pub trait TransformKeyExt: HasRawTransformKey {
    /// Zero-cost projection to a well-formed raw `-t-` key slice view.
    #[must_use]
    #[inline]
    fn as_raw_transform_key(&self) -> &RawTransformKeyStr {
        // SAFETY: `HasRawTransformKey` statically proves the underlying `str` satisfies `IsRawTransformKey`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Zero-cost projection to a canonical `-t-` key slice view.
    #[must_use]
    #[inline]
    fn as_canonical_transform_key(&self) -> &TransformKeyStr
    where
        Self: HasCanonicalTransformKey,
    {
        // SAFETY: `HasCanonicalTransformKey` statically proves the underlying `str` satisfies `IsCanonicalTransformKey`.
        unsafe { Subset::from_ref_unchecked(self.view().as_base()) }
    }

    /// Canonicalizes and copies into the compact 2-byte stack carrier [`TransformKey`].
    #[must_use]
    #[inline]
    fn to_canonical_transform_key(&self) -> TransformKey {
        match parse_transform_key(self.view().as_base()) {
            Ok(v) => v,
            Err(_) => unreachable!("HasRawTransformKey guarantees valid transform key syntax"),
        }
    }
}

impl<T: ?Sized + HasRawTransformKey> TransformKeyExt for T {}

/// Read-only iteration and count extension trait for generic subtag sequences.
pub trait SubtagListExt: HasRawSubtagList {
    /// Iterates over well-formed raw subtag slices in physical order.
    #[inline]
    fn raw_subtags(&self) -> impl DoubleEndedIterator<Item = &RawSubtagStr> + FusedIterator {
        self.view().as_base().split('-').map(|seg| {
            // SAFETY: `HasRawSubtagList` statically proves every `'-'`-delimited segment satisfies `IsRawSubtag`.
            unsafe { Subset::from_ref_unchecked(seg) }
        })
    }

    /// Iterates over canonical subtag slices in order (available at canonical and stronger refinement tiers).
    #[inline]
    fn canonical_subtags(&self) -> impl DoubleEndedIterator<Item = &SubtagStr> + FusedIterator
    where
        Self: HasCanonicalSubtagList,
    {
        self.view().as_base().split('-').map(|seg| {
            // SAFETY: `HasCanonicalSubtagList` statically proves every `'-'`-delimited segment satisfies `IsCanonicalSubtag`.
            unsafe { Subset::from_ref_unchecked(seg) }
        })
    }

    /// Returns the number of subtags in the sequence (always `>= 1`).
    #[must_use]
    #[inline]
    fn subtag_count(&self) -> usize {
        self.view().as_base().split('-').count()
    }
}

impl<T: ?Sized + HasRawSubtagList> SubtagListExt for T {}

/// Read-only iteration and membership query extension trait for variant subtag sequences.
pub trait VariantListExt: HasRawVariantList {
    /// Iterates over well-formed raw variant slices in physical order.
    #[inline]
    fn raw_variants(&self) -> impl DoubleEndedIterator<Item = &RawVariantStr> + FusedIterator {
        self.view().as_base().split('-').map(|seg| {
            // SAFETY: `HasRawVariantList` statically proves every `'-'`-delimited segment satisfies `IsRawVariant`.
            unsafe { Subset::from_ref_unchecked(seg) }
        })
    }

    /// Iterates over canonical variant slices in canonical ASCII lexicographical order (available at canonical and stronger refinement tiers).
    #[inline]
    fn canonical_variants(&self) -> impl DoubleEndedIterator<Item = &VariantStr> + FusedIterator
    where
        Self: HasCanonicalVariantList,
    {
        self.view().as_base().split('-').map(|seg| {
            // SAFETY: `HasCanonicalVariantList` statically proves every segment satisfies `IsCanonicalVariant`.
            unsafe { Subset::from_ref_unchecked(seg) }
        })
    }

    /// Returns the number of variants (always `>= 1`).
    #[must_use]
    #[inline]
    fn variant_count(&self) -> usize {
        self.view().as_base().split('-').count()
    }

    /// Checks whether the list contains the given variant, ignoring ASCII case (accepts any well-formed or canonical variant carrier, such as `Variant`, `&VariantStr`, or `ValidVariant`).
    #[must_use]
    #[inline]
    fn contains_variant(&self, target: &(impl ?Sized + HasRawVariant)) -> bool {
        let target_str = target.view().as_base();
        self.view()
            .as_base()
            .split('-')
            .any(|seg| seg.eq_ignore_ascii_case(target_str))
    }
}

impl<T: ?Sized + HasRawVariantList> VariantListExt for T {}

/// Read-only structural access extension trait for a single generic standard extension block.
pub trait ExtensionExt: HasRawExtension {
    /// Returns the well-formed raw singleton starting the extension block.
    #[must_use]
    #[inline]
    fn raw_extension_singleton(&self) -> &RawExtensionSingletonStr {
        let s = self.view().as_base();
        let head = s.split_at(1).0;
        // SAFETY: `HasRawExtension` statically proves the first byte is a valid ASCII `IsRawExtensionSingleton` followed by `'-'`.
        unsafe { Subset::from_ref_unchecked(head) }
    }

    /// Returns the canonical lowercase singleton starting the extension block (available at canonical and stronger refinement tiers).
    #[must_use]
    #[inline]
    fn extension_singleton(&self) -> &ExtensionSingletonStr
    where
        Self: HasCanonicalExtension,
    {
        let s = self.view().as_base();
        let head = s.split_at(1).0;
        // SAFETY: `HasCanonicalExtension` statically proves the first byte is a canonical lowercase `IsCanonicalExtensionSingleton`.
        unsafe { Subset::from_ref_unchecked(head) }
    }

    /// Returns the extension payload slice after stripping the `<singleton>-` prefix (`2*8alphanum` sequence).
    #[must_use]
    #[inline]
    fn extension_payload(&self) -> &str {
        self.view().as_base().split_at(2).1
    }

    /// Iterates over well-formed raw payload subtags (`2*8alphanum`) in physical order.
    #[inline]
    fn raw_extension_subtags(
        &self,
    ) -> impl DoubleEndedIterator<Item = &RawExtensionSubtagStr> + FusedIterator {
        self.extension_payload().split('-').map(|seg| {
            // SAFETY: `HasRawExtension` statically proves every payload segment satisfies `IsRawExtensionSubtag`.
            unsafe { Subset::from_ref_unchecked(seg) }
        })
    }

    /// Iterates over canonical lowercase payload subtags in order (available at canonical and stronger refinement tiers).
    #[inline]
    fn extension_subtags(
        &self,
    ) -> impl DoubleEndedIterator<Item = &ExtensionSubtagStr> + FusedIterator
    where
        Self: HasCanonicalExtension,
    {
        self.extension_payload().split('-').map(|seg| {
            // SAFETY: `HasCanonicalExtension` statically proves every payload segment satisfies `IsCanonicalExtensionSubtag`.
            unsafe { Subset::from_ref_unchecked(seg) }
        })
    }
}

impl<T: ?Sized + HasRawExtension> ExtensionExt for T {}

/// Read-only payload access extension trait for private-use extension segments (`x-...`).
pub trait PrivateExtensionExt: HasRawPrivateExtension {
    /// Returns the well-formed raw private-use subtag sequence after stripping the `x-`/`X-` prefix.
    #[must_use]
    #[inline]
    fn raw_private_payload(&self) -> &RawSubtagListStr {
        let payload = self.view().as_base().split_at(2).1;
        // SAFETY: `HasRawPrivateExtension` statically proves the first two bytes are `x-`/`X-` and the remainder satisfies `IsRawSubtagList`.
        unsafe { Subset::from_ref_unchecked(payload) }
    }

    /// Returns the canonical lowercase private-use subtag sequence after stripping the `x-` prefix (available at canonical and stronger refinement tiers).
    #[must_use]
    #[inline]
    fn private_payload(&self) -> &SubtagListStr
    where
        Self: HasCanonicalPrivateExtension,
    {
        let payload = self.view().as_base().split_at(2).1;
        // SAFETY: `HasCanonicalPrivateExtension` statically proves the first two bytes are `x-` and the remainder satisfies `IsCanonicalSubtagList`.
        unsafe { Subset::from_ref_unchecked(payload) }
    }
}

impl<T: ?Sized + HasRawPrivateExtension> PrivateExtensionExt for T {}
