//! CLDR 49.1 registered-valid refined carrier aliases (`Valid*<C>` / `Valid*Str`) with zero-copy and `const` checked entry points.

use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

use fy_i18n_lang_tag_core::{
    CoreTag, DiagnosticOrigin, FixedAsciiStr, Language, LanguageId, LanguageIdStr, LanguageStr,
    LanguageTag, LanguageTagStr, Region, RegionStr, Script, ScriptStr, TransformExtension,
    TransformExtensionStr, TransformKey, TransformKeyStr, UnicodeExtension, UnicodeExtensionStr,
    UnicodeKey, UnicodeKeyStr, Variant, VariantList, VariantListStr, VariantStr,
};

use super::check::{
    check_language_bytes, check_language_id_bytes, check_language_tag_bytes, check_region_bytes,
    check_script_bytes, check_transform_extension_bytes, check_transform_key_bytes,
    check_unicode_extension_bytes, check_unicode_key_bytes, check_variant_bytes,
    check_variant_list_bytes,
};
use super::error::ValidationError;
use super::predicates::{
    IsValidCoreTag, IsValidLanguage, IsValidLanguageId, IsValidLanguageTag, IsValidRegion,
    IsValidScript, IsValidTransformExtension, IsValidTransformKey, IsValidUnicodeExtension,
    IsValidUnicodeKey, IsValidVariant, IsValidVariantList,
};

macro_rules! define_valid_aliases_and_validators {
    (
        $(
            $(#[$doc:meta])*
            $Valid:ident, $ValidStr:ident, $Canon:ident, $CanonStr:ident, $Pred:ty, $DefaultCap:literal,
            $val_fn:ident, $val_fixed_fn:ident, $val_ref_fn:ident, $check:path, $origin:expr;
        )+
    ) => {
        $(
            $(#[$doc])*
            pub type $Valid<C = FixedAsciiStr<$DefaultCap>> = Subset<$Pred, $Canon<C>>;

            #[doc = concat!("CLDR 49.1 registered-valid unsized string slice view type for `", stringify!($Valid), "`.")]
            pub type $ValidStr = Subset<$Pred, $CanonStr>;

            #[doc = concat!("Validates CLDR 49.1 registry validity of a canonical `", stringify!($Canon), "<C>` carrier and upgrades it to [`", stringify!($Valid), "`] with zero copies.")]
            ///
            /// # Errors
            ///
            /// Returns [`ValidationError`] with an exact span if any subtag is unregistered, deprecated, private-use, or reserved.
            pub fn $val_fn<C: HasView<View = str>>(
                value: $Canon<C>,
            ) -> Result<$Valid<C>, ValidationError> {
                $check(value.as_view().as_inner().as_bytes(), $origin)?;
                // SAFETY: `value` passed the CLDR 49.1 static-table validation strictly equivalent to `$Pred`.
                Ok(unsafe { Subset::from_val_unchecked(value) })
            }

            #[doc = concat!("Validates CLDR 49.1 registry validity of a fixed stack carrier `", stringify!($Canon), "<FixedAsciiStr<N>>` (usable in `const` contexts).")]
            ///
            /// # Errors
            ///
            /// Returns [`ValidationError`] with an exact span if CLDR 49.1 registry validation fails.
            pub const fn $val_fixed_fn<const N: usize>(
                value: $Canon<FixedAsciiStr<N>>,
            ) -> Result<$Valid<FixedAsciiStr<N>>, ValidationError> {
                if let Err(e) = $check(value.as_inner().as_bytes(), $origin) {
                    return Err(e);
                }
                // SAFETY: `value` passed the `const` CLDR 49.1 static-table validation strictly equivalent to `$Pred`.
                Ok(unsafe { Subset::from_val_unchecked(value) })
            }

            #[doc = concat!("Validates CLDR 49.1 registry validity of a borrowed canonical view `&", stringify!($CanonStr), "` with zero copies (usable in `const` contexts).")]
            ///
            /// # Errors
            ///
            /// Returns [`ValidationError`] with an exact span if CLDR 49.1 registry validation fails.
            pub const fn $val_ref_fn(value: &$CanonStr) -> Result<&$ValidStr, ValidationError> {
                if let Err(e) = $check(value.as_inner().as_bytes(), $origin) {
                    return Err(e);
                }
                // SAFETY: `value` passed the `const` CLDR 49.1 validation strictly equivalent to `$Pred`.
                Ok(unsafe { Subset::from_ref_unchecked(value) })
            }
        )+
    };
}

define_valid_aliases_and_validators!(
    /// CLDR 49.1 registered-valid primary language subtag (`#[repr(transparent)]`, 8 bytes by default).
    ValidLanguage, ValidLanguageStr, Language, LanguageStr, IsValidLanguage, 8,
        validate_language, validate_language_fixed, validate_language_ref, check_language_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid script subtag (`#[repr(transparent)]`, 4 bytes by default).
    ValidScript, ValidScriptStr, Script, ScriptStr, IsValidScript, 4,
        validate_script, validate_script_fixed, validate_script_ref, check_script_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid region subtag (`#[repr(transparent)]`, 3 bytes by default).
    ValidRegion, ValidRegionStr, Region, RegionStr, IsValidRegion, 3,
        validate_region, validate_region_fixed, validate_region_ref, check_region_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid variant subtag (`#[repr(transparent)]`, 8 bytes by default).
    ValidVariant, ValidVariantStr, Variant, VariantStr, IsValidVariant, 8,
        validate_variant, validate_variant_fixed, validate_variant_ref, check_variant_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid variant list (`#[repr(transparent)]`, 32 bytes by default).
    ValidVariantList, ValidVariantListStr, VariantList, VariantListStr, IsValidVariantList, 32,
        validate_variant_list, validate_variant_list_fixed, validate_variant_list_ref, check_variant_list_bytes, DiagnosticOrigin::VariantList;

    /// CLDR 49.1 registered-valid Unicode `-u-` extension key (`#[repr(transparent)]`, 2 bytes by default).
    ValidUnicodeKey, ValidUnicodeKeyStr, UnicodeKey, UnicodeKeyStr, IsValidUnicodeKey, 2,
        validate_unicode_key, validate_unicode_key_fixed, validate_unicode_key_ref, check_unicode_key_bytes, DiagnosticOrigin::UnicodeExtension;

    /// CLDR 49.1 registered-valid Unicode `-u-` extension (`#[repr(transparent)]`, 32 bytes by default).
    ValidUnicodeExtension, ValidUnicodeExtensionStr, UnicodeExtension, UnicodeExtensionStr, IsValidUnicodeExtension, 32,
        validate_unicode_extension, validate_unicode_extension_fixed, validate_unicode_extension_ref, check_unicode_extension_bytes, DiagnosticOrigin::UnicodeExtension;

    /// CLDR 49.1 registered-valid Transform `-t-` extension key (`#[repr(transparent)]`, 2 bytes by default).
    ValidTransformKey, ValidTransformKeyStr, TransformKey, TransformKeyStr, IsValidTransformKey, 2,
        validate_transform_key, validate_transform_key_fixed, validate_transform_key_ref, check_transform_key_bytes, DiagnosticOrigin::TransformExtension;

    /// CLDR 49.1 registered-valid Transform `-t-` extension (`#[repr(transparent)]`, 32 bytes by default).
    ValidTransformExtension, ValidTransformExtensionStr, TransformExtension, TransformExtensionStr, IsValidTransformExtension, 32,
        validate_transform_extension, validate_transform_extension_fixed, validate_transform_extension_ref, check_transform_extension_bytes, DiagnosticOrigin::TransformExtension;

    /// CLDR 49.1 registered-valid modern language ID (`#[repr(transparent)]`, 32 bytes by default).
    ValidLanguageId, ValidLanguageIdStr, LanguageId, LanguageIdStr, IsValidLanguageId, 32,
        validate_language_id, validate_language_id_fixed, validate_language_id_ref, check_language_id_bytes, DiagnosticOrigin::LanguageId;

    /// CLDR 49.1 registered-valid full modern language tag (`#[repr(transparent)]`, strictly 32 bytes by default).
    ValidLanguageTag, ValidLanguageTagStr, LanguageTag, LanguageTagStr, IsValidLanguageTag, 32,
        validate_language_tag, validate_language_tag_fixed, validate_language_tag_ref, check_language_tag_bytes, DiagnosticOrigin::Input;
);

/// CLDR 49.1 registered-valid compact core triple (`#[repr(transparent)]`, strictly 17 bytes, `Copy`).
pub type ValidCoreTag = Subset<IsValidCoreTag, CoreTag>;

/// Validates CLDR 49.1 registry validity of a [`CoreTag`] and upgrades it to [`ValidCoreTag`] at zero cost (`const`).
///
/// # Errors
///
/// Returns [`ValidationError`] if the primary language, optional script, or optional region fails CLDR 49.1 registry validation.
pub const fn validate_core_tag(core: CoreTag) -> Result<ValidCoreTag, ValidationError> {
    if let Err(e) = check_language_bytes(
        core.language().as_inner().as_bytes(),
        DiagnosticOrigin::Input,
    ) {
        return Err(ValidationError::without_span(e.kind));
    }
    if let Some(script) = core.script()
        && let Err(e) = check_script_bytes(script.as_inner().as_bytes(), DiagnosticOrigin::Input)
    {
        return Err(ValidationError::without_span(e.kind));
    }
    if let Some(region) = core.region()
        && let Err(e) = check_region_bytes(region.as_inner().as_bytes(), DiagnosticOrigin::Input)
    {
        return Err(ValidationError::without_span(e.kind));
    }
    // SAFETY: The primary language, script, and region of `core` all passed CLDR 49.1 validation, strictly satisfying `IsValidCoreTag`.
    Ok(unsafe { Subset::from_val_unchecked(core) })
}
