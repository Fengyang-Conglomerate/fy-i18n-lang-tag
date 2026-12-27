//! `fy-i18n-lang-tag-valid`: modern Unicode language tag registry validation,
//! Likely Subtags inference caching, semantic alias canonicalization, and knowledge-based
//! matching built on CLDR 49.1 and [`fy_i18n_lang_tag_core::fy_refine`] (`no_std`).

#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;

/// Re-export of the knowledge-free syntax core crate.
pub use fy_i18n_lang_tag_core as core;

pub mod canonicalize;
mod generated;
pub mod matching;
pub mod resolve;
pub mod validity;

pub use generated::{CLDR_VERSION, IANA_REGISTRY_DATE};

pub use matching::{
    KnowledgeFallbackIter, KnowledgeLanguageMatch, KnowledgeMatcher, KnowledgeRegionMatch,
    KnowledgeScore, KnowledgeScriptMatch, knowledge_fallback_chain,
    knowledge_fallback_chain_core_tag, parent_locale,
};

pub use canonicalize::{
    canonicalize_bcp47_language_tag, canonicalize_bcp47_language_tag_fixed, canonicalize_core_tag,
    canonicalize_language_tag, canonicalize_language_tag_fixed,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use canonicalize::{canonicalize_bcp47_language_tag_string, canonicalize_language_tag_string};

pub use resolve::{
    Resolution, ResolvedCoreTag, ResolvedLanguageTag, maximize_core_tag, maximize_language_tag,
    maximize_language_tag_fixed, minimize_core_tag, minimize_core_tag_favor_script,
    minimize_language_tag, minimize_language_tag_favor_script,
    minimize_language_tag_favor_script_fixed, minimize_language_tag_fixed,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use resolve::{
    maximize_language_tag_string, minimize_language_tag_favor_script_string,
    minimize_language_tag_string,
};

pub use validity::{
    HasValidLanguage, HasValidLanguageId, HasValidLanguageTag, HasValidRegion, HasValidScript,
    HasValidTransformExtension, HasValidTransformKey, HasValidUnicodeExtension, HasValidUnicodeKey,
    HasValidVariant, HasValidVariantList, IsValidCoreTag, IsValidLanguage, IsValidLanguageId,
    IsValidLanguageTag, IsValidRegion, IsValidScript, IsValidTransformExtension,
    IsValidTransformKey, IsValidUnicodeExtension, IsValidUnicodeKey, IsValidVariant,
    IsValidVariantList, SubtagValidityStatus, ValidCoreTag, ValidLanguage, ValidLanguageId,
    ValidLanguageIdStr, ValidLanguageStr, ValidLanguageTag, ValidLanguageTagStr, ValidRegion,
    ValidRegionStr, ValidScript, ValidScriptStr, ValidTransformExtension,
    ValidTransformExtensionStr, ValidTransformKey, ValidTransformKeyStr, ValidUnicodeExtension,
    ValidUnicodeExtensionStr, ValidUnicodeKey, ValidUnicodeKeyStr, ValidVariant, ValidVariantList,
    ValidVariantListStr, ValidVariantStr, ValidationError, ValidationErrorKind, VariantPrefixIssue,
    VariantPrefixIssuesIter, inspect_variant_prefixes, language_validity_status,
    region_validity_status, script_validity_status, subdivision_validity_status, validate_core_tag,
    validate_language, validate_language_fixed, validate_language_id, validate_language_id_fixed,
    validate_language_id_ref, validate_language_ref, validate_language_tag,
    validate_language_tag_fixed, validate_language_tag_ref, validate_region, validate_region_fixed,
    validate_region_ref, validate_script, validate_script_fixed, validate_script_ref,
    validate_transform_extension, validate_transform_extension_fixed,
    validate_transform_extension_ref, validate_transform_key, validate_transform_key_fixed,
    validate_transform_key_ref, validate_unicode_extension, validate_unicode_extension_fixed,
    validate_unicode_extension_ref, validate_unicode_key, validate_unicode_key_fixed,
    validate_unicode_key_ref, validate_variant, validate_variant_fixed, validate_variant_list,
    validate_variant_list_fixed, validate_variant_list_ref, validate_variant_ref,
    variant_validity_status,
};
