//! Modern UTS #35 canonicalizing parsers, explicit-workspace `O(n + k log k)` canonicalizers,
//! heap/zero-copy `Cow` parsers, and re-parse-free composition/editing entry points.
//!
//! This module provides four cleanly layered families of entry points (with no legacy branches and
//! no truncation on the number of variants, attributes, or keys):
//! 1. **Stack fixed-capacity `const` parsers** (`parse_*` / `parse_*_fixed::<N>`): zero heap allocation,
//!    `const`-evaluable, checking capacity against the final canonicalized byte length (e.g., `"en-u-kn-true"`
//!    canonicalizes to 7 bytes and fits in `FixedAsciiStr<7>`).
//! 2. **Explicit-workspace `O(n + k log k)` parsers** (`parse_*_in_workspace::<N>`): zero heap allocation
//!    while defending against adversarial inputs with many repeated items, cleanly distinguishing parse errors,
//!    insufficient workspace slots, and insufficient output capacity.
//! 3. **`alloc` heap and zero-copy `Cow` parsers** (`parse_*_string` / `_cow` / `_box` / `_arc` / `_small`):
//!    `Cow` paths borrow zero-copy when the input is already canonical.
//! 4. **Re-parse-free composition and editing** (`compose_language_tag*`, `with_core_tag*`, `with_tag_tail*`,
//!    `strip_tag_tail`).

pub(crate) mod compose;
pub(crate) mod writer;

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
#[cfg(feature = "alloc")]
use alloc::boxed::Box;
#[cfg(feature = "alloc")]
use alloc::string::String;
#[cfg(feature = "alloc")]
use alloc::sync::Arc;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use fy_refine::subset::Subset;

#[cfg(feature = "alloc")]
use crate::carrier::SmallAscii;
use crate::carrier::{CapacityError, FixedAsciiStr};
#[cfg(feature = "alloc")]
use crate::parse::ParseError;
use crate::parse::scanner::{
    is_canonical_extension_list_bytes, is_canonical_language_id_bytes,
    is_canonical_language_tag_bytes, is_canonical_tag_tail_bytes,
    is_canonical_transform_extension_bytes, is_canonical_unicode_extension_bytes,
    scan_extension_list, scan_language_id, scan_language_tag, scan_tag_tail,
    scan_transform_extension, scan_unicode_extension,
};
use crate::parse::{
    DiagnosticOrigin, NormalizationError, NormalizationSlot, ParseErrorKind, TagError,
};
use crate::tag::{
    ExtensionList, LanguageId, LanguageTag, TagTail, TransformExtension, UnicodeExtension,
};
#[cfg(feature = "alloc")]
use crate::tag::{LanguageIdStr, LanguageTagStr};

#[cfg(feature = "alloc")]
use writer::ByteSink;
use writer::{
    FixedBuf, canonical_len_with_opt_u, check_segment_duplicates_ws, count_omitted_u_true_bytes,
    ensure_workspace, required_slots_extension_list, required_slots_language_tag,
    required_slots_tag_tail, required_slots_transform_ext, required_slots_unicode_ext,
    validate_opt_u_t_dups_ws, validate_transform_ext_dups_ws, validate_unicode_ext_dups_ws,
    write_extension_list_const, write_extension_list_ws, write_language_id_const,
    write_language_id_ws, write_language_tag_const, write_language_tag_ws, write_tag_tail_const,
    write_tag_tail_ws, write_transform_ext_const, write_transform_ext_ws, write_unicode_ext_const,
    write_unicode_ext_ws,
};

#[cfg(feature = "alloc")]
use writer::{finish_ascii_string, with_alloc_workspace};

pub use compose::{
    compose_language_tag, compose_language_tag_fixed, language_id_from_core_tag,
    language_tag_from_core_tag, strip_tag_tail, with_core_tag, with_core_tag_fixed, with_tag_tail,
    with_tag_tail_fixed,
};
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use compose::{compose_language_tag_string, with_core_tag_string, with_tag_tail_string};

// ============================================================================
// 1. Fixed-capacity `const` canonicalizers (zero heap allocation, unbounded item count, exact canonical capacity check)
// ============================================================================

/// Canonicalizes and parses a Unicode `-u-` extension into a custom-capacity fixed carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds `N`.
pub const fn parse_unicode_extension_fixed<const N: usize>(
    s: &str,
) -> Result<UnicodeExtension<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    let parsed = match scan_unicode_extension(bytes, DiagnosticOrigin::UnicodeExtension, true) {
        Ok(p) => p,
        Err(e) => return Err(TagError::Parse(e)),
    };
    let canonical_len = bytes
        .len()
        .saturating_sub(count_omitted_u_true_bytes::<false>(bytes));
    if canonical_len > N {
        return Err(TagError::Capacity(CapacityError::new(canonical_len, N)));
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_unicode_extension_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_unicode_ext_const::<N, false>(&mut out, bytes, parsed);
    }
    // SAFETY: The canonicalizing writer strictly guarantees `IsCanonicalUnicodeExtension`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes and parses a Unicode `-u-` extension into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds 32.
#[inline]
pub const fn parse_unicode_extension(s: &str) -> Result<UnicodeExtension, TagError> {
    parse_unicode_extension_fixed::<32>(s)
}

/// Canonicalizes and parses a Transform `-t-` extension into a custom-capacity fixed carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds `N`.
pub const fn parse_transform_extension_fixed<const N: usize>(
    s: &str,
) -> Result<TransformExtension<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    let parsed = match scan_transform_extension(bytes, DiagnosticOrigin::TransformExtension, true) {
        Ok(p) => p,
        Err(e) => return Err(TagError::Parse(e)),
    };
    if bytes.len() > N {
        return Err(TagError::Capacity(CapacityError::new(bytes.len(), N)));
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_transform_extension_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_transform_ext_const::<N, false>(&mut out, bytes, parsed);
    }
    // SAFETY: The canonicalizing writer strictly guarantees `IsCanonicalTransformExtension`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes and parses a Transform `-t-` extension into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds 32.
#[inline]
pub const fn parse_transform_extension(s: &str) -> Result<TransformExtension, TagError> {
    parse_transform_extension_fixed::<32>(s)
}

/// Canonicalizes and parses a standard extension list into a custom-capacity fixed carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds `N`.
pub const fn parse_extension_list_fixed<const N: usize>(
    s: &str,
) -> Result<ExtensionList<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    let parsed = match scan_extension_list(bytes, DiagnosticOrigin::ExtensionList, true) {
        Ok(p) => p,
        Err(e) => return Err(TagError::Parse(e)),
    };
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    if canonical_len > N {
        return Err(TagError::Capacity(CapacityError::new(canonical_len, N)));
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_extension_list_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_extension_list_const::<N, false>(
            &mut out,
            bytes,
            crate::parse::scanner::ByteSpan::new(0, bytes.len()),
        );
    }
    // SAFETY: 36-bucket counting sort and sub-extension canonicalization strictly guarantee `IsCanonicalExtensionList`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes and parses a standard extension list into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds 32.
#[inline]
pub const fn parse_extension_list(s: &str) -> Result<ExtensionList, TagError> {
    parse_extension_list_fixed::<32>(s)
}

/// Canonicalizes and parses a non-empty tag tail into a custom-capacity fixed carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds `N`.
pub const fn parse_tag_tail_fixed<const N: usize>(
    s: &str,
) -> Result<TagTail<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    let parsed = match scan_tag_tail(bytes, DiagnosticOrigin::TagTail, true) {
        Ok(p) => p,
        Err(e) => return Err(TagError::Parse(e)),
    };
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    if canonical_len > N {
        return Err(TagError::Capacity(CapacityError::new(canonical_len, N)));
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_tag_tail_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_tag_tail_const::<N>(&mut out, bytes, parsed);
    }
    // SAFETY: The canonicalizing writer strictly guarantees `IsCanonicalTagTail`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes and parses a non-empty tag tail into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds 32.
#[inline]
pub const fn parse_tag_tail(s: &str) -> Result<TagTail, TagError> {
    parse_tag_tail_fixed::<32>(s)
}

/// Canonicalizes and parses a modern UTS #35 language identifier (`LanguageId`) into a custom-capacity fixed carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds `N`.
pub const fn parse_language_id_fixed<const N: usize>(
    s: &str,
) -> Result<LanguageId<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    let parsed = match scan_language_id(bytes, DiagnosticOrigin::LanguageId, true) {
        Ok(p) => p,
        Err(e) => return Err(TagError::Parse(e)),
    };
    if bytes.len() > N {
        return Err(TagError::Capacity(CapacityError::new(bytes.len(), N)));
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_language_id_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_language_id_const::<N, false>(&mut out, bytes, parsed, false);
    }
    // SAFETY: Case normalization and ascending variant sorting strictly guarantee `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes and parses a modern UTS #35 language identifier (`LanguageId`) into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds 32.
#[inline]
pub const fn parse_language_id(s: &str) -> Result<LanguageId, TagError> {
    parse_language_id_fixed::<32>(s)
}

/// Canonicalizes and parses a modern UTS #35 full language tag (`unicode_bcp47_locale_id`) into a custom-capacity fixed carrier (`const`).
///
/// The fast path enforces strictly modern UTS #35 syntax (rejecting `_`, `root`, standalone `x-`, `extlang`, and legacy grandfathered tags);
/// capacity is checked against the final canonicalized length (e.g., `"en-u-kn-true"` canonicalizes to `"en-u-kn"`, fitting in 7 bytes).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds `N`.
pub const fn parse_language_tag_fixed<const N: usize>(
    s: &str,
) -> Result<LanguageTag<FixedAsciiStr<N>>, TagError> {
    let bytes = s.as_bytes();
    let parsed = match scan_language_tag(bytes, DiagnosticOrigin::Input, true) {
        Ok(p) => p,
        Err(e) => return Err(TagError::Parse(e)),
    };
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    if canonical_len > N {
        return Err(TagError::Capacity(CapacityError::new(canonical_len, N)));
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_language_tag_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_language_tag_const::<N>(&mut out, bytes, parsed);
    }
    // SAFETY: The output strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes and parses a modern UTS #35 full language tag into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] on invalid syntax, or [`TagError::Capacity`] if the canonicalized byte length exceeds 32.
#[inline]
pub const fn parse_language_tag(s: &str) -> Result<LanguageTag, TagError> {
    parse_language_tag_fixed::<32>(s)
}

// ============================================================================
// 2. Explicit-workspace `O(n + k log k)` zero-heap-allocation canonicalizers
// ============================================================================

/// Canonicalizes a Unicode `-u-` extension in worst-case `O(n + k log k)` time with zero heap allocation using a caller-supplied [`NormalizationSlot`] workspace.
///
/// # Errors
///
/// Strictly distinguishes syntax errors ([`NormalizationError::Parse`]), insufficient workspace slots ([`NormalizationError::Workspace`]),
/// and insufficient output capacity ([`NormalizationError::Capacity`]).
pub fn parse_unicode_extension_in_workspace<const N: usize>(
    s: &str,
    workspace: &mut [NormalizationSlot],
) -> Result<UnicodeExtension<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_unicode_extension(bytes, DiagnosticOrigin::UnicodeExtension, false)?;
    let req = required_slots_unicode_ext(parsed);
    ensure_workspace(req, workspace.len())?;
    validate_unicode_ext_dups_ws(bytes, parsed, DiagnosticOrigin::UnicodeExtension, workspace)?;
    let canonical_len = bytes
        .len()
        .saturating_sub(count_omitted_u_true_bytes::<false>(bytes));
    if canonical_len > N {
        return Err(CapacityError::new(canonical_len, N).into());
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_unicode_extension_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_unicode_ext_ws(&mut out, bytes, parsed, workspace);
    }
    // SAFETY: Syntax validation, deduplication, and workspace-backed canonicalization strictly guarantee `IsCanonicalUnicodeExtension`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes a Transform `-t-` extension in worst-case `O(n + k log k)` time with zero heap allocation using a caller-supplied [`NormalizationSlot`] workspace.
///
/// # Errors
///
/// Strictly distinguishes [`NormalizationError::Parse`], [`NormalizationError::Workspace`], and [`NormalizationError::Capacity`].
pub fn parse_transform_extension_in_workspace<const N: usize>(
    s: &str,
    workspace: &mut [NormalizationSlot],
) -> Result<TransformExtension<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_transform_extension(bytes, DiagnosticOrigin::TransformExtension, false)?;
    let req = required_slots_transform_ext(parsed);
    ensure_workspace(req, workspace.len())?;
    validate_transform_ext_dups_ws(
        bytes,
        parsed,
        DiagnosticOrigin::TransformExtension,
        workspace,
    )?;
    if bytes.len() > N {
        return Err(CapacityError::new(bytes.len(), N).into());
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_transform_extension_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_transform_ext_ws(&mut out, bytes, parsed, workspace);
    }
    // SAFETY: Syntax validation, deduplication, and workspace-backed canonicalization strictly guarantee `IsCanonicalTransformExtension`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes a standard extension list in worst-case `O(n + k log k)` time with zero heap allocation using a caller-supplied [`NormalizationSlot`] workspace.
///
/// # Errors
///
/// Strictly distinguishes [`NormalizationError::Parse`], [`NormalizationError::Workspace`], and [`NormalizationError::Capacity`].
pub fn parse_extension_list_in_workspace<const N: usize>(
    s: &str,
    workspace: &mut [NormalizationSlot],
) -> Result<ExtensionList<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_extension_list(bytes, DiagnosticOrigin::ExtensionList, false)?;
    let req = required_slots_extension_list(bytes, parsed);
    ensure_workspace(req, workspace.len())?;
    validate_opt_u_t_dups_ws(
        bytes,
        parsed.unicode_ext,
        parsed.transform_ext,
        DiagnosticOrigin::ExtensionList,
        workspace,
    )?;
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    if canonical_len > N {
        return Err(CapacityError::new(canonical_len, N).into());
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_extension_list_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_extension_list_ws(
            &mut out,
            bytes,
            crate::parse::scanner::ByteSpan::new(0, bytes.len()),
            workspace,
        );
    }
    // SAFETY: Syntax validation, deduplication, 36-bucket counting sort, and sub-extension canonicalization strictly guarantee `IsCanonicalExtensionList`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes a non-empty tag tail in worst-case `O(n + k log k)` time with zero heap allocation using a caller-supplied [`NormalizationSlot`] workspace.
///
/// # Errors
///
/// Strictly distinguishes [`NormalizationError::Parse`], [`NormalizationError::Workspace`], and [`NormalizationError::Capacity`].
pub fn parse_tag_tail_in_workspace<const N: usize>(
    s: &str,
    workspace: &mut [NormalizationSlot],
) -> Result<TagTail<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_tag_tail(bytes, DiagnosticOrigin::TagTail, false)?;
    let req = required_slots_tag_tail(bytes, parsed);
    ensure_workspace(req, workspace.len())?;
    if let Some(vars) = parsed.variants {
        check_segment_duplicates_ws(
            bytes,
            vars,
            parsed.variant_count,
            workspace,
            ParseErrorKind::DuplicateVariant,
            DiagnosticOrigin::TagTail,
        )?;
    }
    validate_opt_u_t_dups_ws(
        bytes,
        parsed.unicode_ext,
        parsed.transform_ext,
        DiagnosticOrigin::TagTail,
        workspace,
    )?;
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    if canonical_len > N {
        return Err(CapacityError::new(canonical_len, N).into());
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_tag_tail_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_tag_tail_ws(&mut out, bytes, parsed, workspace);
    }
    // SAFETY: The output strictly satisfies `IsCanonicalTagTail`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes a modern language identifier in worst-case `O(n + k log k)` time with zero heap allocation using a caller-supplied [`NormalizationSlot`] workspace.
///
/// # Errors
///
/// Strictly distinguishes [`NormalizationError::Parse`], [`NormalizationError::Workspace`], and [`NormalizationError::Capacity`].
pub fn parse_language_id_in_workspace<const N: usize>(
    s: &str,
    workspace: &mut [NormalizationSlot],
) -> Result<LanguageId<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_language_id(bytes, DiagnosticOrigin::LanguageId, false)?;
    let req = if parsed.variant_count > 1 {
        parsed.variant_count
    } else {
        0
    };
    ensure_workspace(req, workspace.len())?;
    if let Some(vars) = parsed.variants {
        check_segment_duplicates_ws(
            bytes,
            vars,
            parsed.variant_count,
            workspace,
            ParseErrorKind::DuplicateVariant,
            DiagnosticOrigin::LanguageId,
        )?;
    }
    if bytes.len() > N {
        return Err(CapacityError::new(bytes.len(), N).into());
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_language_id_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_language_id_ws(&mut out, bytes, parsed, false, workspace);
    }
    // SAFETY: The output strictly satisfies `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Canonicalizes a full language tag in worst-case `O(n + k log k)` time with zero heap allocation using a caller-supplied [`NormalizationSlot`] workspace.
///
/// Recommended for untrusted inputs (e.g., from network traffic) with arbitrary numbers of variants or extensions
/// to prevent quadratic blowup while reporting exact slot requirements.
///
/// # Errors
///
/// Strictly distinguishes [`NormalizationError::Parse`], [`NormalizationError::Workspace`], and [`NormalizationError::Capacity`].
pub fn parse_language_tag_in_workspace<const N: usize>(
    s: &str,
    workspace: &mut [NormalizationSlot],
) -> Result<LanguageTag<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_language_tag(bytes, DiagnosticOrigin::Input, false)?;
    let req = required_slots_language_tag(bytes, parsed);
    ensure_workspace(req, workspace.len())?;
    if let Some(vars) = parsed.language_id.variants {
        check_segment_duplicates_ws(
            bytes,
            vars,
            parsed.language_id.variant_count,
            workspace,
            ParseErrorKind::DuplicateVariant,
            DiagnosticOrigin::Input,
        )?;
    }
    validate_opt_u_t_dups_ws(
        bytes,
        parsed.unicode_ext,
        parsed.transform_ext,
        DiagnosticOrigin::Input,
        workspace,
    )?;
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    if canonical_len > N {
        return Err(CapacityError::new(canonical_len, N).into());
    }
    let mut out = FixedBuf::<N>::new();
    if is_canonical_language_tag_bytes(bytes) {
        out.push_bytes_exact(bytes);
    } else {
        write_language_tag_ws(&mut out, bytes, parsed, workspace);
    }
    // SAFETY: The output strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

// ============================================================================
// 3. `alloc` heap and zero-copy `Cow` canonicalizers (worst-case `O(n + k log k)` on all paths)
// ============================================================================

/// Canonicalizes and parses a Unicode `-u-` extension into a `String` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_unicode_extension_string(s: &str) -> Result<UnicodeExtension<String>, ParseError> {
    let bytes = s.as_bytes();
    let parsed = scan_unicode_extension(bytes, DiagnosticOrigin::UnicodeExtension, false)?;
    let req = required_slots_unicode_ext(parsed);
    let canonical_len = bytes
        .len()
        .saturating_sub(count_omitted_u_true_bytes::<false>(bytes));
    let out = with_alloc_workspace(req, |ws| -> Result<String, ParseError> {
        validate_unicode_ext_dups_ws(bytes, parsed, DiagnosticOrigin::UnicodeExtension, ws)?;
        let mut buf = Vec::with_capacity(canonical_len);
        if is_canonical_unicode_extension_bytes(bytes) {
            buf.push_bytes_exact(bytes);
        } else {
            write_unicode_ext_ws(&mut buf, bytes, parsed, ws);
        }
        // SAFETY: The canonicalizing writer emits only 7-bit ASCII bytes, which are always valid UTF-8.
        Ok(unsafe { finish_ascii_string(buf) })
    })?;
    // SAFETY: The written string strictly satisfies `IsCanonicalUnicodeExtension`.
    Ok(unsafe { Subset::from_val_unchecked(out) })
}

/// Canonicalizes and parses a Unicode `-u-` extension into `Cow<'_, str>` (borrows zero-copy when already canonical).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_unicode_extension_cow(s: &str) -> Result<UnicodeExtension<Cow<'_, str>>, ParseError> {
    if is_canonical_unicode_extension_bytes(s.as_bytes()) {
        // SAFETY: `s` passed `is_canonical_unicode_extension_bytes`.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    let owned = parse_unicode_extension_string(s)?.into_inner();
    // SAFETY: `owned` comes from canonicalizing parsing and strictly satisfies `IsCanonicalUnicodeExtension`.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
}

/// Canonicalizes and parses a Transform `-t-` extension into a `String` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_transform_extension_string(s: &str) -> Result<TransformExtension<String>, ParseError> {
    let bytes = s.as_bytes();
    let parsed = scan_transform_extension(bytes, DiagnosticOrigin::TransformExtension, false)?;
    let req = required_slots_transform_ext(parsed);
    let out = with_alloc_workspace(req, |ws| -> Result<String, ParseError> {
        validate_transform_ext_dups_ws(bytes, parsed, DiagnosticOrigin::TransformExtension, ws)?;
        let mut buf = Vec::with_capacity(bytes.len());
        if is_canonical_transform_extension_bytes(bytes) {
            buf.push_bytes_exact(bytes);
        } else {
            write_transform_ext_ws(&mut buf, bytes, parsed, ws);
        }
        // SAFETY: The canonicalizing writer emits only 7-bit ASCII bytes, which are always valid UTF-8.
        Ok(unsafe { finish_ascii_string(buf) })
    })?;
    // SAFETY: The written string strictly satisfies `IsCanonicalTransformExtension`.
    Ok(unsafe { Subset::from_val_unchecked(out) })
}

/// Canonicalizes and parses a Transform `-t-` extension into `Cow<'_, str>` (borrows zero-copy when already canonical).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_transform_extension_cow(
    s: &str,
) -> Result<TransformExtension<Cow<'_, str>>, ParseError> {
    if is_canonical_transform_extension_bytes(s.as_bytes()) {
        // SAFETY: `s` passed `is_canonical_transform_extension_bytes`.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    let owned = parse_transform_extension_string(s)?.into_inner();
    // SAFETY: `owned` comes from canonicalizing parsing and strictly satisfies `IsCanonicalTransformExtension`.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
}

/// Canonicalizes and parses a standard extension list into a `String` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_extension_list_string(s: &str) -> Result<ExtensionList<String>, ParseError> {
    let bytes = s.as_bytes();
    let parsed = scan_extension_list(bytes, DiagnosticOrigin::ExtensionList, false)?;
    let req = required_slots_extension_list(bytes, parsed);
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    let out = with_alloc_workspace(req, |ws| -> Result<String, ParseError> {
        validate_opt_u_t_dups_ws(
            bytes,
            parsed.unicode_ext,
            parsed.transform_ext,
            DiagnosticOrigin::ExtensionList,
            ws,
        )?;
        let mut buf = Vec::with_capacity(canonical_len);
        if is_canonical_extension_list_bytes(bytes) {
            buf.push_bytes_exact(bytes);
        } else {
            write_extension_list_ws(
                &mut buf,
                bytes,
                crate::parse::scanner::ByteSpan::new(0, bytes.len()),
                ws,
            );
        }
        // SAFETY: The canonicalizing writer emits only 7-bit ASCII bytes, which are always valid UTF-8.
        Ok(unsafe { finish_ascii_string(buf) })
    })?;
    // SAFETY: The written string strictly satisfies `IsCanonicalExtensionList`.
    Ok(unsafe { Subset::from_val_unchecked(out) })
}

/// Canonicalizes and parses a standard extension list into `Cow<'_, str>` (borrows zero-copy when already canonical).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_extension_list_cow(s: &str) -> Result<ExtensionList<Cow<'_, str>>, ParseError> {
    if is_canonical_extension_list_bytes(s.as_bytes()) {
        // SAFETY: `s` passed `is_canonical_extension_list_bytes`.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    let owned = parse_extension_list_string(s)?.into_inner();
    // SAFETY: `owned` comes from canonicalizing parsing and strictly satisfies `IsCanonicalExtensionList`.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
}

/// Canonicalizes and parses a non-empty tag tail into a `String` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_tag_tail_string(s: &str) -> Result<TagTail<String>, ParseError> {
    let bytes = s.as_bytes();
    let parsed = scan_tag_tail(bytes, DiagnosticOrigin::TagTail, false)?;
    let req = required_slots_tag_tail(bytes, parsed);
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    let out = with_alloc_workspace(req, |ws| -> Result<String, ParseError> {
        if let Some(vars) = parsed.variants {
            check_segment_duplicates_ws(
                bytes,
                vars,
                parsed.variant_count,
                ws,
                ParseErrorKind::DuplicateVariant,
                DiagnosticOrigin::TagTail,
            )?;
        }
        validate_opt_u_t_dups_ws(
            bytes,
            parsed.unicode_ext,
            parsed.transform_ext,
            DiagnosticOrigin::TagTail,
            ws,
        )?;
        let mut buf = Vec::with_capacity(canonical_len);
        if is_canonical_tag_tail_bytes(bytes) {
            buf.push_bytes_exact(bytes);
        } else {
            write_tag_tail_ws(&mut buf, bytes, parsed, ws);
        }
        // SAFETY: The canonicalizing writer emits only 7-bit ASCII bytes, which are always valid UTF-8.
        Ok(unsafe { finish_ascii_string(buf) })
    })?;
    // SAFETY: The written string strictly satisfies `IsCanonicalTagTail`.
    Ok(unsafe { Subset::from_val_unchecked(out) })
}

/// Canonicalizes and parses a non-empty tag tail into `Cow<'_, str>` (borrows zero-copy when already canonical).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_tag_tail_cow(s: &str) -> Result<TagTail<Cow<'_, str>>, ParseError> {
    if is_canonical_tag_tail_bytes(s.as_bytes()) {
        // SAFETY: `s` passed `is_canonical_tag_tail_bytes`.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    let owned = parse_tag_tail_string(s)?.into_inner();
    // SAFETY: `owned` comes from canonicalizing parsing and strictly satisfies `IsCanonicalTagTail`.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
}

/// Canonicalizes and parses a modern UTS #35 language identifier into a `String` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_id_string(s: &str) -> Result<LanguageId<String>, ParseError> {
    let bytes = s.as_bytes();
    let parsed = scan_language_id(bytes, DiagnosticOrigin::LanguageId, false)?;
    let req = if parsed.variant_count > 1 {
        parsed.variant_count
    } else {
        0
    };
    let out = with_alloc_workspace(req, |ws| -> Result<String, ParseError> {
        if let Some(vars) = parsed.variants {
            check_segment_duplicates_ws(
                bytes,
                vars,
                parsed.variant_count,
                ws,
                ParseErrorKind::DuplicateVariant,
                DiagnosticOrigin::LanguageId,
            )?;
        }
        let mut buf = Vec::with_capacity(bytes.len());
        if is_canonical_language_id_bytes(bytes) {
            buf.push_bytes_exact(bytes);
        } else {
            write_language_id_ws(&mut buf, bytes, parsed, false, ws);
        }
        // SAFETY: The canonicalizing writer emits only 7-bit ASCII bytes, which are always valid UTF-8.
        Ok(unsafe { finish_ascii_string(buf) })
    })?;
    // SAFETY: The written string strictly satisfies `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_val_unchecked(out) })
}

/// Canonicalizes and parses a modern UTS #35 language identifier into `Cow<'_, str>` (borrows zero-copy when already canonical).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_id_cow(s: &str) -> Result<LanguageId<Cow<'_, str>>, ParseError> {
    if is_canonical_language_id_bytes(s.as_bytes()) {
        // SAFETY: `s` passed `is_canonical_language_id_bytes`.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    let owned = parse_language_id_string(s)?.into_inner();
    // SAFETY: `owned` comes from canonicalizing parsing and strictly satisfies `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
}

/// Canonicalizes and parses a modern UTS #35 language identifier into a compact boxed slice `Box<LanguageIdStr>` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_id_box(s: &str) -> Result<Box<LanguageIdStr>, ParseError> {
    let boxed: Box<str> = parse_language_id_string(s)?.into_inner().into_boxed_str();
    // SAFETY: `boxed` comes from `parse_language_id_string` and strictly satisfies `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_box_unchecked(boxed) })
}

/// Canonicalizes and parses a modern UTS #35 language identifier into an atomically reference-counted slice `Arc<LanguageIdStr>` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_id_arc(s: &str) -> Result<Arc<LanguageIdStr>, ParseError> {
    let arc: Arc<str> = Arc::from(parse_language_id_string(s)?.into_inner());
    // SAFETY: `arc` comes from `parse_language_id_string` and strictly satisfies `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_arc_unchecked(arc) })
}

/// Canonicalizes and parses a modern UTS #35 language identifier into the 24-byte SSO carrier [`SmallAscii`] (`<= 23` bytes inline with zero heap allocation; spills to heap when longer, never returning a capacity error).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_id_small(s: &str) -> Result<LanguageId<SmallAscii>, ParseError> {
    if s.len() <= SmallAscii::INLINE_CAPACITY {
        match parse_language_id_fixed::<23>(s) {
            Ok(fixed) => {
                // SAFETY: `fixed` strictly satisfies `IsCanonicalLanguageId`, and moving into `SmallAscii` preserves the exact view bytes.
                return Ok(unsafe {
                    Subset::from_val_unchecked(SmallAscii::from_inline(fixed.into_inner()))
                });
            }
            Err(TagError::Parse(e)) => return Err(e),
            Err(TagError::Capacity(_)) => {}
        }
    }
    let owned = parse_language_id_string(s)?.into_inner();
    // SAFETY: `owned` comes from `parse_language_id_string` and strictly satisfies `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_val_unchecked(SmallAscii::from_validated_string(owned)) })
}

/// Canonicalizes and parses a modern UTS #35 full language tag into a `String` (no capacity limit, worst-case `O(n + k log k)`).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_tag_string(s: &str) -> Result<LanguageTag<String>, ParseError> {
    let bytes = s.as_bytes();
    let parsed = scan_language_tag(bytes, DiagnosticOrigin::Input, false)?;
    let req = required_slots_language_tag(bytes, parsed);
    let canonical_len = canonical_len_with_opt_u::<false>(bytes, parsed.unicode_ext);
    let out = with_alloc_workspace(req, |ws| -> Result<String, ParseError> {
        if let Some(vars) = parsed.language_id.variants {
            check_segment_duplicates_ws(
                bytes,
                vars,
                parsed.language_id.variant_count,
                ws,
                ParseErrorKind::DuplicateVariant,
                DiagnosticOrigin::Input,
            )?;
        }
        validate_opt_u_t_dups_ws(
            bytes,
            parsed.unicode_ext,
            parsed.transform_ext,
            DiagnosticOrigin::Input,
            ws,
        )?;
        let mut buf = Vec::with_capacity(canonical_len);
        if is_canonical_language_tag_bytes(bytes) {
            buf.push_bytes_exact(bytes);
        } else {
            write_language_tag_ws(&mut buf, bytes, parsed, ws);
        }
        // SAFETY: The canonicalizing writer emits only 7-bit ASCII bytes, which are always valid UTF-8.
        Ok(unsafe { finish_ascii_string(buf) })
    })?;
    // SAFETY: The written string strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_val_unchecked(out) })
}

/// Canonicalizes and parses a modern UTS #35 full language tag into `Cow<'_, str>` (borrows zero-copy when already canonical).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_tag_cow(s: &str) -> Result<LanguageTag<Cow<'_, str>>, ParseError> {
    if is_canonical_language_tag_bytes(s.as_bytes()) {
        // SAFETY: `s` passed `is_canonical_language_tag_bytes`.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    let owned = parse_language_tag_string(s)?.into_inner();
    // SAFETY: `owned` comes from canonicalizing parsing and strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
}

/// Canonicalizes and parses a modern UTS #35 full language tag into a compact boxed slice `Box<LanguageTagStr>` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_tag_box(s: &str) -> Result<Box<LanguageTagStr>, ParseError> {
    let boxed: Box<str> = parse_language_tag_string(s)?.into_inner().into_boxed_str();
    // SAFETY: `boxed` comes from `parse_language_tag_string` and strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_box_unchecked(boxed) })
}

/// Canonicalizes and parses a modern UTS #35 full language tag into an atomically reference-counted slice `Arc<LanguageTagStr>` (no capacity limit).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_tag_arc(s: &str) -> Result<Arc<LanguageTagStr>, ParseError> {
    let arc: Arc<str> = Arc::from(parse_language_tag_string(s)?.into_inner());
    // SAFETY: `arc` comes from `parse_language_tag_string` and strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_arc_unchecked(arc) })
}

/// Canonicalizes and parses a modern UTS #35 full language tag into the 24-byte SSO carrier [`SmallAscii`] (`<= 23` bytes inline with zero heap allocation; spills to heap when longer, never returning a capacity error).
///
/// # Errors
///
/// Returns a [`ParseError`] with an exact byte span if the input syntax is invalid.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_language_tag_small(s: &str) -> Result<LanguageTag<SmallAscii>, ParseError> {
    if s.len() <= SmallAscii::INLINE_CAPACITY {
        match parse_language_tag_fixed::<23>(s) {
            Ok(fixed) => {
                // SAFETY: `fixed` strictly satisfies `IsCanonicalLanguageTag`, and moving into `SmallAscii` preserves the exact view bytes.
                return Ok(unsafe {
                    Subset::from_val_unchecked(SmallAscii::from_inline(fixed.into_inner()))
                });
            }
            Err(TagError::Parse(e)) => return Err(e),
            Err(TagError::Capacity(_)) => {}
        }
    }
    let owned = parse_language_tag_string(s)?.into_inner();
    // SAFETY: `owned` comes from `parse_language_tag_string` and strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_val_unchecked(SmallAscii::from_validated_string(owned)) })
}

// ============================================================================
// 4. Internal `alloc + serde` `O(n + k log k)` fixed-capacity deserialization bridges (stack for typical inputs, auto-growing workspace for long inputs)
// ============================================================================

#[cfg(all(feature = "alloc", feature = "serde"))]
pub(crate) fn parse_unicode_extension_fixed_serde<const N: usize>(
    s: &str,
) -> Result<UnicodeExtension<FixedAsciiStr<N>>, NormalizationError> {
    let parsed = scan_unicode_extension(s.as_bytes(), DiagnosticOrigin::UnicodeExtension, false)?;
    let req = required_slots_unicode_ext(parsed);
    with_alloc_workspace(req, |ws| parse_unicode_extension_in_workspace::<N>(s, ws))
}

#[cfg(all(feature = "alloc", feature = "serde"))]
pub(crate) fn parse_transform_extension_fixed_serde<const N: usize>(
    s: &str,
) -> Result<TransformExtension<FixedAsciiStr<N>>, NormalizationError> {
    let parsed =
        scan_transform_extension(s.as_bytes(), DiagnosticOrigin::TransformExtension, false)?;
    let req = required_slots_transform_ext(parsed);
    with_alloc_workspace(req, |ws| parse_transform_extension_in_workspace::<N>(s, ws))
}

#[cfg(all(feature = "alloc", feature = "serde"))]
pub(crate) fn parse_extension_list_fixed_serde<const N: usize>(
    s: &str,
) -> Result<ExtensionList<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_extension_list(bytes, DiagnosticOrigin::ExtensionList, false)?;
    let req = required_slots_extension_list(bytes, parsed);
    with_alloc_workspace(req, |ws| parse_extension_list_in_workspace::<N>(s, ws))
}

#[cfg(all(feature = "alloc", feature = "serde"))]
pub(crate) fn parse_tag_tail_fixed_serde<const N: usize>(
    s: &str,
) -> Result<TagTail<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_tag_tail(bytes, DiagnosticOrigin::TagTail, false)?;
    let req = required_slots_tag_tail(bytes, parsed);
    with_alloc_workspace(req, |ws| parse_tag_tail_in_workspace::<N>(s, ws))
}

#[cfg(all(feature = "alloc", feature = "serde"))]
pub(crate) fn parse_language_id_fixed_serde<const N: usize>(
    s: &str,
) -> Result<LanguageId<FixedAsciiStr<N>>, NormalizationError> {
    let parsed = scan_language_id(s.as_bytes(), DiagnosticOrigin::LanguageId, false)?;
    let req = if parsed.variant_count > 1 {
        parsed.variant_count
    } else {
        0
    };
    with_alloc_workspace(req, |ws| parse_language_id_in_workspace::<N>(s, ws))
}

#[cfg(all(feature = "alloc", feature = "serde"))]
pub(crate) fn parse_language_tag_fixed_serde<const N: usize>(
    s: &str,
) -> Result<LanguageTag<FixedAsciiStr<N>>, NormalizationError> {
    let bytes = s.as_bytes();
    let parsed = scan_language_tag(bytes, DiagnosticOrigin::Input, false)?;
    let req = required_slots_language_tag(bytes, parsed);
    with_alloc_workspace(req, |ws| parse_language_tag_in_workspace::<N>(s, ws))
}
