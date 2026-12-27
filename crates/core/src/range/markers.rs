//! View-anchored two-layer monotonic inheritance markers for RFC 4647 language ranges.
//!
//! Because every RFC 4647 §2.1 basic language range is syntactically a valid §2.2 extended language range,
//! `HasRawBasicLanguageRange` and `HasCanonicalBasicLanguageRange` monotonically imply
//! `HasRawExtendedLanguageRange` and `HasCanonicalExtendedLanguageRange`, allowing basic ranges
//! to be passed directly to extended filtering APIs without conversion.

use fy_refine::pure::pred::PredOnView;
use fy_refine::pure::ty::HasBase;
use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

use crate::grammar::{
    IsCanonicalBasicLanguageRange, IsCanonicalExtendedLanguageRange, IsRawBasicLanguageRange,
    IsRawExtendedLanguageRange,
};

mod sealed {
    use fy_refine::pure::pred::PredOnView;
    use fy_refine::pure::view::HasView;
    use fy_refine::subset::Subset;

    pub trait Sealed {}
    impl<P: PredOnView<C>, C: ?Sized + HasView> Sealed for Subset<P, C> {}
}

/// View-layer monotonic inheritance marker proving the underlying `str` satisfies RFC 4647 §2.2 well-formed extended language range syntax.
///
/// # Safety
///
/// Sealed trait implemented only for valid language range views and outer `Subset` wrappers.
pub unsafe trait HasRawExtendedLanguageRangeView:
    sealed::Sealed + HasBase<Base = str> + HasView
{
}

/// View-layer monotonic inheritance marker proving the underlying `str` satisfies RFC 4647 §2.2 canonical lowercase extended language range syntax.
///
/// # Safety
///
/// Sealed trait implemented only for canonical language range views and outer `Subset` wrappers.
pub unsafe trait HasCanonicalExtendedLanguageRangeView:
    HasRawExtendedLanguageRangeView
{
}

// SAFETY: Raw and canonical extended ranges, as well as raw and canonical basic ranges, all satisfy `IsRawExtendedLanguageRange`.
unsafe impl HasRawExtendedLanguageRangeView for Subset<IsRawExtendedLanguageRange, str> {}
// SAFETY: Canonical extended ranges are a subset of raw extended ranges.
unsafe impl HasRawExtendedLanguageRangeView for Subset<IsCanonicalExtendedLanguageRange, str> {}
// SAFETY: Basic range grammar is a strict subset of extended range grammar.
unsafe impl HasRawExtendedLanguageRangeView for Subset<IsRawBasicLanguageRange, str> {}
// SAFETY: Canonical basic ranges are a strict subset of canonical extended ranges.
unsafe impl HasRawExtendedLanguageRangeView for Subset<IsCanonicalBasicLanguageRange, str> {}
// SAFETY: Inductive step: outer `Subset` monotonically preserves the inner extended range invariant.
unsafe impl<P: PredOnView<V>, V: ?Sized + HasRawExtendedLanguageRangeView>
    HasRawExtendedLanguageRangeView for Subset<P, V>
{
}

// SAFETY: Canonical extended language ranges directly satisfy `IsCanonicalExtendedLanguageRange`.
unsafe impl HasCanonicalExtendedLanguageRangeView
    for Subset<IsCanonicalExtendedLanguageRange, str>
{
}
// SAFETY: Canonical basic language ranges are lowercase and satisfy extended range grammar, hence `IsCanonicalExtendedLanguageRange`.
unsafe impl HasCanonicalExtendedLanguageRangeView for Subset<IsCanonicalBasicLanguageRange, str> {}
// SAFETY: Inductive step: outer `Subset` monotonically preserves the canonical extended range invariant.
unsafe impl<P: PredOnView<V>, V: ?Sized + HasCanonicalExtendedLanguageRangeView>
    HasCanonicalExtendedLanguageRangeView for Subset<P, V>
{
}

/// View-layer monotonic inheritance marker proving the underlying `str` satisfies RFC 4647 §2.1 well-formed basic language range syntax.
///
/// # Safety
///
/// Sealed trait implemented only for valid basic language range views and outer `Subset` wrappers.
pub unsafe trait HasRawBasicLanguageRangeView: HasRawExtendedLanguageRangeView {}

/// View-layer monotonic inheritance marker proving the underlying `str` satisfies RFC 4647 §2.1 canonical lowercase basic language range syntax.
///
/// # Safety
///
/// Sealed trait implemented only for canonical basic language range views and outer `Subset` wrappers.
pub unsafe trait HasCanonicalBasicLanguageRangeView:
    HasRawBasicLanguageRangeView + HasCanonicalExtendedLanguageRangeView
{
}

// SAFETY: Base case: well-formed and canonical basic ranges both satisfy `IsRawBasicLanguageRange`.
unsafe impl HasRawBasicLanguageRangeView for Subset<IsRawBasicLanguageRange, str> {}
// SAFETY: Canonical basic ranges are a subset of raw basic ranges.
unsafe impl HasRawBasicLanguageRangeView for Subset<IsCanonicalBasicLanguageRange, str> {}
// SAFETY: Inductive step: outer `Subset` monotonically preserves the basic range invariant.
unsafe impl<P: PredOnView<V>, V: ?Sized + HasRawBasicLanguageRangeView> HasRawBasicLanguageRangeView
    for Subset<P, V>
{
}

// SAFETY: Base case: canonical basic ranges directly satisfy `IsCanonicalBasicLanguageRange`.
unsafe impl HasCanonicalBasicLanguageRangeView for Subset<IsCanonicalBasicLanguageRange, str> {}
// SAFETY: Inductive step: outer `Subset` monotonically preserves the canonical basic range invariant.
unsafe impl<P: PredOnView<V>, V: ?Sized + HasCanonicalBasicLanguageRangeView>
    HasCanonicalBasicLanguageRangeView for Subset<P, V>
{
}

/// Carrier-agnostic monotonic inheritance marker covering all well-formed or canonical extended (and basic) language range carriers.
pub trait HasRawExtendedLanguageRange: HasView<View: HasRawExtendedLanguageRangeView> {}
impl<T: ?Sized + HasView> HasRawExtendedLanguageRange for T where
    T::View: HasRawExtendedLanguageRangeView
{
}

/// Carrier-agnostic monotonic inheritance marker covering all canonical extended (and canonical basic) language range carriers.
pub trait HasCanonicalExtendedLanguageRange:
    HasRawExtendedLanguageRange + HasView<View: HasCanonicalExtendedLanguageRangeView>
{
}
impl<T: ?Sized + HasView> HasCanonicalExtendedLanguageRange for T where
    T::View: HasCanonicalExtendedLanguageRangeView
{
}

/// Carrier-agnostic monotonic inheritance marker covering all well-formed or canonical basic language range carriers.
pub trait HasRawBasicLanguageRange:
    HasRawExtendedLanguageRange + HasView<View: HasRawBasicLanguageRangeView>
{
}
impl<T: ?Sized + HasView> HasRawBasicLanguageRange for T where T::View: HasRawBasicLanguageRangeView {}

/// Carrier-agnostic monotonic inheritance marker covering all canonical basic language range carriers.
pub trait HasCanonicalBasicLanguageRange:
    HasRawBasicLanguageRange
    + HasCanonicalExtendedLanguageRange
    + HasView<View: HasCanonicalBasicLanguageRangeView>
{
}
impl<T: ?Sized + HasView> HasCanonicalBasicLanguageRange for T where
    T::View: HasCanonicalBasicLanguageRangeView
{
}
