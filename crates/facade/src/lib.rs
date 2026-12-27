//! `fy-i18n-lang-tag`: a `no_std` refinement-type library for language and locale tags
//! built on [`fy_refine`] and modern Unicode UTS #35 (`unicode_bcp47_locale_id` / CLDR 49.1).

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Re-export of the underlying refinement framework.
pub use fy_refine;

/// Knowledge-free syntax core module.
pub use fy_i18n_lang_tag_core as core;

/// Re-exports of carrier, grammar predicate, parse diagnostic, subtag, tag, normalization, structural matching, RFC 4647 range, and legacy compatibility modules.
pub use fy_i18n_lang_tag_core::{
    carrier, grammar, legacy, matching, normalize, parse, range, subtag, tag,
};

/// Re-export of optional lenient normalizing `serde` deserialization adapters.
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub use fy_i18n_lang_tag_core::serde_normalize;

/// Commonly used knowledge-free domain types, core monotonic inheritance markers, errors,
/// high-frequency parsing/composition/matching functions, and field projections.
///
/// Additional fine-grained `Raw*` / `Canonical*` aliases, full subtag monotonic markers,
/// `const_parse_*` helpers, and explicit workspace entry points are available in their
/// respective submodules ([`subtag`], [`tag`], [`range`], [`normalize`], [`legacy`], [`core`]).
pub use fy_i18n_lang_tag_core::{
    BasicFilterIter, BasicLanguageRange, BasicLanguageRangeExt, BasicLanguageRangeStr,
    BasicLookupStepsIter, CapacityError, CoreTag, CoreTagParseError, CoreTagView, DiagnosticOrigin,
    DiagnosticSpan, ExtendedFilterIter, ExtendedLanguageRange, ExtendedLanguageRangeExt,
    ExtendedLanguageRangeStr, Extension, ExtensionExt, ExtensionList, ExtensionListExt,
    ExtensionListStr, ExtensionMatchScore, ExtensionSingleton, ExtensionSingletonExt,
    ExtensionSingletonStr, ExtensionStr, ExtensionSubtag, ExtensionSubtagExt, ExtensionSubtagStr,
    ExtensionValueSubtag, ExtensionValueSubtagExt, ExtensionValueSubtagStr, ExtensionsIter,
    FixedAsciiError, FixedAsciiStr, GetCoreTag, GetExtensionList, GetLanguage, GetLanguageId,
    GetPrivateExtension, GetRegion, GetScript, GetTagTail, GetTransformExtension,
    GetUnicodeExtension, GetVariantList, HasCanonicalLanguageHeader, HasCanonicalLanguageId,
    HasCanonicalLanguageTag, Language, LanguageExt, LanguageHeaderExt, LanguageId, LanguageIdExt,
    LanguageIdStr, LanguageMatcher, LanguageStr, LanguageTag, LanguageTagExt, LanguageTagStr,
    MatchResult, NormalizationError, NormalizationSlot, OtherExtensionsIter, ParseError,
    ParseErrorKind, PreferenceStrategy, PriorityMatchResult, PrivateExtension, PrivateExtensionExt,
    PrivateExtensionStr, RangeError, RangeErrorKind, RangeParseError, RefinedStrExt, Region,
    RegionExt, RegionStr, Script, ScriptExt, ScriptStr, StructuralCoreFallbackIter,
    StructuralFallbackIter, StructuralMatcher, StructuralScore, Subtag, SubtagError, SubtagExt,
    SubtagList, SubtagListExt, SubtagListStr, SubtagMatchLevel, SubtagStr, TagError, TagTail,
    TagTailExt, TagTailStr, TransformExtension, TransformExtensionExt, TransformExtensionStr,
    TransformFieldList, TransformFieldListStr, TransformFieldsIter, TransformKey, TransformKeyExt,
    TransformKeyStr, UnicodeExtension, UnicodeExtensionExt, UnicodeExtensionStr, UnicodeKey,
    UnicodeKeyExt, UnicodeKeyStr, UnicodeKeywordsIter, Variant, VariantExt, VariantList,
    VariantListExt, VariantListStr, VariantMatchScore, VariantStr, WorkspaceError, basic_filter,
    basic_lookup, basic_lookup_steps, basic_lookup_with_default, basic_range_matches,
    compose_language_tag, compose_language_tag_fixed, core_tag, extended_filter,
    extended_range_matches, extended_range_to_basic_range, from_bcp47_language_tag,
    from_cldr_language_tag, language_id_from_core_tag, language_tag_from_core_tag,
    parse_basic_language_range, parse_extended_language_range, parse_extension_list,
    parse_language, parse_language_id, parse_language_id_fixed, parse_language_tag,
    parse_language_tag_fixed, parse_region, parse_script, parse_tag_tail,
    parse_transform_extension, parse_unicode_extension, parse_variant, strip_tag_tail,
    structural_fallback_chain, structural_fallback_chain_core_tag, to_cldr_language_tag,
    to_cldr_language_tag_fixed, with_core_tag, with_core_tag_fixed, with_tag_tail,
    with_tag_tail_fixed,
};

/// Heap/SSO carriers and high-frequency parsing, composition, and filtering functions enabled by `alloc`.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use fy_i18n_lang_tag_core::{
    SmallAscii, basic_filter_vec, compose_language_tag_string, extended_filter_vec,
    from_bcp47_language_tag_string, from_cldr_language_tag_string, parse_basic_language_range_cow,
    parse_basic_language_range_string, parse_extended_language_range_cow,
    parse_extended_language_range_string, parse_language_id_arc, parse_language_id_box,
    parse_language_id_cow, parse_language_id_small, parse_language_id_string,
    parse_language_tag_arc, parse_language_tag_box, parse_language_tag_cow,
    parse_language_tag_small, parse_language_tag_string, to_cldr_language_tag_string,
    with_core_tag_string, with_tag_tail_string,
};

/// Re-export of the CLDR 49.1 registry validity and linguistic knowledge crate.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
pub use fy_i18n_lang_tag_valid as valid;

/// Re-exports of CLDR 49.1 knowledge submodules (semantic canonicalization, Likely Subtags resolution cache, and registry validity).
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
pub use fy_i18n_lang_tag_valid::{canonicalize, resolve, validity};

/// High-frequency re-exports for CLDR 49.1 registry validity, Likely Subtags resolution caching,
/// semantic alias canonicalization, and knowledge-based matching.
///
/// Additional fine-grained `IsValid*` / `HasValid*` predicate markers and component-level
/// `validate_*_fixed` / `validate_*_ref` functions are available in [`validity`] or [`valid`].
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
pub use fy_i18n_lang_tag_valid::{
    CLDR_VERSION, HasValidLanguageId, HasValidLanguageTag, IANA_REGISTRY_DATE,
    KnowledgeFallbackIter, KnowledgeLanguageMatch, KnowledgeMatcher, KnowledgeRegionMatch,
    KnowledgeScore, KnowledgeScriptMatch, Resolution, ResolvedCoreTag, ResolvedLanguageTag,
    SubtagValidityStatus, ValidCoreTag, ValidLanguage, ValidLanguageId, ValidLanguageIdStr,
    ValidLanguageStr, ValidLanguageTag, ValidLanguageTagStr, ValidRegion, ValidRegionStr,
    ValidScript, ValidScriptStr, ValidTransformExtension, ValidTransformExtensionStr,
    ValidTransformKey, ValidTransformKeyStr, ValidUnicodeExtension, ValidUnicodeExtensionStr,
    ValidUnicodeKey, ValidUnicodeKeyStr, ValidVariant, ValidVariantList, ValidVariantListStr,
    ValidVariantStr, ValidationError, ValidationErrorKind, VariantPrefixIssue,
    VariantPrefixIssuesIter, canonicalize_bcp47_language_tag, canonicalize_core_tag,
    canonicalize_language_tag, inspect_variant_prefixes, knowledge_fallback_chain,
    knowledge_fallback_chain_core_tag, language_validity_status, maximize_core_tag,
    maximize_language_tag, minimize_core_tag, minimize_core_tag_favor_script,
    minimize_language_tag, minimize_language_tag_favor_script, parent_locale,
    region_validity_status, script_validity_status, subdivision_validity_status, validate_core_tag,
    validate_language, validate_language_id, validate_language_tag, validate_language_tag_fixed,
    validate_language_tag_ref, validate_region, validate_script, validate_transform_extension,
    validate_transform_key, validate_unicode_extension, validate_unicode_key, validate_variant,
    validate_variant_list, variant_validity_status,
};

/// Heap-carrier maximization, minimization, and semantic alias canonicalization functions enabled by `valid` + `alloc`.
#[cfg(all(feature = "valid", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(all(feature = "valid", feature = "alloc"))))]
pub use fy_i18n_lang_tag_valid::{
    canonicalize_bcp47_language_tag_string, canonicalize_language_tag_string,
    maximize_language_tag_string, minimize_language_tag_favor_script_string,
    minimize_language_tag_string,
};

/// Compile-time checked literal procedural macro module.
///
/// All macros require source literals in strict canonical UTS #35 form and expand into safe
/// `const { ... }` re-validation expressions:
///
/// ```compile_fail
/// use fy_i18n_lang_tag::language_tag;
/// let _ = language_tag!("ZH-hans-cn");
/// ```
///
/// ```compile_fail
/// use fy_i18n_lang_tag::language_tag;
/// let _ = language_tag!("zh_CN");
/// ```
///
/// ```compile_fail
/// use fy_i18n_lang_tag::language_tag;
/// let _ = language_tag!("zh-Hans-CN", 5);
/// ```
#[cfg(feature = "macro")]
#[cfg_attr(docsrs, doc(cfg(feature = "macro")))]
pub use fy_i18n_lang_tag_macro as macros;

/// Pure-syntax compile-time checked literal procedural macros (no `valid` feature, zero CLDR data tables).
#[cfg(feature = "macro")]
#[cfg_attr(docsrs, doc(cfg(feature = "macro")))]
pub use fy_i18n_lang_tag_macro::{
    basic_language_range, basic_language_range_str, core_tag, extended_language_range,
    extended_language_range_str, language, language_id, language_id_str, language_tag,
    language_tag_str, region, script, tag_tail_str, transform_key, transform_key_str, unicode_key,
    unicode_key_str, variant,
};

/// CLDR 49.1 registry-validated compile-time literal procedural macros (requires `valid-macro`).
///
/// Rejects deprecated, unregistered, or region/`-u-sd-` subdivision-conflicting tags at compile time:
///
/// ```compile_fail
/// use fy_i18n_lang_tag::valid_language_tag;
/// let _ = valid_language_tag!("iw");
/// ```
///
/// ```compile_fail
/// use fy_i18n_lang_tag::valid_language_tag;
/// let _ = valid_language_tag!("zzz");
/// ```
///
/// ```compile_fail
/// use fy_i18n_lang_tag::valid_language_tag;
/// let _ = valid_language_tag!("en-u-ca");
/// ```
///
/// ```compile_fail
/// use fy_i18n_lang_tag::valid_language_tag;
/// let _ = valid_language_tag!("en-CA-u-sd-gbsct");
/// ```
#[cfg(feature = "valid-macro")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid-macro")))]
pub use fy_i18n_lang_tag_macro::{
    valid_core_tag, valid_language, valid_language_id, valid_language_id_str, valid_language_tag,
    valid_language_tag_str, valid_region, valid_script, valid_transform_key, valid_unicode_key,
    valid_variant,
};

/// Conflict-free prelude exporting core domain types, extension traits, matchers, and compile-time macros without leaking projection modules into the type namespace.
pub mod prelude {
    pub use fy_refine::subset::Subset;

    pub use crate::{
        BasicLanguageRange, BasicLanguageRangeExt, BasicLanguageRangeStr, CoreTag,
        ExtendedLanguageRange, ExtendedLanguageRangeExt, ExtendedLanguageRangeStr, Extension,
        ExtensionExt, ExtensionList, ExtensionListExt, ExtensionListStr, ExtensionSingleton,
        ExtensionSingletonExt, ExtensionSingletonStr, ExtensionStr, ExtensionSubtag,
        ExtensionSubtagExt, ExtensionSubtagStr, ExtensionValueSubtag, ExtensionValueSubtagExt,
        ExtensionValueSubtagStr, FixedAsciiStr, Language, LanguageExt, LanguageHeaderExt,
        LanguageId, LanguageIdExt, LanguageIdStr, LanguageMatcher, LanguageStr, LanguageTag,
        LanguageTagExt, LanguageTagStr, PreferenceStrategy, PrivateExtension, PrivateExtensionExt,
        PrivateExtensionStr, RefinedStrExt, Region, RegionExt, RegionStr, Script, ScriptExt,
        ScriptStr, StructuralMatcher, Subtag, SubtagExt, SubtagList, SubtagListExt, SubtagListStr,
        SubtagStr, TagTail, TagTailExt, TagTailStr, TransformExtension, TransformExtensionExt,
        TransformExtensionStr, TransformKey, TransformKeyExt, TransformKeyStr, UnicodeExtension,
        UnicodeExtensionExt, UnicodeExtensionStr, UnicodeKey, UnicodeKeyExt, UnicodeKeyStr,
        Variant, VariantExt, VariantList, VariantListExt, VariantListStr, VariantStr,
    };

    #[cfg(feature = "valid")]
    #[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
    pub use crate::{
        KnowledgeMatcher, Resolution, ResolvedCoreTag, ResolvedLanguageTag, ValidCoreTag,
        ValidLanguage, ValidLanguageId, ValidLanguageIdStr, ValidLanguageStr, ValidLanguageTag,
        ValidLanguageTagStr, ValidRegion, ValidRegionStr, ValidScript, ValidScriptStr,
        ValidTransformExtension, ValidTransformExtensionStr, ValidTransformKey,
        ValidTransformKeyStr, ValidUnicodeExtension, ValidUnicodeExtensionStr, ValidUnicodeKey,
        ValidUnicodeKeyStr, ValidVariant, ValidVariantList, ValidVariantListStr, ValidVariantStr,
    };

    // Re-export directly from the proc-macro crate so `core_tag` does not also import the `crate::core_tag` projection module into the type/module namespace.
    #[cfg(feature = "macro")]
    #[cfg_attr(docsrs, doc(cfg(feature = "macro")))]
    pub use fy_i18n_lang_tag_macro::{
        basic_language_range, basic_language_range_str, core_tag, extended_language_range,
        extended_language_range_str, language, language_id, language_id_str, language_tag,
        language_tag_str, region, script, tag_tail_str, transform_key, transform_key_str,
        unicode_key, unicode_key_str, variant,
    };

    #[cfg(feature = "valid-macro")]
    #[cfg_attr(docsrs, doc(cfg(feature = "valid-macro")))]
    pub use fy_i18n_lang_tag_macro::{
        valid_core_tag, valid_language, valid_language_id, valid_language_id_str,
        valid_language_tag, valid_language_tag_str, valid_region, valid_script,
        valid_transform_key, valid_unicode_key, valid_variant,
    };
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use crate::{parse_language, parse_language_tag, parse_region, parse_script};

    #[test]
    fn facade_smoke() {
        let core = CoreTag::new(
            parse_language("ZH").expect("valid language"),
            Some(parse_script("HANS").expect("valid script")),
            Some(parse_region("cn").expect("valid region")),
        );
        assert_eq!(core.language().as_str(), "zh");
        assert_eq!(core.script().map(|s| s.as_str().len()), Some(4));
        assert_eq!(core.region().map(|r| r.is_numeric_region()), Some(false));

        let tag = parse_language_tag("ZH-hans-cn-u-co-phonebk-kn-true").expect("valid tag");
        assert_eq!(tag.as_str(), "zh-Hans-CN-u-co-phonebk-kn");
        assert_eq!(tag.core_tag(), core);
        assert_eq!(
            tag.unicode_extension().map(RefinedStrExt::as_str),
            Some("u-co-phonebk-kn")
        );
    }
}
