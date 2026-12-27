//! Refined carrier type aliases for atomic subtags and basic sequences (all built directly on [`fy_refine::subset::Subset`]).
//!
//! Naming follows a binomial tier convention:
//! - `Raw<Concept><C>` / `Raw<Concept>Str`: well-formed raw tier (allows arbitrary ASCII casing and unsorted sequences);
//! - `Canonical<Concept><C>` / `Canonical<Concept>Str` (aliased to `<Concept><C>` / `<Concept>Str` for convenience):
//!   UTS #35 canonical grammar tier, defaulting to fixed-width [`FixedAsciiStr`] stack carriers.

#![forbid(unsafe_code)]

use fy_refine::subset::Subset;

use crate::carrier::FixedAsciiStr;
use crate::grammar::{
    IsCanonicalExtension, IsCanonicalExtensionSingleton, IsCanonicalExtensionSubtag,
    IsCanonicalExtensionValueSubtag, IsCanonicalLanguage, IsCanonicalPrivateExtension,
    IsCanonicalRegion, IsCanonicalScript, IsCanonicalSubtag, IsCanonicalSubtagList,
    IsCanonicalTransformFieldList, IsCanonicalTransformKey, IsCanonicalUnicodeKey,
    IsCanonicalVariant, IsCanonicalVariantList, IsRawExtension, IsRawExtensionSingleton,
    IsRawExtensionSubtag, IsRawExtensionValueSubtag, IsRawLanguage, IsRawPrivateExtension,
    IsRawRegion, IsRawScript, IsRawSubtag, IsRawSubtagList, IsRawTransformFieldList,
    IsRawTransformKey, IsRawUnicodeKey, IsRawUnicodeSubtagList, IsRawVariant, IsRawVariantList,
};

macro_rules! define_paired_aliases {
    (
        $(
            $(#[$doc:meta])*
            $Concept:ident, $Raw:ident, $RawStr:ident, $Canon:ident, $CanonStr:ident, $Str:ident,
            $RawPred:ty, $CanonPred:ty, $DefaultCap:literal;
        )+
    ) => {
        $(
            #[doc = concat!("Well-formed raw `", stringify!($Concept), "` refined carrier (allows arbitrary ASCII casing and original ordering).")]
            pub type $Raw<C = FixedAsciiStr<$DefaultCap>> = Subset<$RawPred, C>;

            #[doc = concat!("Unsized string slice view for a well-formed raw `", stringify!($Concept), "` (used as `&", stringify!($RawStr), "`, `Box<", stringify!($RawStr), ">`, etc.).")]
            pub type $RawStr = $Raw<str>;

            #[doc = concat!("Canonical `", stringify!($Concept), "` refined carrier (explicit full-tier name, equivalent to [`", stringify!($Concept), "`]).")]
            pub type $Canon<C = FixedAsciiStr<$DefaultCap>> = Subset<$CanonPred, C>;

            #[doc = concat!("Unsized string slice view for a canonical `", stringify!($Concept), "` (explicit full-tier name, equivalent to [`", stringify!($Str), "`]).")]
            pub type $CanonStr = $Canon<str>;

            $(#[$doc])*
            pub type $Concept<C = FixedAsciiStr<$DefaultCap>> = $Canon<C>;

            #[doc = concat!("Unsized string slice view for a canonical `", stringify!($Concept), "` (used as `&", stringify!($Str), "`, `Box<", stringify!($Str), ">`, `Arc<", stringify!($Str), ">`).")]
            pub type $Str = $Concept<str>;
        )+
    };
}

define_paired_aliases!(
    /// Canonical primary language subtag (default stack carrier `FixedAsciiStr<8>`, exactly 8 bytes).
    Language, RawLanguage, RawLanguageStr, CanonicalLanguage, CanonicalLanguageStr, LanguageStr,
        IsRawLanguage, IsCanonicalLanguage, 8;

    /// Canonical script subtag (default stack carrier `FixedAsciiStr<4>`, exactly 4 bytes).
    Script, RawScript, RawScriptStr, CanonicalScript, CanonicalScriptStr, ScriptStr,
        IsRawScript, IsCanonicalScript, 4;

    /// Canonical region subtag (default stack carrier `FixedAsciiStr<3>`, exactly 3 bytes).
    Region, RawRegion, RawRegionStr, CanonicalRegion, CanonicalRegionStr, RegionStr,
        IsRawRegion, IsCanonicalRegion, 3;

    /// Canonical single variant subtag (default stack carrier `FixedAsciiStr<8>`, exactly 8 bytes).
    Variant, RawVariant, RawVariantStr, CanonicalVariant, CanonicalVariantStr, VariantStr,
        IsRawVariant, IsCanonicalVariant, 8;

    /// Canonical generic subtag (default stack carrier `FixedAsciiStr<8>`, exactly 8 bytes).
    Subtag, RawSubtag, RawSubtagStr, CanonicalSubtag, CanonicalSubtagStr, SubtagStr,
        IsRawSubtag, IsCanonicalSubtag, 8;

    /// Canonical standard extension singleton (default stack carrier `FixedAsciiStr<1>`, exactly 1 byte).
    ExtensionSingleton, RawExtensionSingleton, RawExtensionSingletonStr, CanonicalExtensionSingleton, CanonicalExtensionSingletonStr, ExtensionSingletonStr,
        IsRawExtensionSingleton, IsCanonicalExtensionSingleton, 1;

    /// Canonical generic extension payload subtag (default stack carrier `FixedAsciiStr<8>`, exactly 8 bytes).
    ExtensionSubtag, RawExtensionSubtag, RawExtensionSubtagStr, CanonicalExtensionSubtag, CanonicalExtensionSubtagStr, ExtensionSubtagStr,
        IsRawExtensionSubtag, IsCanonicalExtensionSubtag, 8;

    /// Canonical Unicode / Transform extension attribute or value subtag (default stack carrier `FixedAsciiStr<8>`, exactly 8 bytes).
    ExtensionValueSubtag, RawExtensionValueSubtag, RawExtensionValueSubtagStr, CanonicalExtensionValueSubtag, CanonicalExtensionValueSubtagStr, ExtensionValueSubtagStr,
        IsRawExtensionValueSubtag, IsCanonicalExtensionValueSubtag, 8;

    /// Canonical Unicode `-u-` extension key (default stack carrier `FixedAsciiStr<2>`, exactly 2 bytes).
    UnicodeKey, RawUnicodeKey, RawUnicodeKeyStr, CanonicalUnicodeKey, CanonicalUnicodeKeyStr, UnicodeKeyStr,
        IsRawUnicodeKey, IsCanonicalUnicodeKey, 2;

    /// Canonical Transform `-t-` extension key (default stack carrier `FixedAsciiStr<2>`, exactly 2 bytes).
    TransformKey, RawTransformKey, RawTransformKeyStr, CanonicalTransformKey, CanonicalTransformKeyStr, TransformKeyStr,
        IsRawTransformKey, IsCanonicalTransformKey, 2;

    /// Canonical generic subtag sequence (default stack carrier `FixedAsciiStr<32>`, exactly 32 bytes).
    SubtagList, RawSubtagList, RawSubtagListStr, CanonicalSubtagList, CanonicalSubtagListStr, SubtagListStr,
        IsRawSubtagList, IsCanonicalSubtagList, 32;

    /// Canonical variant subtag sequence (lowercase and strictly ascending in ASCII lexicographical order; default stack carrier `FixedAsciiStr<32>`).
    VariantList, RawVariantList, RawVariantListStr, CanonicalVariantList, CanonicalVariantListStr, VariantListStr,
        IsRawVariantList, IsCanonicalVariantList, 32;

    /// Canonical single generic standard extension block (lowercase; default stack carrier `FixedAsciiStr<32>`).
    Extension, RawExtension, RawExtensionStr, CanonicalExtension, CanonicalExtensionStr, ExtensionStr,
        IsRawExtension, IsCanonicalExtension, 32;

    /// Canonical private-use extension segment (`x-...`, lowercase; default stack carrier `FixedAsciiStr<32>`).
    PrivateExtension, RawPrivateExtension, RawPrivateExtensionStr, CanonicalPrivateExtension, CanonicalPrivateExtensionStr, PrivateExtensionStr,
        IsRawPrivateExtension, IsCanonicalPrivateExtension, 32;

    /// Canonical Transform `-t-` field sequence (lowercase, sorted by key, preserving `"true"`; default stack carrier `FixedAsciiStr<32>`).
    TransformFieldList, RawTransformFieldList, RawTransformFieldListStr, CanonicalTransformFieldList, CanonicalTransformFieldListStr, TransformFieldListStr,
        IsRawTransformFieldList, IsCanonicalTransformFieldList, 32;
);

/// Well-formed raw Unicode `-u-` extension internal subtag sequence carrier (excluding the `u-` prefix).
pub type RawUnicodeSubtagList<C = FixedAsciiStr<32>> = Subset<IsRawUnicodeSubtagList, C>;

/// Unsized string slice view for a well-formed raw Unicode `-u-` extension internal subtag sequence.
pub type RawUnicodeSubtagListStr = RawUnicodeSubtagList<str>;
