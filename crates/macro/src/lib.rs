//! `fy-i18n-lang-tag-macro`: compile-time checked procedural macros for language tag literals.
//!
//! Source literals must already be in strict canonical modern UTS #35 form (if only casing or
//! ordering is non-canonical, the compile error suggests the expected canonical spelling).
//! After validating syntax (and the CLDR 49.1 registry under the `valid` feature) on the host,
//! each macro expands strictly into a safe public `const { ... }` re-validation expression on the
//! target without emitting any `unsafe` code. Internal bindings use `Span::mixed_site()` for
//! hygiene, natively supporting `#![forbid(unsafe_code)]`, `const` / `static` evaluation, and
//! `crate = alias` path overrides (the `valid_*!` macros work with both the facade crate and the
//! standalone `fy_i18n_lang_tag_valid` path).

#![forbid(unsafe_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod args;

use proc_macro::TokenStream;
use proc_macro2::{Ident, Span};
use quote::quote;
use syn::parse_macro_input;

use fy_i18n_lang_tag_core::{
    CoreTag, RefinedStrExt, const_parse_basic_language_range, const_parse_extended_language_range,
    const_parse_language, const_parse_language_id, const_parse_language_tag, const_parse_region,
    const_parse_script, const_parse_tag_tail, const_parse_transform_key, const_parse_unicode_key,
    const_parse_variant, parse_basic_language_range_string, parse_extended_language_range_string,
    parse_language, parse_language_id_string, parse_language_tag_string, parse_region,
    parse_script, parse_tag_tail_string, parse_transform_key, parse_unicode_key, parse_variant,
};

use args::{LitWithCapAndCrate, LitWithCrate};

fn mixed_ident(name: &str) -> Ident {
    Ident::new(name, Span::mixed_site())
}

fn capacity_tokens(
    capacity: usize,
    capacity_lit: Option<&syn::LitInt>,
) -> proc_macro2::TokenStream {
    if let Some(lit) = capacity_lit {
        quote!(#lit)
    } else {
        quote!(#capacity)
    }
}

#[cfg(feature = "valid")]
fn compile_err(span: Span, msg: &str) -> TokenStream {
    syn::Error::new(span, msg).to_compile_error().into()
}

fn check_canonical_language(raw: &str, span: Span) -> Result<(), syn::Error> {
    if const_parse_language(raw).is_ok() {
        return Ok(());
    }
    if let Ok(canon) = parse_language(raw) {
        return Err(syn::Error::new(
            span,
            format!(
                "language subtag literal `{raw}` is not in canonical form; expected `{}`",
                canon.as_str()
            ),
        ));
    }
    Err(syn::Error::new(
        span,
        format!(
            "invalid primary language subtag literal `{raw}` (expected 2..=3 or 5..=8 ASCII letters)"
        ),
    ))
}

fn check_canonical_script(raw: &str, span: Span) -> Result<(), syn::Error> {
    if const_parse_script(raw).is_ok() {
        return Ok(());
    }
    if let Ok(canon) = parse_script(raw) {
        return Err(syn::Error::new(
            span,
            format!(
                "script subtag literal `{raw}` is not in canonical Titlecase form; expected `{}`",
                canon.as_str()
            ),
        ));
    }
    Err(syn::Error::new(
        span,
        format!("invalid script subtag literal `{raw}` (expected 4 ASCII letters)"),
    ))
}

fn check_canonical_region(raw: &str, span: Span) -> Result<(), syn::Error> {
    if const_parse_region(raw).is_ok() {
        return Ok(());
    }
    if let Ok(canon) = parse_region(raw) {
        return Err(syn::Error::new(
            span,
            format!(
                "region subtag literal `{raw}` is not in canonical uppercase form; expected `{}`",
                canon.as_str()
            ),
        ));
    }
    Err(syn::Error::new(
        span,
        format!(
            "invalid region subtag literal `{raw}` (expected 2 ASCII letters or 3 ASCII digits)"
        ),
    ))
}

fn check_canonical_variant(raw: &str, span: Span) -> Result<(), syn::Error> {
    if const_parse_variant(raw).is_ok() {
        return Ok(());
    }
    if let Ok(canon) = parse_variant(raw) {
        return Err(syn::Error::new(
            span,
            format!(
                "variant subtag literal `{raw}` is not in canonical lowercase form; expected `{}`",
                canon.as_str()
            ),
        ));
    }
    Err(syn::Error::new(
        span,
        format!("invalid variant subtag literal `{raw}` (expected 5..=8 alnum or DIGIT + 3 alnum)"),
    ))
}

fn check_canonical_unicode_key(raw: &str, span: Span) -> Result<(), syn::Error> {
    if const_parse_unicode_key(raw).is_ok() {
        return Ok(());
    }
    if let Ok(canon) = parse_unicode_key(raw) {
        return Err(syn::Error::new(
            span,
            format!(
                "unicode extension key literal `{raw}` is not in canonical lowercase form; expected `{}`",
                canon.as_str()
            ),
        ));
    }
    Err(syn::Error::new(
        span,
        format!("invalid unicode extension key literal `{raw}` (expected alnum + alpha)"),
    ))
}

fn check_canonical_transform_key(raw: &str, span: Span) -> Result<(), syn::Error> {
    if const_parse_transform_key(raw).is_ok() {
        return Ok(());
    }
    if let Ok(canon) = parse_transform_key(raw) {
        return Err(syn::Error::new(
            span,
            format!(
                "transform extension key literal `{raw}` is not in canonical lowercase form; expected `{}`",
                canon.as_str()
            ),
        ));
    }
    Err(syn::Error::new(
        span,
        format!("invalid transform extension key literal `{raw}` (expected alpha + digit)"),
    ))
}

fn check_canonical_core_tag(raw: &str, span: Span) -> Result<CoreTag, syn::Error> {
    match CoreTag::parse_canonical(raw) {
        Ok(parsed) => Ok(parsed),
        Err(err) => {
            if let Ok(canon) = CoreTag::parse(raw) {
                return Err(syn::Error::new(
                    span,
                    format!(
                        "core tag literal `{raw}` is not in canonical UTS #35 form; expected `{canon}`"
                    ),
                ));
            }
            Err(syn::Error::new(
                span,
                format!("invalid core tag literal `{raw}`: {err}"),
            ))
        }
    }
}

fn check_canonical_language_tag(raw: &str, span: Span) -> Result<(), syn::Error> {
    match const_parse_language_tag(raw) {
        Ok(_) => Ok(()),
        Err(err) => {
            if let Ok(canon) = parse_language_tag_string(raw) {
                return Err(syn::Error::new(
                    span,
                    format!(
                        "language tag literal `{raw}` is not in canonical UTS #35 form; expected `{}`",
                        canon.as_str()
                    ),
                ));
            }
            Err(syn::Error::new(
                span,
                format!("invalid language tag literal `{raw}`: {err}"),
            ))
        }
    }
}

fn check_canonical_language_id(raw: &str, span: Span) -> Result<(), syn::Error> {
    match const_parse_language_id(raw) {
        Ok(_) => Ok(()),
        Err(err) => {
            if let Ok(canon) = parse_language_id_string(raw) {
                return Err(syn::Error::new(
                    span,
                    format!(
                        "language id literal `{raw}` is not in canonical UTS #35 form; expected `{}`",
                        canon.as_str()
                    ),
                ));
            }
            Err(syn::Error::new(
                span,
                format!("invalid language id literal `{raw}`: {err}"),
            ))
        }
    }
}

fn check_canonical_tag_tail(raw: &str, span: Span) -> Result<(), syn::Error> {
    match const_parse_tag_tail(raw) {
        Ok(_) => Ok(()),
        Err(err) => {
            if let Ok(canon) = parse_tag_tail_string(raw) {
                return Err(syn::Error::new(
                    span,
                    format!(
                        "tag tail literal `{raw}` is not in canonical UTS #35 form; expected `{}`",
                        canon.as_str()
                    ),
                ));
            }
            Err(syn::Error::new(
                span,
                format!("invalid tag tail literal `{raw}`: {err}"),
            ))
        }
    }
}

fn check_canonical_basic_range(raw: &str, span: Span) -> Result<(), syn::Error> {
    match const_parse_basic_language_range(raw) {
        Ok(_) => Ok(()),
        Err(err) => {
            if let Ok(canon) = parse_basic_language_range_string(raw) {
                return Err(syn::Error::new(
                    span,
                    format!(
                        "basic language range literal `{raw}` is not in canonical lowercase form; expected `{}`",
                        canon.as_str()
                    ),
                ));
            }
            Err(syn::Error::new(
                span,
                format!("invalid basic language range literal `{raw}`: {err}"),
            ))
        }
    }
}

fn check_canonical_extended_range(raw: &str, span: Span) -> Result<(), syn::Error> {
    match const_parse_extended_language_range(raw) {
        Ok(_) => Ok(()),
        Err(err) => {
            if let Ok(canon) = parse_extended_language_range_string(raw) {
                return Err(syn::Error::new(
                    span,
                    format!(
                        "extended language range literal `{raw}` is not in canonical lowercase form; expected `{}`",
                        canon.as_str()
                    ),
                ));
            }
            Err(syn::Error::new(
                span,
                format!("invalid extended language range literal `{raw}`: {err}"),
            ))
        }
    }
}

fn check_capacity(
    raw: &str,
    lit_span: Span,
    capacity: usize,
    capacity_lit: Option<&syn::LitInt>,
    kind_label: &str,
    macro_name: &str,
) -> Result<(), syn::Error> {
    if raw.len() <= capacity {
        return Ok(());
    }
    let span = capacity_lit.map_or(lit_span, syn::LitInt::span);
    Err(syn::Error::new(
        span,
        format!(
            "{kind_label} literal `{raw}` requires {} bytes, exceeding fixed capacity {capacity}; \
             pass a larger capacity such as `{macro_name}!(\"{raw}\", {})` or use the `*_str!` view macro",
            raw.len(),
            raw.len()
        ),
    ))
}

fn expand_single_const(call: &proc_macro2::TokenStream, panic_msg: &str) -> TokenStream {
    let val = mixed_ident("__fy_i18n_val");
    quote! {
        const {
            #[allow(unused_qualifications, clippy::panic, clippy::unreadable_literal)]
            let #val = match #call {
                ::core::result::Result::Ok(#val) => #val,
                ::core::result::Result::Err(_) => ::core::panic!(#panic_msg),
            };
            #val
        }
    }
    .into()
}

#[cfg(feature = "valid")]
fn expand_validated_const(
    parse_call: &proc_macro2::TokenStream,
    validate_fn: &proc_macro2::TokenStream,
    parse_panic_msg: &str,
    valid_panic_msg: &str,
) -> TokenStream {
    let raw = mixed_ident("__fy_i18n_raw");
    let val = mixed_ident("__fy_i18n_val");
    quote! {
        const {
            #[allow(unused_qualifications, clippy::panic, clippy::unreadable_literal)]
            let #val = match #parse_call {
                ::core::result::Result::Ok(#raw) => match #validate_fn(#raw) {
                    ::core::result::Result::Ok(#val) => #val,
                    ::core::result::Result::Err(_) => ::core::panic!(#valid_panic_msg),
                },
                ::core::result::Result::Err(_) => ::core::panic!(#parse_panic_msg),
            };
            #val
        }
    }
    .into()
}

// ============================================================================
// 1. Pure-syntax compile-time macros (no `valid` feature, zero CLDR tables)
// ============================================================================

/// Validates a canonical primary language subtag literal at compile time and produces a `const`-usable `Language` (8-byte stack value).
///
/// Requires strictly canonical lowercase form; supports an optional `crate = alias` path override.
#[proc_macro]
pub fn language(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::parse_language(#lit)),
        "invalid canonical language literal",
    )
}

/// Validates a canonical script subtag literal at compile time and produces a `const`-usable `Script` (4-byte stack value).
///
/// Requires strictly canonical titlecase form (e.g., `"Hans"`); supports an optional `crate = alias` path override.
#[proc_macro]
pub fn script(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_script(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::parse_script(#lit)),
        "invalid canonical script literal",
    )
}

/// Validates a canonical region subtag literal at compile time and produces a `const`-usable `Region` (3-byte stack value).
///
/// Requires strictly canonical uppercase or 3-digit form (e.g., `"CN"`, `"419"`); supports an optional `crate = alias` path override.
#[proc_macro]
pub fn region(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_region(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::parse_region(#lit)),
        "invalid canonical region literal",
    )
}

/// Validates a canonical variant subtag literal at compile time and produces a `const`-usable `Variant` (8-byte stack value).
///
/// Requires strictly canonical lowercase form (e.g., `"fonipa"`); supports an optional `crate = alias` path override.
#[proc_macro]
pub fn variant(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_variant(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::parse_variant(#lit)),
        "invalid canonical variant literal",
    )
}

/// Validates a canonical Unicode `-u-` extension key literal at compile time and produces a `const`-usable `UnicodeKey` (2-byte stack value).
///
/// Requires strictly canonical lowercase form (e.g., `"ca"`, `"co"`, `"kn"`); supports an optional `crate = alias` path override.
#[proc_macro]
pub fn unicode_key(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_unicode_key(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::parse_unicode_key(#lit)),
        "invalid canonical unicode key literal",
    )
}

/// Validates a canonical Unicode `-u-` extension key literal at compile time and produces a zero-copy `&'static UnicodeKeyStr` view.
#[proc_macro]
pub fn unicode_key_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_unicode_key(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::const_parse_unicode_key(#lit)),
        "invalid canonical unicode key literal",
    )
}

/// Validates a canonical Transform `-t-` extension key literal at compile time and produces a `const`-usable `TransformKey` (2-byte stack value).
///
/// Requires strictly canonical lowercase form (e.g., `"m0"`, `"s0"`); supports an optional `crate = alias` path override.
#[proc_macro]
pub fn transform_key(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_transform_key(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::parse_transform_key(#lit)),
        "invalid canonical transform key literal",
    )
}

/// Validates a canonical Transform `-t-` extension key literal at compile time and produces a zero-copy `&'static TransformKeyStr` view.
#[proc_macro]
pub fn transform_key_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_transform_key(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::const_parse_transform_key(#lit)),
        "invalid canonical transform key literal",
    )
}

/// Validates a canonical core triple literal at compile time and produces a `const`-usable `CoreTag` (17-byte `Copy` value).
///
/// Requires strictly canonical UTS #35 casing (e.g., `"zh-Hans-CN"`); supports an optional `crate = alias` path override.
#[proc_macro]
pub fn core_tag(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_core_tag(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::CoreTag::parse_canonical(#lit)),
        "invalid canonical core tag literal",
    )
}

/// Validates a canonical modern language identifier literal at compile time and produces a `const`-usable `LanguageId<FixedAsciiStr<N>>` (default `N = 32`).
#[proc_macro]
pub fn language_id(input: TokenStream) -> TokenStream {
    let LitWithCapAndCrate {
        lit,
        capacity,
        capacity_lit,
        crate_path,
    } = parse_macro_input!(input as LitWithCapAndCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_id(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    if let Err(e) = check_capacity(
        &raw,
        lit.span(),
        capacity,
        capacity_lit.as_ref(),
        "language id",
        "language_id",
    ) {
        return e.to_compile_error().into();
    }
    let cap_tok = capacity_tokens(capacity, capacity_lit.as_ref());
    expand_single_const(
        &quote!(#crate_path::core::parse_language_id_fixed::<#cap_tok>(#lit)),
        "invalid canonical language id literal",
    )
}

/// Validates a canonical modern language identifier literal at compile time and produces a non-truncating `&'static LanguageIdStr` slice view (unbounded length).
#[proc_macro]
pub fn language_id_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_id(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::const_parse_language_id(#lit)),
        "invalid canonical language id literal",
    )
}

/// Validates a canonical non-empty tag tail literal at compile time and produces a non-truncating `&'static TagTailStr` slice view (unbounded length).
#[proc_macro]
pub fn tag_tail_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_tag_tail(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::const_parse_tag_tail(#lit)),
        "invalid canonical tag tail literal",
    )
}

/// Validates a canonical modern language tag literal at compile time and produces a `const`-usable `LanguageTag<FixedAsciiStr<N>>` (default `N = 32`).
///
/// Syntax: `language_tag!("zh-Hans-CN")`, `language_tag!("...", 64)`, `language_tag!("...", crate = alias)`,
/// or `language_tag!("...", 64, crate = alias)`.
#[proc_macro]
pub fn language_tag(input: TokenStream) -> TokenStream {
    let LitWithCapAndCrate {
        lit,
        capacity,
        capacity_lit,
        crate_path,
    } = parse_macro_input!(input as LitWithCapAndCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_tag(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    if let Err(e) = check_capacity(
        &raw,
        lit.span(),
        capacity,
        capacity_lit.as_ref(),
        "language tag",
        "language_tag",
    ) {
        return e.to_compile_error().into();
    }
    let cap_tok = capacity_tokens(capacity, capacity_lit.as_ref());
    expand_single_const(
        &quote!(#crate_path::core::parse_language_tag_fixed::<#cap_tok>(#lit)),
        "invalid canonical language tag literal",
    )
}

/// Validates a canonical modern language tag literal at compile time and produces a non-truncating `&'static LanguageTagStr` slice view (unbounded length).
#[proc_macro]
pub fn language_tag_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_tag(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::const_parse_language_tag(#lit)),
        "invalid canonical language tag literal",
    )
}

/// Validates a canonical RFC 4647 basic language range literal at compile time and produces a `const`-usable `BasicLanguageRange<FixedAsciiStr<N>>` (default `N = 32`).
#[proc_macro]
pub fn basic_language_range(input: TokenStream) -> TokenStream {
    let LitWithCapAndCrate {
        lit,
        capacity,
        capacity_lit,
        crate_path,
    } = parse_macro_input!(input as LitWithCapAndCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_basic_range(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    if let Err(e) = check_capacity(
        &raw,
        lit.span(),
        capacity,
        capacity_lit.as_ref(),
        "basic language range",
        "basic_language_range",
    ) {
        return e.to_compile_error().into();
    }
    let cap_tok = capacity_tokens(capacity, capacity_lit.as_ref());
    expand_single_const(
        &quote!(#crate_path::core::parse_basic_language_range_fixed::<#cap_tok>(#lit)),
        "invalid canonical basic language range literal",
    )
}

/// Validates a canonical RFC 4647 basic language range literal at compile time and produces a `&'static BasicLanguageRangeStr` slice view.
#[proc_macro]
pub fn basic_language_range_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_basic_range(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::const_parse_basic_language_range(#lit)),
        "invalid canonical basic language range literal",
    )
}

/// Validates a canonical RFC 4647 extended language range literal at compile time and produces a `const`-usable `ExtendedLanguageRange<FixedAsciiStr<N>>` (default `N = 32`).
#[proc_macro]
pub fn extended_language_range(input: TokenStream) -> TokenStream {
    let LitWithCapAndCrate {
        lit,
        capacity,
        capacity_lit,
        crate_path,
    } = parse_macro_input!(input as LitWithCapAndCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_extended_range(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    if let Err(e) = check_capacity(
        &raw,
        lit.span(),
        capacity,
        capacity_lit.as_ref(),
        "extended language range",
        "extended_language_range",
    ) {
        return e.to_compile_error().into();
    }
    let cap_tok = capacity_tokens(capacity, capacity_lit.as_ref());
    expand_single_const(
        &quote!(#crate_path::core::parse_extended_language_range_fixed::<#cap_tok>(#lit)),
        "invalid canonical extended language range literal",
    )
}

/// Validates a canonical RFC 4647 extended language range literal at compile time and produces a `&'static ExtendedLanguageRangeStr` slice view.
#[proc_macro]
pub fn extended_language_range_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_extended_range(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    expand_single_const(
        &quote!(#crate_path::core::const_parse_extended_language_range(#lit)),
        "invalid canonical extended language range literal",
    )
}

// ============================================================================
// 2. CLDR 49.1 registry-validated compile-time macros (requires `valid` feature)
// ============================================================================

/// Validates a canonical primary language subtag literal against the CLDR 49.1 registry at compile time and produces a `ValidLanguage`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_language(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_language(&raw) else {
        return compile_err(lit.span(), "invalid canonical language literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_language_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for language `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::parse_language(#lit)),
        &quote!(#crate_path::validity::validate_language_fixed),
        "invalid canonical language literal",
        "invalid CLDR 49.1 language literal",
    )
}

/// Validates a canonical script subtag literal against the CLDR 49.1 registry at compile time and produces a `ValidScript`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_script(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_script(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_script(&raw) else {
        return compile_err(lit.span(), "invalid canonical script literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_script_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for script `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::parse_script(#lit)),
        &quote!(#crate_path::validity::validate_script_fixed),
        "invalid canonical script literal",
        "invalid CLDR 49.1 script literal",
    )
}

/// Validates a canonical region subtag literal against the CLDR 49.1 registry at compile time and produces a `ValidRegion`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_region(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_region(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_region(&raw) else {
        return compile_err(lit.span(), "invalid canonical region literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_region_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for region `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::parse_region(#lit)),
        &quote!(#crate_path::validity::validate_region_fixed),
        "invalid canonical region literal",
        "invalid CLDR 49.1 region literal",
    )
}

/// Validates a canonical variant subtag literal against the CLDR 49.1 registry at compile time and produces a `ValidVariant`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_variant(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_variant(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_variant(&raw) else {
        return compile_err(lit.span(), "invalid canonical variant literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_variant_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for variant `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::parse_variant(#lit)),
        &quote!(#crate_path::validity::validate_variant_fixed),
        "invalid canonical variant literal",
        "invalid CLDR 49.1 variant literal",
    )
}

/// Validates a canonical Unicode `-u-` key literal against the CLDR 49.1 registry at compile time and produces a `ValidUnicodeKey`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_unicode_key(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_unicode_key(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_unicode_key(&raw) else {
        return compile_err(lit.span(), "invalid canonical unicode key literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_unicode_key_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for unicode key `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::parse_unicode_key(#lit)),
        &quote!(#crate_path::validity::validate_unicode_key_fixed),
        "invalid canonical unicode key literal",
        "invalid CLDR 49.1 unicode key literal",
    )
}

/// Validates a canonical Transform `-t-` key literal against the CLDR 49.1 registry at compile time and produces a `ValidTransformKey`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_transform_key(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_transform_key(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_transform_key(&raw) else {
        return compile_err(lit.span(), "invalid canonical transform key literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_transform_key_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for transform key `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::parse_transform_key(#lit)),
        &quote!(#crate_path::validity::validate_transform_key_fixed),
        "invalid canonical transform key literal",
        "invalid CLDR 49.1 transform key literal",
    )
}

/// Validates a canonical core triple literal against the CLDR 49.1 registry at compile time and produces a `ValidCoreTag` (17-byte `Copy` value).
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_core_tag(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    let parsed = match check_canonical_core_tag(&raw, lit.span()) {
        Ok(v) => v,
        Err(e) => return e.to_compile_error().into(),
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_core_tag(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for core tag `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::CoreTag::parse_canonical(#lit)),
        &quote!(#crate_path::validity::validate_core_tag),
        "invalid canonical core tag literal",
        "invalid CLDR 49.1 core tag literal",
    )
}

/// Validates a canonical modern language identifier literal against the CLDR 49.1 registry at compile time and produces a `ValidLanguageId<FixedAsciiStr<N>>` (default `N = 32`).
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_language_id(input: TokenStream) -> TokenStream {
    let LitWithCapAndCrate {
        lit,
        capacity,
        capacity_lit,
        crate_path,
    } = parse_macro_input!(input as LitWithCapAndCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_id(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_language_id(&raw) else {
        return compile_err(lit.span(), "invalid canonical language id literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_language_id_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for language id `{raw}`: {e}"),
        );
    }
    if let Err(e) = check_capacity(
        &raw,
        lit.span(),
        capacity,
        capacity_lit.as_ref(),
        "valid language id",
        "valid_language_id",
    ) {
        return e.to_compile_error().into();
    }
    let cap_tok = capacity_tokens(capacity, capacity_lit.as_ref());
    expand_validated_const(
        &quote!(#crate_path::core::parse_language_id_fixed::<#cap_tok>(#lit)),
        &quote!(#crate_path::validity::validate_language_id_fixed),
        "invalid canonical language id literal",
        "invalid CLDR 49.1 language id literal",
    )
}

/// Validates a canonical modern language identifier literal against the CLDR 49.1 registry at compile time and produces a `&'static ValidLanguageIdStr`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_language_id_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_id(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_language_id(&raw) else {
        return compile_err(lit.span(), "invalid canonical language id literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_language_id_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for language id `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::const_parse_language_id(#lit)),
        &quote!(#crate_path::validity::validate_language_id_ref),
        "invalid canonical language id literal",
        "invalid CLDR 49.1 language id literal",
    )
}

/// Validates a canonical modern language tag literal against the CLDR 49.1 registry at compile time and produces a `ValidLanguageTag<FixedAsciiStr<N>>` (default `N = 32`).
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_language_tag(input: TokenStream) -> TokenStream {
    let LitWithCapAndCrate {
        lit,
        capacity,
        capacity_lit,
        crate_path,
    } = parse_macro_input!(input as LitWithCapAndCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_tag(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_language_tag(&raw) else {
        return compile_err(lit.span(), "invalid canonical language tag literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_language_tag_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for language tag `{raw}`: {e}"),
        );
    }
    if let Err(e) = check_capacity(
        &raw,
        lit.span(),
        capacity,
        capacity_lit.as_ref(),
        "valid language tag",
        "valid_language_tag",
    ) {
        return e.to_compile_error().into();
    }
    let cap_tok = capacity_tokens(capacity, capacity_lit.as_ref());
    expand_validated_const(
        &quote!(#crate_path::core::parse_language_tag_fixed::<#cap_tok>(#lit)),
        &quote!(#crate_path::validity::validate_language_tag_fixed),
        "invalid canonical language tag literal",
        "invalid CLDR 49.1 language tag literal",
    )
}

/// Validates a canonical modern language tag literal against the CLDR 49.1 registry at compile time and produces a `&'static ValidLanguageTagStr`.
#[cfg(feature = "valid")]
#[cfg_attr(docsrs, doc(cfg(feature = "valid")))]
#[proc_macro]
pub fn valid_language_tag_str(input: TokenStream) -> TokenStream {
    let LitWithCrate { lit, crate_path } = parse_macro_input!(input as LitWithCrate);
    let raw = lit.value();
    if let Err(e) = check_canonical_language_tag(&raw, lit.span()) {
        return e.to_compile_error().into();
    }
    let Ok(parsed) = const_parse_language_tag(&raw) else {
        return compile_err(lit.span(), "invalid canonical language tag literal");
    };
    if let Err(e) = fy_i18n_lang_tag_valid::validate_language_tag_ref(parsed) {
        return compile_err(
            lit.span(),
            &format!("CLDR 49.1 validation failed for language tag `{raw}`: {e}"),
        );
    }
    expand_validated_const(
        &quote!(#crate_path::core::const_parse_language_tag(#lit)),
        &quote!(#crate_path::validity::validate_language_tag_ref),
        "invalid canonical language tag literal",
        "invalid CLDR 49.1 language tag literal",
    )
}
