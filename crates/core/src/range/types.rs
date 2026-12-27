//! Refined carrier type aliases for RFC 4647 basic and extended language ranges (all built directly on [`fy_refine::subset::Subset`]).

#![forbid(unsafe_code)]

use fy_refine::subset::Subset;

use crate::carrier::FixedAsciiStr;
use crate::grammar::{
    IsCanonicalBasicLanguageRange, IsCanonicalExtendedLanguageRange, IsRawBasicLanguageRange,
    IsRawExtendedLanguageRange,
};

/// Well-formed raw RFC 4647 basic language range carrier (allows any ASCII casing; default stack carrier `FixedAsciiStr<32>`).
pub type RawBasicLanguageRange<C = FixedAsciiStr<32>> = Subset<IsRawBasicLanguageRange, C>;

/// Unsized string slice view for a well-formed raw RFC 4647 basic language range.
pub type RawBasicLanguageRangeStr = RawBasicLanguageRange<str>;

/// Canonical RFC 4647 basic language range carrier (explicit full-tier name, equivalent to [`BasicLanguageRange`]).
pub type CanonicalBasicLanguageRange<C = FixedAsciiStr<32>> =
    Subset<IsCanonicalBasicLanguageRange, C>;

/// Unsized string slice view for a canonical RFC 4647 basic language range (explicit full-tier name, equivalent to [`BasicLanguageRangeStr`]).
pub type CanonicalBasicLanguageRangeStr = CanonicalBasicLanguageRange<str>;

/// Canonical RFC 4647 §2.1 basic language range (lowercase ASCII or `"*"`; default stack carrier `FixedAsciiStr<32>`).
pub type BasicLanguageRange<C = FixedAsciiStr<32>> = CanonicalBasicLanguageRange<C>;

/// Unsized string slice view for a canonical RFC 4647 §2.1 basic language range.
pub type BasicLanguageRangeStr = BasicLanguageRange<str>;

/// Well-formed raw RFC 4647 extended language range carrier (allows any ASCII casing; default stack carrier `FixedAsciiStr<32>`).
pub type RawExtendedLanguageRange<C = FixedAsciiStr<32>> = Subset<IsRawExtendedLanguageRange, C>;

/// Unsized string slice view for a well-formed raw RFC 4647 extended language range.
pub type RawExtendedLanguageRangeStr = RawExtendedLanguageRange<str>;

/// Canonical RFC 4647 extended language range carrier (explicit full-tier name, equivalent to [`ExtendedLanguageRange`]).
pub type CanonicalExtendedLanguageRange<C = FixedAsciiStr<32>> =
    Subset<IsCanonicalExtendedLanguageRange, C>;

/// Unsized string slice view for a canonical RFC 4647 extended language range (explicit full-tier name, equivalent to [`ExtendedLanguageRangeStr`]).
pub type CanonicalExtendedLanguageRangeStr = CanonicalExtendedLanguageRange<str>;

/// Canonical RFC 4647 §2.2 extended language range (lowercase ASCII, preserving `"*"` wildcard subtags; default stack carrier `FixedAsciiStr<32>`).
pub type ExtendedLanguageRange<C = FixedAsciiStr<32>> = CanonicalExtendedLanguageRange<C>;

/// Unsized string slice view for a canonical RFC 4647 §2.2 extended language range.
pub type ExtendedLanguageRangeStr = ExtendedLanguageRange<str>;
