//! Grammar predicates for modern Unicode language tags (UTS #35 `unicode_bcp47_locale_id`).
//!
//! All predicates follow a binomial naming convention:
//! - `IsRaw<Concept>`: well-formed syntax predicate (allows arbitrary ASCII casing and unsorted sequences).
//! - `IsCanonical<Concept>`: UTS #35 canonical syntax predicate (unique canonical representation with Leibniz equality).
//!
//! [`atomic`] and [`sequence`] are 100% [`fy_refine`] built-in white-box combinators (zero handwritten `unsafe`);
//! [`tag`] and [`range`] provide single-pass `O(n)` pure state-machine leaf predicates for composite extensions,
//! full language tags, and RFC 4647 language ranges.

pub mod atomic;
pub mod range;
pub mod sequence;
pub mod tag;

pub use atomic::{
    IsCanonicalExtensionSingleton, IsCanonicalExtensionSubtag, IsCanonicalExtensionValueSubtag,
    IsCanonicalLanguage, IsCanonicalRegion, IsCanonicalScript, IsCanonicalSubtag,
    IsCanonicalTransformKey, IsCanonicalUnicodeKey, IsCanonicalVariant, IsRawExtensionSingleton,
    IsRawExtensionSubtag, IsRawExtensionValueSubtag, IsRawLanguage, IsRawRegion, IsRawScript,
    IsRawSubtag, IsRawTransformKey, IsRawUnicodeKey, IsRawVariant,
};
pub use range::{
    IsCanonicalBasicLanguageRange, IsCanonicalExtendedLanguageRange, IsRawBasicLanguageRange,
    IsRawExtendedLanguageRange,
};
pub use sequence::{
    IsCanonicalExtension, IsCanonicalPrivateExtension, IsCanonicalSubtagList,
    IsCanonicalTransformFieldList, IsCanonicalVariantList, IsRawExtension, IsRawPrivateExtension,
    IsRawSubtagList, IsRawTransformFieldList, IsRawUnicodeSubtagList, IsRawVariantList,
};
pub use tag::{
    IsCanonicalExtensionList, IsCanonicalLanguageId, IsCanonicalLanguageTag, IsCanonicalTagTail,
    IsCanonicalTransformExtension, IsCanonicalUnicodeExtension, IsRawExtensionList,
    IsRawLanguageId, IsRawLanguageTag, IsRawTagTail, IsRawTransformExtension,
    IsRawUnicodeExtension,
};
