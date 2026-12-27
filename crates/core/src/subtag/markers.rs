//! View-anchored two-layer monotonic inheritance marker traits (`HasRaw<Concept>` <- `HasCanonical<Concept>`).
//!
//! # Architecture
//!
//! Following `fy-refine`'s orthogonal two-axis peeling protocol:
//! 1. View-layer markers (`Has*View`) anchor on the concrete root view `Subset<Pred, str>` and use the inductive
//!    blanket `impl<P, V: Has*View> Has*View for Subset<P, V>` to support arbitrary outer refinement layers
//!    (completely avoiding `E0119` coherence overlaps between generic carriers and the inductive step).
//! 2. Consumer-layer markers (`Has*`) cover any `T: ?Sized + HasView<View: Has*View>`, seamlessly piercing
//!    `str`, `&str`, `FixedAsciiStr<N>`, `String`, `Box<str>`, `Arc<str>`, `Rc<str>`, `Cow<'_, str>`,
//!    and downstream custom refinements such as `Subset<UserRule, ValidLanguage<C>>`.

use fy_refine::pure::pred::PredOnView;
use fy_refine::pure::ty::HasBase;
use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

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

mod sealed {
    use fy_refine::pure::pred::PredOnView;
    use fy_refine::pure::view::HasView;
    use fy_refine::subset::Subset;

    pub trait Sealed {}
    impl<P: PredOnView<C>, C: ?Sized + HasView> Sealed for Subset<P, C> {}
}

macro_rules! define_paired_markers {
    (
        $(
            $HasRawView:ident, $HasCanonView:ident, $HasRaw:ident, $HasCanon:ident,
            $RawPred:ty, $CanonPred:ty, $Label:literal;
        )+
    ) => {
        $(
            #[doc = concat!("View-layer monotonic inheritance marker proving the underlying `str` satisfies the well-formed `", $Label, "` grammar invariant.")]
            ///
            /// # Safety
            ///
            /// Sealed trait implemented only for views proved by the corresponding grammar predicate and outer `Subset` wrappers.
            pub unsafe trait $HasRawView: sealed::Sealed + HasBase<Base = str> + HasView {}

            #[doc = concat!("View-layer monotonic inheritance marker proving the underlying `str` satisfies the UTS #35 canonical `", $Label, "` invariant.")]
            ///
            /// # Safety
            ///
            /// Sealed trait implemented only for views proved by the corresponding canonical predicate and outer `Subset` wrappers.
            pub unsafe trait $HasCanonView: $HasRawView {}

            // SAFETY: Base case 1: `Subset<IsRaw*, str>` statically proves the underlying `str` satisfies the well-formed raw grammar.
            unsafe impl $HasRawView for Subset<$RawPred, str> {}

            // SAFETY: Base case 2: canonical grammar is a subset of well-formed raw grammar.
            unsafe impl $HasRawView for Subset<$CanonPred, str> {}

            // SAFETY: Base case 3: `Subset<IsCanonical*, str>` statically proves the underlying `str` satisfies the canonical grammar.
            unsafe impl $HasCanonView for Subset<$CanonPred, str> {}

            // SAFETY: Inductive step: any outer `Subset<P, V>` only narrows the domain, monotonically preserving the inner well-formed proof.
            unsafe impl<P: PredOnView<V>, V: ?Sized + $HasRawView> $HasRawView for Subset<P, V> {}

            // SAFETY: Inductive step: any outer `Subset<P, V>` only narrows the domain, monotonically preserving the inner canonical proof.
            unsafe impl<P: PredOnView<V>, V: ?Sized + $HasCanonView> $HasCanonView for Subset<P, V> {}

            #[doc = concat!("Carrier-agnostic monotonic inheritance marker covering all well-formed or stronger refined `", $Label, "` carriers (including downstream nested `Subset`s).")]
            pub trait $HasRaw: HasView<View: $HasRawView> {}

            impl<T: ?Sized + HasView> $HasRaw for T where T::View: $HasRawView {}

            #[doc = concat!("Carrier-agnostic monotonic inheritance marker covering all canonical or stronger refined `", $Label, "` carriers (including `Valid*` and downstream nested `Subset`s).")]
            pub trait $HasCanon: $HasRaw + HasView<View: $HasCanonView> {}

            impl<T: ?Sized + HasView> $HasCanon for T where T::View: $HasCanonView {}
        )+
    };
}

define_paired_markers!(
    HasRawLanguageView, HasCanonicalLanguageView, HasRawLanguage, HasCanonicalLanguage,
        IsRawLanguage, IsCanonicalLanguage, "Language";
    HasRawScriptView, HasCanonicalScriptView, HasRawScript, HasCanonicalScript,
        IsRawScript, IsCanonicalScript, "Script";
    HasRawRegionView, HasCanonicalRegionView, HasRawRegion, HasCanonicalRegion,
        IsRawRegion, IsCanonicalRegion, "Region";
    HasRawVariantView, HasCanonicalVariantView, HasRawVariant, HasCanonicalVariant,
        IsRawVariant, IsCanonicalVariant, "Variant";
    HasRawSubtagView, HasCanonicalSubtagView, HasRawSubtag, HasCanonicalSubtag,
        IsRawSubtag, IsCanonicalSubtag, "Subtag";
    HasRawExtensionSingletonView, HasCanonicalExtensionSingletonView, HasRawExtensionSingleton, HasCanonicalExtensionSingleton,
        IsRawExtensionSingleton, IsCanonicalExtensionSingleton, "ExtensionSingleton";
    HasRawExtensionSubtagView, HasCanonicalExtensionSubtagView, HasRawExtensionSubtag, HasCanonicalExtensionSubtag,
        IsRawExtensionSubtag, IsCanonicalExtensionSubtag, "ExtensionSubtag";
    HasRawExtensionValueSubtagView, HasCanonicalExtensionValueSubtagView, HasRawExtensionValueSubtag, HasCanonicalExtensionValueSubtag,
        IsRawExtensionValueSubtag, IsCanonicalExtensionValueSubtag, "ExtensionValueSubtag";
    HasRawUnicodeKeyView, HasCanonicalUnicodeKeyView, HasRawUnicodeKey, HasCanonicalUnicodeKey,
        IsRawUnicodeKey, IsCanonicalUnicodeKey, "UnicodeKey";
    HasRawTransformKeyView, HasCanonicalTransformKeyView, HasRawTransformKey, HasCanonicalTransformKey,
        IsRawTransformKey, IsCanonicalTransformKey, "TransformKey";
    HasRawSubtagListView, HasCanonicalSubtagListView, HasRawSubtagList, HasCanonicalSubtagList,
        IsRawSubtagList, IsCanonicalSubtagList, "SubtagList";
    HasRawVariantListView, HasCanonicalVariantListView, HasRawVariantList, HasCanonicalVariantList,
        IsRawVariantList, IsCanonicalVariantList, "VariantList";
    HasRawExtensionView, HasCanonicalExtensionView, HasRawExtension, HasCanonicalExtension,
        IsRawExtension, IsCanonicalExtension, "Extension";
    HasRawPrivateExtensionView, HasCanonicalPrivateExtensionView, HasRawPrivateExtension, HasCanonicalPrivateExtension,
        IsRawPrivateExtension, IsCanonicalPrivateExtension, "PrivateExtension";
    HasRawTransformFieldListView, HasCanonicalTransformFieldListView, HasRawTransformFieldList, HasCanonicalTransformFieldList,
        IsRawTransformFieldList, IsCanonicalTransformFieldList, "TransformFieldList";
);

/// View-layer monotonic inheritance marker proving the underlying `str` satisfies the well-formed Unicode `-u-` internal subtag sequence grammar.
///
/// # Safety
///
/// Sealed trait implemented only for views proved by [`IsRawUnicodeSubtagList`] and outer `Subset` wrappers.
pub unsafe trait HasRawUnicodeSubtagListView:
    sealed::Sealed + HasBase<Base = str> + HasView
{
}

// SAFETY: `Subset<IsRawUnicodeSubtagList, str>` statically proves the underlying `str` satisfies well-formed `-u-` internal subtag sequence grammar.
unsafe impl HasRawUnicodeSubtagListView for Subset<IsRawUnicodeSubtagList, str> {}

// SAFETY: Any outer `Subset<P, V>` only narrows the domain, monotonically preserving the inner proof.
unsafe impl<P: PredOnView<V>, V: ?Sized + HasRawUnicodeSubtagListView> HasRawUnicodeSubtagListView
    for Subset<P, V>
{
}

/// Carrier-agnostic monotonic inheritance marker covering all well-formed Unicode `-u-` internal subtag sequence carriers.
pub trait HasRawUnicodeSubtagList: HasView<View: HasRawUnicodeSubtagListView> {}

impl<T: ?Sized + HasView> HasRawUnicodeSubtagList for T where T::View: HasRawUnicodeSubtagListView {}
