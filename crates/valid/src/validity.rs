//! CLDR 49.1 registry validity refinement hierarchy, read-only status queries, and advisory IANA variant `Prefix` diagnostics.

pub(crate) mod check;
mod error;
mod markers;
mod predicates;
mod prefix;
pub(crate) mod status;
mod types;

pub use error::{ValidationError, ValidationErrorKind};
pub use markers::{
    HasValidLanguage, HasValidLanguageId, HasValidLanguageIdView, HasValidLanguageTag,
    HasValidLanguageTagView, HasValidLanguageView, HasValidRegion, HasValidRegionView,
    HasValidScript, HasValidScriptView, HasValidTransformExtension, HasValidTransformExtensionView,
    HasValidTransformKey, HasValidTransformKeyView, HasValidUnicodeExtension,
    HasValidUnicodeExtensionView, HasValidUnicodeKey, HasValidUnicodeKeyView, HasValidVariant,
    HasValidVariantList, HasValidVariantListView, HasValidVariantView,
};
pub use predicates::{
    IsValidCoreTag, IsValidLanguage, IsValidLanguageId, IsValidLanguageTag, IsValidRegion,
    IsValidScript, IsValidTransformExtension, IsValidTransformKey, IsValidUnicodeExtension,
    IsValidUnicodeKey, IsValidVariant, IsValidVariantList,
};
pub use prefix::{VariantPrefixIssue, VariantPrefixIssuesIter, inspect_variant_prefixes};
pub use status::{
    SubtagValidityStatus, language_validity_status, region_validity_status, script_validity_status,
    subdivision_validity_status, variant_validity_status,
};
pub use types::{
    ValidCoreTag, ValidLanguage, ValidLanguageId, ValidLanguageIdStr, ValidLanguageStr,
    ValidLanguageTag, ValidLanguageTagStr, ValidRegion, ValidRegionStr, ValidScript,
    ValidScriptStr, ValidTransformExtension, ValidTransformExtensionStr, ValidTransformKey,
    ValidTransformKeyStr, ValidUnicodeExtension, ValidUnicodeExtensionStr, ValidUnicodeKey,
    ValidUnicodeKeyStr, ValidVariant, ValidVariantList, ValidVariantListStr, ValidVariantStr,
    validate_core_tag, validate_language, validate_language_fixed, validate_language_id,
    validate_language_id_fixed, validate_language_id_ref, validate_language_ref,
    validate_language_tag, validate_language_tag_fixed, validate_language_tag_ref, validate_region,
    validate_region_fixed, validate_region_ref, validate_script, validate_script_fixed,
    validate_script_ref, validate_transform_extension, validate_transform_extension_fixed,
    validate_transform_extension_ref, validate_transform_key, validate_transform_key_fixed,
    validate_transform_key_ref, validate_unicode_extension, validate_unicode_extension_fixed,
    validate_unicode_extension_ref, validate_unicode_key, validate_unicode_key_fixed,
    validate_unicode_key_ref, validate_variant, validate_variant_fixed, validate_variant_list,
    validate_variant_list_fixed, validate_variant_list_ref, validate_variant_ref,
};
