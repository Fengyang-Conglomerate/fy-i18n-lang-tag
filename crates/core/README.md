# fy-i18n-lang-tag-core

[![Crates.io](https://img.shields.io/crates/v/fy-i18n-lang-tag-core.svg)](https://crates.io/crates/fy-i18n-lang-tag-core)
[![docs.rs](https://img.shields.io/docsrs/fy-i18n-lang-tag-core)](https://docs.rs/fy-i18n-lang-tag-core)
[![Downloads](https://img.shields.io/crates/d/fy-i18n-lang-tag-core.svg)](https://crates.io/crates/fy-i18n-lang-tag-core)
[![CI](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml)
[![Coverage](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag/graph/badge.svg)](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag)
[![MSRV](https://img.shields.io/badge/MSRV-1.88%2B%20(Edition%202024)-orange?logo=rust)](https://blog.rust-lang.org/)
[![no_std](https://img.shields.io/badge/no__std-default-brightgreen)](https://crates.io/crates/fy-i18n-lang-tag-core)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-MIT)

Minimal knowledge-free syntax kernel for the `fy-i18n-lang-tag` workspace (default `no_std`, no heap allocation), built on [`fy-refine`](https://github.com/Fengyang-Conglomerate/fy-refine-code):

- **Compact stack and SSO carriers**: `FixedAsciiStr<N>` (strictly `N` bytes, 1-byte aligned, `Copy`, `HasView<View = str>`, `PureBorrow<str>`) and, under `alloc`, the 24-byte small-string-optimized carrier `SmallAscii` (zero heap allocation up to `<= 23` bytes, spilling transparently to the heap for longer inputs); all carriers natively support zero-allocation lookups via `&str` and `&*Str`;
- **Modern UTS #35 syntax refinement system**: White-box predicates for atomic subtags, base sequences, and Unicode `-u-` extensions (zero `unsafe`), a single-pass `const` scanner, canonicalization with an explicit-workspace `O(n + k log k)` sort/dedup engine, view-anchored two-layer monotonic inheritance markers (`HasRaw*` ← `HasCanonical*`, including `LanguageId ⊂ LanguageTag`), and pure field projections `Get*`;
- **Reparse-free editing and isolated legacy compatibility**: `compose_language_tag*` / `with_core_tag*` / `with_tag_tail*` and `legacy` adapters (CLDR underscores / `root` and BCP 47 standalone `x-`);
- **Knowledge-free structural matching and RFC 4647**: `StructuralMatcher`, `StructuralFallbackIter` / `StructuralCoreFallbackIter`, basic/extended language range refinements, and zero-allocation filtering/lookup (`basic_filter` / `extended_filter` / `basic_lookup`).

Dual-licensed under [Apache-2.0](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-APACHE) OR [MIT](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-MIT).
