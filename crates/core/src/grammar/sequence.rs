//! White-box grammar predicates for subtag sequences and single extension blocks (well-formed `IsRaw*` and canonical `IsCanonical*`).
//!
//! Expressed entirely with zero-allocation pure stream operators from [`fy_refine`] (zero handwritten `unsafe`).

#![forbid(unsafe_code)]

use fy_refine::func::ascii::{EqIgnoreAsciiCaseConst, EqIgnoreAsciiCaseRef, NoAsciiUppercase};
use fy_refine::func::branch::IsSomeAnd;
use fy_refine::func::cmp::LtRef;
use fy_refine::func::constant::{Const, U8};
use fy_refine::func::iter::{
    IterAll, IterAllDistinct, IterCountGe, IterFilter, IterFirst, IterIsSortedBy, IterLast,
    IterSkip, IterSkipWhile, IterTakeWhile, IterWindows2, SplitByte,
};
use fy_refine::func::len::{LenEq, LenGe};
use fy_refine::func::logic::AndPair;
use fy_refine::func::slice::FirstByte;
use fy_refine::pure::pred::Not;
use fy_refine::{and_fork, or_fork, then};

use super::atomic::{
    IsCanonicalExtensionValueSubtag, IsCanonicalTransformKey, IsCanonicalVariant,
    IsRawExtensionSingleton, IsRawExtensionSubtag, IsRawExtensionValueSubtag, IsRawSubtag,
    IsRawTransformKey, IsRawUnicodeKey, IsRawVariant,
};

/// Well-formed generic subtag list predicate: `subtag *("-" subtag)`.
pub type IsRawSubtagList = then!(SplitByte<b'-'>, IterAll<IsRawSubtag>);

/// Canonical generic subtag list predicate: well-formed and lowercase.
pub type IsCanonicalSubtagList = and_fork!(IsRawSubtagList, NoAsciiUppercase);

/// Well-formed variant subtag list predicate: every item is a valid variant and all items are pairwise distinct (ASCII case-insensitive).
pub type IsRawVariantList = and_fork!(
    then!(SplitByte<b'-'>, IterAll<IsRawVariant>),
    then!(SplitByte<b'-'>, IterAllDistinct<EqIgnoreAsciiCaseRef>),
);

/// Canonical variant subtag list predicate: every item is a canonical lowercase variant and the sequence is strictly sorted in ascending ASCII lexicographical order (implies uniqueness in linear time).
pub type IsCanonicalVariantList = and_fork!(
    then!(SplitByte<b'-'>, IterAll<IsCanonicalVariant>),
    then!(SplitByte<b'-'>, IterIsSortedBy<LtRef>),
);

/// Well-formed single generic standard extension block predicate: `singleton 1*("-" 2*8alphanum)`.
pub type IsRawExtension = and_fork!(
    then!(SplitByte<b'-'>, IterCountGe<2>),
    then!(
        SplitByte<b'-'>,
        IterFirst,
        IsSomeAnd<IsRawExtensionSingleton>
    ),
    then!(SplitByte<b'-'>, IterSkip<1>, IterAll<IsRawExtensionSubtag>),
);

/// Canonical single generic standard extension block predicate: well-formed and lowercase (preserves the original order of payload subtags).
pub type IsCanonicalExtension = and_fork!(IsRawExtension, NoAsciiUppercase);

/// Well-formed private-use extension predicate: `("x" / "X") 1*("-" 1*8alphanum)`.
pub type IsRawPrivateExtension = and_fork!(
    then!(SplitByte<b'-'>, IterCountGe<2>),
    then!(
        SplitByte<b'-'>,
        IterFirst,
        IsSomeAnd<
            and_fork!(
                LenEq<1>,
                then!(FirstByte, IsSomeAnd<EqIgnoreAsciiCaseConst<Const<U8<b'x'>>>>),
            ),
        >,
    ),
    then!(SplitByte<b'-'>, IterSkip<1>, IterAll<IsRawSubtag>),
);

/// Canonical private-use extension predicate: well-formed and lowercase (e.g., `"x-custom-1"`).
pub type IsCanonicalPrivateExtension = and_fork!(IsRawPrivateExtension, NoAsciiUppercase);

/// Well-formed inner subtag list of a Unicode `-u-` extension (excluding the `u-` prefix):
/// - Each subtag satisfies `ukey` (2-char `alphanum alpha`) or `3*8alphanum`.
/// - All attributes preceding the first `ukey` are pairwise distinct (ASCII case-insensitive).
/// - All keys starting from the first `ukey` are pairwise distinct (ASCII case-insensitive).
pub type IsRawUnicodeSubtagList = and_fork!(
    then!(
        SplitByte<b'-'>,
        IterAll<or_fork!(IsRawUnicodeKey, IsRawExtensionValueSubtag)>,
    ),
    then!(
        SplitByte<b'-'>,
        IterTakeWhile<LenGe<3>>,
        IterAllDistinct<EqIgnoreAsciiCaseRef>,
    ),
    then!(
        SplitByte<b'-'>,
        IterSkipWhile<LenGe<3>>,
        IterFilter<LenEq<2>>,
        IterAllDistinct<EqIgnoreAsciiCaseRef>,
    ),
);

/// Well-formed Transform `-t-` extension field list predicate: `1*(tkey 1*("-" 3*8alphanum))`:
/// - The first subtag must be a `tkey` and the last subtag must be `3*8alphanum`.
/// - Every subtag is a `tkey` or `3*8alphanum`, with no adjacent value-less `tkey`s.
/// - All `tkey`s are pairwise distinct (ASCII case-insensitive).
pub type IsRawTransformFieldList = and_fork!(
    then!(SplitByte<b'-'>, IterFirst, IsSomeAnd<IsRawTransformKey>),
    then!(
        SplitByte<b'-'>,
        IterLast,
        IsSomeAnd<IsRawExtensionValueSubtag>
    ),
    then!(
        SplitByte<b'-'>,
        IterAll<or_fork!(IsRawTransformKey, IsRawExtensionValueSubtag)>,
    ),
    then!(
        SplitByte<b'-'>,
        IterWindows2,
        IterAll<Not<AndPair<IsRawTransformKey, IsRawTransformKey>>>,
    ),
    then!(
        SplitByte<b'-'>,
        IterFilter<IsRawTransformKey>,
        IterAllDistinct<EqIgnoreAsciiCaseRef>,
    ),
);

/// Canonical Transform `-t-` extension field list predicate: lowercase, structurally complete, with all `tkey`s strictly sorted in ascending ASCII lexicographical order (retains `"true"` values).
pub type IsCanonicalTransformFieldList = and_fork!(
    then!(
        SplitByte<b'-'>,
        IterFirst,
        IsSomeAnd<IsCanonicalTransformKey>
    ),
    then!(
        SplitByte<b'-'>,
        IterLast,
        IsSomeAnd<IsCanonicalExtensionValueSubtag>,
    ),
    then!(
        SplitByte<b'-'>,
        IterAll<or_fork!(IsCanonicalTransformKey, IsCanonicalExtensionValueSubtag)>,
    ),
    then!(
        SplitByte<b'-'>,
        IterWindows2,
        IterAll<Not<AndPair<IsCanonicalTransformKey, IsCanonicalTransformKey>>>,
    ),
    then!(
        SplitByte<b'-'>,
        IterFilter<IsCanonicalTransformKey>,
        IterIsSortedBy<LtRef>,
    ),
);
