//! Grammar predicates for composite extensions and full language tags (well-formed `IsRaw*` and canonical `IsCanonical*`).
//!
//! - Unicode `-u-` extensions ([`IsRawUnicodeExtension`] / [`IsCanonicalUnicodeExtension`]) are composed
//!   with 100% zero-`unsafe` white-box combinators using [`fy_refine`]'s `IterSplitBefore`, `IterCountGe`,
//!   `IterCountNe`, and `define_const_val!`.
//! - All other cross-segment composite extensions and full language tags use deterministic,
//!   allocation-free byte state-machine leaf predicates from [`crate::parse`], natively supporting
//!   exact negation via `AutoNot` and transparent refinement via [`fy_refine::subset::Subset`] over any
//!   `C: ?Sized + HasView<View = str>` carrier.

use fy_refine::func::ascii::{EqIgnoreAsciiCaseConst, EqIgnoreAsciiCaseRef};
use fy_refine::func::branch::IsSomeAnd;
use fy_refine::func::cmp::{EqConst, LtRef, NeConst};
use fy_refine::func::constant::Const;
use fy_refine::func::iter::{
    IterAll, IterAllDistinct, IterCountGe, IterCountNe, IterFilter, IterFirst, IterIsSortedBy,
    IterLast, IterSkip, IterSkipWhile, IterSplitBefore, IterTakeWhile, SplitByte,
};
use fy_refine::func::len::{LenEq, LenGe};
use fy_refine::pure::func::PureFunc;
use fy_refine::pure::pred::AutoNot;
use fy_refine::{and_fork, define_const_val, or_fork, then};

use crate::parse::DiagnosticOrigin;
use crate::parse::scanner::{
    is_canonical_extension_list_bytes, is_canonical_language_id_bytes,
    is_canonical_language_tag_bytes, is_canonical_tag_tail_bytes,
    is_canonical_transform_extension_bytes, scan_extension_list, scan_language_id,
    scan_language_tag, scan_tag_tail, scan_transform_extension,
};

use super::atomic::{
    IsCanonicalExtensionValueSubtag, IsCanonicalUnicodeKey, IsRawExtensionValueSubtag,
    IsRawUnicodeKey,
};

define_const_val!(
    /// Canonical Unicode `-u-` extension prefix byte constant (`b"u"`).
    pub BytesU: &'static [u8] = b"u";
    /// Unicode `-u-` extension default boolean truth value byte constant (`b"true"`).
    pub BytesTrue: &'static [u8] = b"true";
);

/// Well-formed white-box predicate for Unicode `-u-` extensions (including the `u-` prefix; distinct attributes and keys, zero `unsafe`).
pub type IsRawUnicodeExtension = and_fork!(
    then!(SplitByte<b'-'>, IterCountGe<2>),
    then!(
        SplitByte<b'-'>,
        IterFirst,
        IsSomeAnd<EqIgnoreAsciiCaseConst<Const<BytesU>>>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkip<1>,
        IterAll<or_fork!(IsRawUnicodeKey, IsRawExtensionValueSubtag)>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkip<1>,
        IterTakeWhile<LenGe<3>>,
        IterAllDistinct<EqIgnoreAsciiCaseRef>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkip<1>,
        IterSkipWhile<LenGe<3>>,
        IterFilter<LenEq<2>>,
        IterAllDistinct<EqIgnoreAsciiCaseRef>,
    ),
);

/// Canonical white-box predicate for Unicode `-u-` extensions (including the `u-` prefix; lowercase, strictly sorted attributes and keys, forbids standalone single-subtag `"true"` keyword values, zero `unsafe`).
///
/// Uses [`IterSplitBefore`] on [`IsCanonicalUnicodeKey`] to split the keyword stream, rejecting only
/// 2-element segments ending in `"true"` while allowing multi-subtag values (e.g., `u-kn-true-foo`)
/// and attributes (e.g., `u-true`).
pub type IsCanonicalUnicodeExtension = and_fork!(
    then!(SplitByte<b'-'>, IterCountGe<2>),
    then!(
        SplitByte<b'-'>,
        IterFirst,
        IsSomeAnd<EqConst<Const<BytesU>>>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkip<1>,
        IterAll<or_fork!(IsCanonicalUnicodeKey, IsCanonicalExtensionValueSubtag)>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkip<1>,
        IterTakeWhile<LenGe<3>>,
        IterIsSortedBy<LtRef>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkip<1>,
        IterSkipWhile<LenGe<3>>,
        IterFilter<LenEq<2>>,
        IterIsSortedBy<LtRef>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkip<1>,
        IterSkipWhile<LenGe<3>>,
        IterSplitBefore<IsCanonicalUnicodeKey>,
        IterAll<
            or_fork!(
                IterCountNe<2>,
                then!(IterLast, IsSomeAnd<NeConst<Const<BytesTrue>>>)
            ),
        >,
    ),
);

macro_rules! define_str_leaf_pred {
    (
        $(
            $(#[$doc:meta])*
            pub struct $Name:ident => $eval:expr;
        )+
    ) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
            pub struct $Name;

            impl AutoNot for $Name {}

            // SAFETY: Only reads bytes from `&str` and executes a deterministic finite-state check; guaranteed to terminate, side-effect-free, and independent of physical addresses or interior mutability.
            unsafe impl<'a> PureFunc<&'a str> for $Name {
                type Output = bool;

                #[inline]
                fn call(input: &'a str) -> bool {
                    ($eval)(input.as_bytes())
                }
            }
        )+
    };
}

define_str_leaf_pred!(
    /// Well-formed Transform `-t-` extension predicate (including the `t-` prefix; optional `tlang` + optional `tfield`, at least one present; distinct keys and `tlang` variants).
    pub struct IsRawTransformExtension => |b: &[u8]| {
        scan_transform_extension(b, DiagnosticOrigin::TransformExtension, true).is_ok()
    };

    /// Canonical Transform `-t-` extension predicate (including the `t-` prefix; lowercase including `tlang`, strictly sorted variants and keys, retains `"true"`).
    pub struct IsCanonicalTransformExtension => is_canonical_transform_extension_bytes;

    /// Well-formed standard extension list predicate (at least one standard extension block, distinct singletons, specialized syntax for `u` and `t` blocks).
    pub struct IsRawExtensionList => |b: &[u8]| {
        scan_extension_list(b, DiagnosticOrigin::ExtensionList, true).is_ok()
    };

    /// Canonical standard extension list predicate (strictly sorted by singleton, with every block in canonical form).
    pub struct IsCanonicalExtensionList => is_canonical_extension_list_bytes;

    /// Well-formed non-empty tag tail predicate (`variants? + extension_list? + private_extension?`).
    pub struct IsRawTagTail => |b: &[u8]| {
        scan_tag_tail(b, DiagnosticOrigin::TagTail, true).is_ok()
    };

    /// Canonical non-empty tag tail predicate (variants, standard extensions, and private-use extension all in canonical form).
    pub struct IsCanonicalTagTail => is_canonical_tag_tail_bytes;

    /// Well-formed modern UTS #35 language identifier predicate (`language[-script][-region]*(-variant)`, without extensions).
    pub struct IsRawLanguageId => |b: &[u8]| {
        scan_language_id(b, DiagnosticOrigin::LanguageId, true).is_ok()
    };

    /// Canonical modern UTS #35 language identifier predicate (lowercase `language`, title-case `script`, uppercase/numeric `region`, lowercase strictly sorted variants).
    pub struct IsCanonicalLanguageId => is_canonical_language_id_bytes;

    /// Well-formed modern UTS #35 full language tag predicate (`unicode_bcp47_locale_id` fast path, no legacy branches).
    pub struct IsRawLanguageTag => |b: &[u8]| {
        scan_language_tag(b, DiagnosticOrigin::Input, true).is_ok()
    };

    /// Canonical modern UTS #35 full language tag predicate (unique canonical representation with Leibniz equality; every `PureBorrow<str>` carrier natively supports `Borrow<str>` and `Borrow<LanguageTagStr>`).
    pub struct IsCanonicalLanguageTag => is_canonical_language_tag_bytes;
);
