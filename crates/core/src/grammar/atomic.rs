//! White-box grammar predicates for atomic subtags (well-formed `IsRaw*` and canonical `IsCanonical*`).
//!
//! All predicates strictly follow UTS #35 Part 1 §3 (`unicode_bcp47_locale_id`):
//! - Every `IsCanonical*` places the corresponding `IsRaw*` as the first conjunct, enabling zero-cost
//!   weakening to the raw layer as well as distinguishing "invalid syntax" from "valid syntax with
//!   non-canonical casing" via `try_prove_*`.

#![forbid(unsafe_code)]

use fy_refine::func::ascii::{
    AsBytes, IsAsciiAlphabetic, IsAsciiAlphanumeric, IsAsciiDigit, IsAsciiLowercase,
    IsAsciiUppercase, NeIgnoreAsciiCaseConst, NoAsciiLowercase, NoAsciiUppercase,
};
use fy_refine::func::branch::IsSomeAnd;
use fy_refine::func::constant::{Const, U8};
use fy_refine::func::iter::AllBytes;
use fy_refine::func::len::{LenEq, LenInRangeClosedClosed};
use fy_refine::func::proj::Proj;
use fy_refine::func::slice::{FirstByte, LastByte, SplitFirst};
use fy_refine::{and_fork, or_fork, then};

/// Well-formed primary language subtag predicate: `language = 2*3ALPHA / 5*8ALPHA`.
pub type IsRawLanguage = and_fork!(
    or_fork!(LenInRangeClosedClosed<2, 3>, LenInRangeClosedClosed<5, 8>),
    AllBytes<IsAsciiAlphabetic>,
);

/// Canonical primary language subtag predicate: well-formed and lowercase (no uppercase ASCII letters).
pub type IsCanonicalLanguage = and_fork!(IsRawLanguage, NoAsciiUppercase);

/// Well-formed script subtag predicate: `script = 4ALPHA`.
pub type IsRawScript = and_fork!(LenEq<4>, AllBytes<IsAsciiAlphabetic>);

/// Canonical script subtag predicate: well-formed and title case (first letter uppercase, remaining three lowercase, e.g., `"Hans"`).
pub type IsCanonicalScript = and_fork!(
    IsRawScript,
    then!(
        AsBytes,
        SplitFirst,
        IsSomeAnd<
            and_fork!(
                then!(Proj<0>, IsAsciiUppercase),
                then!(Proj<1>, AllBytes<IsAsciiLowercase>),
            ),
        >,
    ),
);

/// Well-formed region subtag predicate: `region = 2ALPHA / 3DIGIT`.
pub type IsRawRegion = or_fork!(
    and_fork!(LenEq<2>, AllBytes<IsAsciiAlphabetic>),
    and_fork!(LenEq<3>, AllBytes<IsAsciiDigit>),
);

/// Canonical region subtag predicate: well-formed with no lowercase ASCII letters (two uppercase letters or three digits, e.g., `"CN"`, `"419"`).
pub type IsCanonicalRegion = and_fork!(IsRawRegion, NoAsciiLowercase);

/// Well-formed single variant subtag predicate: `variant = 5*8alphanum / (DIGIT 3alphanum)`.
pub type IsRawVariant = and_fork!(
    AllBytes<IsAsciiAlphanumeric>,
    or_fork!(
        LenInRangeClosedClosed<5, 8>,
        and_fork!(LenEq<4>, then!(FirstByte, IsSomeAnd<IsAsciiDigit>)),
    ),
);

/// Canonical single variant subtag predicate: well-formed with no uppercase ASCII letters (e.g., `"fonipa"`, `"1996"`).
pub type IsCanonicalVariant = and_fork!(IsRawVariant, NoAsciiUppercase);

/// Well-formed generic subtag predicate: `subtag = 1*8alphanum`.
pub type IsRawSubtag = and_fork!(LenInRangeClosedClosed<1, 8>, AllBytes<IsAsciiAlphanumeric>);

/// Canonical generic subtag predicate: well-formed with no uppercase ASCII letters.
pub type IsCanonicalSubtag = and_fork!(IsRawSubtag, NoAsciiUppercase);

/// Well-formed standard extension singleton predicate: `singleton = alphanum - {'x', 'X'}`.
pub type IsRawExtensionSingleton = and_fork!(
    LenEq<1>,
    then!(
        FirstByte,
        IsSomeAnd<and_fork!(IsAsciiAlphanumeric, NeIgnoreAsciiCaseConst<Const<U8<b'x'>>>)>,
    ),
);

/// Canonical standard extension singleton predicate: well-formed and lowercase (`0-9` / `a-w` / `y-z`).
pub type IsCanonicalExtensionSingleton = and_fork!(IsRawExtensionSingleton, NoAsciiUppercase);

/// Well-formed generic extension payload subtag predicate: `2*8alphanum`.
pub type IsRawExtensionSubtag =
    and_fork!(LenInRangeClosedClosed<2, 8>, AllBytes<IsAsciiAlphanumeric>);

/// Canonical generic extension payload subtag predicate: well-formed with no uppercase ASCII letters.
pub type IsCanonicalExtensionSubtag = and_fork!(IsRawExtensionSubtag, NoAsciiUppercase);

/// Well-formed Unicode / Transform extension attribute or value subtag predicate: `3*8alphanum`.
pub type IsRawExtensionValueSubtag =
    and_fork!(LenInRangeClosedClosed<3, 8>, AllBytes<IsAsciiAlphanumeric>);

/// Canonical Unicode / Transform extension attribute or value subtag predicate: well-formed with no uppercase ASCII letters.
pub type IsCanonicalExtensionValueSubtag = and_fork!(IsRawExtensionValueSubtag, NoAsciiUppercase);

/// Well-formed Unicode `-u-` extension key predicate: `ukey = alphanum alpha` (strictly disjoint from `tkey`).
pub type IsRawUnicodeKey = and_fork!(
    LenEq<2>,
    then!(FirstByte, IsSomeAnd<IsAsciiAlphanumeric>),
    then!(LastByte, IsSomeAnd<IsAsciiAlphabetic>),
);

/// Canonical Unicode `-u-` extension key predicate: well-formed with no uppercase ASCII letters.
pub type IsCanonicalUnicodeKey = and_fork!(IsRawUnicodeKey, NoAsciiUppercase);

/// Well-formed Transform `-t-` extension key predicate: `tkey = alpha digit` (strictly disjoint from `ukey`).
pub type IsRawTransformKey = and_fork!(
    LenEq<2>,
    then!(FirstByte, IsSomeAnd<IsAsciiAlphabetic>),
    then!(LastByte, IsSomeAnd<IsAsciiDigit>),
);

/// Canonical Transform `-t-` extension key predicate: well-formed with no uppercase ASCII letters.
pub type IsCanonicalTransformKey = and_fork!(IsRawTransformKey, NoAsciiUppercase);
