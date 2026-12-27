//! Stateless pure-function field projection operators (`Get<Field>`) for [`fy_refine`].
//!
//! All operators implement [`PureFunc<&'a T>`] over the monotonic inheritance marker traits, letting downstream crates
//! compose white-box domain refinements directly on `LanguageId`, `LanguageTag`, `ValidLanguageTag`, or nested `Subset`s,
//! for example:
//! - `Subset<then!(GetRegion, IsSome), LanguageTag<String>>` (must include an explicit region);
//! - `Subset<then!(GetRegion, IsSomeAnd<LenEq<3>>), LanguageTag>` (must be a 3-digit UN M.49 macro-region);
//! - `Subset<then!(GetUnicodeExtension, IsSome), LanguageTag>` (must carry a `-u-` extension).

use fy_refine::pure::func::PureFunc;

use crate::subtag::{
    CoreTag, LanguageStr, PrivateExtensionStr, RegionStr, ScriptStr, VariantListStr,
};

use super::ext::{LanguageHeaderExt, LanguageTagExt};
use super::markers::{HasCanonicalLanguageHeader, HasCanonicalLanguageTag};
use super::types::{
    ExtensionListStr, LanguageIdStr, TagTailStr, TransformExtensionStr, UnicodeExtensionStr,
};

/// Projects the primary language subtag `&LanguageStr` (covers `LanguageId`, `LanguageTag`, and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetLanguage;

// SAFETY: Reads only the pure `&str` view guaranteed by `HasCanonicalLanguageHeader`; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageHeader> PureFunc<&'a T> for GetLanguage {
    type Output = &'a LanguageStr;

    #[inline]
    fn call(input: &'a T) -> &'a LanguageStr {
        input.language()
    }
}

/// Projects the optional explicit script subtag `Option<&ScriptStr>` (covers `LanguageId`, `LanguageTag`, and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetScript;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageHeader> PureFunc<&'a T> for GetScript {
    type Output = Option<&'a ScriptStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a ScriptStr> {
        input.script()
    }
}

/// Projects the optional explicit region subtag `Option<&RegionStr>` (covers `LanguageId`, `LanguageTag`, and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetRegion;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageHeader> PureFunc<&'a T> for GetRegion {
    type Output = Option<&'a RegionStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a RegionStr> {
        input.region()
    }
}

/// Projects the structured core triplet [`CoreTag`] (covers `LanguageId`, `LanguageTag`, and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetCoreTag;

// SAFETY: Reads only the pure `&str` view and constructs a `Copy` `CoreTag` by value; side-effect-free and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageHeader> PureFunc<&'a T> for GetCoreTag {
    type Output = CoreTag;

    #[inline]
    fn call(input: &'a T) -> CoreTag {
        input.core_tag()
    }
}

/// Projects the optional variant sequence `Option<&VariantListStr>` (covers `LanguageId`, `LanguageTag`, and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetVariantList;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageHeader> PureFunc<&'a T> for GetVariantList {
    type Output = Option<&'a VariantListStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a VariantListStr> {
        input.variant_list()
    }
}

/// Projects the language identifier prefix `&LanguageIdStr` (covers `LanguageTag` and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetLanguageId;

// SAFETY: Reads only the pure `&str` view guaranteed by `HasCanonicalLanguageTag`; side-effect-free and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageTag> PureFunc<&'a T> for GetLanguageId {
    type Output = &'a LanguageIdStr;

    #[inline]
    fn call(input: &'a T) -> &'a LanguageIdStr {
        input.language_id()
    }
}

/// Projects the optional non-empty tag tail `Option<&TagTailStr>` (covers `LanguageTag` and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetTagTail;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageTag> PureFunc<&'a T> for GetTagTail {
    type Output = Option<&'a TagTailStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a TagTailStr> {
        input.tag_tail()
    }
}

/// Projects the optional standard extension list `Option<&ExtensionListStr>` (covers `LanguageTag` and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetExtensionList;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageTag> PureFunc<&'a T> for GetExtensionList {
    type Output = Option<&'a ExtensionListStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a ExtensionListStr> {
        input.extension_list()
    }
}

/// Projects the optional Unicode `-u-` extension `Option<&UnicodeExtensionStr>` (covers `LanguageTag` and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetUnicodeExtension;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageTag> PureFunc<&'a T> for GetUnicodeExtension {
    type Output = Option<&'a UnicodeExtensionStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a UnicodeExtensionStr> {
        input.unicode_extension()
    }
}

/// Projects the optional Transform `-t-` extension `Option<&TransformExtensionStr>` (covers `LanguageTag` and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetTransformExtension;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageTag> PureFunc<&'a T> for GetTransformExtension {
    type Output = Option<&'a TransformExtensionStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a TransformExtensionStr> {
        input.transform_extension()
    }
}

/// Projects the optional private-use extension `Option<&PrivateExtensionStr>` (covers `LanguageTag` and all outer refinements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GetPrivateExtension;

// SAFETY: Reads only the pure `&str` view; total, side-effect-free, and consistent across refinement layers.
unsafe impl<'a, T: ?Sized + HasCanonicalLanguageTag> PureFunc<&'a T> for GetPrivateExtension {
    type Output = Option<&'a PrivateExtensionStr>;

    #[inline]
    fn call(input: &'a T) -> Option<&'a PrivateExtensionStr> {
        input.private_extension()
    }
}
