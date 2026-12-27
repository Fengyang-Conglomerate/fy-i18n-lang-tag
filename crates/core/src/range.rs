//! RFC 4647 language range refined types and the three standard matching algorithms (Basic Filtering, Extended Filtering, and Lookup).
//!
//! All types are built directly on [`fy_refine::subset::Subset`]. Filtering and lookup are zero-allocation
//! by default (pure `no_std`), with convenient collection and `String` / `Cow` parsing helpers under `alloc`.

mod filter;
mod lookup;
mod markers;
pub(crate) mod parse;
mod types;

pub use filter::{
    BasicFilterIter, BasicLanguageRangeExt, ExtendedFilterIter, ExtendedLanguageRangeExt,
    basic_filter, basic_range_matches, extended_filter, extended_range_matches,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use filter::{basic_filter_vec, extended_filter_vec};
pub use lookup::{
    BasicLookupStepsIter, basic_lookup, basic_lookup_steps, basic_lookup_with_default,
};
pub use markers::{
    HasCanonicalBasicLanguageRange, HasCanonicalBasicLanguageRangeView,
    HasCanonicalExtendedLanguageRange, HasCanonicalExtendedLanguageRangeView,
    HasRawBasicLanguageRange, HasRawBasicLanguageRangeView, HasRawExtendedLanguageRange,
    HasRawExtendedLanguageRangeView,
};
pub use parse::{
    RangeError, RangeErrorKind, RangeParseError, const_parse_basic_language_range,
    const_parse_extended_language_range, extended_range_to_basic_range,
    extended_range_to_basic_range_fixed, parse_basic_language_range,
    parse_basic_language_range_fixed, parse_extended_language_range,
    parse_extended_language_range_fixed, parse_raw_basic_language_range,
    parse_raw_extended_language_range,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use parse::{
    extended_range_to_basic_range_string, parse_basic_language_range_cow,
    parse_basic_language_range_string, parse_extended_language_range_cow,
    parse_extended_language_range_string,
};
pub use types::{
    BasicLanguageRange, BasicLanguageRangeStr, CanonicalBasicLanguageRange,
    CanonicalBasicLanguageRangeStr, CanonicalExtendedLanguageRange,
    CanonicalExtendedLanguageRangeStr, ExtendedLanguageRange, ExtendedLanguageRangeStr,
    RawBasicLanguageRange, RawBasicLanguageRangeStr, RawExtendedLanguageRange,
    RawExtendedLanguageRangeStr,
};
