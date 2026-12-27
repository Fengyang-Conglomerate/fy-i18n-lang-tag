//! Knowledge-based fallback chains and semantic language matching backed by CLDR 49.1 `likelySubtags` and `parentLocales` (`no_std`, zero heap allocation).
//!
//! This module extends the knowledge-free [`fy_i18n_lang_tag_core::matching::StructuralMatcher`] with CLDR 49.1 linguistic knowledge:
//! - [`parent_locale`] and [`KnowledgeFallbackIter`] strictly follow CLDR `parentLocales` (including `nonlikelyScript` rules, e.g.
//!   `zh-TW` -> `zh-Hant-TW` -> `zh-Hant` -> `und`, `zh-Hans-TW` -> `zh-Hans` -> `zh` -> `und`,
//!   `ru-Latn` -> `und`, `es-AR` -> `es-419` -> `es` -> `und`, `en-AT` -> `en-150` -> `en-001` -> `en` -> `und`);
//! - [`KnowledgeMatcher`] implements [`fy_i18n_lang_tag_core::LanguageMatcher`] for canonical tags,
//!   [`crate::ResolvedLanguageTag`] (zero-recomputation cached hot path and cross-type pairs), and [`crate::ResolvedCoreTag`].

mod fallback;
mod matcher;

pub use fallback::{
    KnowledgeFallbackIter, knowledge_fallback_chain, knowledge_fallback_chain_core_tag,
    parent_locale,
};
pub use matcher::{
    KnowledgeLanguageMatch, KnowledgeMatcher, KnowledgeRegionMatch, KnowledgeScore,
    KnowledgeScriptMatch,
};
