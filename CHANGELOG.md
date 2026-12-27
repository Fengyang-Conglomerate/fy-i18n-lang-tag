# Changelog

English | [简体中文](CHANGELOG.zh-CN.md)

All notable changes to `fy-i18n-lang-tag` are documented in this file. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/).

## [0.3.0] - 2026-12-27

This release is a complete architectural rewrite built on [`fy-refine 0.3`](https://crates.io/crates/fy-refine), split into a four-crate workspace (`fy-i18n-lang-tag`, `fy-i18n-lang-tag-core`, `fy-i18n-lang-tag-valid`, and `fy-i18n-lang-tag-macro`) with breaking API changes.

### Breaking Changes

- **New four-crate refinement architecture**: Replaces the previous `NormalTag<S>` / `PrivateUseTag<S>` / `Fixed<N>` / `Grow<N>` / `NormalTagView` hierarchy with contiguous canonical string carriers refined via `fy-refine::Subset<P, C>` (defaulting to a 32-byte, 1-byte-aligned fixed stack carrier `FixedAsciiStr<32>`, with polymorphic support for `str`, `SmallAscii`, `String`, `Box<str>`, `Arc<str>`, `Rc<str>`, `Cow<'_, str>`, and more) plus the compact `Copy` core triple `CoreTag` (17 bytes).
- **Pure modern UTS #35 fast path**: Primary parsing entry points strictly enforce modern UTS #35 (`unicode_bcp47_locale_id`, `-` separators only, `2*3ALPHA / 5*8ALPHA`); CLDR underscores / `root` and legacy RFC 5646 forms (`grandfathered`, `extlang`, standalone `x-`) are isolated behind explicit adapter boundaries (`legacy` and `valid::canonicalize_bcp47_*`).
- **Minimum Supported Rust Version (MSRV)**: Raised to Rust **1.88.0** (Edition 2024).

### Added

- **White-box zero-`unsafe` syntax predicate system**: Atomic subtags, base sequences, and Unicode `-u-` extensions (`IsRawUnicodeExtension` / `IsCanonicalUnicodeExtension`, built on `fy-refine 0.3` `IterSplitBefore` + `IterCountGe` + `IterCountNe` + `define_const_val!`) are 100% white-box purely compositional predicates, paired with a single-pass allocation-free `const` byte scanner reporting `ParseError` with exact byte spans (`DiagnosticSpan`).
- **View-anchored two-layer monotonic inheritance markers**: Introduces `HasRaw*` ← `HasCanonical*` ← `HasValid*` (including `LanguageId ⊂ LanguageTag` and `BasicLanguageRange ⊂ ExtendedLanguageRange`) and a complete suite of pure field projection operators `Get*`, enabling any downstream `Subset<UserPred, _>` layering to automatically inherit all extension methods, matching, and fallback capabilities.
- **`SmallAscii` 24-byte SSO carrier (`alloc` feature)**: Stores up to `<= 23` bytes inline on the stack with zero heap allocation and transparently spills longer inputs to `Box<str>` without capacity errors; together with `fy-refine 0.3`'s generalized `PureBorrow<str>`, the default stack carriers (`LanguageTag` / `ValidLanguageTag`) as well as `SmallAscii` and heap carriers directly support zero-allocation container lookups via `&str`, `&LanguageTagStr`, and `&ValidLanguageTagStr`.
- **Deterministic CLDR 49.1 / IANA knowledge crate (`valid` feature, pure `no_std`)**:
  - Strict modern registry validity refinements (including `-u-sd-` prefix consistency against explicit regions), read-only status queries, and advisory IANA variant `Prefix` diagnostics;
  - Construction-time inference caches `ResolvedCoreTag` / `ResolvedLanguageTag<C>` using `#[refine(opaque)]` (supporting `#[refine(cross_carrier)]` cross-carrier symmetric comparisons and zero-allocation `Borrow<str>` / `Borrow<LanguageTagStr>` / `Borrow<CoreTag>` lookups);
  - UTS #35 §4.3 `const fn` `maximize` / `minimize`, Annex C semantic alias canonicalization, `KnowledgeFallbackIter` following `parentLocales` (including `nonlikelyScript`), and multi-tier `KnowledgeMatcher` (with cached `Resolved*` fast paths).
- **Zero-`unsafe` compile-time procedural macros (`macro` / `valid-macro` features)**: Provides 18 syntax-only macros (with zero CLDR table dependencies) and 11 CLDR 49.1 registry-validated macros; non-canonical literals fail at compile time with canonical form suggestions, expanding to `#![forbid(unsafe_code)]`-clean `const { ... }` re-verification expressions on the target side.
- **Full RFC 4647 support and reparse-free editing**: Adds `BasicLanguageRange` / `ExtendedLanguageRange`, `basic_filter` / `extended_filter` / `basic_lookup`, `compose_language_tag*` / `with_core_tag*` / `with_tag_tail*` / `strip_tag_tail`, as well as strict canonical `serde` support and lenient normalizing `serde_normalize` adapters.

## [0.2.0] - 2026-10-16

- Rewritten as a no-`alloc` modern language tag parsing, canonicalization, and structural matching library based on `NormalTag<S>` / `PrivateUseTag<S>` and `NormalTagView` (MSRV 1.86.0).

## [0.1.0] - 2026-10-15

- Initial public release: `alloc`-based modern language tag parsing, canonicalization, and `Tag` enum.
