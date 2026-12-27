//! Unified argument parsing for proc-macros: string literal, optional fixed capacity, and optional `crate = path` override.

use syn::parse::{Parse, ParseStream};
use syn::{LitInt, LitStr, Path, Token};

/// Default fixed-capacity stack carrier size (32 bytes).
pub(crate) const DEFAULT_FIXED_CAPACITY: usize = 32;

/// Accepts a string literal and an optional `crate = path` argument.
pub(crate) struct LitWithCrate {
    pub(crate) lit: LitStr,
    pub(crate) crate_path: Path,
}

/// Accepts a string literal, an optional fixed capacity `N`, and an optional `crate = path` argument.
pub(crate) struct LitWithCapAndCrate {
    pub(crate) lit: LitStr,
    pub(crate) capacity: usize,
    pub(crate) capacity_lit: Option<LitInt>,
    pub(crate) crate_path: Path,
}

fn default_crate_path() -> Path {
    syn::parse_quote!(::fy_i18n_lang_tag)
}

fn parse_crate_override(input: ParseStream<'_>) -> syn::Result<Path> {
    let _kw: Token![crate] = input.parse()?;
    let _eq: Token![=] = input.parse()?;
    Path::parse_mod_style(input)
}

impl Parse for LitWithCrate {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let lit: LitStr = input.parse()?;
        let mut crate_path = default_crate_path();

        if input.peek(Token![,]) {
            let _comma: Token![,] = input.parse()?;
            if !input.is_empty() {
                crate_path = parse_crate_override(input)?;
                if input.peek(Token![,]) {
                    let _trailing: Token![,] = input.parse()?;
                }
            }
        }

        if !input.is_empty() {
            return Err(input.error("expected optional `crate = path` argument"));
        }

        Ok(Self { lit, crate_path })
    }
}

impl Parse for LitWithCapAndCrate {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let lit: LitStr = input.parse()?;
        let mut capacity = DEFAULT_FIXED_CAPACITY;
        let mut capacity_lit = None;
        let mut crate_path = default_crate_path();

        if input.peek(Token![,]) {
            let _comma: Token![,] = input.parse()?;
            if !input.is_empty() {
                if input.peek(Token![crate]) {
                    crate_path = parse_crate_override(input)?;
                    if input.peek(Token![,]) {
                        let _trailing: Token![,] = input.parse()?;
                        if input.peek(LitInt) {
                            return Err(input.error(
                                "fixed capacity must appear before `crate = path`, \
                                 e.g. `macro!(\"tag\", 64, crate = alias)`",
                            ));
                        }
                    }
                } else {
                    let cap_lit: LitInt = input.parse()?;
                    let parsed_cap: usize = cap_lit.base10_parse()?;
                    if parsed_cap == 0 {
                        return Err(syn::Error::new(
                            cap_lit.span(),
                            "fixed capacity must be greater than 0",
                        ));
                    }
                    capacity = parsed_cap;
                    capacity_lit = Some(cap_lit);

                    if input.peek(Token![,]) {
                        let _comma2: Token![,] = input.parse()?;
                        if !input.is_empty() {
                            crate_path = parse_crate_override(input)?;
                        }
                    }
                    if input.peek(Token![,]) {
                        let _trailing: Token![,] = input.parse()?;
                    }
                }
            }
        }

        if !input.is_empty() {
            return Err(
                input.error("expected optional fixed capacity integer and/or `crate = path`")
            );
        }

        Ok(Self {
            lit,
            capacity,
            capacity_lit,
            crate_path,
        })
    }
}
