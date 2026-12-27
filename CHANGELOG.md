# Changelog

English | [简体中文](CHANGELOG.zh-CN.md)

All notable changes to `fy-i18n-lang-tag` are documented in this file. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/).

## [0.4.0] - 2026-12-27

This release upgrades the underlying refinement dependency to [`fy-refine 0.4`](https://crates.io/crates/fy-refine), tightens RFC 5646 §2.1 legacy grandfathered tag enforcement, fixes pure `no_std` high-variant canonicalization and knowledge-matching edge cases, and replaces the Python data generation script with the standalone pure-Rust tool `tools/cldr-gen`.

### Breaking Changes

- **Upgraded underlying dependency to `fy-refine 0.4`**: The workspace upgrades its publicly re-exported `fy-refine` dependency to `"0.4"`. When comparing standard-library strings (such as `&str` or `String`) against a `Subset`, place the `Subset` on the left-hand side (e.g. `tag == "zh-Hans-CN"`) or use `PureEq::pure_eq` for symmetric comparisons.
- **Strict RFC 5646 §2.1 irregular grandfathered contract**: `BCP47_LEGACY_RULES` now uses the data-driven `allow_extensions` field to distinguish valid `extlang` prefixes from irregular `grandfathered` whole tags; `canonicalize_bcp47_language_tag*` strictly rejects trailing extensions or private-use subtags appended to irregular `grandfathered` tags.

### Added

- **Standalone pure-Rust CLDR 49.1 data generator (`tools/cldr-gen`)**: Replaces the Python script with a workspace-`exclude`d Rust tool that reproduces frozen upstream SHA-256 verification and CLDR 49.1 XML / IANA registry parsing, supporting both regeneration and `--check` offline drift verification in CI.
- **Additional `serde_normalize` carrier adapters**: Adds lenient normalizing deserialization modules `language_tag_small`, `language_id_small`, `language_id_cow`, `language_id_box`, and `language_id_arc`, and switches `language_tag_cow` to `deserialize_str` to preserve zero-copy borrowing when input is already canonical.
- **Standalone `core` proc-macro path and facade root exports**: Adds a hidden self re-export in `fy-i18n-lang-tag-core` so syntax proc-macros work out of the box with `crate = fy_i18n_lang_tag_core`, and completes facade root re-exports for `ExtensionMatchScore` and extension `validate_*` constructors.
- **Safe carrier comparisons and feature forwarding**: Completes safe forward comparisons on `FixedAsciiStr<N>` and `SmallAscii` against `str` / `String` / `Box<str>` / `Cow<'_, str>` / `Subset` as well as reverse equality against `String`, and forwards `serde?/alloc` and `serde?/std` in `fy-i18n-lang-tag-valid`.

### Fixed

- **Pure `no_std` canonicalization with >128 variants**: Implements allocation-free lexicographic minimum selection with automatic deduplication in the `no_std` overflow branch of `canonicalize`, while tracking variants consumed by multi-field aliases so alias replacement remains strictly ordered, duplicate-free, and panic-free.
- **`KnowledgeMatcher` multi-field aliases and `-u-sd-` region matching**: Integrates multi-field and single-variant `languageAlias` reduction into `SideSnapshot` (covering `sgn-<REGION>`, `hy-arevmda`, `no-bokmal`, `und-aaland`, etc.) with `AliasEquivalent` tagging, and combines explicit regions with `-u-sd-` subdivision intent via `specified_region` to fix shared-parent and parent-child region matching.

### Quality & Testing

- Added comprehensive unit tests and `trybuild` compile-diagnostic UI tests for procedural macros (covering invalid syntax, zero capacity, argument order, non-canonical suggestions, CLDR 49.1 rejections, and standalone `core` paths), plus boundary and `serde_normalize` coverage tests across `core` and `valid`, raising workspace line coverage to 91%+.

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
