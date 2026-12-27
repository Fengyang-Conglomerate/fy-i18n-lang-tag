# fy-i18n-lang-tag-macro

[![Crates.io](https://img.shields.io/crates/v/fy-i18n-lang-tag-macro.svg)](https://crates.io/crates/fy-i18n-lang-tag-macro)
[![docs.rs](https://img.shields.io/docsrs/fy-i18n-lang-tag-macro)](https://docs.rs/fy-i18n-lang-tag-macro)
[![Downloads](https://img.shields.io/crates/d/fy-i18n-lang-tag-macro.svg)](https://crates.io/crates/fy-i18n-lang-tag-macro)
[![CI](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml)
[![Coverage](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag/graph/badge.svg)](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag)
[![MSRV](https://img.shields.io/badge/MSRV-1.88%2B%20(Edition%202024)-orange?logo=rust)](https://blog.rust-lang.org/)
[![proc-macro](https://img.shields.io/badge/proc--macro-zero%20unsafe-blueviolet)](https://crates.io/crates/fy-i18n-lang-tag-macro)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-MIT)

Compile-time checked language tag literal procedural macros for the `fy-i18n-lang-tag` workspace (`#![forbid(unsafe_code)]`):

- Strictly requires source literals to be in canonical modern UTS #35 form (non-canonical input fails at compile time with direct canonical spelling suggestions);
- Default features provide 18 syntax-only macros (covering subtags, `-u-`/`-t-` keys, `CoreTag`, `LanguageId`, `TagTail`, `LanguageTag`, and RFC 4647 ranges) **without pulling in `fy-i18n-lang-tag-valid` or CLDR data tables**; enabling the `valid` feature adds 11 CLDR 49.1 registry-validated macros;
- After host-side validation, every macro expands to a hygienic, zero-`unsafe` `const { ... }` safe re-verification expression on the target side—supporting `const` / `static` evaluation, custom fixed capacities, and renamed crate paths via `crate = alias` (syntax macros work with the facade crate, standalone `fy-i18n-lang-tag-core`, and standalone `fy-i18n-lang-tag-valid`; knowledge macros work with the facade crate and standalone `fy-i18n-lang-tag-valid`).

Dual-licensed under [Apache-2.0](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-APACHE) OR [MIT](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/blob/main/LICENSE-MIT).
