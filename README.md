# fy-i18n-lang-tag

English | [简体中文](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/README.zh-CN.md)

[![Crates.io](https://img.shields.io/crates/v/fy-i18n-lang-tag.svg)](https://crates.io/crates/fy-i18n-lang-tag)
[![docs.rs](https://img.shields.io/docsrs/fy-i18n-lang-tag)](https://docs.rs/fy-i18n-lang-tag)
[![Downloads](https://img.shields.io/crates/d/fy-i18n-lang-tag.svg)](https://crates.io/crates/fy-i18n-lang-tag)
[![CI](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml)
[![Coverage](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag/graph/badge.svg)](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag)
[![MSRV](https://img.shields.io/badge/MSRV-1.88%2B%20(Edition%202024)-orange?logo=rust)](https://blog.rust-lang.org/)
[![no_std](https://img.shields.io/badge/no__std-supported-brightgreen)](#feature-matrix)
[![CLDR 49.1](https://img.shields.io/badge/CLDR-49.1%20%2F%20UTS%20%2335-blue)](https://unicode.org/reports/tr35/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![GitHub Stars](https://img.shields.io/github/stars/Fengyang-Conglomerate/fy-i18n-lang-tag?style=flat&logo=github)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag)

A `no_std` refinement-typed language and locale tag library built on [`fy-refine`](https://github.com/Fengyang-Conglomerate/fy-refine-code) and modern Unicode UTS #35 (Rev. 79 / `unicode_bcp47_locale_id` / CLDR 49.1).

## Key Features

- **Pure modern UTS #35 fast path**: The primary parsing path strictly follows modern `unicode_bcp47_locale_id` (`-` separators only, `2*3ALPHA / 5*8ALPHA`, canonical casing, and ordered subtags); legacy BCP 47 forms (grandfathered tags, `extlang`, standalone `x-`) and CLDR underscores / `root` are explicitly isolated behind the `legacy` and `canonicalize` adapter boundaries.
- **`fy-refine 0.4` dependent refinement and zero-cost abstractions**:
  - Atomic subtags, base sequences, and Unicode `-u-` extensions (`IsRawUnicodeExtension` / `IsCanonicalUnicodeExtension`) are implemented as 100% white-box refinement predicates (zero `unsafe`);
  - Complete tags, extensions, RFC 4647 ranges, and CLDR 49.1 registry validity use view-anchored two-layer monotonic inheritance markers (`HasRaw*` ← `HasCanonical*` ← `HasValid*`, including `LanguageId ⊂ LanguageTag` and `BasicLanguageRange ⊂ ExtendedLanguageRange`), so any downstream `Subset<UserPred, _>` layering automatically inherits all extension methods, matching, and fallback capabilities;
  - Strictly fixed-length compact stack carriers `FixedAsciiStr<N>` (1-byte aligned, `Copy`, supporting cross-capacity and symmetric `str` comparison): `Language` 8B, `Script` 4B, `Region` 3B, `CoreTag` / `ValidCoreTag` 17B, `LanguageTag` / `ValidLanguageTag` 32B; under `alloc`, an additional 24-byte small-string-optimized (SSO) carrier `SmallAscii` (zero heap allocation up to `<= 23` bytes, spilling automatically to the heap for longer inputs without capacity errors) plus `String`, `Box<str>`, `Arc<str>`, and `Cow<'_, str>` heap parsing entry points; all stack, SSO, and heap carriers satisfying `PureBorrow<str>` as well as multi-layer nested `ValidLanguageTag` types support zero-allocation table lookups via `&str`, `&LanguageTagStr`, and `&ValidLanguageTagStr` out of the box.
- **Deterministic knowledge layer (`valid` feature, pure `no_std`)**: Embeds frozen CLDR 49.1 and IANA registry snapshots compiled deterministically via the standalone pure-Rust tool `tools/cldr-gen` into zero-relocation static tables; provides strict modern registry validation (including `-u-sd-` prefix consistency with explicit regions and exact-span `ValidationError`), read-only status queries, advisory IANA variant `Prefix` diagnostics, `#[refine(opaque)]` + `#[refine(cross_carrier)]` construction-time inference caches (`ResolvedCoreTag` / `ResolvedLanguageTag<C>`, supporting cross-carrier symmetric comparison and `Borrow<str>` / `Borrow<LanguageTagStr>` lookups), UTS #35 §4.3 `const fn` `maximize`/`minimize`, Annex C semantic alias canonicalization, and `KnowledgeFallbackIter` & `KnowledgeMatcher` following `parentLocales` (including `nonlikelyScript` rules).
- **Zero-`unsafe` compile-time procedural macros (`macro` / `valid-macro` features)**: Require source literals to be in strict canonical form (producing compile-time errors with canonical suggestions for non-canonical input), and expand to hygienic, zero-`unsafe` `const { ... }` re-verification expressions on the target side—compatible with `#![forbid(unsafe_code)]`, `const` / `static` evaluation, and renamed dependencies (`crate = alias`).

## Workspace Structure

| Crate | Path | Responsibility |
| --- | --- | --- |
| `fy-i18n-lang-tag` | `crates/facade` | Unified facade crate: re-exports `core` / `valid` / `macro` and `prelude` according to the feature matrix (`#![forbid(unsafe_code)]`) |
| `fy-i18n-lang-tag-core` | `crates/core` | Minimal knowledge-free kernel (default `no_std`, no heap): `FixedAsciiStr<N>`, white-box/FSM syntax predicates, canonicalization engine, isolated legacy adapters, structural matching, and RFC 4647 |
| `fy-i18n-lang-tag-valid` | `crates/valid` | CLDR 49.1 knowledge crate (default `no_std`, no heap): registry validity refinements, `Resolved*` caches, Likely Subtags, Annex C alias canonicalization, knowledge fallback, and knowledge matching |
| `fy-i18n-lang-tag-macro` | `crates/macro` | Compile-time checked literal proc-macros (`#![forbid(unsafe_code)]`); syntax-only with zero CLDR dependency by default, with knowledge macros gated behind the `valid` feature |

## Feature Matrix

The facade `fy-i18n-lang-tag` uses `default = []` (pure `no_std`, no heap allocation, zero knowledge tables):

| Feature | Description |
| --- | --- |
| `alloc` | Enables the 24-byte SSO carrier `SmallAscii`, `String` / `Box<str>` / `Arc<str>` / `Cow<'_, str>` parsing, composition, and filtering entry points, and `O(n + k log k)` deserialization protection for `serde_normalize` (also compatible with `fy-refine`'s built-in `HasView<View = str>` carriers such as `Rc<str>`) |
| `std` | Enables standard library support (automatically implies `alloc`) |
| `serde` | Enables transparent serialization, strict canonical/registry-valid deserialization, and lenient normalizing `serde_normalize` adapters |
| `valid` | Enables CLDR 49.1 registry validity, inference caches, Likely Subtags, Annex C alias canonicalization, knowledge fallback, and knowledge matching |
| `macro` | Enables 18 syntax-only compile-time checked procedural macros (without pulling in `fy-i18n-lang-tag-valid`) |
| `valid-macro` | Enables 11 CLDR 49.1 registry-validated compile-time checked procedural macros (automatically enables `valid` and `macro`) |

## Quick Start

Add the dependency to your `Cargo.toml`:

```toml
[dependencies]
# Default: pure no_std, no heap allocation, zero knowledge tables
fy-i18n-lang-tag = "0.4"

# To enable CLDR 49.1 validation, knowledge matching, and compile-time macros:
# fy-i18n-lang-tag = { version = "0.4", features = ["valid-macro"] }
```

```rust
use fy_i18n_lang_tag::prelude::*;
use fy_i18n_lang_tag::{
    GetRegion, parse_language_tag, structural_fallback_chain,
};

// 1. Zero-allocation canonicalizing parse (32-byte Copy stack value)
let tag = parse_language_tag("ZH-hans-cn-u-co-PINYIN-kn-TRUE").unwrap();
assert_eq!(tag.as_str(), "zh-Hans-CN-u-co-pinyin-kn");
assert_eq!(tag.language().as_str(), "zh");
assert_eq!(tag.script().map(RefinedStrExt::as_str), Some("Hans"));
assert_eq!(tag.region().map(RefinedStrExt::as_str), Some("CN"));

// 2. Compose downstream domain constraints with zero unsafe while monotonically inheriting all tag capabilities
type TagWithRegion = Subset<
    fy_i18n_lang_tag::fy_refine::then!(GetRegion, fy_i18n_lang_tag::fy_refine::func::branch::IsSome),
    LanguageTag,
>;
let refined = TagWithRegion::try_from_val(tag).unwrap();
assert_eq!(structural_fallback_chain(&refined).count(), 4);
```

Compile-time validation and CLDR 49.1 knowledge negotiation with `valid-macro`:

```rust
use fy_i18n_lang_tag::prelude::*;

const ZH_MO: ValidLanguageTag = valid_language_tag!("zh-MO");
let available = [
    valid_language_tag!("zh-Hans-CN"),
    valid_language_tag!("zh-Hant-HK"),
    valid_language_tag!("zh-Hant-TW"),
];

// `zh-MO` resolves accurately to `zh-Hant-HK` via CLDR 49.1 likelySubtags + parentLocales, never crossing scripts to `zh-Hans-CN`
let matcher = KnowledgeMatcher::new();
let best = matcher.select_best(&ZH_MO, &available).unwrap();
assert_eq!(best.candidate.as_str(), "zh-Hant-HK");
```

## Local Verification & Data Reproduction

```bash
# Re-verify frozen upstream SHA-256 digests and deterministically regenerate (or offline-verify) static tables
cargo run --manifest-path tools/cldr-gen/Cargo.toml
cargo run --manifest-path tools/cldr-gen/Cargo.toml -- --check

# Formatting, lints, documentation, and full-feature tests
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
cargo test --workspace --all-features

# Bare-metal no-heap cross-check and Miri memory-safety verification
cargo check -p fy-i18n-lang-tag --no-default-features --features valid-macro --target thumbv7m-none-eabi
cargo +nightly miri test -p fy-i18n-lang-tag-core --all-features
cargo +nightly miri test -p fy-i18n-lang-tag-valid --all-features
```

## Star & Download History

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Fengyang-Conglomerate/fy-i18n-lang-tag/star-history/charts/star-chart.en.dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Fengyang-Conglomerate/fy-i18n-lang-tag/star-history/charts/star-chart.en.light.svg" />
    <img alt="fy-i18n-lang-tag Stars and crates.io Download History" width="100%" src="https://raw.githubusercontent.com/Fengyang-Conglomerate/fy-i18n-lang-tag/star-history/charts/star-chart.en.light.svg" />
  </picture>
</p>

## License

Dual-licensed under either [Apache-2.0](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-APACHE) or [MIT](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-MIT), at your option.
