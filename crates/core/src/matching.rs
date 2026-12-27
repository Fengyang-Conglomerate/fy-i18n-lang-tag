//! Knowledge-free structural matching, unified matcher abstraction ([`LanguageMatcher`]), and structural fallback chains ([`StructuralFallbackIter`]).
//!
//! This module strictly has no dependency on CLDR or IANA language knowledge tables:
//! - [`StructuralMatcher`] scores canonical tags solely by structural hierarchy (language, script, region, variants, extensions).
//! - [`StructuralFallbackIter`] strips canonical prefixes layer by layer (zero-copy, zero heap allocation).
//! - Semantic matching involving `likelySubtags`, `parentLocales`, and cross-language equivalence lives in `fy-i18n-lang-tag-valid`.

mod fallback;
mod matcher;
mod structural;

pub use fallback::{
    StructuralCoreFallbackIter, StructuralFallbackIter, structural_fallback_chain,
    structural_fallback_chain_core_tag,
};
pub use matcher::{LanguageMatcher, MatchResult, PreferenceStrategy, PriorityMatchResult};
pub use structural::{
    ExtensionMatchScore, StructuralMatcher, StructuralScore, SubtagMatchLevel, VariantMatchScore,
};
