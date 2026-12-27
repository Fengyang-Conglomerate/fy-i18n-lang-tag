//! Single-pass `O(n)` pure state-machine leaf predicates for RFC 4647 language ranges (basic §2.1 and extended §2.2).

use fy_refine::pure::func::PureFunc;
use fy_refine::pure::pred::AutoNot;

use crate::range::parse::{
    is_canonical_basic_language_range_bytes, is_canonical_extended_language_range_bytes,
    is_raw_basic_language_range_bytes, is_raw_extended_language_range_bytes,
};

macro_rules! define_range_leaf_pred {
    (
        $(
            $(#[$doc:meta])*
            pub struct $Name:ident => $eval:path;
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
                    $eval(input.as_bytes())
                }
            }
        )+
    };
}

define_range_leaf_pred!(
    /// Well-formed RFC 4647 §2.1 basic language range predicate (`(1*8ALPHA *("-" 1*8alphanum)) / "*"`, arbitrary ASCII case).
    pub struct IsRawBasicLanguageRange => is_raw_basic_language_range_bytes;

    /// Canonical RFC 4647 §2.1 basic language range predicate (lowercase ASCII, or standalone `"*"`).
    pub struct IsCanonicalBasicLanguageRange => is_canonical_basic_language_range_bytes;

    /// Well-formed RFC 4647 §2.2 extended language range predicate (`(1*8ALPHA / "*") *("-" (1*8alphanum / "*"))`, arbitrary ASCII case).
    pub struct IsRawExtendedLanguageRange => is_raw_extended_language_range_bytes;

    /// Canonical RFC 4647 §2.2 extended language range predicate (lowercase ASCII, preserving `"*"` wildcard subtags at any position).
    pub struct IsCanonicalExtendedLanguageRange => is_canonical_extended_language_range_bytes;
);
