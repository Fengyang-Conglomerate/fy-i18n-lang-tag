//! Dependent refinement predicates (`IsValid*`) for CLDR 49.1, anchored directly on canonical `core` view types so they cannot be misused on unvalidated strings.

use fy_refine::pure::func::PureFunc;
use fy_refine::pure::pred::AutoNot;

use fy_i18n_lang_tag_core::{
    CoreTagView, DiagnosticOrigin, LanguageIdStr, LanguageStr, LanguageTagStr, RegionStr,
    ScriptStr, TransformExtensionStr, TransformKeyStr, UnicodeExtensionStr, UnicodeKeyStr,
    VariantListStr, VariantStr, core_tag,
};

use super::check::{
    check_language_bytes, check_language_id_bytes, check_language_tag_bytes, check_region_bytes,
    check_script_bytes, check_transform_extension_bytes, check_transform_key_bytes,
    check_unicode_extension_bytes, check_unicode_key_bytes, check_variant_bytes,
    check_variant_list_bytes,
};

macro_rules! define_valid_str_pred {
    (
        $(
            $(#[$doc:meta])*
            pub struct $Pred:ident on $View:ty => $check:path, $origin:expr;
        )+
    ) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
            pub struct $Pred;

            impl AutoNot for $Pred {}

            // SAFETY: Only queries compile-time frozen CLDR 49.1 read-only static tables and pure view bytes; always terminates deterministically with no side effects.
            unsafe impl<'a> PureFunc<&'a $View> for $Pred {
                type Output = bool;

                #[inline]
                fn call(input: &'a $View) -> bool {
                    $check(input.as_inner().as_bytes(), $origin).is_ok()
                }
            }
        )+
    };
}

define_valid_str_pred!(
    /// CLDR 49.1 registered-valid primary language predicate (`Regular | Special | Unknown`; rejects deprecated/private-use/reserved codes).
    pub struct IsValidLanguage on LanguageStr => check_language_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid script predicate (`Regular | Special | Unknown`; rejects deprecated/private-use/reserved codes).
    pub struct IsValidScript on ScriptStr => check_script_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid region predicate (`Regular | Special | Macroregion | Unknown`; rejects deprecated/private-use/reserved codes).
    pub struct IsValidRegion on RegionStr => check_region_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid variant predicate (`Regular`; rejects deprecated variants).
    pub struct IsValidVariant on VariantStr => check_variant_bytes, DiagnosticOrigin::Input;

    /// CLDR 49.1 registered-valid variant list predicate (every variant is registered and valid).
    pub struct IsValidVariantList on VariantListStr => check_variant_list_bytes, DiagnosticOrigin::VariantList;

    /// CLDR 49.1 registered-valid Unicode `-u-` extension key predicate (registered and not deprecated).
    pub struct IsValidUnicodeKey on UnicodeKeyStr => check_unicode_key_bytes, DiagnosticOrigin::UnicodeExtension;

    /// CLDR 49.1 registered-valid Unicode `-u-` extension predicate (all keys and values conform to CLDR 49.1 registry rules and are not deprecated).
    pub struct IsValidUnicodeExtension on UnicodeExtensionStr => check_unicode_extension_bytes, DiagnosticOrigin::UnicodeExtension;

    /// CLDR 49.1 registered-valid Transform `-t-` extension key predicate (registered and not deprecated).
    pub struct IsValidTransformKey on TransformKeyStr => check_transform_key_bytes, DiagnosticOrigin::TransformExtension;

    /// CLDR 49.1 registered-valid Transform `-t-` extension predicate (`tlang` and all `tkey`/`tvalue` entries conform to CLDR 49.1 registry rules).
    pub struct IsValidTransformExtension on TransformExtensionStr => check_transform_extension_bytes, DiagnosticOrigin::TransformExtension;

    /// CLDR 49.1 registered-valid language ID predicate (language, script, region, and all variants are registered and valid).
    pub struct IsValidLanguageId on LanguageIdStr => check_language_id_bytes, DiagnosticOrigin::LanguageId;

    /// CLDR 49.1 registered-valid full language tag predicate (primary ID, `-u-`, and `-t-` are registered and valid; other standard extensions and `-x-` pass through).
    pub struct IsValidLanguageTag on LanguageTagStr => check_language_tag_bytes, DiagnosticOrigin::Input;
);

/// Dependent refinement predicate proving a [`CoreTag`](fy_i18n_lang_tag_core::CoreTag) is registered and valid in CLDR 49.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IsValidCoreTag;

impl AutoNot for IsValidCoreTag {}

// SAFETY: Only queries compile-time frozen CLDR 49.1 read-only static tables on canonical subtags inside `CoreTagView`; always terminates with no side effects.
unsafe impl<'a> PureFunc<&'a CoreTagView> for IsValidCoreTag {
    type Output = bool;

    #[inline]
    fn call(input: &'a CoreTagView) -> bool {
        let lang = core_tag::Language::call(input);
        if check_language_bytes(lang.as_inner().as_bytes(), DiagnosticOrigin::Input).is_err() {
            return false;
        }
        if let Some(script) = core_tag::Script::call(input).as_view()
            && check_script_bytes(script.as_inner().as_bytes(), DiagnosticOrigin::Input).is_err()
        {
            return false;
        }
        if let Some(region) = core_tag::Region::call(input).as_view()
            && check_region_bytes(region.as_inner().as_bytes(), DiagnosticOrigin::Input).is_err()
        {
            return false;
        }
        true
    }
}
