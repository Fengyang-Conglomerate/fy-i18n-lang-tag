//! Refined carrier type aliases for composite extensions and complete language tags (all built directly on [`fy_refine::subset::Subset`]).

#![forbid(unsafe_code)]

use fy_refine::subset::Subset;

use crate::carrier::FixedAsciiStr;
use crate::grammar::{
    IsCanonicalExtensionList, IsCanonicalLanguageId, IsCanonicalLanguageTag, IsCanonicalTagTail,
    IsCanonicalTransformExtension, IsCanonicalUnicodeExtension, IsRawExtensionList,
    IsRawLanguageId, IsRawLanguageTag, IsRawTagTail, IsRawTransformExtension,
    IsRawUnicodeExtension,
};

macro_rules! define_tag_aliases {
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

            #[doc = concat!("Unsized string slice view for a well-formed raw `", stringify!($Concept), "`.")]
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

define_tag_aliases!(
    /// Canonical Unicode `-u-` extension (including the `u-` prefix; default stack carrier `FixedAsciiStr<32>`).
    UnicodeExtension, RawUnicodeExtension, RawUnicodeExtensionStr, CanonicalUnicodeExtension, CanonicalUnicodeExtensionStr, UnicodeExtensionStr,
        IsRawUnicodeExtension, IsCanonicalUnicodeExtension, 32;

    /// Canonical Transform `-t-` extension (including the `t-` prefix; default stack carrier `FixedAsciiStr<32>`).
    TransformExtension, RawTransformExtension, RawTransformExtensionStr, CanonicalTransformExtension, CanonicalTransformExtensionStr, TransformExtensionStr,
        IsRawTransformExtension, IsCanonicalTransformExtension, 32;

    /// Canonical standard extension list (strictly ascending by singleton; default stack carrier `FixedAsciiStr<32>`).
    ExtensionList, RawExtensionList, RawExtensionListStr, CanonicalExtensionList, CanonicalExtensionListStr, ExtensionListStr,
        IsRawExtensionList, IsCanonicalExtensionList, 32;

    /// Canonical non-empty tag tail (variants, standard extensions, and private-use extension; default stack carrier `FixedAsciiStr<32>`).
    TagTail, RawTagTail, RawTagTailStr, CanonicalTagTail, CanonicalTagTailStr, TagTailStr,
        IsRawTagTail, IsCanonicalTagTail, 32;

    /// Canonical modern UTS #35 language identifier (`language[-script][-region]*(-variant)`; default stack carrier `FixedAsciiStr<32>`).
    LanguageId, RawLanguageId, RawLanguageIdStr, CanonicalLanguageId, CanonicalLanguageIdStr, LanguageIdStr,
        IsRawLanguageId, IsCanonicalLanguageId, 32;

    /// Canonical modern UTS #35 complete language tag (`unicode_bcp47_locale_id`; default stack carrier `FixedAsciiStr<32>`, exactly 32 bytes).
    LanguageTag, RawLanguageTag, RawLanguageTagStr, CanonicalLanguageTag, CanonicalLanguageTagStr, LanguageTagStr,
        IsRawLanguageTag, IsCanonicalLanguageTag, 32;
);
