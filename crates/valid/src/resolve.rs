//! CLDR 49.1 Likely Subtags inference caching ([`ResolvedCoreTag`], [`ResolvedLanguageTag`]) and UTS #35 §4.3 maximize/minimize operations.

mod cache_types;
pub(crate) mod likely;

pub(crate) use cache_types::resolve_tag_effective;
pub use cache_types::{Resolution, ResolvedCoreTag, ResolvedLanguageTag};
pub use likely::{
    maximize_core_tag, maximize_language_tag, maximize_language_tag_fixed, minimize_core_tag,
    minimize_core_tag_favor_script, minimize_language_tag, minimize_language_tag_favor_script,
    minimize_language_tag_favor_script_fixed, minimize_language_tag_fixed,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use likely::{
    maximize_language_tag_string, minimize_language_tag_favor_script_string,
    minimize_language_tag_string,
};
