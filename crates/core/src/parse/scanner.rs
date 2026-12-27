//! Single-pass `const` UTS #35 (`unicode_bcp47_locale_id`) state-machine scanner and canonicality validation kernel.
//!
//! This module serves as the single source of truth for:
//! - Pure leaf predicates (`IsRaw*` / `IsCanonical*`) in `grammar::tag`;
//! - Precise spanned diagnostics via [`ParseError`];
//! - Zero-copy boundary slice projections in `tag::ext`;
//! - Normalized length computation, workspace-free writing, and workspace-backed writing in `normalize`.

use core::cmp::Ordering;

use crate::subtag::{
    is_canonical_extension_singleton_bytes, is_canonical_extension_subtag_bytes,
    is_canonical_extension_value_subtag_bytes, is_canonical_language_bytes,
    is_canonical_region_bytes, is_canonical_script_bytes, is_canonical_subtag_bytes,
    is_canonical_transform_key_bytes, is_canonical_unicode_key_bytes, is_canonical_variant_bytes,
    is_raw_extension_singleton_bytes, is_raw_extension_subtag_bytes,
    is_raw_extension_value_subtag_bytes, is_raw_language_bytes, is_raw_region_bytes,
    is_raw_script_bytes, is_raw_subtag_bytes, is_raw_transform_key_bytes, is_raw_unicode_key_bytes,
    is_raw_variant_bytes,
};

use super::error::{DiagnosticOrigin, ParseError, ParseErrorKind};

/// Internal half-open byte range `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ByteSpan {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

impl ByteSpan {
    #[must_use]
    #[inline]
    pub(crate) const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    #[must_use]
    #[inline]
    pub(crate) const fn slice_bytes(self, bytes: &[u8]) -> &[u8] {
        slice_bytes(bytes, self.start, self.end)
    }

    #[must_use]
    #[inline]
    pub(crate) const fn slice_str(self, s: &str) -> &str {
        slice_str(s, self.start, self.end)
    }
}

/// Scanned structural boundaries of a `LanguageId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedLanguageId {
    pub(crate) span: ByteSpan,
    pub(crate) language: ByteSpan,
    pub(crate) script: Option<ByteSpan>,
    pub(crate) region: Option<ByteSpan>,
    pub(crate) variants: Option<ByteSpan>,
    pub(crate) variant_count: usize,
}

/// Scanned structural boundaries of a `UnicodeExtension` (including the `u-` prefix).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedUnicodeExt {
    pub(crate) attributes: Option<ByteSpan>,
    pub(crate) attribute_count: usize,
    pub(crate) keywords: Option<ByteSpan>,
    pub(crate) keyword_count: usize,
}

/// Scanned structural boundaries of a `TransformExtension` (including the `t-` prefix).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedTransformExt {
    pub(crate) tlang: Option<ParsedLanguageId>,
    pub(crate) tfields: Option<ByteSpan>,
    pub(crate) tfield_count: usize,
}

/// Scanned structural boundaries of an `ExtensionList`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedExtensionList {
    pub(crate) unicode_ext: Option<ByteSpan>,
    pub(crate) transform_ext: Option<ByteSpan>,
    pub(crate) block_count: usize,
    pub(crate) has_other_ext: bool,
}

/// Scanned structural boundaries of a non-empty `TagTail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedTagTail {
    pub(crate) variants: Option<ByteSpan>,
    pub(crate) variant_count: usize,
    pub(crate) extensions: Option<ByteSpan>,
    pub(crate) unicode_ext: Option<ByteSpan>,
    pub(crate) transform_ext: Option<ByteSpan>,
    pub(crate) private_ext: Option<ByteSpan>,
}

/// Scanned structural boundaries of a complete `LanguageTag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedLanguageTag {
    pub(crate) language_id: ParsedLanguageId,
    pub(crate) tail: Option<ByteSpan>,
    pub(crate) extensions: Option<ByteSpan>,
    pub(crate) unicode_ext: Option<ByteSpan>,
    pub(crate) transform_ext: Option<ByteSpan>,
    pub(crate) private_ext: Option<ByteSpan>,
}

/// Leading segment form of a scanned legacy CLDR language tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParsedCldrLead {
    /// Standard primary language subtag lead.
    Language(ParsedLanguageId),
    /// Special `root` lead (mapped to `und` per UTS #35; may only be followed by extensions or private-use).
    Root,
    /// Leading 4-letter script subtag (receives an implicit `und-` prefix per UTS #35).
    Script {
        script: ByteSpan,
        region: Option<ByteSpan>,
        variants: Option<ByteSpan>,
        variant_count: usize,
    },
}

/// Scanned structural boundaries of a legacy CLDR language tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedCldrLanguageTag {
    pub(crate) lead: ParsedCldrLead,
    pub(crate) extensions: Option<ByteSpan>,
    pub(crate) unicode_ext: Option<ByteSpan>,
    pub(crate) transform_ext: Option<ByteSpan>,
    pub(crate) private_ext: Option<ByteSpan>,
}

// ============================================================================
// Basic `const` slicing, scanning, and case-insensitive comparison utilities
// ============================================================================

#[inline]
pub(crate) const fn slice_bytes(bytes: &[u8], start: usize, end: usize) -> &[u8] {
    let (_, rest) = bytes.split_at(start);
    let (seg, _) = rest.split_at(end.saturating_sub(start));
    seg
}

#[inline]
pub(crate) const fn slice_str(s: &str, start: usize, end: usize) -> &str {
    s.split_at(start).1.split_at(end.saturating_sub(start)).0
}

/// Returns whether a byte is a separator in the active scan mode (the main fast path accepts only `'-'`; legacy CLDR mode also accepts `'_'`).
#[inline]
const fn is_sep<const ALLOW_UNDERSCORE: bool>(b: u8) -> bool {
    b == b'-' || (ALLOW_UNDERSCORE && b == b'_')
}

/// Finds the next segment `[start, seg_end)` starting at `start` and returns whether another separator follows (parameterized on `'_'`).
#[inline]
pub(crate) const fn next_segment_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    start: usize,
) -> (usize, bool) {
    let mut i = start;
    while i < bytes.len() {
        if is_sep::<ALLOW_UNDERSCORE>(bytes[i]) {
            return (i, true);
        }
        i = i.saturating_add(1);
    }
    (bytes.len(), false)
}

/// Finds the next segment `[start, seg_end)` starting at `start` and returns whether another hyphen follows.
#[inline]
pub(crate) const fn next_segment(bytes: &[u8], start: usize) -> (usize, bool) {
    next_segment_sep::<false>(bytes, start)
}

/// Validates that the entire slice contains only non-NUL 7-bit ASCII bytes with no leading, trailing, or consecutive separators (parameterized on `'_'`).
pub(crate) const fn check_basic_shape_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    if bytes.is_empty() {
        return Err(ParseError::without_span(ParseErrorKind::EmptyInput));
    }
    let mut i = 0;
    let mut prev_sep = true;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0 || !b.is_ascii() {
            // For multi-byte UTF-8 characters, cover all continuation bytes so `DiagnosticSpan` stays on valid char boundaries.
            let mut end = i.saturating_add(1);
            if b >= 0x80 {
                while end < bytes.len() && (bytes[end] & 0xC0) == 0x80 {
                    end = end.saturating_add(1);
                }
            }
            return Err(ParseError::with_span(
                ParseErrorKind::NonAscii,
                origin,
                i,
                end,
            ));
        }
        if is_sep::<ALLOW_UNDERSCORE>(b) {
            if prev_sep {
                return Err(ParseError::with_span(
                    ParseErrorKind::EmptySubtag,
                    origin,
                    i,
                    i.saturating_add(1),
                ));
            }
            prev_sep = true;
        } else {
            prev_sep = false;
        }
        i = i.saturating_add(1);
    }
    if prev_sep {
        return Err(ParseError::with_span(
            ParseErrorKind::EmptySubtag,
            origin,
            bytes.len(),
            bytes.len(),
        ));
    }
    Ok(())
}

/// Validates that the entire slice contains only non-NUL 7-bit ASCII bytes with no leading, trailing, or consecutive hyphens.
pub(crate) const fn check_basic_shape(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    check_basic_shape_sep::<false>(bytes, origin)
}

/// Compares two byte slices lexicographically ignoring ASCII case.
#[inline]
pub(crate) const fn cmp_bytes_ignore_ascii_case(a: &[u8], b: &[u8]) -> Ordering {
    let min_len = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i = 0;
    while i < min_len {
        let la = a[i].to_ascii_lowercase();
        let lb = b[i].to_ascii_lowercase();
        if la < lb {
            return Ordering::Less;
        }
        if la > lb {
            return Ordering::Greater;
        }
        i = i.saturating_add(1);
    }
    if a.len() < b.len() {
        Ordering::Less
    } else if a.len() > b.len() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Exact lexicographical byte comparison (`const`-compatible).
#[inline]
pub(crate) const fn cmp_bytes_exact(a: &[u8], b: &[u8]) -> Ordering {
    let min_len = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i = 0;
    while i < min_len {
        if a[i] < b[i] {
            return Ordering::Less;
        }
        if a[i] > b[i] {
            return Ordering::Greater;
        }
        i = i.saturating_add(1);
    }
    if a.len() < b.len() {
        Ordering::Less
    } else if a.len() > b.len() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

#[inline]
pub(crate) const fn eq_bytes_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    matches!(cmp_bytes_ignore_ascii_case(a, b), Ordering::Equal)
}

#[inline]
pub(crate) const fn is_true_ignore_case(seg: &[u8]) -> bool {
    seg.len() == 4
        && seg[0].eq_ignore_ascii_case(&b't')
        && seg[1].eq_ignore_ascii_case(&b'r')
        && seg[2].eq_ignore_ascii_case(&b'u')
        && seg[3].eq_ignore_ascii_case(&b'e')
}

/// Maps a standard extension singleton (`0-9` / `a-z` / `A-Z`) to an ascending slot index in `0..36` (preserving ASCII lexicographical order).
#[inline]
pub(crate) const fn singleton_index(b: u8) -> usize {
    let lower = b.to_ascii_lowercase();
    if lower.is_ascii_digit() {
        lower.saturating_sub(b'0') as usize
    } else {
        lower.saturating_sub(b'a').saturating_add(10) as usize
    }
}

/// Maps a standard extension singleton (`0-9` / `a-z` / `A-Z`) to a bitmask position in `0..36`.
#[inline]
const fn singleton_bit(b: u8) -> u64 {
    1u64 << singleton_index(b)
}

#[inline]
const fn is_root_ignore_case(seg: &[u8]) -> bool {
    seg.len() == 4
        && seg[0].eq_ignore_ascii_case(&b'r')
        && seg[1].eq_ignore_ascii_case(&b'o')
        && seg[2].eq_ignore_ascii_case(&b'o')
        && seg[3].eq_ignore_ascii_case(&b't')
}

/// Scans backwards over `[range_start, cur_start)` to check if any prior segment equals `cur_seg` ignoring ASCII case.
const fn has_prior_duplicate_segment_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    range_start: usize,
    cur_start: usize,
    cur_seg: &[u8],
    only_len_2: bool,
) -> bool {
    let mut pos = range_start;
    while pos < cur_start {
        let (end, _) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if (!only_len_2 || seg.len() == 2) && eq_bytes_ignore_ascii_case(seg, cur_seg) {
            return true;
        }
        pos = end.saturating_add(1);
    }
    false
}

// ============================================================================
// 1. Unicode `-u-` extension scanning (including the `u-` prefix)
// ============================================================================

/// Scans and validates a `UnicodeExtension` (including the `u-` prefix, parameterized on separator).
#[allow(clippy::too_many_lines)]
pub(crate) const fn scan_unicode_extension_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedUnicodeExt, ParseError> {
    if let Err(e) = check_basic_shape_sep::<ALLOW_UNDERSCORE>(bytes, origin) {
        return Err(e);
    }
    let (seg0_end, has_more) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, 0);
    if seg0_end != 1 || !bytes[0].eq_ignore_ascii_case(&b'u') || !has_more {
        return Err(ParseError::with_span(
            ParseErrorKind::InvalidUnicodeExtension,
            origin,
            0,
            seg0_end,
        ));
    }

    let mut pos = seg0_end.saturating_add(1);
    let mut attr_start: Option<usize> = None;
    let mut attr_end: usize = 0;
    let mut attr_count: usize = 0;
    let mut kw_start: Option<usize> = None;
    let mut kw_count: usize = 0;
    let mut in_keywords = false;

    while pos < bytes.len() {
        let (end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if !in_keywords {
            if seg.len() == 2 {
                if !is_raw_unicode_key_bytes(seg) {
                    return Err(ParseError::with_span(
                        ParseErrorKind::InvalidUnicodeExtension,
                        origin,
                        pos,
                        end,
                    ));
                }
                in_keywords = true;
                kw_start = Some(pos);
                kw_count = 1;
            } else if is_raw_extension_value_subtag_bytes(seg) {
                if attr_start.is_none() {
                    attr_start = Some(pos);
                }
                attr_end = end;
                attr_count = attr_count.saturating_add(1);
            } else {
                return Err(ParseError::with_span(
                    ParseErrorKind::InvalidUnicodeExtension,
                    origin,
                    pos,
                    end,
                ));
            }
        } else if seg.len() == 2 {
            if !is_raw_unicode_key_bytes(seg) {
                return Err(ParseError::with_span(
                    ParseErrorKind::InvalidUnicodeExtension,
                    origin,
                    pos,
                    end,
                ));
            }
            kw_count = kw_count.saturating_add(1);
        } else if !is_raw_extension_value_subtag_bytes(seg) {
            return Err(ParseError::with_span(
                ParseErrorKind::InvalidUnicodeExtension,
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

    let attributes = match attr_start {
        Some(s) => Some(ByteSpan::new(s, attr_end)),
        None => None,
    };
    let keywords = match kw_start {
        Some(s) => Some(ByteSpan::new(s, bytes.len())),
        None => None,
    };
    let parsed = ParsedUnicodeExt {
        attributes,
        attribute_count: attr_count,
        keywords,
        keyword_count: kw_count,
    };
    if check_duplicates
        && let Err(e) = check_unicode_ext_dups::<ALLOW_UNDERSCORE>(bytes, parsed, origin)
    {
        return Err(e);
    }
    Ok(parsed)
}

/// Scans a syntax-validated span left-to-right for the first case-insensitive duplicate segment
/// (matching the exact error reporting of the workspace path).
const fn check_span_dups_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    span: ByteSpan,
    only_len2: bool,
    kind: ParseErrorKind,
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    let mut pos = span.start;
    while pos < span.end {
        let (raw_end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let end = if raw_end > span.end {
            span.end
        } else {
            raw_end
        };
        let seg = slice_bytes(bytes, pos, end);
        if (!only_len2 || seg.len() == 2)
            && has_prior_duplicate_segment_sep::<ALLOW_UNDERSCORE>(
                bytes, span.start, pos, seg, only_len2,
            )
        {
            return Err(ParseError::with_span(kind, origin, pos, end));
        }
        if !has_next || end >= span.end {
            break;
        }
        pos = end.saturating_add(1);
    }
    Ok(())
}

const fn check_unicode_ext_dups<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    parsed: ParsedUnicodeExt,
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    if let Some(attrs) = parsed.attributes
        && parsed.attribute_count > 1
        && let Err(e) = check_span_dups_sep::<ALLOW_UNDERSCORE>(
            bytes,
            attrs,
            false,
            ParseErrorKind::DuplicateUnicodeAttribute,
            origin,
        )
    {
        return Err(e);
    }
    if let Some(kws) = parsed.keywords
        && parsed.keyword_count > 1
        && let Err(e) = check_span_dups_sep::<ALLOW_UNDERSCORE>(
            bytes,
            kws,
            true,
            ParseErrorKind::DuplicateUnicodeKey,
            origin,
        )
    {
        return Err(e);
    }
    Ok(())
}

const fn check_transform_ext_dups<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    parsed: ParsedTransformExt,
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    if let Some(tlang) = parsed.tlang
        && let Some(vars) = tlang.variants
        && tlang.variant_count > 1
        && let Err(e) = check_span_dups_sep::<ALLOW_UNDERSCORE>(
            bytes,
            vars,
            false,
            ParseErrorKind::DuplicateVariant,
            origin,
        )
    {
        return Err(e);
    }
    if let Some(fields) = parsed.tfields
        && parsed.tfield_count > 1
        && let Err(e) = check_span_dups_sep::<ALLOW_UNDERSCORE>(
            bytes,
            fields,
            true,
            ParseErrorKind::DuplicateTransformKey,
            origin,
        )
    {
        return Err(e);
    }
    Ok(())
}

const fn check_opt_u_t_dups<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    unicode_ext: Option<ByteSpan>,
    transform_ext: Option<ByteSpan>,
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    let u_before_t = match (unicode_ext, transform_ext) {
        (Some(u_sp), Some(t_sp)) => u_sp.start < t_sp.start,
        _ => true,
    };
    if u_before_t {
        if let Some(u_sp) = unicode_ext {
            let u_bytes = u_sp.slice_bytes(bytes);
            if let Ok(pu) = scan_unicode_extension_sep::<ALLOW_UNDERSCORE>(
                u_bytes,
                DiagnosticOrigin::UnicodeExtension,
                false,
            ) && let Err(e) = check_unicode_ext_dups::<ALLOW_UNDERSCORE>(
                u_bytes,
                pu,
                DiagnosticOrigin::UnicodeExtension,
            ) {
                return Err(e.rebase(origin, u_sp.start));
            }
        }
        if let Some(t_sp) = transform_ext {
            let t_bytes = t_sp.slice_bytes(bytes);
            if let Ok(pt) = scan_transform_extension_sep::<ALLOW_UNDERSCORE>(
                t_bytes,
                DiagnosticOrigin::TransformExtension,
                false,
            ) && let Err(e) = check_transform_ext_dups::<ALLOW_UNDERSCORE>(
                t_bytes,
                pt,
                DiagnosticOrigin::TransformExtension,
            ) {
                return Err(e.rebase(origin, t_sp.start));
            }
        }
    } else {
        if let Some(t_sp) = transform_ext {
            let t_bytes = t_sp.slice_bytes(bytes);
            if let Ok(pt) = scan_transform_extension_sep::<ALLOW_UNDERSCORE>(
                t_bytes,
                DiagnosticOrigin::TransformExtension,
                false,
            ) && let Err(e) = check_transform_ext_dups::<ALLOW_UNDERSCORE>(
                t_bytes,
                pt,
                DiagnosticOrigin::TransformExtension,
            ) {
                return Err(e.rebase(origin, t_sp.start));
            }
        }
        if let Some(u_sp) = unicode_ext {
            let u_bytes = u_sp.slice_bytes(bytes);
            if let Ok(pu) = scan_unicode_extension_sep::<ALLOW_UNDERSCORE>(
                u_bytes,
                DiagnosticOrigin::UnicodeExtension,
                false,
            ) && let Err(e) = check_unicode_ext_dups::<ALLOW_UNDERSCORE>(
                u_bytes,
                pu,
                DiagnosticOrigin::UnicodeExtension,
            ) {
                return Err(e.rebase(origin, u_sp.start));
            }
        }
    }
    Ok(())
}

/// Scans and validates a `UnicodeExtension` (including the `u-` prefix).
///
/// When `check_duplicates == false`, skips `O(k^2)` backward duplicate scanning so the workspace `O(k log k)` path can handle it.
pub(crate) const fn scan_unicode_extension(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedUnicodeExt, ParseError> {
    scan_unicode_extension_sep::<false>(bytes, origin, check_duplicates)
}

/// Strictly checks whether a byte slice satisfies `IsCanonicalUnicodeExtension` (including the `u-` prefix):
/// - All lowercase (no ASCII uppercase letters);
/// - Attributes in strictly ascending ASCII lexicographical order;
/// - Keys in strictly ascending ASCII lexicographical order;
/// - No keyword whose entire value is the single subtag `"true"` (multi-subtag values like `kn-true-foo` and attribute `u-true` are allowed).
pub(crate) const fn is_canonical_unicode_extension_bytes(bytes: &[u8]) -> bool {
    if check_basic_shape(bytes, DiagnosticOrigin::UnicodeExtension).is_err() {
        return false;
    }
    let (seg0_end, has_more) = next_segment(bytes, 0);
    if seg0_end != 1 || bytes[0] != b'u' || !has_more {
        return false;
    }

    let mut pos = seg0_end.saturating_add(1);
    let mut in_keywords = false;
    let mut prev_attr: Option<ByteSpan> = None;
    let mut prev_key: Option<ByteSpan> = None;
    let mut cur_val_count: usize = 0;
    let mut cur_first_val_is_true = false;

    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if !in_keywords {
            if seg.len() == 2 {
                if !is_canonical_unicode_key_bytes(seg) {
                    return false;
                }
                in_keywords = true;
                prev_key = Some(ByteSpan::new(pos, end));
                cur_val_count = 0;
                cur_first_val_is_true = false;
            } else if is_canonical_extension_value_subtag_bytes(seg) {
                if let Some(prev) = prev_attr
                    && !matches!(
                        cmp_bytes_exact(prev.slice_bytes(bytes), seg),
                        Ordering::Less
                    )
                {
                    return false;
                }
                prev_attr = Some(ByteSpan::new(pos, end));
            } else {
                return false;
            }
        } else if seg.len() == 2 {
            // When finishing the previous key, reject a standalone `"true"` value.
            if cur_val_count == 1 && cur_first_val_is_true {
                return false;
            }
            if !is_canonical_unicode_key_bytes(seg) {
                return false;
            }
            if let Some(prev) = prev_key
                && !matches!(
                    cmp_bytes_exact(prev.slice_bytes(bytes), seg),
                    Ordering::Less
                )
            {
                return false;
            }
            prev_key = Some(ByteSpan::new(pos, end));
            cur_val_count = 0;
            cur_first_val_is_true = false;
        } else if is_canonical_extension_value_subtag_bytes(seg) {
            if cur_val_count == 0 {
                cur_first_val_is_true = is_true_ignore_case(seg);
            }
            cur_val_count = cur_val_count.saturating_add(1);
        } else {
            return false;
        }

        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }

    !(in_keywords && cur_val_count == 1 && cur_first_val_is_true)
}

// ============================================================================
// 2. `LanguageId` prefix scanning (shared kernel for primary tags and `tlang` in `-t-`)
// ============================================================================

/// Scans a `LanguageId` prefix on `bytes[start..]`, returning its boundaries and stop position (parameterized on separator).
#[allow(clippy::too_many_lines)]
pub(crate) const fn scan_language_id_prefix_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    start: usize,
    origin: DiagnosticOrigin,
    stop_at_singleton: bool,
    stop_at_tkey: bool,
    check_duplicates: bool,
) -> Result<(ParsedLanguageId, usize), ParseError> {
    let (lang_end, has_more) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, start);
    let lang_seg = slice_bytes(bytes, start, lang_end);
    if !is_raw_language_bytes(lang_seg) {
        return Err(ParseError::with_span(
            if stop_at_tkey {
                ParseErrorKind::InvalidTransformExtension
            } else {
                ParseErrorKind::InvalidLanguage
            },
            origin,
            start,
            lang_end,
        ));
    }

    let language = ByteSpan::new(start, lang_end);
    let mut script: Option<ByteSpan> = None;
    let mut region: Option<ByteSpan> = None;
    let mut var_start: Option<usize> = None;
    let mut var_end: usize = lang_end;
    let mut var_count: usize = 0;

    // 0 = accepts script/region/variant, 1 = accepts region/variant, 2 = accepts variant only
    let mut phase: u8 = 0;
    let mut end_of_id = lang_end;

    if !has_more {
        return Ok((
            ParsedLanguageId {
                span: ByteSpan::new(start, end_of_id),
                language,
                script,
                region,
                variants: None,
                variant_count: 0,
            },
            bytes.len(),
        ));
    }

    let mut pos = lang_end.saturating_add(1);
    while pos < bytes.len() {
        let (seg_end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let seg = slice_bytes(bytes, pos, seg_end);

        if stop_at_singleton && seg.len() == 1 {
            return Ok((
                ParsedLanguageId {
                    span: ByteSpan::new(start, end_of_id),
                    language,
                    script,
                    region,
                    variants: match var_start {
                        Some(vs) => Some(ByteSpan::new(vs, var_end)),
                        None => None,
                    },
                    variant_count: var_count,
                },
                pos,
            ));
        }

        if stop_at_tkey && is_raw_transform_key_bytes(seg) {
            return Ok((
                ParsedLanguageId {
                    span: ByteSpan::new(start, end_of_id),
                    language,
                    script,
                    region,
                    variants: match var_start {
                        Some(vs) => Some(ByteSpan::new(vs, var_end)),
                        None => None,
                    },
                    variant_count: var_count,
                },
                pos,
            ));
        }

        if phase == 0 && is_raw_script_bytes(seg) {
            script = Some(ByteSpan::new(pos, seg_end));
            phase = 1;
            end_of_id = seg_end;
        } else if phase <= 1 && is_raw_region_bytes(seg) {
            region = Some(ByteSpan::new(pos, seg_end));
            phase = 2;
            end_of_id = seg_end;
        } else if is_raw_variant_bytes(seg) {
            if let Some(vs) = var_start {
                if check_duplicates
                    && has_prior_duplicate_segment_sep::<ALLOW_UNDERSCORE>(
                        bytes, vs, pos, seg, false,
                    )
                {
                    return Err(ParseError::with_span(
                        ParseErrorKind::DuplicateVariant,
                        origin,
                        pos,
                        seg_end,
                    ));
                }
            } else {
                var_start = Some(pos);
            }
            var_end = seg_end;
            var_count = var_count.saturating_add(1);
            phase = 2;
            end_of_id = seg_end;
        } else {
            return Err(ParseError::with_span(
                if stop_at_tkey {
                    ParseErrorKind::InvalidTransformExtension
                } else {
                    ParseErrorKind::InvalidSubtag
                },
                origin,
                pos,
                seg_end,
            ));
        }

        if !has_next {
            break;
        }
        pos = seg_end.saturating_add(1);
    }

    Ok((
        ParsedLanguageId {
            span: ByteSpan::new(start, end_of_id),
            language,
            script,
            region,
            variants: match var_start {
                Some(vs) => Some(ByteSpan::new(vs, var_end)),
                None => None,
            },
            variant_count: var_count,
        },
        bytes.len(),
    ))
}

/// Scans a `LanguageId` prefix on `bytes[start..]`, returning its boundaries and stop position.
///
/// - When `stop_at_singleton` is `true` (primary tag mode): stops at a 1-character segment.
/// - When `stop_at_tkey` is `true` (`tlang` mode): stops at a `tkey` (`alpha digit`).
/// - When both are `false` (standalone `LanguageId` mode): requires consuming the entire input.
pub(crate) const fn scan_language_id_prefix(
    bytes: &[u8],
    start: usize,
    origin: DiagnosticOrigin,
    stop_at_singleton: bool,
    stop_at_tkey: bool,
    check_duplicates: bool,
) -> Result<(ParsedLanguageId, usize), ParseError> {
    scan_language_id_prefix_sep::<false>(
        bytes,
        start,
        origin,
        stop_at_singleton,
        stop_at_tkey,
        check_duplicates,
    )
}

/// Scans and validates a standalone `LanguageId`.
pub(crate) const fn scan_language_id(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedLanguageId, ParseError> {
    if let Err(e) = check_basic_shape(bytes, origin) {
        return Err(e);
    }
    let parsed = match scan_language_id_prefix(bytes, 0, origin, false, false, false) {
        Ok((parsed, _)) => parsed,
        Err(e) => return Err(e),
    };
    if check_duplicates
        && let Some(vars) = parsed.variants
        && parsed.variant_count > 1
        && let Err(e) = check_span_dups_sep::<false>(
            bytes,
            vars,
            false,
            ParseErrorKind::DuplicateVariant,
            origin,
        )
    {
        return Err(e);
    }
    Ok(parsed)
}

/// Checks whether a scanned `ParsedLanguageId` has canonical casing and strictly ascending variants.
///
/// - `all_lowercase == false`: primary tag canonical form (`language` lowercase, `script` Titlecase, `region` uppercase/digits, `variants` lowercase and strictly ascending).
/// - `all_lowercase == true`: `-t-` `tlang` canonical form (all components lowercase, `variants` strictly ascending).
const fn check_parsed_language_id_canonical(
    bytes: &[u8],
    parsed: ParsedLanguageId,
    all_lowercase: bool,
) -> bool {
    if !is_canonical_language_bytes(parsed.language.slice_bytes(bytes)) {
        return false;
    }
    if let Some(s) = parsed.script {
        let sb = s.slice_bytes(bytes);
        let ok = if all_lowercase {
            is_raw_script_bytes(sb) && no_uppercase_bytes(sb)
        } else {
            is_canonical_script_bytes(sb)
        };
        if !ok {
            return false;
        }
    }
    if let Some(r) = parsed.region {
        let rb = r.slice_bytes(bytes);
        let ok = if all_lowercase {
            is_raw_region_bytes(rb) && no_uppercase_bytes(rb)
        } else {
            is_canonical_region_bytes(rb)
        };
        if !ok {
            return false;
        }
    }
    if let Some(vars) = parsed.variants
        && !is_canonical_variant_list_slice(vars.slice_bytes(bytes))
    {
        return false;
    }
    true
}

const fn no_uppercase_bytes(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_uppercase() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

pub(crate) const fn is_canonical_variant_list_slice(bytes: &[u8]) -> bool {
    let mut pos = 0;
    let mut prev: Option<ByteSpan> = None;
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if !is_canonical_variant_bytes(seg) {
            return false;
        }
        if let Some(p) = prev
            && !matches!(cmp_bytes_exact(p.slice_bytes(bytes), seg), Ordering::Less)
        {
            return false;
        }
        prev = Some(ByteSpan::new(pos, end));
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }
    true
}

pub(crate) const fn is_canonical_language_id_bytes(bytes: &[u8]) -> bool {
    let Ok(parsed) = scan_language_id(bytes, DiagnosticOrigin::LanguageId, false) else {
        return false;
    };
    check_parsed_language_id_canonical(bytes, parsed, false)
}

// ============================================================================
// 3. Transform `-t-` extension scanning (including the `t-` prefix)
// ============================================================================

/// Scans and validates a `TransformExtension` (including the `t-` prefix, parameterized on separator).
#[allow(clippy::too_many_lines)]
pub(crate) const fn scan_transform_extension_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedTransformExt, ParseError> {
    if let Err(e) = check_basic_shape_sep::<ALLOW_UNDERSCORE>(bytes, origin) {
        return Err(e);
    }
    let (seg0_end, has_more) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, 0);
    if seg0_end != 1 || !bytes[0].eq_ignore_ascii_case(&b't') || !has_more {
        return Err(ParseError::with_span(
            ParseErrorKind::InvalidTransformExtension,
            origin,
            0,
            seg0_end,
        ));
    }

    let first_pos = seg0_end.saturating_add(1);
    let (first_end, _) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, first_pos);
    let first_seg = slice_bytes(bytes, first_pos, first_end);

    let (tlang, fields_start) = if is_raw_transform_key_bytes(first_seg) {
        (None, first_pos)
    } else {
        match scan_language_id_prefix_sep::<ALLOW_UNDERSCORE>(
            bytes, first_pos, origin, false, true, false,
        ) {
            Ok((lang_id, next_pos)) => (Some(lang_id), next_pos),
            Err(e) => return Err(e),
        }
    };

    if fields_start >= bytes.len() {
        let parsed = ParsedTransformExt {
            tlang,
            tfields: None,
            tfield_count: 0,
        };
        if check_duplicates
            && let Err(e) = check_transform_ext_dups::<ALLOW_UNDERSCORE>(bytes, parsed, origin)
        {
            return Err(e);
        }
        return Ok(parsed);
    }

    // Scan 1+ `tfield` entries: `tkey 1*("-" 3*8alphanum)`
    let mut pos = fields_start;
    let mut field_count: usize = 0;
    let mut expecting_value = false;

    while pos < bytes.len() {
        let (end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);

        if is_raw_transform_key_bytes(seg) {
            if expecting_value {
                return Err(ParseError::with_span(
                    ParseErrorKind::InvalidTransformExtension,
                    origin,
                    pos,
                    end,
                ));
            }
            field_count = field_count.saturating_add(1);
            expecting_value = true;
        } else if is_raw_extension_value_subtag_bytes(seg) {
            if field_count == 0 {
                return Err(ParseError::with_span(
                    ParseErrorKind::InvalidTransformExtension,
                    origin,
                    pos,
                    end,
                ));
            }
            expecting_value = false;
        } else {
            return Err(ParseError::with_span(
                ParseErrorKind::InvalidTransformExtension,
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

    if expecting_value {
        return Err(ParseError::with_span(
            ParseErrorKind::InvalidTransformExtension,
            origin,
            bytes.len(),
            bytes.len(),
        ));
    }

    let parsed = ParsedTransformExt {
        tlang,
        tfields: Some(ByteSpan::new(fields_start, bytes.len())),
        tfield_count: field_count,
    };
    if check_duplicates
        && let Err(e) = check_transform_ext_dups::<ALLOW_UNDERSCORE>(bytes, parsed, origin)
    {
        return Err(e);
    }
    Ok(parsed)
}

/// Scans and validates a `TransformExtension` (including the `t-` prefix).
pub(crate) const fn scan_transform_extension(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedTransformExt, ParseError> {
    scan_transform_extension_sep::<false>(bytes, origin, check_duplicates)
}

/// Strictly checks whether a byte slice satisfies `IsCanonicalTransformExtension` (including the `t-` prefix).
pub(crate) const fn is_canonical_transform_extension_bytes(bytes: &[u8]) -> bool {
    let Ok(parsed) = scan_transform_extension(bytes, DiagnosticOrigin::TransformExtension, false)
    else {
        return false;
    };
    if bytes[0] != b't' {
        return false;
    }
    if let Some(tlang) = parsed.tlang
        && !check_parsed_language_id_canonical(bytes, tlang, true)
    {
        return false;
    }
    if let Some(fields) = parsed.tfields {
        let mut pos = fields.start;
        let mut prev_key: Option<ByteSpan> = None;
        while pos < fields.end {
            let (end, has_next) = next_segment(bytes, pos);
            let seg = slice_bytes(bytes, pos, end);
            if seg.len() == 2 {
                if !is_canonical_transform_key_bytes(seg) {
                    return false;
                }
                if let Some(prev) = prev_key
                    && !matches!(
                        cmp_bytes_exact(prev.slice_bytes(bytes), seg),
                        Ordering::Less
                    )
                {
                    return false;
                }
                prev_key = Some(ByteSpan::new(pos, end));
            } else if !is_canonical_extension_value_subtag_bytes(seg) {
                return false;
            }
            if !has_next {
                break;
            }
            pos = end.saturating_add(1);
        }
    }
    true
}

// ============================================================================
// 4. `ExtensionList` / `PrivateExtension` / `TagTail` / `LanguageTag` scanning
// ============================================================================

/// Scans and validates a `PrivateExtension` (`x-` followed by 1+ `1*8alphanum`, parameterized on separator).
pub(crate) const fn scan_private_extension_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    if let Err(e) = check_basic_shape_sep::<ALLOW_UNDERSCORE>(bytes, origin) {
        return Err(e);
    }
    let (seg0_end, has_more) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, 0);
    if seg0_end != 1 || !bytes[0].eq_ignore_ascii_case(&b'x') || !has_more {
        return Err(ParseError::with_span(
            ParseErrorKind::InvalidPrivateExtension,
            origin,
            0,
            seg0_end,
        ));
    }
    let mut pos = seg0_end.saturating_add(1);
    while pos < bytes.len() {
        let (end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if !is_raw_subtag_bytes(seg) {
            return Err(ParseError::with_span(
                ParseErrorKind::InvalidPrivateExtension,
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

/// Scans and validates a `PrivateExtension` (`x-` followed by 1+ `1*8alphanum`).
pub(crate) const fn scan_private_extension(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    scan_private_extension_sep::<false>(bytes, origin)
}

pub(crate) const fn is_canonical_private_extension_bytes(bytes: &[u8]) -> bool {
    if scan_private_extension(bytes, DiagnosticOrigin::PrivateExtension).is_err() {
        return false;
    }
    if bytes[0] != b'x' {
        return false;
    }
    let mut pos = 2;
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        if !is_canonical_subtag_bytes(slice_bytes(bytes, pos, end)) {
            return false;
        }
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }
    true
}

/// Scans a standard extension sequence starting at `start` (stopping at `x`/`X` when `allow_trailing_private` is set, parameterized on separator).
#[allow(clippy::too_many_lines)]
const fn scan_extension_list_from_sep<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    start: usize,
    origin: DiagnosticOrigin,
    allow_trailing_private: bool,
    check_duplicates: bool,
) -> Result<(ParsedExtensionList, usize), ParseError> {
    let mut pos = start;
    let mut seen_mask: u64 = 0;
    let mut unicode_ext: Option<ByteSpan> = None;
    let mut transform_ext: Option<ByteSpan> = None;
    let mut block_count: usize = 0;
    let mut has_other_ext = false;
    let mut last_block_end = start;

    while pos < bytes.len() {
        let (s_end, has_after_s) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let s_seg = slice_bytes(bytes, pos, s_end);

        if allow_trailing_private && s_seg.len() == 1 && s_seg[0].eq_ignore_ascii_case(&b'x') {
            break;
        }
        if !is_raw_extension_singleton_bytes(s_seg) {
            return Err(ParseError::with_span(
                ParseErrorKind::InvalidExtension,
                origin,
                pos,
                s_end,
            ));
        }

        let singleton = s_seg[0];
        let bit = singleton_bit(singleton);
        if (seen_mask & bit) != 0 {
            return Err(ParseError::with_span(
                ParseErrorKind::DuplicateExtensionSingleton,
                origin,
                pos,
                s_end,
            ));
        }
        seen_mask |= bit;

        if !has_after_s {
            return Err(ParseError::with_span(
                if singleton.eq_ignore_ascii_case(&b'u') {
                    ParseErrorKind::InvalidUnicodeExtension
                } else if singleton.eq_ignore_ascii_case(&b't') {
                    ParseErrorKind::InvalidTransformExtension
                } else {
                    ParseErrorKind::InvalidExtension
                },
                origin,
                pos,
                s_end,
            ));
        }

        // Find the end boundary of the current extension block (up to the next 1-char segment or end of input).
        let mut scan = s_end.saturating_add(1);
        let mut subtag_count: usize = 0;
        let mut block_end = s_end;
        while scan < bytes.len() {
            let (seg_end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, scan);
            let seg = slice_bytes(bytes, scan, seg_end);
            if seg.len() == 1 {
                break;
            }
            if !is_raw_extension_subtag_bytes(seg) {
                return Err(ParseError::with_span(
                    if singleton.eq_ignore_ascii_case(&b'u') {
                        ParseErrorKind::InvalidUnicodeExtension
                    } else if singleton.eq_ignore_ascii_case(&b't') {
                        ParseErrorKind::InvalidTransformExtension
                    } else {
                        ParseErrorKind::InvalidExtension
                    },
                    origin,
                    scan,
                    seg_end,
                ));
            }
            subtag_count = subtag_count.saturating_add(1);
            block_end = seg_end;
            if !has_next {
                scan = bytes.len();
                break;
            }
            scan = seg_end.saturating_add(1);
        }

        if subtag_count == 0 {
            return Err(ParseError::with_span(
                if singleton.eq_ignore_ascii_case(&b'u') {
                    ParseErrorKind::InvalidUnicodeExtension
                } else if singleton.eq_ignore_ascii_case(&b't') {
                    ParseErrorKind::InvalidTransformExtension
                } else {
                    ParseErrorKind::InvalidExtension
                },
                origin,
                pos,
                s_end,
            ));
        }

        let block_span = ByteSpan::new(pos, block_end);
        let block_bytes = block_span.slice_bytes(bytes);

        if singleton.eq_ignore_ascii_case(&b'u') {
            if let Err(e) = scan_unicode_extension_sep::<ALLOW_UNDERSCORE>(
                block_bytes,
                DiagnosticOrigin::UnicodeExtension,
                false,
            ) {
                return Err(e.rebase(origin, pos));
            }
            unicode_ext = Some(block_span);
        } else if singleton.eq_ignore_ascii_case(&b't') {
            if let Err(e) = scan_transform_extension_sep::<ALLOW_UNDERSCORE>(
                block_bytes,
                DiagnosticOrigin::TransformExtension,
                false,
            ) {
                return Err(e.rebase(origin, pos));
            }
            transform_ext = Some(block_span);
        } else {
            has_other_ext = true;
        }

        block_count = block_count.saturating_add(1);
        last_block_end = block_end;
        pos = scan;
    }

    if block_count == 0 {
        return Err(ParseError::with_span(
            ParseErrorKind::InvalidExtension,
            origin,
            start,
            bytes.len(),
        ));
    }

    if check_duplicates
        && let Err(e) =
            check_opt_u_t_dups::<ALLOW_UNDERSCORE>(bytes, unicode_ext, transform_ext, origin)
    {
        return Err(e);
    }

    Ok((
        ParsedExtensionList {
            unicode_ext,
            transform_ext,
            block_count,
            has_other_ext,
        },
        last_block_end,
    ))
}

const fn scan_extension_list_from(
    bytes: &[u8],
    start: usize,
    origin: DiagnosticOrigin,
    allow_trailing_private: bool,
    check_duplicates: bool,
) -> Result<(ParsedExtensionList, usize), ParseError> {
    scan_extension_list_from_sep::<false>(
        bytes,
        start,
        origin,
        allow_trailing_private,
        check_duplicates,
    )
}

/// Scans a standalone `ExtensionList`.
pub(crate) const fn scan_extension_list(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedExtensionList, ParseError> {
    if let Err(e) = check_basic_shape(bytes, origin) {
        return Err(e);
    }
    match scan_extension_list_from(bytes, 0, origin, false, check_duplicates) {
        Ok((parsed, _)) => Ok(parsed),
        Err(e) => Err(e),
    }
}

/// Strictly checks whether a standard extension list slice satisfies `IsCanonicalExtensionList`.
pub(crate) const fn is_canonical_extension_list_bytes(bytes: &[u8]) -> bool {
    if check_basic_shape(bytes, DiagnosticOrigin::ExtensionList).is_err() {
        return false;
    }
    let mut pos = 0;
    let mut prev_singleton: u8 = 0;
    let mut block_count: usize = 0;

    while pos < bytes.len() {
        let (s_end, has_after_s) = next_segment(bytes, pos);
        let s_seg = slice_bytes(bytes, pos, s_end);
        if !is_canonical_extension_singleton_bytes(s_seg) || !has_after_s {
            return false;
        }
        let s = s_seg[0];
        if block_count > 0 && s <= prev_singleton {
            return false;
        }
        prev_singleton = s;

        let mut scan = s_end.saturating_add(1);
        let mut block_end = s_end;
        let mut subtag_count: usize = 0;
        while scan < bytes.len() {
            let (seg_end, has_next) = next_segment(bytes, scan);
            let seg = slice_bytes(bytes, scan, seg_end);
            if seg.len() == 1 {
                break;
            }
            if !is_canonical_extension_subtag_bytes(seg) {
                return false;
            }
            subtag_count = subtag_count.saturating_add(1);
            block_end = seg_end;
            if !has_next {
                scan = bytes.len();
                break;
            }
            scan = seg_end.saturating_add(1);
        }
        if subtag_count == 0 {
            return false;
        }

        let block = slice_bytes(bytes, pos, block_end);
        if s == b'u' && !is_canonical_unicode_extension_bytes(block) {
            return false;
        }
        if s == b't' && !is_canonical_transform_extension_bytes(block) {
            return false;
        }

        block_count = block_count.saturating_add(1);
        pos = scan;
    }

    block_count > 0
}

/// Scans a non-empty `TagTail` (`variants? + extension_list? + private_extension?`).
pub(crate) const fn scan_tag_tail(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedTagTail, ParseError> {
    if let Err(e) = check_basic_shape(bytes, origin) {
        return Err(e);
    }

    let mut pos = 0;
    let mut var_start: Option<usize> = None;
    let mut var_end: usize = 0;
    let mut var_count: usize = 0;

    // 1. Optional variant sequence
    while pos < bytes.len() {
        let (seg_end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, seg_end);
        if seg.len() == 1 {
            break;
        }
        if !is_raw_variant_bytes(seg) {
            return Err(ParseError::with_span(
                ParseErrorKind::InvalidSubtag,
                origin,
                pos,
                seg_end,
            ));
        }
        if var_start.is_none() {
            var_start = Some(pos);
        }
        var_end = seg_end;
        var_count = var_count.saturating_add(1);
        if !has_next {
            pos = bytes.len();
            break;
        }
        pos = seg_end.saturating_add(1);
    }

    let mut extensions: Option<ByteSpan> = None;
    let mut unicode_ext: Option<ByteSpan> = None;
    let mut transform_ext: Option<ByteSpan> = None;
    let mut private_ext: Option<ByteSpan> = None;

    // 2. Optional standard extension list (if not starting with `x`/`X`)
    if pos < bytes.len() && !bytes[pos].eq_ignore_ascii_case(&b'x') {
        match scan_extension_list_from(bytes, pos, origin, true, false) {
            Ok((parsed_ext, ext_end)) => {
                extensions = Some(ByteSpan::new(pos, ext_end));
                unicode_ext = parsed_ext.unicode_ext;
                transform_ext = parsed_ext.transform_ext;
                pos = if ext_end < bytes.len() {
                    ext_end.saturating_add(1)
                } else {
                    bytes.len()
                };
            }
            Err(e) => return Err(e),
        }
    }

    // 3. Optional private-use extension
    if pos < bytes.len() {
        let priv_bytes = slice_bytes(bytes, pos, bytes.len());
        if let Err(e) = scan_private_extension(priv_bytes, DiagnosticOrigin::PrivateExtension) {
            return Err(e.rebase(origin, pos));
        }
        private_ext = Some(ByteSpan::new(pos, bytes.len()));
    }

    let variants = match var_start {
        Some(vs) => Some(ByteSpan::new(vs, var_end)),
        None => None,
    };

    if check_duplicates {
        if let Some(vars) = variants
            && var_count > 1
            && let Err(e) = check_span_dups_sep::<false>(
                bytes,
                vars,
                false,
                ParseErrorKind::DuplicateVariant,
                origin,
            )
        {
            return Err(e);
        }
        if let Err(e) = check_opt_u_t_dups::<false>(bytes, unicode_ext, transform_ext, origin) {
            return Err(e);
        }
    }

    Ok(ParsedTagTail {
        variants,
        variant_count: var_count,
        extensions,
        unicode_ext,
        transform_ext,
        private_ext,
    })
}

pub(crate) const fn is_canonical_tag_tail_bytes(bytes: &[u8]) -> bool {
    let Ok(parsed) = scan_tag_tail(bytes, DiagnosticOrigin::TagTail, false) else {
        return false;
    };
    if let Some(vars) = parsed.variants
        && !is_canonical_variant_list_slice(vars.slice_bytes(bytes))
    {
        return false;
    }
    if let Some(exts) = parsed.extensions
        && !is_canonical_extension_list_bytes(exts.slice_bytes(bytes))
    {
        return false;
    }
    if let Some(priv_ext) = parsed.private_ext
        && !is_canonical_private_extension_bytes(priv_ext.slice_bytes(bytes))
    {
        return false;
    }
    true
}

/// Scans and validates a complete modern UTS #35 `LanguageTag` (`unicode_bcp47_locale_id`).
pub(crate) const fn scan_language_tag(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedLanguageTag, ParseError> {
    if let Err(e) = check_basic_shape(bytes, origin) {
        return Err(e);
    }

    let (language_id, mut pos) = match scan_language_id_prefix(bytes, 0, origin, true, false, false)
    {
        Ok(v) => v,
        Err(e) => return Err(e),
    };

    let mut extensions: Option<ByteSpan> = None;
    let mut unicode_ext: Option<ByteSpan> = None;
    let mut transform_ext: Option<ByteSpan> = None;
    let mut private_ext: Option<ByteSpan> = None;

    if pos < bytes.len() && !bytes[pos].eq_ignore_ascii_case(&b'x') {
        match scan_extension_list_from(bytes, pos, origin, true, false) {
            Ok((parsed_ext, ext_end)) => {
                extensions = Some(ByteSpan::new(pos, ext_end));
                unicode_ext = parsed_ext.unicode_ext;
                transform_ext = parsed_ext.transform_ext;
                pos = if ext_end < bytes.len() {
                    ext_end.saturating_add(1)
                } else {
                    bytes.len()
                };
            }
            Err(e) => return Err(e),
        }
    }

    if pos < bytes.len() {
        let priv_bytes = slice_bytes(bytes, pos, bytes.len());
        if let Err(e) = scan_private_extension(priv_bytes, DiagnosticOrigin::PrivateExtension) {
            return Err(e.rebase(origin, pos));
        }
        private_ext = Some(ByteSpan::new(pos, bytes.len()));
    }

    if check_duplicates {
        if let Some(vars) = language_id.variants
            && language_id.variant_count > 1
            && let Err(e) = check_span_dups_sep::<false>(
                bytes,
                vars,
                false,
                ParseErrorKind::DuplicateVariant,
                origin,
            )
        {
            return Err(e);
        }
        if let Err(e) = check_opt_u_t_dups::<false>(bytes, unicode_ext, transform_ext, origin) {
            return Err(e);
        }
    }

    let tail_start = match language_id.variants {
        Some(v) => Some(v.start),
        None => match extensions {
            Some(e) => Some(e.start),
            None => match private_ext {
                Some(p) => Some(p.start),
                None => None,
            },
        },
    };
    let tail = match tail_start {
        Some(ts) => Some(ByteSpan::new(ts, bytes.len())),
        None => None,
    };

    Ok(ParsedLanguageTag {
        language_id,
        tail,
        extensions,
        unicode_ext,
        transform_ext,
        private_ext,
    })
}

/// Strictly checks whether a complete modern UTS #35 `LanguageTag` is in its unique canonical form.
pub(crate) const fn is_canonical_language_tag_bytes(bytes: &[u8]) -> bool {
    let Ok(parsed) = scan_language_tag(bytes, DiagnosticOrigin::Input, false) else {
        return false;
    };
    if !check_parsed_language_id_canonical(bytes, parsed.language_id, false) {
        return false;
    }
    if let Some(exts) = parsed.extensions
        && !is_canonical_extension_list_bytes(exts.slice_bytes(bytes))
    {
        return false;
    }
    if let Some(priv_ext) = parsed.private_ext
        && !is_canonical_private_extension_bytes(priv_ext.slice_bytes(bytes))
    {
        return false;
    }
    true
}

/// Scans a legacy CLDR leading 4-letter script subtag with optional region/variants (syntax only; duplicate checks run later in the caller).
const fn scan_cldr_script_led_prefix(
    bytes: &[u8],
    head_end: usize,
    has_more: bool,
    origin: DiagnosticOrigin,
) -> Result<(ParsedCldrLead, usize), ParseError> {
    let script = ByteSpan::new(0, head_end);
    let mut region: Option<ByteSpan> = None;
    let mut var_start: Option<usize> = None;
    let mut var_end: usize = head_end;
    let mut var_count: usize = 0;
    let mut phase: u8 = 1; // 1 = accepts region/variant, 2 = accepts variant only
    let mut scan = if has_more {
        head_end.saturating_add(1)
    } else {
        bytes.len()
    };
    let mut stop_pos = bytes.len();

    while scan < bytes.len() {
        let (seg_end, has_next) = next_segment_sep::<true>(bytes, scan);
        let seg = slice_bytes(bytes, scan, seg_end);
        if seg.len() == 1 {
            stop_pos = scan;
            break;
        }
        if phase <= 1 && is_raw_region_bytes(seg) {
            region = Some(ByteSpan::new(scan, seg_end));
            phase = 2;
        } else if is_raw_variant_bytes(seg) {
            if var_start.is_none() {
                var_start = Some(scan);
            }
            var_end = seg_end;
            var_count = var_count.saturating_add(1);
            phase = 2;
        } else {
            return Err(ParseError::with_span(
                ParseErrorKind::InvalidSubtag,
                origin,
                scan,
                seg_end,
            ));
        }
        if !has_next {
            break;
        }
        scan = seg_end.saturating_add(1);
    }

    Ok((
        ParsedCldrLead::Script {
            script,
            region,
            variants: match var_start {
                Some(vs) => Some(ByteSpan::new(vs, var_end)),
                None => None,
            },
            variant_count: var_count,
        },
        stop_pos,
    ))
}

/// Scans and validates a legacy CLDR language tag (accepting `'-'` and `'_'` separators, leading `root`, and leading 4-letter script subtags).
pub(crate) const fn scan_cldr_language_tag(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    check_duplicates: bool,
) -> Result<ParsedCldrLanguageTag, ParseError> {
    if let Err(e) = check_basic_shape_sep::<true>(bytes, origin) {
        return Err(e);
    }

    let (head_end, has_more) = next_segment_sep::<true>(bytes, 0);
    let head = slice_bytes(bytes, 0, head_end);

    let (lead, mut pos) = if is_root_ignore_case(head) {
        let next_pos = if has_more {
            let p = head_end.saturating_add(1);
            let (next_end, _) = next_segment_sep::<true>(bytes, p);
            if next_end.saturating_sub(p) != 1 {
                return Err(ParseError::with_span(
                    ParseErrorKind::InvalidSubtag,
                    origin,
                    p,
                    next_end,
                ));
            }
            p
        } else {
            bytes.len()
        };
        (ParsedCldrLead::Root, next_pos)
    } else if is_raw_script_bytes(head) {
        match scan_cldr_script_led_prefix(bytes, head_end, has_more, origin) {
            Ok(v) => v,
            Err(e) => return Err(e),
        }
    } else {
        match scan_language_id_prefix_sep::<true>(bytes, 0, origin, true, false, false) {
            Ok((lang_id, next_pos)) => (ParsedCldrLead::Language(lang_id), next_pos),
            Err(e) => return Err(e),
        }
    };

    let mut extensions: Option<ByteSpan> = None;
    let mut unicode_ext: Option<ByteSpan> = None;
    let mut transform_ext: Option<ByteSpan> = None;
    let mut private_ext: Option<ByteSpan> = None;

    if pos < bytes.len() && !bytes[pos].eq_ignore_ascii_case(&b'x') {
        match scan_extension_list_from_sep::<true>(bytes, pos, origin, true, false) {
            Ok((parsed_ext, ext_end)) => {
                extensions = Some(ByteSpan::new(pos, ext_end));
                unicode_ext = parsed_ext.unicode_ext;
                transform_ext = parsed_ext.transform_ext;
                pos = if ext_end < bytes.len() {
                    ext_end.saturating_add(1)
                } else {
                    bytes.len()
                };
            }
            Err(e) => return Err(e),
        }
    }

    if pos < bytes.len() {
        let priv_bytes = slice_bytes(bytes, pos, bytes.len());
        if let Err(e) =
            scan_private_extension_sep::<true>(priv_bytes, DiagnosticOrigin::PrivateExtension)
        {
            return Err(e.rebase(origin, pos));
        }
        private_ext = Some(ByteSpan::new(pos, bytes.len()));
    }

    if check_duplicates {
        let lead_vars = match lead {
            ParsedCldrLead::Language(lid) if lid.variant_count > 1 => lid.variants,
            ParsedCldrLead::Script {
                variants,
                variant_count,
                ..
            } if variant_count > 1 => variants,
            _ => None,
        };
        if let Some(vars) = lead_vars
            && let Err(e) = check_span_dups_sep::<true>(
                bytes,
                vars,
                false,
                ParseErrorKind::DuplicateVariant,
                origin,
            )
        {
            return Err(e);
        }
        if let Err(e) = check_opt_u_t_dups::<true>(bytes, unicode_ext, transform_ext, origin) {
            return Err(e);
        }
    }

    Ok(ParsedCldrLanguageTag {
        lead,
        extensions,
        unicode_ext,
        transform_ext,
        private_ext,
    })
}
