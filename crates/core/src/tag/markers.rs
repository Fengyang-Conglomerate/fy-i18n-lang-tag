//! View-anchored two-layer monotonic inheritance markers (`HasRaw*` <- `HasCanonical*`) for composite extensions and complete language tags.

use fy_refine::pure::pred::PredOnView;
use fy_refine::pure::ty::HasBase;
use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

use crate::grammar::{
    IsCanonicalExtensionList, IsCanonicalLanguageId, IsCanonicalLanguageTag, IsCanonicalTagTail,
    IsCanonicalTransformExtension, IsCanonicalUnicodeExtension, IsRawExtensionList,
    IsRawLanguageId, IsRawLanguageTag, IsRawTagTail, IsRawTransformExtension,
    IsRawUnicodeExtension,
};

mod sealed {
    use fy_refine::pure::pred::PredOnView;
    use fy_refine::pure::view::HasView;
    use fy_refine::subset::Subset;

    pub trait Sealed {}
    impl<P: PredOnView<C>, C: ?Sized + HasView> Sealed for Subset<P, C> {}
}

/// View-layer shared monotonic inheritance marker proving the underlying `str` starts with a canonical `language[-script][-region]*(-variant)` header
/// (covering canonical [`LanguageId`](super::LanguageId), [`LanguageTag`](super::LanguageTag), and any outer `Subset` wrappers).
///
/// # Safety
///
/// Sealed trait implemented only for `IsCanonicalLanguageId` and `IsCanonicalLanguageTag` views and outer `Subset` wrappers.
pub unsafe trait HasCanonicalLanguageHeaderView:
    sealed::Sealed + HasBase<Base = str> + HasView
{
}

// SAFETY: A canonical `LanguageId`'s full string is a canonical language header.
unsafe impl HasCanonicalLanguageHeaderView for Subset<IsCanonicalLanguageId, str> {}

// SAFETY: A canonical `LanguageTag` starts with a canonical `LanguageId` prefix.
unsafe impl HasCanonicalLanguageHeaderView for Subset<IsCanonicalLanguageTag, str> {}

// SAFETY: Inductive step: any outer `Subset<P, V>` only narrows the domain, monotonically preserving the canonical header invariant.
unsafe impl<P: PredOnView<V>, V: ?Sized + HasCanonicalLanguageHeaderView>
    HasCanonicalLanguageHeaderView for Subset<P, V>
{
}

/// Carrier-agnostic shared monotonic inheritance marker covering all canonical `LanguageId`, `LanguageTag`, and stronger refined tiers (such as `Valid*` and downstream `Subset`s).
pub trait HasCanonicalLanguageHeader: HasView<View: HasCanonicalLanguageHeaderView> {}

impl<T: ?Sized + HasView> HasCanonicalLanguageHeader for T where
    T::View: HasCanonicalLanguageHeaderView
{
}

macro_rules! define_tag_markers {
    (
        $(
            $HasRawView:ident $(: $ExtraRawViewSuper:path)?,
            $HasCanonView:ident $(: $ExtraViewSuper:path)?,
            $HasRaw:ident $(: $ExtraRawSuper:path)?,
            $HasCanon:ident $(: $ExtraSuper:path)?,
            $RawPred:ty, $CanonPred:ty, $Label:literal;
        )+
    ) => {
        $(
            #[doc = concat!("View-layer monotonic inheritance marker proving the underlying `str` satisfies the well-formed `", $Label, "` grammar invariant.")]
            ///
            /// # Safety
            ///
            /// Sealed trait implemented only for views proved by the corresponding grammar predicate and outer `Subset` wrappers.
            pub unsafe trait $HasRawView: sealed::Sealed $(+ $ExtraRawViewSuper)? + HasBase<Base = str> + HasView {}

            #[doc = concat!("View-layer monotonic inheritance marker proving the underlying `str` satisfies the UTS #35 canonical `", $Label, "` invariant.")]
            ///
            /// # Safety
            ///
            /// Sealed trait implemented only for views proved by the corresponding canonical predicate and outer `Subset` wrappers.
            pub unsafe trait $HasCanonView: $HasRawView $(+ $ExtraViewSuper)? {}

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

            #[doc = concat!("Carrier-agnostic monotonic inheritance marker covering all well-formed or stronger refined `", $Label, "` carriers.")]
            pub trait $HasRaw: $( $ExtraRawSuper + )? HasView<View: $HasRawView> {}

            impl<T: ?Sized + HasView> $HasRaw for T where T::View: $HasRawView {}

            #[doc = concat!("Carrier-agnostic monotonic inheritance marker covering all canonical or stronger refined `", $Label, "` carriers (including `Valid*` and downstream nested `Subset`s).")]
            pub trait $HasCanon: $HasRaw $(+ $ExtraSuper)? + HasView<View: $HasCanonView> {}

            impl<T: ?Sized + HasView> $HasCanon for T where T::View: $HasCanonView {}
        )+
    };
}

define_tag_markers!(
    HasRawUnicodeExtensionView, HasCanonicalUnicodeExtensionView, HasRawUnicodeExtension, HasCanonicalUnicodeExtension,
        IsRawUnicodeExtension, IsCanonicalUnicodeExtension, "UnicodeExtension";
    HasRawTransformExtensionView, HasCanonicalTransformExtensionView, HasRawTransformExtension, HasCanonicalTransformExtension,
        IsRawTransformExtension, IsCanonicalTransformExtension, "TransformExtension";
    HasRawExtensionListView, HasCanonicalExtensionListView, HasRawExtensionList, HasCanonicalExtensionList,
        IsRawExtensionList, IsCanonicalExtensionList, "ExtensionList";
    HasRawTagTailView, HasCanonicalTagTailView, HasRawTagTail, HasCanonicalTagTail,
        IsRawTagTail, IsCanonicalTagTail, "TagTail";
    HasRawLanguageTagView, HasCanonicalLanguageTagView: HasCanonicalLanguageHeaderView,
        HasRawLanguageTag, HasCanonicalLanguageTag: HasCanonicalLanguageHeader,
        IsRawLanguageTag, IsCanonicalLanguageTag, "LanguageTag";
    HasRawLanguageIdView: HasRawLanguageTagView, HasCanonicalLanguageIdView: HasCanonicalLanguageTagView,
        HasRawLanguageId: HasRawLanguageTag, HasCanonicalLanguageId: HasCanonicalLanguageTag,
        IsRawLanguageId, IsCanonicalLanguageId, "LanguageId";
);

// SAFETY: Any well-formed `LanguageId` is a well-formed `LanguageTag` without extensions (`LanguageId` is a subset of `LanguageTag`).
unsafe impl HasRawLanguageTagView for Subset<IsRawLanguageId, str> {}

// SAFETY: Any canonical `LanguageId` is a well-formed `LanguageTag`.
unsafe impl HasRawLanguageTagView for Subset<IsCanonicalLanguageId, str> {}

// SAFETY: Any canonical `LanguageId` is a canonical `LanguageTag` without extensions.
unsafe impl HasCanonicalLanguageTagView for Subset<IsCanonicalLanguageId, str> {}
