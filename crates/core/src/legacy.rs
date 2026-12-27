//! Isolated legacy syntax compatibility adapters (explicit UTS #35 §3.3 boundary, keeping the modern fast path clean).
//!
//! The primary parser [`crate::normalize::parse_language_tag`] accepts strictly modern UTS #35
//! `unicode_bcp47_locale_id` tags. When interoperating with legacy external data, opt into these
//! boundary adapters explicitly:
//! - **`from_bcp47_language_tag*`**: extends modern syntax with RFC 5646 standalone private-use tags
//!   (`x-...` / `X-...`), mapping them canonically to `und-x-...` per UTS #35 §3.3.1 (syntax-only layer;
//!   does not perform grandfathered or `extlang` folding -- full RFC 5646 compatibility lives in
//!   `fy-i18n-lang-tag-valid::canonicalize_bcp47_language_tag*`).
//! - **`from_cldr_language_tag*`**: accepts CLDR legacy locale identifiers per UTS #35 §3.3.1.1:
//!   replaces `_` separators with `-`, maps standalone or extension-only `root` to `und`, and prepends
//!   `und-` before a leading 4-letter script subtag.
//! - **`to_cldr_language_tag` / `to_cldr_language_tag_fixed` / `to_cldr_language_tag_string`**: formats
//!   canonical tags back into CLDR legacy format per UTS #35 §3.3.1.2 (replaces `-` with `_`, and maps
//!   `und` to `root` if and only if the primary language is `und` with no script, region, or variants).
//!
//! Semantic canonicalization relying on CLDR alias tables (such as `iw` -> `he`, `cmn` -> `zh`,
//! grandfathered tags, and `extlang` folding) belongs to the knowledge-backed crate `fy-i18n-lang-tag-valid`.

#[cfg(feature = "alloc")]
use alloc::string::String;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use fy_refine::pure::ty::HasBase;
use fy_refine::subset::Subset;

use crate::carrier::{CapacityError, FixedAsciiStr};
use crate::normalize::parse_language_tag_fixed;
#[cfg(feature = "alloc")]
use crate::normalize::parse_language_tag_string;
use crate::normalize::writer::{FixedBuf, canonical_len_cldr, write_cldr_language_tag_const};
#[cfg(feature = "alloc")]
use crate::parse::ParseError;
#[cfg(feature = "alloc")]
use crate::parse::scanner::ParsedCldrLead;
use crate::parse::scanner::{
    next_segment, scan_cldr_language_tag, scan_private_extension, slice_bytes,
};
use crate::parse::{DiagnosticOrigin, TagError};
use crate::tag::{HasCanonicalLanguageTag, LanguageTag};

#[inline]
const fn starts_with_standalone_private(bytes: &[u8]) -> bool {
    if bytes.is_empty() || !bytes[0].eq_ignore_ascii_case(&b'x') {
        return false;
    }
    bytes.len() == 1 || bytes[1] == b'-'
}

// ============================================================================
// 1. RFC 5646 BCP 47 standalone private-use tag adapter (`x-...` -> `und-x-...`)
// ============================================================================

/// Parses an RFC 5646 BCP 47 tag into a custom-capacity fixed stack carrier (`const`):
/// accepts standalone private-use tags `x-...` in addition to modern UTS #35 tags, mapping them to canonical `und-x-...`.
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the mapped and canonicalized byte length exceeds `N`.
pub const fn from_bcp47_language_tag_fixed<const N: usize>(
    s: &str,
) -> Result<LanguageTag<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    if starts_with_standalone_private(bytes) {
        if let Err(e) = scan_private_extension(bytes, DiagnosticOrigin::Input) {
            return Err(TagError::Parse(e));
        }
        let required = bytes.len().saturating_add(4);
        if required > N {
            return Err(TagError::Capacity(CapacityError::new(required, N)));
        }
        let mut out = FixedBuf::<N>::new();
        out.push_bytes_exact(b"und-");
        out.push_lower::<false>(bytes);
        // SAFETY: `bytes` passed `scan_private_extension` and is lowercased; prefixing `"und-"` strictly satisfies `IsCanonicalLanguageTag`.
        return Ok(unsafe { Subset::from_val_unchecked(out.finish()) });
    }
    parse_language_tag_fixed::<N>(s)
}

/// Parses an RFC 5646 BCP 47 tag into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the mapped and canonicalized byte length exceeds 32.
#[inline]
pub const fn from_bcp47_language_tag(s: &str) -> Result<LanguageTag, TagError> {
    from_bcp47_language_tag_fixed::<32>(s)
}

/// Parses an RFC 5646 BCP 47 tag into a heap-allocated `LanguageTag<String>` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn from_bcp47_language_tag_string(s: &str) -> Result<LanguageTag<String>, ParseError> {
    let bytes = s.as_bytes();
    if starts_with_standalone_private(bytes) {
        scan_private_extension(bytes, DiagnosticOrigin::Input)?;
        let mut out = String::with_capacity(bytes.len().saturating_add(4));
        out.push_str("und-");
        for &b in bytes {
            out.push(b.to_ascii_lowercase() as char);
        }
        // SAFETY: `bytes` passed `scan_private_extension` and is lowercased; prefixing `"und-"` strictly satisfies `IsCanonicalLanguageTag`.
        return Ok(unsafe { Subset::from_val_unchecked(out) });
    }
    parse_language_tag_string(s)
}

// ============================================================================
// 2. CLDR legacy locale identifier adapter (`_` -> `-`, `root` -> `und`, leading script -> `und-Script`)
// ============================================================================

/// Parses a CLDR legacy locale identifier into a custom-capacity fixed stack carrier (`const`, zero intermediate buffers, no item truncation).
///
/// Accepts `_` separators, `root` (with optional extensions), and leading 4-letter script subtags per UTS #35 §3.3.1.1,
/// producing a canonical modern [`LanguageTag`].
///
/// # Errors
///
/// Returns [`TagError::Parse`] (with span pointing into the original input `s`) on invalid syntax, or [`TagError::Capacity`] if the canonicalized length exceeds `N` bytes.
pub const fn from_cldr_language_tag_fixed<const N: usize>(
    s: &str,
) -> Result<LanguageTag<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    let parsed = match scan_cldr_language_tag(bytes, DiagnosticOrigin::Input, true) {
        Ok(p) => p,
        Err(e) => return Err(TagError::Parse(e)),
    };
    let required = canonical_len_cldr(bytes, parsed);
    if required > N {
        return Err(TagError::Capacity(CapacityError::new(required, N)));
    }
    let mut out = FixedBuf::<N>::new();
    write_cldr_language_tag_const::<N>(&mut out, bytes, parsed);
    // SAFETY: Validated by `scan_cldr_language_tag` and canonicalized by `write_cldr_language_tag_const`, strictly satisfying `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Parses a CLDR legacy locale identifier into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized length exceeds 32 bytes.
#[inline]
pub const fn from_cldr_language_tag(s: &str) -> Result<LanguageTag, TagError> {
    from_cldr_language_tag_fixed::<32>(s)
}

/// Parses a CLDR legacy locale identifier into a heap-allocated `LanguageTag<String>` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span pointing into the original input `s` if syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn from_cldr_language_tag_string(s: &str) -> Result<LanguageTag<String>, ParseError> {
    let bytes = s.as_bytes();
    // Scan raw input without duplicate checking first so syntax errors (e.g., `root_US`, consecutive `_`) carry exact original spans.
    let parsed = scan_cldr_language_tag(bytes, DiagnosticOrigin::Input, false)?;
    // Normalize separators to `'-'` and rewrite `root` / leading script, then delegate deduplication and sorting to the `O(n + k log k)` heap canonicalizer.
    let cap = match parsed.lead {
        ParsedCldrLead::Language(_) => bytes.len(),
        ParsedCldrLead::Root => bytes.len().saturating_sub(1),
        ParsedCldrLead::Script { .. } => bytes.len().saturating_add(4),
    };
    let mut normalized_input = Vec::with_capacity(cap);
    let offset_delta: isize = match parsed.lead {
        ParsedCldrLead::Language(_) => {
            for &b in bytes {
                normalized_input.push(if b == b'_' { b'-' } else { b });
            }
            0
        }
        ParsedCldrLead::Root => {
            normalized_input.extend_from_slice(b"und");
            if bytes.len() > 4 {
                for &b in &bytes[4..] {
                    normalized_input.push(if b == b'_' { b'-' } else { b });
                }
            }
            1
        }
        ParsedCldrLead::Script { .. } => {
            normalized_input.extend_from_slice(b"und-");
            for &b in bytes {
                normalized_input.push(if b == b'_' { b'-' } else { b });
            }
            -4
        }
    };
    // SAFETY: `bytes` passed `scan_cldr_language_tag` as pure 7-bit ASCII, so the rewritten bytes are guaranteed valid UTF-8.
    let temp = unsafe { String::from_utf8_unchecked(normalized_input) };
    parse_language_tag_string(&temp).map_err(|mut err| {
        if let Some(span) = &mut err.span {
            if offset_delta > 0 {
                let d = offset_delta.unsigned_abs();
                span.start = span.start.saturating_add(d);
                span.end = span.end.saturating_add(d);
            } else if offset_delta < 0 {
                let d = offset_delta.unsigned_abs();
                span.start = span.start.saturating_sub(d);
                span.end = span.end.saturating_sub(d);
            }
        }
        err
    })
}

// ============================================================================
// 3. UTS #35 §3.3.1.2 reverse formatting: modern `LanguageTag` -> CLDR legacy format
// ============================================================================

/// Checks whether a canonical tag satisfies the UTS #35 §3.3.1.2 `und` -> `root` rule:
/// primary language is `und` with no `script`, `region`, or `variants` (i.e., bare `und` or immediately followed by a singleton extension `und-<singleton>-...`).
#[inline]
const fn should_emit_cldr_root(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 3 || bytes[0] != b'u' || bytes[1] != b'n' || bytes[2] != b'd' {
        return false;
    }
    if bytes.len() == 3 {
        return true;
    }
    // In a canonical tag, if the first subtag after `"und-"` has length 1 (`bytes[5] == b'-'`), it must be an extension singleton, meaning no script/region/variant is present.
    bytes[3] == b'-' && bytes.len() >= 6 && bytes[5] == b'-'
}

/// Formats a canonical modern tag into a fixed-capacity CLDR legacy string per UTS #35 §3.3.1.2 (`-` -> `_`, bare `und` and extension-only `und-*` -> `root`).
///
/// # Errors
///
/// Returns [`CapacityError`] if the formatted length (which grows by 1 byte when `und` becomes `root`) exceeds `N`.
pub fn to_cldr_language_tag_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<FixedAsciiStr<N>, CapacityError> {
    let s = tag.view().as_base();
    let bytes = s.as_bytes();
    let emit_root = should_emit_cldr_root(s);
    let required = if emit_root {
        bytes.len().saturating_add(1)
    } else {
        bytes.len()
    };
    if required > N {
        return Err(CapacityError::new(required, N));
    }
    let mut out = FixedBuf::<N>::new();
    let start = if emit_root {
        out.push_bytes_exact(b"root");
        let (lang_end, _) = next_segment(bytes, 0);
        lang_end
    } else {
        0
    };
    for &b in slice_bytes(bytes, start, bytes.len()) {
        out.push_byte(if b == b'-' { b'_' } else { b });
    }
    Ok(out.finish())
}

/// Formats a canonical modern tag into the default 32-byte CLDR legacy stack string per UTS #35 §3.3.1.2.
///
/// # Errors
///
/// Returns [`CapacityError`] if the formatted length exceeds 32 bytes.
#[inline]
pub fn to_cldr_language_tag<T: ?Sized + HasCanonicalLanguageTag>(
    tag: &T,
) -> Result<FixedAsciiStr<32>, CapacityError> {
    to_cldr_language_tag_fixed::<32>(tag)
}

/// Formats a canonical modern tag into a CLDR legacy `String` per UTS #35 §3.3.1.2 (no capacity limit).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn to_cldr_language_tag_string<T: ?Sized + HasCanonicalLanguageTag>(tag: &T) -> String {
    let s = tag.view().as_base();
    let bytes = s.as_bytes();
    let emit_root = should_emit_cldr_root(s);
    let mut out = String::with_capacity(if emit_root {
        bytes.len().saturating_add(1)
    } else {
        bytes.len()
    });
    let start = if emit_root {
        out.push_str("root");
        let (lang_end, _) = next_segment(bytes, 0);
        lang_end
    } else {
        0
    };
    for &b in slice_bytes(bytes, start, bytes.len()) {
        out.push(if b == b'-' { '_' } else { b as char });
    }
    out
}
