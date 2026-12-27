//! View-anchored two-layer monotonic inheritance markers for registry validity (`HasValid*` strictly implies the corresponding `HasCanonical*`).

use fy_refine::pure::pred::PredOnView;
use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

use fy_i18n_lang_tag_core::subtag::{
    HasCanonicalLanguage, HasCanonicalLanguageView, HasCanonicalRegion, HasCanonicalRegionView,
    HasCanonicalScript, HasCanonicalScriptView, HasCanonicalTransformKey,
    HasCanonicalTransformKeyView, HasCanonicalUnicodeKey, HasCanonicalUnicodeKeyView,
    HasCanonicalVariant, HasCanonicalVariantList, HasCanonicalVariantListView,
    HasCanonicalVariantView,
};
use fy_i18n_lang_tag_core::tag::{
    HasCanonicalLanguageId, HasCanonicalLanguageIdView, HasCanonicalLanguageTag,
    HasCanonicalLanguageTagView, HasCanonicalTransformExtension,
    HasCanonicalTransformExtensionView, HasCanonicalUnicodeExtension,
    HasCanonicalUnicodeExtensionView,
};
use fy_i18n_lang_tag_core::{
    LanguageIdStr, LanguageStr, LanguageTagStr, RegionStr, ScriptStr, TransformExtensionStr,
    TransformKeyStr, UnicodeExtensionStr, UnicodeKeyStr, VariantListStr, VariantStr,
};

use super::predicates::{
    IsValidLanguage, IsValidLanguageId, IsValidLanguageTag, IsValidRegion, IsValidScript,
    IsValidTransformExtension, IsValidTransformKey, IsValidUnicodeExtension, IsValidUnicodeKey,
    IsValidVariant, IsValidVariantList,
};

mod sealed {
    use fy_refine::pure::pred::PredOnView;
    use fy_refine::pure::view::HasView;
    use fy_refine::subset::Subset;

    pub trait Sealed {}
    impl<P: PredOnView<C>, C: ?Sized + HasView> Sealed for Subset<P, C> {}
}

macro_rules! define_valid_markers {
    (
        $(
            $HasValidView:ident: $HasCanonView:path,
            $HasValid:ident: $HasCanon:path,
            $ValidPred:ty, $CanonStr:ty, $Label:literal;
        )+
    ) => {
        $(
            #[doc = concat!("View-level monotonic inheritance marker proving the underlying `str` satisfies the CLDR 49.1 registered-valid `", $Label, "` invariant.")]
            ///
            /// # Safety
            ///
            /// Sealed trait implemented only by views validated against CLDR 49.1 and outer `Subset` wrappers.
            pub unsafe trait $HasValidView: sealed::Sealed + $HasCanonView {}

            // SAFETY: Base case: `Subset<IsValid*, Canonical*Str>` statically proves the underlying canonical view satisfies the CLDR 49.1 registry validity invariant.
            unsafe impl $HasValidView for Subset<$ValidPred, $CanonStr> {}

            // SAFETY: Inductive step: any outer `Subset<P, V>` only narrows the value domain and monotonically preserves the registry validity proof.
            unsafe impl<P: PredOnView<V>, V: ?Sized + $HasValidView> $HasValidView for Subset<P, V> {}

            #[doc = concat!("Carrier-agnostic monotonic inheritance marker covering all CLDR 49.1 registered-valid `", $Label, "` carriers and any outer nested `Subset`.")]
            pub trait $HasValid: $HasCanon + HasView<View: $HasValidView> {}

            impl<T: ?Sized + HasView> $HasValid for T where T::View: $HasValidView {}
        )+
    };
}

define_valid_markers!(
    HasValidLanguageView: HasCanonicalLanguageView, HasValidLanguage: HasCanonicalLanguage,
        IsValidLanguage, LanguageStr, "Language";
    HasValidScriptView: HasCanonicalScriptView, HasValidScript: HasCanonicalScript,
        IsValidScript, ScriptStr, "Script";
    HasValidRegionView: HasCanonicalRegionView, HasValidRegion: HasCanonicalRegion,
        IsValidRegion, RegionStr, "Region";
    HasValidVariantView: HasCanonicalVariantView, HasValidVariant: HasCanonicalVariant,
        IsValidVariant, VariantStr, "Variant";
    HasValidVariantListView: HasCanonicalVariantListView, HasValidVariantList: HasCanonicalVariantList,
        IsValidVariantList, VariantListStr, "VariantList";
    HasValidUnicodeKeyView: HasCanonicalUnicodeKeyView, HasValidUnicodeKey: HasCanonicalUnicodeKey,
        IsValidUnicodeKey, UnicodeKeyStr, "UnicodeKey";
    HasValidUnicodeExtensionView: HasCanonicalUnicodeExtensionView, HasValidUnicodeExtension: HasCanonicalUnicodeExtension,
        IsValidUnicodeExtension, UnicodeExtensionStr, "UnicodeExtension";
    HasValidTransformKeyView: HasCanonicalTransformKeyView, HasValidTransformKey: HasCanonicalTransformKey,
        IsValidTransformKey, TransformKeyStr, "TransformKey";
    HasValidTransformExtensionView: HasCanonicalTransformExtensionView, HasValidTransformExtension: HasCanonicalTransformExtension,
        IsValidTransformExtension, TransformExtensionStr, "TransformExtension";
    HasValidLanguageTagView: HasCanonicalLanguageTagView, HasValidLanguageTag: HasCanonicalLanguageTag,
        IsValidLanguageTag, LanguageTagStr, "LanguageTag";
);

/// View-level monotonic inheritance marker proving the underlying `str` satisfies the CLDR 49.1 registered-valid `LanguageId` invariant
/// (monotonically implying [`HasValidLanguageTagView`], i.e. `ValidLanguageId` is a subset of `ValidLanguageTag`).
///
/// # Safety
///
/// Sealed trait implemented only by views validated with `IsValidLanguageId` and outer `Subset` wrappers.
pub unsafe trait HasValidLanguageIdView:
    sealed::Sealed + HasCanonicalLanguageIdView + HasValidLanguageTagView
{
}

// SAFETY: Every registered-valid `LanguageId` is a registered-valid `LanguageTag` without extensions.
unsafe impl HasValidLanguageTagView for Subset<IsValidLanguageId, LanguageIdStr> {}

// SAFETY: Base case: `Subset<IsValidLanguageId, LanguageIdStr>` statically proves the underlying canonical language ID passed registry validation.
unsafe impl HasValidLanguageIdView for Subset<IsValidLanguageId, LanguageIdStr> {}

// SAFETY: Inductive step: any outer `Subset<P, V>` only narrows the value domain and monotonically preserves the registry validity proof.
unsafe impl<P: PredOnView<V>, V: ?Sized + HasValidLanguageIdView> HasValidLanguageIdView
    for Subset<P, V>
{
}

/// Carrier-agnostic monotonic inheritance marker covering all CLDR 49.1 registered-valid `LanguageId` carriers and any outer nested `Subset`
/// (also implying [`HasValidLanguageTag`]).
pub trait HasValidLanguageId:
    HasCanonicalLanguageId + HasValidLanguageTag + HasView<View: HasValidLanguageIdView>
{
}

impl<T: ?Sized + HasView> HasValidLanguageId for T where T::View: HasValidLanguageIdView {}
