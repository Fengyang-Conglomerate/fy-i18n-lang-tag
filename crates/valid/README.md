# fy-i18n-lang-tag-valid

[![Crates.io](https://img.shields.io/crates/v/fy-i18n-lang-tag-valid.svg)](https://crates.io/crates/fy-i18n-lang-tag-valid)
[![docs.rs](https://img.shields.io/docsrs/fy-i18n-lang-tag-valid)](https://docs.rs/fy-i18n-lang-tag-valid)
[![Downloads](https://img.shields.io/crates/d/fy-i18n-lang-tag-valid.svg)](https://crates.io/crates/fy-i18n-lang-tag-valid)
[![CI](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml)
[![Coverage](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag/graph/badge.svg)](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag)
[![MSRV](https://img.shields.io/badge/MSRV-1.88%2B%20(Edition%202024)-orange?logo=rust)](https://blog.rust-lang.org/)
[![no_std](https://img.shields.io/badge/no__std-default-brightgreen)](https://crates.io/crates/fy-i18n-lang-tag-valid)
[![CLDR 49.1](https://img.shields.io/badge/CLDR-49.1%20%2F%20UTS%20%2335-blue)](https://unicode.org/reports/tr35/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-MIT)

CLDR 49.1 registry validity and linguistic knowledge crate for the `fy-i18n-lang-tag` workspace (default `no_std`, no heap allocation), built on frozen CLDR 49.1 and IANA Language Subtag Registry snapshots:

- **Strict modern registry validity refinements**: Dependent predicates `IsValid*`, refined types `Valid*<C>` / `Valid*Str` / `ValidCoreTag`, monotonic inheritance markers `HasValid*` (including `ValidLanguageId ⊂ ValidLanguageTag`), fully `const` validation (including `-u-sd-` prefix consistency with explicit regions), and exact-span `ValidationError`;
- **Read-only status queries and advisory variant prefixes**: `*_validity_status` queries and zero-allocation IANA variant `Prefix` diagnostics via `inspect_variant_prefixes`;
- **Likely Subtags and construction-time inference caches**: UTS #35 §4.3 `const fn` `maximize_core_tag` / `minimize_core_tag` and full-tag transforms (including synchronized `-t-` source language transforms), plus `ResolvedCoreTag` / `ResolvedLanguageTag<C>` with `#[refine(opaque)]` caching, `#[refine(cross_carrier)]` cross-carrier comparisons, `Borrow` lookups, optional `serde` support, and `-u-sd-` subdivision hints;
- **UTS #35 Annex C semantic alias canonicalization**: `canonicalize_core_tag`, modern canonical entry points `canonicalize_language_tag*` (strict multi-field → L → S → R → V precedence with Territory Exceptions and `-u-` `"true"` elision), and RFC 5646 BCP 47 compatibility entry points `canonicalize_bcp47_language_tag*` (covering grandfathered tags, `extlang` folding, and span remapping);
- **CLDR 49.1 knowledge fallback and matching**: `const fn` `parent_locale` (including `nonlikelyScript` rules), `KnowledgeFallbackIter`, and `KnowledgeMatcher` implementing `LanguageMatcher` (with zero-re-inference cached fast paths for homogeneous and cross-type `ResolvedLanguageTag` lookups).

Dual-licensed under [Apache-2.0](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-APACHE) OR [MIT](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-MIT).
