//! `const` byte validation, normalizing parsers, and RFC 4647 §3.2 explicit downgrade for basic and extended language ranges.

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
#[cfg(feature = "alloc")]
use alloc::string::String;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use core::fmt;

use fy_refine::pure::ty::HasBase;
use fy_refine::subset::Subset;

use crate::carrier::{CapacityError, FixedAsciiStr};
use crate::normalize::writer::FixedBuf;
use crate::parse::scanner::{next_segment, slice_bytes};
use crate::parse::{DiagnosticOrigin, DiagnosticSpan};

use super::markers::HasRawExtendedLanguageRange;
use super::types::{
    BasicLanguageRange, BasicLanguageRangeStr, ExtendedLanguageRange, ExtendedLanguageRangeStr,
    RawBasicLanguageRangeStr, RawExtendedLanguageRangeStr,
};

/// Syntax error categories for RFC 4647 language ranges.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangeErrorKind {
    /// Input string is empty.
    EmptyInput,
    /// Empty subtag caused by leading, trailing, or consecutive hyphens.
    EmptySubtag,
    /// Contains a NUL or non-7-bit ASCII byte.
    NonAscii,
    /// Primary subtag does not satisfy RFC 4647 (`1*8ALPHA` or standalone `"*"` for basic ranges; `1*8ALPHA` or `"*"` for extended ranges).
    InvalidPrimarySubtag,
    /// Subsequent subtag does not satisfy RFC 4647 (`1*8alphanum` for basic ranges; `1*8alphanum` or `"*"` for extended ranges).
    InvalidSubtag,
    /// Strict canonical check detected non-lowercase characters.
    NotCanonical,
}

/// Syntax parse error for an RFC 4647 language range, carrying an optional byte span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RangeParseError {
    /// Specific error kind.
    pub kind: RangeErrorKind,
    /// Half-open byte span in the source input where the error occurred.
    pub span: Option<DiagnosticSpan>,
}

impl RangeParseError {
    /// Constructs a range parse error with a diagnostic span.
    #[must_use]
    #[inline]
    pub const fn with_span(
        kind: RangeErrorKind,
        origin: DiagnosticOrigin,
        start: usize,
        end: usize,
    ) -> Self {
        Self {
            kind,
            span: Some(DiagnosticSpan::new(origin, start, end)),
        }
    }

    /// Constructs a range parse error without a diagnostic span.
    #[must_use]
    #[inline]
    pub const fn without_span(kind: RangeErrorKind) -> Self {
        Self { kind, span: None }
    }
}

impl fmt::Display for RangeParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self.kind {
            RangeErrorKind::EmptyInput => "language range input is empty",
            RangeErrorKind::EmptySubtag => "empty subtag in language range",
            RangeErrorKind::NonAscii => "non-ASCII or NUL byte in language range",
            RangeErrorKind::InvalidPrimarySubtag => "invalid primary subtag in language range",
            RangeErrorKind::InvalidSubtag => "invalid subtag in language range",
            RangeErrorKind::NotCanonical => "language range is not in canonical lowercase form",
        };
        match self.span {
            Some(span) => write!(f, "{msg} at bytes {}..{}", span.start, span.end),
            None => f.write_str(msg),
        }
    }
}

impl core::error::Error for RangeParseError {}

/// Combined error for parsing a language range into a fixed-capacity carrier, separating syntax failure from capacity exhaustion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangeError {
    /// Invalid range syntax.
    Parse(RangeParseError),
    /// Target fixed-capacity carrier is too small.
    Capacity(CapacityError),
}

impl From<RangeParseError> for RangeError {
    #[inline]
    fn from(err: RangeParseError) -> Self {
        Self::Parse(err)
    }
}

impl From<CapacityError> for RangeError {
    #[inline]
    fn from(err: CapacityError) -> Self {
        Self::Capacity(err)
    }
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(e) => e.fmt(f),
            Self::Capacity(e) => e.fmt(f),
        }
    }
}

impl core::error::Error for RangeError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Parse(e) => Some(e),
            Self::Capacity(e) => Some(e),
        }
    }
}

// ============================================================================
// Internal `const` single-pass byte validation kernel
// ============================================================================

const fn is_1_to_8_alpha(seg: &[u8]) -> bool {
    if seg.is_empty() || seg.len() > 8 {
        return false;
    }
    let mut i = 0;
    while i < seg.len() {
        if !seg[i].is_ascii_alphabetic() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

const fn is_1_to_8_alnum(seg: &[u8]) -> bool {
    if seg.is_empty() || seg.len() > 8 {
        return false;
    }
    let mut i = 0;
    while i < seg.len() {
        if !seg[i].is_ascii_alphanumeric() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

const fn no_ascii_uppercase(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_uppercase() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

const fn check_range_shape(bytes: &[u8], origin: DiagnosticOrigin) -> Result<(), RangeParseError> {
    if bytes.is_empty() {
        return Err(RangeParseError::without_span(RangeErrorKind::EmptyInput));
    }
    let mut i = 0;
    let mut prev_hyphen = true;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0 || !b.is_ascii() {
            let mut end = i.saturating_add(1);
            if b >= 0x80 {
                while end < bytes.len() && (bytes[end] & 0xC0) == 0x80 {
                    end = end.saturating_add(1);
                }
            }
            return Err(RangeParseError::with_span(
                RangeErrorKind::NonAscii,
                origin,
                i,
                end,
            ));
        }
        if b == b'-' {
            if prev_hyphen {
                return Err(RangeParseError::with_span(
                    RangeErrorKind::EmptySubtag,
                    origin,
                    i,
                    i.saturating_add(1),
                ));
            }
            prev_hyphen = true;
        } else {
            prev_hyphen = false;
        }
        i = i.saturating_add(1);
    }
    if prev_hyphen {
        return Err(RangeParseError::with_span(
            RangeErrorKind::EmptySubtag,
            origin,
            bytes.len(),
            bytes.len(),
        ));
    }
    Ok(())
}

const fn scan_basic_range(bytes: &[u8]) -> Result<(), RangeParseError> {
    let origin = DiagnosticOrigin::BasicLanguageRange;
    if let Err(e) = check_range_shape(bytes, origin) {
        return Err(e);
    }
    if bytes.len() == 1 && bytes[0] == b'*' {
        return Ok(());
    }
    let (seg0_end, has_more) = next_segment(bytes, 0);
    if !is_1_to_8_alpha(slice_bytes(bytes, 0, seg0_end)) {
        return Err(RangeParseError::with_span(
            RangeErrorKind::InvalidPrimarySubtag,
            origin,
            0,
            seg0_end,
        ));
    }
    if !has_more {
        return Ok(());
    }
    let mut pos = seg0_end.saturating_add(1);
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        if !is_1_to_8_alnum(slice_bytes(bytes, pos, end)) {
            return Err(RangeParseError::with_span(
                RangeErrorKind::InvalidSubtag,
                origin,
                pos,
                end,
            ));
        }
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }
    Ok(())
}

const fn scan_extended_range(bytes: &[u8]) -> Result<(), RangeParseError> {
    let origin = DiagnosticOrigin::ExtendedLanguageRange;
    if let Err(e) = check_range_shape(bytes, origin) {
        return Err(e);
    }
    let (head_end, has_more) = next_segment(bytes, 0);
    let head = slice_bytes(bytes, 0, head_end);
    let head_ok = (head.len() == 1 && head[0] == b'*') || is_1_to_8_alpha(head);
    if !head_ok {
        return Err(RangeParseError::with_span(
            RangeErrorKind::InvalidPrimarySubtag,
            origin,
            0,
            head_end,
        ));
    }
    if !has_more {
        return Ok(());
    }
    let mut pos = head_end.saturating_add(1);
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        let seg_ok = (seg.len() == 1 && seg[0] == b'*') || is_1_to_8_alnum(seg);
        if !seg_ok {
            return Err(RangeParseError::with_span(
                RangeErrorKind::InvalidSubtag,
                origin,
                pos,
                end,
            ));
        }
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }
    Ok(())
}

#[inline]
pub(crate) const fn is_raw_basic_language_range_bytes(bytes: &[u8]) -> bool {
    scan_basic_range(bytes).is_ok()
}

#[inline]
pub(crate) const fn is_canonical_basic_language_range_bytes(bytes: &[u8]) -> bool {
    scan_basic_range(bytes).is_ok() && no_ascii_uppercase(bytes)
}

#[inline]
pub(crate) const fn is_raw_extended_language_range_bytes(bytes: &[u8]) -> bool {
    scan_extended_range(bytes).is_ok()
}

#[inline]
pub(crate) const fn is_canonical_extended_language_range_bytes(bytes: &[u8]) -> bool {
    scan_extended_range(bytes).is_ok() && no_ascii_uppercase(bytes)
}

// ============================================================================
// Public parsing entry points (zero-copy raw, `const` strict canonical, fixed-capacity normalizing, `alloc` heap and `Cow`)
// ============================================================================

/// Zero-copy validation for a well-formed raw RFC 4647 basic language range.
///
/// # Errors
///
/// Returns a spanned [`RangeParseError`] if the input violates RFC 4647 §2.1 syntax.
pub const fn parse_raw_basic_language_range(
    s: &str,
) -> Result<&RawBasicLanguageRangeStr, RangeParseError> {
    if let Err(e) = scan_basic_range(s.as_bytes()) {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_basic_range`, which is equivalent to `IsRawBasicLanguageRange`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a strictly canonical lowercase RFC 4647 basic language range.
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`RangeErrorKind::NotCanonical`] if uppercase ASCII letters are present.
pub const fn const_parse_basic_language_range(
    s: &str,
) -> Result<&BasicLanguageRangeStr, RangeParseError> {
    if let Err(e) = scan_basic_range(s.as_bytes()) {
        return Err(e);
    }
    if !no_ascii_uppercase(s.as_bytes()) {
        return Err(RangeParseError::with_span(
            RangeErrorKind::NotCanonical,
            DiagnosticOrigin::BasicLanguageRange,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `scan_basic_range` with no uppercase bytes, strictly satisfying `IsCanonicalBasicLanguageRange`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Parses and normalizes an RFC 4647 basic language range into a custom-capacity stack carrier (any case -> lowercase, `const`).
///
/// # Errors
///
/// Returns [`RangeError::Parse`] on invalid syntax, or [`RangeError::Capacity`] if byte length exceeds `N`.
pub const fn parse_basic_language_range_fixed<const N: usize>(
    s: &str,
) -> Result<BasicLanguageRange<FixedAsciiStr<N>>, RangeError> {
    let bytes = s.as_bytes();
    if let Err(e) = scan_basic_range(bytes) {
        return Err(RangeError::Parse(e));
    }
    if bytes.len() > N {
        return Err(RangeError::Capacity(CapacityError::new(bytes.len(), N)));
    }
    let mut out = FixedBuf::<N>::new();
    out.push_lower::<false>(bytes);
    // SAFETY: `bytes` passed `scan_basic_range` and was lowercased, strictly satisfying `IsCanonicalBasicLanguageRange`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Parses and normalizes an RFC 4647 basic language range into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`RangeError::Parse`] on invalid syntax, or [`RangeError::Capacity`] if byte length exceeds 32.
#[inline]
pub const fn parse_basic_language_range(s: &str) -> Result<BasicLanguageRange, RangeError> {
    parse_basic_language_range_fixed::<32>(s)
}

/// Parses and normalizes an RFC 4647 basic language range into a `String` (no capacity limit).
///
/// # Errors
///
/// Returns [`RangeParseError`] on invalid syntax.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_basic_language_range_string(
    s: &str,
) -> Result<BasicLanguageRange<String>, RangeParseError> {
    scan_basic_range(s.as_bytes())?;
    let lowered = s.to_ascii_lowercase();
    // SAFETY: `s` passed `scan_basic_range` and was lowercased, strictly satisfying `IsCanonicalBasicLanguageRange`.
    Ok(unsafe { Subset::from_val_unchecked(lowered) })
}

/// Parses and normalizes an RFC 4647 basic language range into a `Cow<'_, str>` (borrows without allocation if already lowercase).
///
/// # Errors
///
/// Returns [`RangeParseError`] on invalid syntax.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_basic_language_range_cow(
    s: &str,
) -> Result<BasicLanguageRange<Cow<'_, str>>, RangeParseError> {
    scan_basic_range(s.as_bytes())?;
    if no_ascii_uppercase(s.as_bytes()) {
        // SAFETY: `s` passed `scan_basic_range` and has no uppercase bytes.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    // SAFETY: `s` passed `scan_basic_range` and was lowercased.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(s.to_ascii_lowercase())) })
}

/// Zero-copy validation for a well-formed raw RFC 4647 extended language range.
///
/// # Errors
///
/// Returns a spanned [`RangeParseError`] if the input violates RFC 4647 §2.2 syntax.
pub const fn parse_raw_extended_language_range(
    s: &str,
) -> Result<&RawExtendedLanguageRangeStr, RangeParseError> {
    if let Err(e) = scan_extended_range(s.as_bytes()) {
        return Err(e);
    }
    // SAFETY: `s` passed `scan_extended_range`, which is equivalent to `IsRawExtendedLanguageRange`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a strictly canonical lowercase RFC 4647 extended language range.
///
/// # Errors
///
/// Returns the corresponding syntax error on invalid grammar, or [`RangeErrorKind::NotCanonical`] if uppercase ASCII letters are present.
pub const fn const_parse_extended_language_range(
    s: &str,
) -> Result<&ExtendedLanguageRangeStr, RangeParseError> {
    if let Err(e) = scan_extended_range(s.as_bytes()) {
        return Err(e);
    }
    if !no_ascii_uppercase(s.as_bytes()) {
        return Err(RangeParseError::with_span(
            RangeErrorKind::NotCanonical,
            DiagnosticOrigin::ExtendedLanguageRange,
            0,
            s.len(),
        ));
    }
    // SAFETY: `s` passed `scan_extended_range` with no uppercase bytes, strictly satisfying `IsCanonicalExtendedLanguageRange`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Parses and normalizes an RFC 4647 extended language range into a custom-capacity stack carrier (any case -> lowercase, preserving `"*"`, `const`).
///
/// # Errors
///
/// Returns [`RangeError::Parse`] on invalid syntax, or [`RangeError::Capacity`] if byte length exceeds `N`.
pub const fn parse_extended_language_range_fixed<const N: usize>(
    s: &str,
) -> Result<ExtendedLanguageRange<FixedAsciiStr<N>>, RangeError> {
    let bytes = s.as_bytes();
    if let Err(e) = scan_extended_range(bytes) {
        return Err(RangeError::Parse(e));
    }
    if bytes.len() > N {
        return Err(RangeError::Capacity(CapacityError::new(bytes.len(), N)));
    }
    let mut out = FixedBuf::<N>::new();
    out.push_lower::<false>(bytes);
    // SAFETY: `bytes` passed `scan_extended_range` and was lowercased, strictly satisfying `IsCanonicalExtendedLanguageRange`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Parses and normalizes an RFC 4647 extended language range into the default 32-byte stack carrier (`const`).
///
/// # Errors
///
/// Returns [`RangeError::Parse`] on invalid syntax, or [`RangeError::Capacity`] if byte length exceeds 32.
#[inline]
pub const fn parse_extended_language_range(s: &str) -> Result<ExtendedLanguageRange, RangeError> {
    parse_extended_language_range_fixed::<32>(s)
}

/// Parses and normalizes an RFC 4647 extended language range into a `String` (no capacity limit).
///
/// # Errors
///
/// Returns [`RangeParseError`] on invalid syntax.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_extended_language_range_string(
    s: &str,
) -> Result<ExtendedLanguageRange<String>, RangeParseError> {
    scan_extended_range(s.as_bytes())?;
    let lowered = s.to_ascii_lowercase();
    // SAFETY: `s` passed `scan_extended_range` and was lowercased, strictly satisfying `IsCanonicalExtendedLanguageRange`.
    Ok(unsafe { Subset::from_val_unchecked(lowered) })
}

/// Parses and normalizes an RFC 4647 extended language range into a `Cow<'_, str>` (borrows without allocation if already lowercase).
///
/// # Errors
///
/// Returns [`RangeParseError`] on invalid syntax.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn parse_extended_language_range_cow(
    s: &str,
) -> Result<ExtendedLanguageRange<Cow<'_, str>>, RangeParseError> {
    scan_extended_range(s.as_bytes())?;
    if no_ascii_uppercase(s.as_bytes()) {
        // SAFETY: `s` passed `scan_extended_range` and has no uppercase bytes.
        return Ok(unsafe { Subset::from_val_unchecked(Cow::Borrowed(s)) });
    }
    // SAFETY: `s` passed `scan_extended_range` and was lowercased.
    Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(s.to_ascii_lowercase())) })
}

// ============================================================================
// RFC 4647 §3.2 explicit downgrade: extended language range -> canonical basic language range
// ============================================================================

/// Explicitly maps an extended language range to a canonical basic language range in a custom fixed-capacity carrier per RFC 4647 §3.2:
/// - If the first subtag is `"*"` (e.g. `"*"`, `"*-CH"`), maps the entire range to `"*"`.
/// - Otherwise strips all `"*"` wildcard subtags and lowercases the result (e.g. `"en-*-US"` -> `"en-us"`).
///
/// Capacity is checked against the exact collapsed byte length.
///
/// # Errors
///
/// Returns [`CapacityError`] if the mapped byte length exceeds `N`.
pub fn extended_range_to_basic_range_fixed<const N: usize>(
    range: &(impl ?Sized + HasRawExtendedLanguageRange),
) -> Result<BasicLanguageRange<FixedAsciiStr<N>>, CapacityError> {
    let bytes = range.view().as_base().as_bytes();
    if bytes.first() == Some(&b'*') {
        if N < 1 {
            return Err(CapacityError::new(1, N));
        }
        let mut out = FixedBuf::<N>::new();
        out.push_byte(b'*');
        // SAFETY: `"*"` strictly satisfies `IsCanonicalBasicLanguageRange`.
        return Ok(unsafe { Subset::from_val_unchecked(out.finish()) });
    }

    let mut required: usize = 0;
    let mut pos = 0;
    let mut count: usize = 0;
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if !(seg.len() == 1 && seg[0] == b'*') {
            if count > 0 {
                required = required.saturating_add(1);
            }
            required = required.saturating_add(seg.len());
            count = count.saturating_add(1);
        }
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }

    if required > N {
        return Err(CapacityError::new(required, N));
    }

    let mut out = FixedBuf::<N>::new();
    let mut w_pos = 0;
    let mut emitted = false;
    while w_pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, w_pos);
        let seg = slice_bytes(bytes, w_pos, end);
        if !(seg.len() == 1 && seg[0] == b'*') {
            if emitted {
                out.push_byte(b'-');
            }
            out.push_lower::<false>(seg);
            emitted = true;
        }
        if !has_next {
            break;
        }
        w_pos = end.saturating_add(1);
    }

    // SAFETY: The first subtag is a non-`"*"` `1*8ALPHA` and all remaining non-`"*"` subtags are `1*8alphanum`;
    // lowercasing guarantees `IsCanonicalBasicLanguageRange`.
    Ok(unsafe { Subset::from_val_unchecked(out.finish()) })
}

/// Explicitly maps an extended language range to a canonical basic language range in the default 32-byte stack carrier per RFC 4647 §3.2.
///
/// # Errors
///
/// Returns [`CapacityError`] if the mapped byte length exceeds 32.
#[inline]
pub fn extended_range_to_basic_range(
    range: &(impl ?Sized + HasRawExtendedLanguageRange),
) -> Result<BasicLanguageRange, CapacityError> {
    extended_range_to_basic_range_fixed::<32>(range)
}

/// Infallibly maps an extended language range to a heap-allocated `BasicLanguageRange<String>` per RFC 4647 §3.2.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn extended_range_to_basic_range_string(
    range: &(impl ?Sized + HasRawExtendedLanguageRange),
) -> BasicLanguageRange<String> {
    let bytes = range.view().as_base().as_bytes();
    if bytes.first() == Some(&b'*') {
        // SAFETY: `"*"` strictly satisfies `IsCanonicalBasicLanguageRange`.
        return unsafe { Subset::from_val_unchecked(String::from("*")) };
    }
    let mut buf = Vec::with_capacity(bytes.len());
    let mut pos = 0;
    let mut emitted = false;
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if !(seg.len() == 1 && seg[0] == b'*') {
            if emitted {
                buf.push(b'-');
            }
            for &b in seg {
                buf.push(b.to_ascii_lowercase());
            }
            emitted = true;
        }
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }
    // SAFETY: Every pushed byte is 7-bit ASCII lowercase alphanumeric or `'-'`, which is valid UTF-8 and satisfies `IsCanonicalBasicLanguageRange`.
    let s = unsafe { String::from_utf8_unchecked(buf) };
    // SAFETY: As above, the mapped string satisfies `IsCanonicalBasicLanguageRange`.
    unsafe { Subset::from_val_unchecked(s) }
}
