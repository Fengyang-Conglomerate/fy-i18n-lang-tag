//! `fy-i18n-lang-tag-core`: knowledge-free syntax core for modern Unicode language tags built on [`fy_refine`] (`no_std`).
//!
//! This crate provides stack carriers for modern UTS #35 (`unicode_bcp47_locale_id`),
//! white-box and single-pass FSM refinement grammar predicates, a canonicalization engine,
//! isolated legacy compatibility adapters, structural matching, structural fallback chains,
//! and RFC 4647 filtering/lookup, with no dependency on CLDR or IANA registry data.

#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod carrier;
pub mod grammar;
pub mod legacy;
pub mod matching;
pub mod normalize;
pub mod parse;
pub mod range;
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub mod serde_normalize;
pub mod subtag;
pub mod tag;

/// Re-exports the underlying refinement framework [`fy_refine`] so callers and macro expansions reference a single consistent version contract.
pub use fy_refine;

/// Hidden self re-export enabling procedural macros with `crate = fy_i18n_lang_tag_core` to expand uniformly through `#crate_path::core::*`.
#[doc(hidden)]
pub use crate as core;

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use carrier::SmallAscii;
pub use carrier::{CapacityError, FixedAsciiError, FixedAsciiStr};
pub use legacy::{
    from_bcp47_language_tag, from_bcp47_language_tag_fixed, from_cldr_language_tag,
    from_cldr_language_tag_fixed, to_cldr_language_tag, to_cldr_language_tag_fixed,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use legacy::{
    from_bcp47_language_tag_string, from_cldr_language_tag_string, to_cldr_language_tag_string,
};
pub use matching::{
    ExtensionMatchScore, LanguageMatcher, MatchResult, PreferenceStrategy, PriorityMatchResult,
    StructuralCoreFallbackIter, StructuralFallbackIter, StructuralMatcher, StructuralScore,
    SubtagMatchLevel, VariantMatchScore, structural_fallback_chain,
    structural_fallback_chain_core_tag,
};
pub use normalize::{
    compose_language_tag, compose_language_tag_fixed, language_id_from_core_tag,
    language_tag_from_core_tag, parse_extension_list, parse_extension_list_fixed,
    parse_extension_list_in_workspace, parse_language_id, parse_language_id_fixed,
    parse_language_id_in_workspace, parse_language_tag, parse_language_tag_fixed,
    parse_language_tag_in_workspace, parse_tag_tail, parse_tag_tail_fixed,
    parse_tag_tail_in_workspace, parse_transform_extension, parse_transform_extension_fixed,
    parse_transform_extension_in_workspace, parse_unicode_extension, parse_unicode_extension_fixed,
    parse_unicode_extension_in_workspace, strip_tag_tail, with_core_tag, with_core_tag_fixed,
    with_tag_tail, with_tag_tail_fixed,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use normalize::{
    compose_language_tag_string, parse_extension_list_cow, parse_extension_list_string,
    parse_language_id_arc, parse_language_id_box, parse_language_id_cow, parse_language_id_small,
    parse_language_id_string, parse_language_tag_arc, parse_language_tag_box,
    parse_language_tag_cow, parse_language_tag_small, parse_language_tag_string,
    parse_tag_tail_cow, parse_tag_tail_string, parse_transform_extension_cow,
    parse_transform_extension_string, parse_unicode_extension_cow, parse_unicode_extension_string,
    with_core_tag_string, with_tag_tail_string,
};
pub use parse::{
    DiagnosticOrigin, DiagnosticSpan, NormalizationError, NormalizationSlot, ParseError,
    ParseErrorKind, TagError, WorkspaceError,
};
pub use range::{
    BasicFilterIter, BasicLanguageRange, BasicLanguageRangeExt, BasicLanguageRangeStr,
    BasicLookupStepsIter, CanonicalBasicLanguageRange, CanonicalBasicLanguageRangeStr,
    CanonicalExtendedLanguageRange, CanonicalExtendedLanguageRangeStr, ExtendedFilterIter,
    ExtendedLanguageRange, ExtendedLanguageRangeExt, ExtendedLanguageRangeStr,
    HasCanonicalBasicLanguageRange, HasCanonicalExtendedLanguageRange, HasRawBasicLanguageRange,
    HasRawExtendedLanguageRange, RangeError, RangeErrorKind, RangeParseError,
    RawBasicLanguageRange, RawBasicLanguageRangeStr, RawExtendedLanguageRange,
    RawExtendedLanguageRangeStr, basic_filter, basic_lookup, basic_lookup_steps,
    basic_lookup_with_default, basic_range_matches, const_parse_basic_language_range,
    const_parse_extended_language_range, extended_filter, extended_range_matches,
    extended_range_to_basic_range, extended_range_to_basic_range_fixed, parse_basic_language_range,
    parse_basic_language_range_fixed, parse_extended_language_range,
    parse_extended_language_range_fixed, parse_raw_basic_language_range,
    parse_raw_extended_language_range,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use range::{
    basic_filter_vec, extended_filter_vec, extended_range_to_basic_range_string,
    parse_basic_language_range_cow, parse_basic_language_range_string,
    parse_extended_language_range_cow, parse_extended_language_range_string,
};
pub use subtag::{
    CanonicalExtension, CanonicalExtensionSingleton, CanonicalExtensionSingletonStr,
    CanonicalExtensionStr, CanonicalExtensionSubtag, CanonicalExtensionSubtagStr,
    CanonicalExtensionValueSubtag, CanonicalExtensionValueSubtagStr, CanonicalLanguage,
    CanonicalLanguageStr, CanonicalPrivateExtension, CanonicalPrivateExtensionStr, CanonicalRegion,
    CanonicalRegionStr, CanonicalScript, CanonicalScriptStr, CanonicalSubtag, CanonicalSubtagList,
    CanonicalSubtagListStr, CanonicalSubtagStr, CanonicalTransformFieldList,
    CanonicalTransformFieldListStr, CanonicalTransformKey, CanonicalTransformKeyStr,
    CanonicalUnicodeKey, CanonicalUnicodeKeyStr, CanonicalVariant, CanonicalVariantList,
    CanonicalVariantListStr, CanonicalVariantStr, CoreTag, CoreTagParseError, CoreTagView,
    Extension, ExtensionExt, ExtensionSingleton, ExtensionSingletonExt, ExtensionSingletonStr,
    ExtensionStr, ExtensionSubtag, ExtensionSubtagExt, ExtensionSubtagStr, ExtensionValueSubtag,
    ExtensionValueSubtagExt, ExtensionValueSubtagStr, HasCanonicalExtension,
    HasCanonicalExtensionSingleton, HasCanonicalExtensionSubtag, HasCanonicalExtensionValueSubtag,
    HasCanonicalLanguage, HasCanonicalPrivateExtension, HasCanonicalRegion, HasCanonicalScript,
    HasCanonicalSubtag, HasCanonicalSubtagList, HasCanonicalTransformFieldList,
    HasCanonicalTransformKey, HasCanonicalUnicodeKey, HasCanonicalVariant, HasCanonicalVariantList,
    HasRawExtension, HasRawExtensionSingleton, HasRawExtensionSubtag, HasRawExtensionValueSubtag,
    HasRawLanguage, HasRawPrivateExtension, HasRawRegion, HasRawScript, HasRawSubtag,
    HasRawSubtagList, HasRawTransformFieldList, HasRawTransformKey, HasRawUnicodeKey,
    HasRawVariant, HasRawVariantList, Language, LanguageExt, LanguageStr, PrivateExtension,
    PrivateExtensionExt, PrivateExtensionStr, RawExtension, RawExtensionSingleton,
    RawExtensionSingletonStr, RawExtensionStr, RawExtensionSubtag, RawExtensionSubtagStr,
    RawExtensionValueSubtag, RawExtensionValueSubtagStr, RawLanguage, RawLanguageStr,
    RawPrivateExtension, RawPrivateExtensionStr, RawRegion, RawRegionStr, RawScript, RawScriptStr,
    RawSubtag, RawSubtagList, RawSubtagListStr, RawSubtagStr, RawTransformFieldList,
    RawTransformFieldListStr, RawTransformKey, RawTransformKeyStr, RawUnicodeKey, RawUnicodeKeyStr,
    RawVariant, RawVariantList, RawVariantListStr, RawVariantStr, RefinedStrExt, Region, RegionExt,
    RegionStr, Script, ScriptExt, ScriptStr, Subtag, SubtagError, SubtagExt, SubtagList,
    SubtagListExt, SubtagListStr, SubtagStr, TransformFieldList, TransformFieldListStr,
    TransformKey, TransformKeyExt, TransformKeyStr, UnicodeKey, UnicodeKeyExt, UnicodeKeyStr,
    Variant, VariantExt, VariantList, VariantListExt, VariantListStr, VariantStr,
    const_parse_extension_singleton, const_parse_extension_subtag,
    const_parse_extension_value_subtag, const_parse_language, const_parse_region,
    const_parse_script, const_parse_subtag, const_parse_transform_key, const_parse_unicode_key,
    const_parse_variant, core_tag, parse_extension_singleton, parse_extension_subtag,
    parse_extension_value_subtag, parse_language, parse_region, parse_script, parse_subtag,
    parse_transform_key, parse_unicode_key, parse_variant,
};
pub use tag::{
    CanonicalExtensionList, CanonicalExtensionListStr, CanonicalLanguageId, CanonicalLanguageIdStr,
    CanonicalLanguageTag, CanonicalLanguageTagStr, CanonicalTagTail, CanonicalTagTailStr,
    CanonicalTransformExtension, CanonicalTransformExtensionStr, CanonicalUnicodeExtension,
    CanonicalUnicodeExtensionStr, ExtensionList, ExtensionListExt, ExtensionListStr,
    ExtensionsIter, GetCoreTag, GetExtensionList, GetLanguage, GetLanguageId, GetPrivateExtension,
    GetRegion, GetScript, GetTagTail, GetTransformExtension, GetUnicodeExtension, GetVariantList,
    HasCanonicalExtensionList, HasCanonicalLanguageHeader, HasCanonicalLanguageId,
    HasCanonicalLanguageTag, HasCanonicalTagTail, HasCanonicalTransformExtension,
    HasCanonicalUnicodeExtension, HasRawExtensionList, HasRawLanguageId, HasRawLanguageTag,
    HasRawTagTail, HasRawTransformExtension, HasRawUnicodeExtension, LanguageHeaderExt, LanguageId,
    LanguageIdExt, LanguageIdStr, LanguageTag, LanguageTagExt, LanguageTagStr, OtherExtensionsIter,
    RawExtensionList, RawExtensionListStr, RawExtensionsIter, RawLanguageId, RawLanguageIdStr,
    RawLanguageTag, RawLanguageTagStr, RawTagTail, RawTagTailStr, RawTransformExtension,
    RawTransformExtensionStr, RawTransformFieldsIter, RawUnicodeExtension, RawUnicodeExtensionStr,
    RawUnicodeKeywordsIter, TagTail, TagTailExt, TagTailStr, TransformExtension,
    TransformExtensionExt, TransformExtensionStr, TransformFieldsIter, UnicodeExtension,
    UnicodeExtensionExt, UnicodeExtensionStr, UnicodeKeywordsIter, const_parse_extension_list,
    const_parse_language_id, const_parse_language_tag, const_parse_tag_tail,
    const_parse_transform_extension, const_parse_unicode_extension, parse_raw_extension_list,
    parse_raw_language_id, parse_raw_language_tag, parse_raw_tag_tail,
    parse_raw_transform_extension, parse_raw_unicode_extension,
};
