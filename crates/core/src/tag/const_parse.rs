//! Compile-time `const` strict canonical validators and spanned raw parsers for composite extensions and complete language tags.

use fy_refine::subset::Subset;

use crate::parse::scanner::{
    is_canonical_extension_list_bytes, is_canonical_language_id_bytes,
    is_canonical_language_tag_bytes, is_canonical_tag_tail_bytes,
    is_canonical_transform_extension_bytes, is_canonical_unicode_extension_bytes,
    scan_extension_list, scan_language_id, scan_language_tag, scan_tag_tail,
    scan_transform_extension, scan_unicode_extension,
};
use crate::parse::{DiagnosticOrigin, ParseError, ParseErrorKind};

use super::types::{
    ExtensionListStr, LanguageIdStr, LanguageTagStr, RawExtensionListStr, RawLanguageIdStr,
    RawLanguageTagStr, RawTagTailStr, RawTransformExtensionStr, RawUnicodeExtensionStr, TagTailStr,
    TransformExtensionStr, UnicodeExtensionStr,
};

// ============================================================================
// Well-formed raw `parse_raw_*` entry points with spanned diagnostics (zero-copy, `const`)
// ============================================================================

/// Zero-copy validation for a well-formed raw Unicode `-u-` extension, returning a spanned [`ParseError`] on failure.
///
/// # Errors
///
/// Returns [`ParseError`] if `-u-` syntax is invalid or contains duplicate attributes or keys.
pub const fn parse_raw_unicode_extension(s: &str) -> Result<&RawUnicodeExtensionStr, ParseError> {
    if let Err(e) = scan_unicode_extension(s.as_bytes(), DiagnosticOrigin::UnicodeExtension, true) {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_unicode_extension`, which is equivalent to `IsRawUnicodeExtension`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Zero-copy validation for a well-formed raw Transform `-t-` extension, returning a spanned [`ParseError`] on failure.
///
/// # Errors
///
/// Returns [`ParseError`] if `-t-` syntax is invalid or contains duplicate `tkey`s or `tlang` variants.
pub const fn parse_raw_transform_extension(
    s: &str,
) -> Result<&RawTransformExtensionStr, ParseError> {
    if let Err(e) =
        scan_transform_extension(s.as_bytes(), DiagnosticOrigin::TransformExtension, true)
    {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_transform_extension`, which is equivalent to `IsRawTransformExtension`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Zero-copy validation for a well-formed raw standard extension list, returning a spanned [`ParseError`] on failure.
///
/// # Errors
///
/// Returns [`ParseError`] if the input is empty, contains an invalid extension, or has duplicate singletons.
pub const fn parse_raw_extension_list(s: &str) -> Result<&RawExtensionListStr, ParseError> {
    if let Err(e) = scan_extension_list(s.as_bytes(), DiagnosticOrigin::ExtensionList, true) {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_extension_list`, which is equivalent to `IsRawExtensionList`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Zero-copy validation for a well-formed raw non-empty tag tail, returning a spanned [`ParseError`] on failure.
///
/// # Errors
///
/// Returns [`ParseError`] if the input is empty or any segment in the tail is syntactically invalid.
pub const fn parse_raw_tag_tail(s: &str) -> Result<&RawTagTailStr, ParseError> {
    if let Err(e) = scan_tag_tail(s.as_bytes(), DiagnosticOrigin::TagTail, true) {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_tag_tail`, which is equivalent to `IsRawTagTail`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Zero-copy validation for a well-formed raw modern language identifier (`LanguageId`), returning a spanned [`ParseError`] on failure.
///
/// # Errors
///
/// Returns [`ParseError`] if the input does not match `language[-script][-region]*(-variant)` or contains duplicate variants.
pub const fn parse_raw_language_id(s: &str) -> Result<&RawLanguageIdStr, ParseError> {
    if let Err(e) = scan_language_id(s.as_bytes(), DiagnosticOrigin::LanguageId, true) {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_language_id`, which is equivalent to `IsRawLanguageId`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Zero-copy validation for a well-formed raw modern complete language tag (`unicode_bcp47_locale_id`), returning a spanned [`ParseError`] on failure.
///
/// # Errors
///
/// Returns a spanned [`ParseError`] if the input does not conform to modern UTS #35 syntax.
pub const fn parse_raw_language_tag(s: &str) -> Result<&RawLanguageTagStr, ParseError> {
    if let Err(e) = scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, true) {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_language_tag`, which is equivalent to `IsRawLanguageTag`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

// ============================================================================
// Compile-time zero-copy strict canonical `const_parse_*` entry points (for `const` and macro target-side re-verification)
// ============================================================================

/// Compile-time zero-copy validation for a strictly canonical Unicode `-u-` extension.
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`ParseErrorKind::NotCanonical`] if valid but not canonical.
pub const fn const_parse_unicode_extension(s: &str) -> Result<&UnicodeExtensionStr, ParseError> {
    if let Err(e) = scan_unicode_extension(s.as_bytes(), DiagnosticOrigin::UnicodeExtension, true) {
        return Err(e);
    }
    if !is_canonical_unicode_extension_bytes(s.as_bytes()) {
        return Err(ParseError::with_span(
            ParseErrorKind::NotCanonical,
            DiagnosticOrigin::UnicodeExtension,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `is_canonical_unicode_extension_bytes`, which is equivalent to `IsCanonicalUnicodeExtension`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a strictly canonical Transform `-t-` extension.
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`ParseErrorKind::NotCanonical`] if not canonical.
pub const fn const_parse_transform_extension(
    s: &str,
) -> Result<&TransformExtensionStr, ParseError> {
    if let Err(e) =
        scan_transform_extension(s.as_bytes(), DiagnosticOrigin::TransformExtension, true)
    {
        return Err(e);
    }
    if !is_canonical_transform_extension_bytes(s.as_bytes()) {
        return Err(ParseError::with_span(
            ParseErrorKind::NotCanonical,
            DiagnosticOrigin::TransformExtension,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `is_canonical_transform_extension_bytes`, which is equivalent to `IsCanonicalTransformExtension`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a strictly canonical standard extension list.
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`ParseErrorKind::NotCanonical`] if not canonical.
pub const fn const_parse_extension_list(s: &str) -> Result<&ExtensionListStr, ParseError> {
    if let Err(e) = scan_extension_list(s.as_bytes(), DiagnosticOrigin::ExtensionList, true) {
        return Err(e);
    }
    if !is_canonical_extension_list_bytes(s.as_bytes()) {
        return Err(ParseError::with_span(
            ParseErrorKind::NotCanonical,
            DiagnosticOrigin::ExtensionList,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `is_canonical_extension_list_bytes`, which is equivalent to `IsCanonicalExtensionList`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a strictly canonical non-empty tag tail.
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`ParseErrorKind::NotCanonical`] if not canonical.
pub const fn const_parse_tag_tail(s: &str) -> Result<&TagTailStr, ParseError> {
    if let Err(e) = scan_tag_tail(s.as_bytes(), DiagnosticOrigin::TagTail, true) {
        return Err(e);
    }
    if !is_canonical_tag_tail_bytes(s.as_bytes()) {
        return Err(ParseError::with_span(
            ParseErrorKind::NotCanonical,
            DiagnosticOrigin::TagTail,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `is_canonical_tag_tail_bytes`, which is equivalent to `IsCanonicalTagTail`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a strictly canonical modern language identifier (`LanguageId`).
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`ParseErrorKind::NotCanonical`] if not canonical.
pub const fn const_parse_language_id(s: &str) -> Result<&LanguageIdStr, ParseError> {
    if let Err(e) = scan_language_id(s.as_bytes(), DiagnosticOrigin::LanguageId, true) {
        return Err(e);
    }
    if !is_canonical_language_id_bytes(s.as_bytes()) {
        return Err(ParseError::with_span(
            ParseErrorKind::NotCanonical,
            DiagnosticOrigin::LanguageId,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `is_canonical_language_id_bytes`, which is equivalent to `IsCanonicalLanguageId`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a strictly canonical complete modern language tag (`LanguageTag`).
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`ParseErrorKind::NotCanonical`] if not canonical.
pub const fn const_parse_language_tag(s: &str) -> Result<&LanguageTagStr, ParseError> {
    if let Err(e) = scan_language_tag(s.as_bytes(), DiagnosticOrigin::Input, true) {
        return Err(e);
    }
    if !is_canonical_language_tag_bytes(s.as_bytes()) {
        return Err(ParseError::with_span(
            ParseErrorKind::NotCanonical,
            DiagnosticOrigin::Input,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `is_canonical_language_tag_bytes`, which is equivalent to `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}
