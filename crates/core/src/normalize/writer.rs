//! Canonicalized byte-length calculation, workspace-free `const` selection-sort writers, and `O(n + k log k)` workspace-sorted writers.

use core::cmp::Ordering;

use crate::carrier::FixedAsciiStr;
use crate::parse::scanner::{
    ByteSpan, ParsedCldrLanguageTag, ParsedCldrLead, ParsedExtensionList, ParsedLanguageId,
    ParsedLanguageTag, ParsedTagTail, ParsedTransformExt, ParsedUnicodeExt,
    cmp_bytes_ignore_ascii_case, is_true_ignore_case, next_segment_sep,
    scan_transform_extension_sep, scan_unicode_extension_sep, singleton_index, slice_bytes,
};
use crate::parse::workspace::{NormalizationSlot, find_earliest_duplicate, sort_slots};
use crate::parse::{DiagnosticOrigin, ParseError, ParseErrorKind, WorkspaceError};

// ============================================================================
// 1. Exact canonicalized byte-length calculation (`const`)
// ============================================================================

/// Computes the number of bytes saved in a single `-u-` extension block after eliding standalone `"true"` keyword values (5 bytes per elided `"-true"`).
///
/// Notes:
/// - `"true"` in the `-u-` attribute section (e.g., `u-true`) is never elided.
/// - `"true"` inside multi-subtag values (e.g., `u-kn-true-foo`, `u-kn-true-true`) is never elided.
/// - Only elided when a keyword's **entire value** is the single subtag `"true"` (ASCII case-insensitive).
pub(crate) const fn count_omitted_u_true_bytes<const ALLOW_UNDERSCORE: bool>(
    u_bytes: &[u8],
) -> usize {
    let mut pos = 2;
    let mut in_keywords = false;
    let mut val_count: usize = 0;
    let mut first_is_true = false;
    let mut omitted: usize = 0;

    while pos < u_bytes.len() {
        let (end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(u_bytes, pos);
        let seg = slice_bytes(u_bytes, pos, end);
        if !in_keywords {
            if seg.len() == 2 {
                in_keywords = true;
                val_count = 0;
                first_is_true = false;
            }
        } else if seg.len() == 2 {
            if val_count == 1 && first_is_true {
                omitted = omitted.saturating_add(5);
            }
            val_count = 0;
            first_is_true = false;
        } else {
            if val_count == 0 {
                first_is_true = is_true_ignore_case(seg);
            }
            val_count = val_count.saturating_add(1);
        }
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }

    if in_keywords && val_count == 1 && first_is_true {
        omitted = omitted.saturating_add(5);
    }
    omitted
}

/// Computes the exact canonicalized byte length given an optional scanned `-u-` extension block span.
#[must_use]
#[inline]
pub(crate) const fn canonical_len_with_opt_u<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    unicode_ext: Option<ByteSpan>,
) -> usize {
    match unicode_ext {
        Some(sp) => bytes
            .len()
            .saturating_sub(count_omitted_u_true_bytes::<ALLOW_UNDERSCORE>(
                sp.slice_bytes(bytes),
            )),
        None => bytes.len(),
    }
}

/// Computes the exact canonicalized byte length of a CLDR legacy tag (accounting for `root` -> `und` saving 1 byte, leading script adding 4 bytes for `und-`, and `-u-*-true` elision).
#[must_use]
pub(crate) const fn canonical_len_cldr(bytes: &[u8], parsed: ParsedCldrLanguageTag) -> usize {
    let base_len = match parsed.lead {
        ParsedCldrLead::Language(_) => bytes.len(),
        // `root` (4B) -> `und` (3B)
        ParsedCldrLead::Root => bytes.len().saturating_sub(1),
        // `<Script>...` -> `und-<Script>...` (+4B)
        ParsedCldrLead::Script { .. } => bytes.len().saturating_add(4),
    };
    match parsed.unicode_ext {
        Some(sp) => {
            base_len.saturating_sub(count_omitted_u_true_bytes::<true>(sp.slice_bytes(bytes)))
        }
        None => base_len,
    }
}

// ============================================================================
// 2. Fixed-capacity stack writer `FixedBuf<N>` and unified `ByteSink`
// ============================================================================

#[inline]
const fn norm_lower_byte<const ALLOW_UNDERSCORE: bool>(b: u8) -> u8 {
    if ALLOW_UNDERSCORE && b == b'_' {
        b'-'
    } else {
        b.to_ascii_lowercase()
    }
}

/// Compile-time `const`-compatible fixed-capacity stack writer for non-NUL ASCII buffers.
pub(crate) struct FixedBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedBuf<N> {
    #[must_use]
    #[inline]
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    #[inline]
    pub(crate) const fn push_byte(&mut self, b: u8) {
        assert!(
            self.len < N && b != 0 && b.is_ascii(),
            "FixedBuf invariant violated: overflow or invalid ASCII byte"
        );
        self.buf[self.len] = b;
        self.len = self.len.saturating_add(1);
    }

    #[inline]
    pub(crate) const fn push_bytes_exact(&mut self, src: &[u8]) {
        let mut i = 0;
        while i < src.len() {
            self.push_byte(src[i]);
            i = i.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) const fn push_lower<const ALLOW_UNDERSCORE: bool>(&mut self, src: &[u8]) {
        let mut i = 0;
        while i < src.len() {
            self.push_byte(norm_lower_byte::<ALLOW_UNDERSCORE>(src[i]));
            i = i.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) const fn push_upper(&mut self, src: &[u8]) {
        let mut i = 0;
        while i < src.len() {
            self.push_byte(src[i].to_ascii_uppercase());
            i = i.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) const fn push_title4(&mut self, src: &[u8]) {
        assert!(src.len() == 4, "push_title4 requires exactly 4 bytes");
        self.push_byte(src[0].to_ascii_uppercase());
        self.push_byte(src[1].to_ascii_lowercase());
        self.push_byte(src[2].to_ascii_lowercase());
        self.push_byte(src[3].to_ascii_lowercase());
    }

    #[must_use]
    #[inline]
    pub(crate) const fn finish(self) -> FixedAsciiStr<N> {
        // SAFETY: `push_byte` asserts every written byte is non-NUL 7-bit ASCII, and all unwritten trailing slots remain `0`.
        unsafe { FixedAsciiStr::from_validated_array(self.buf) }
    }
}

/// Internal unified byte sink serving both fixed stack `FixedBuf<N>` and heap `Vec<u8>`.
pub(crate) trait ByteSink {
    fn push_byte(&mut self, b: u8);
    #[cfg(feature = "alloc")]
    fn push_bytes_exact(&mut self, src: &[u8]);

    #[inline]
    fn push_lower(&mut self, src: &[u8]) {
        for &b in src {
            self.push_byte(b.to_ascii_lowercase());
        }
    }

    #[inline]
    fn push_upper(&mut self, src: &[u8]) {
        for &b in src {
            self.push_byte(b.to_ascii_uppercase());
        }
    }

    #[inline]
    fn push_title4(&mut self, src: &[u8]) {
        debug_assert_eq!(src.len(), 4, "push_title4 requires exactly 4 bytes");
        if src.len() == 4 {
            self.push_byte(src[0].to_ascii_uppercase());
            self.push_byte(src[1].to_ascii_lowercase());
            self.push_byte(src[2].to_ascii_lowercase());
            self.push_byte(src[3].to_ascii_lowercase());
        }
    }
}

impl<const N: usize> ByteSink for FixedBuf<N> {
    #[inline]
    fn push_byte(&mut self, b: u8) {
        FixedBuf::push_byte(self, b);
    }

    #[cfg(feature = "alloc")]
    #[inline]
    fn push_bytes_exact(&mut self, src: &[u8]) {
        FixedBuf::push_bytes_exact(self, src);
    }
}

#[cfg(feature = "alloc")]
impl ByteSink for alloc::vec::Vec<u8> {
    #[inline]
    fn push_byte(&mut self, b: u8) {
        self.push(b);
    }

    #[inline]
    fn push_bytes_exact(&mut self, src: &[u8]) {
        self.extend_from_slice(src);
    }
}

// ============================================================================
// 3. Workspace-free `const` selection-sort canonicalizing writers (no fixed item limit, zero truncation)
// ============================================================================

/// Emits distinct single-subtag segments in `span` in ascending ASCII case-insensitive order (lowercased).
const fn write_sorted_segments_const<const N: usize, const ALLOW_UNDERSCORE: bool>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    span: ByteSpan,
    count: usize,
) {
    if count <= 1 {
        out.push_lower::<false>(span.slice_bytes(bytes));
        return;
    }

    let mut prev_best: Option<ByteSpan> = None;
    let mut emitted: usize = 0;
    while emitted < count {
        let mut cur_best: Option<ByteSpan> = None;
        let mut pos = span.start;
        while pos < span.end {
            let (end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
            let seg = slice_bytes(bytes, pos, end);
            let after_prev = match prev_best {
                Some(pb) => matches!(
                    cmp_bytes_ignore_ascii_case(seg, pb.slice_bytes(bytes)),
                    Ordering::Greater
                ),
                None => true,
            };
            if after_prev {
                let is_smaller = match cur_best {
                    Some(cb) => matches!(
                        cmp_bytes_ignore_ascii_case(seg, cb.slice_bytes(bytes)),
                        Ordering::Less
                    ),
                    None => true,
                };
                if is_smaller {
                    cur_best = Some(ByteSpan::new(pos, end));
                }
            }
            if !has_next || end >= span.end {
                break;
            }
            pos = end.saturating_add(1);
        }

        if let Some(best) = cur_best {
            if emitted > 0 {
                out.push_byte(b'-');
            }
            out.push_lower::<false>(best.slice_bytes(bytes));
            prev_best = Some(best);
        } else {
            break;
        }
        emitted = emitted.saturating_add(1);
    }
}

/// Parses a single `(key_end, val_end, next_key_pos)` item starting at `pos` within a `key (-val)*` sequence `span`.
#[inline]
const fn next_keyed_item<const ALLOW_UNDERSCORE: bool>(
    bytes: &[u8],
    pos: usize,
    limit: usize,
) -> (usize, usize, usize) {
    let (key_end, has_more) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
    if !has_more || key_end >= limit {
        return (key_end, key_end, limit);
    }
    let mut scan = key_end.saturating_add(1);
    let mut val_end = key_end;
    while scan < limit {
        let (seg_end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, scan);
        if seg_end.saturating_sub(scan) == 2 {
            return (key_end, val_end, scan);
        }
        val_end = seg_end;
        if !has_next || seg_end >= limit {
            break;
        }
        scan = seg_end.saturating_add(1);
    }
    (key_end, val_end, limit)
}

/// Emits `-u-` keywords (eliding standalone `"true"` values per UTS #35) or `-t-` fields (retaining `"true"`) in ascending key order.
const fn write_sorted_keyed_const<
    const N: usize,
    const ALLOW_UNDERSCORE: bool,
    const OMIT_TRUE: bool,
>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    span: ByteSpan,
    count: usize,
) {
    let mut prev_key: Option<ByteSpan> = None;
    let mut emitted: usize = 0;

    while emitted < count {
        let mut best_key: Option<ByteSpan> = None;
        let mut best_val_end: usize = 0;

        let mut pos = span.start;
        while pos < span.end {
            let (key_end, val_end, next_pos) =
                next_keyed_item::<ALLOW_UNDERSCORE>(bytes, pos, span.end);
            let key_seg = slice_bytes(bytes, pos, key_end);

            let after_prev = match prev_key {
                Some(pk) => matches!(
                    cmp_bytes_ignore_ascii_case(key_seg, pk.slice_bytes(bytes)),
                    Ordering::Greater
                ),
                None => true,
            };
            if after_prev {
                let is_smaller = match best_key {
                    Some(bk) => matches!(
                        cmp_bytes_ignore_ascii_case(key_seg, bk.slice_bytes(bytes)),
                        Ordering::Less
                    ),
                    None => true,
                };
                if is_smaller {
                    best_key = Some(ByteSpan::new(pos, key_end));
                    best_val_end = val_end;
                }
            }
            pos = next_pos;
        }

        if let Some(bk) = best_key {
            if emitted > 0 {
                out.push_byte(b'-');
            }
            out.push_lower::<false>(bk.slice_bytes(bytes));
            if best_val_end > bk.end {
                let val_start = bk.end.saturating_add(1);
                let val_bytes = slice_bytes(bytes, val_start, best_val_end);
                if !(OMIT_TRUE && is_true_ignore_case(val_bytes)) {
                    out.push_byte(b'-');
                    out.push_lower::<ALLOW_UNDERSCORE>(val_bytes);
                }
            }
            prev_key = Some(bk);
        } else {
            break;
        }
        emitted = emitted.saturating_add(1);
    }
}

/// Writes a validated `ParsedLanguageId` in canonical form into `FixedBuf<N>`.
pub(crate) const fn write_language_id_const<const N: usize, const ALLOW_UNDERSCORE: bool>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    parsed: ParsedLanguageId,
    all_lowercase: bool,
) {
    out.push_lower::<false>(parsed.language.slice_bytes(bytes));
    if let Some(s) = parsed.script {
        out.push_byte(b'-');
        if all_lowercase {
            out.push_lower::<false>(s.slice_bytes(bytes));
        } else {
            out.push_title4(s.slice_bytes(bytes));
        }
    }
    if let Some(r) = parsed.region {
        out.push_byte(b'-');
        if all_lowercase {
            out.push_lower::<false>(r.slice_bytes(bytes));
        } else {
            out.push_upper(r.slice_bytes(bytes));
        }
    }
    if let Some(vars) = parsed.variants {
        out.push_byte(b'-');
        write_sorted_segments_const::<N, ALLOW_UNDERSCORE>(out, bytes, vars, parsed.variant_count);
    }
}

/// Writes a validated `-u-` extension block in canonical form into `FixedBuf<N>`.
pub(crate) const fn write_unicode_ext_const<const N: usize, const ALLOW_UNDERSCORE: bool>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    parsed: ParsedUnicodeExt,
) {
    out.push_byte(b'u');
    if let Some(attrs) = parsed.attributes {
        out.push_byte(b'-');
        write_sorted_segments_const::<N, ALLOW_UNDERSCORE>(
            out,
            bytes,
            attrs,
            parsed.attribute_count,
        );
    }
    if let Some(kws) = parsed.keywords {
        out.push_byte(b'-');
        write_sorted_keyed_const::<N, ALLOW_UNDERSCORE, true>(
            out,
            bytes,
            kws,
            parsed.keyword_count,
        );
    }
}

/// Writes a validated `-t-` extension block in canonical form into `FixedBuf<N>`.
pub(crate) const fn write_transform_ext_const<const N: usize, const ALLOW_UNDERSCORE: bool>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    parsed: ParsedTransformExt,
) {
    out.push_byte(b't');
    if let Some(tlang) = parsed.tlang {
        out.push_byte(b'-');
        write_language_id_const::<N, ALLOW_UNDERSCORE>(out, bytes, tlang, true);
    }
    if let Some(fields) = parsed.tfields {
        out.push_byte(b'-');
        write_sorted_keyed_const::<N, ALLOW_UNDERSCORE, false>(
            out,
            bytes,
            fields,
            parsed.tfield_count,
        );
    }
}

/// Performs an `O(1)` 36-bucket counting sort over a validated `exts_span` and emits all standard extension blocks in strictly ascending singleton order.
pub(crate) const fn write_extension_list_const<const N: usize, const ALLOW_UNDERSCORE: bool>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    exts_span: ByteSpan,
) {
    let mut buckets: [Option<ByteSpan>; 36] = [None; 36];
    let mut pos = exts_span.start;

    while pos < exts_span.end {
        let (s_end, _) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, pos);
        let singleton = bytes[pos];
        let mut scan = s_end.saturating_add(1);
        let mut block_end = s_end;
        while scan < exts_span.end {
            let (seg_end, has_next) = next_segment_sep::<ALLOW_UNDERSCORE>(bytes, scan);
            if seg_end.saturating_sub(scan) == 1 {
                break;
            }
            block_end = seg_end;
            if !has_next || seg_end >= exts_span.end {
                scan = exts_span.end;
                break;
            }
            scan = seg_end.saturating_add(1);
        }
        buckets[singleton_index(singleton)] = Some(ByteSpan::new(pos, block_end));
        pos = scan;
    }

    let mut emitted = false;
    let mut idx = 0;
    while idx < 36 {
        if let Some(block_span) = buckets[idx] {
            if emitted {
                out.push_byte(b'-');
            }
            let block_bytes = block_span.slice_bytes(bytes);
            let s = block_bytes[0].to_ascii_lowercase();
            if s == b'u' {
                if let Ok(parsed_u) = scan_unicode_extension_sep::<ALLOW_UNDERSCORE>(
                    block_bytes,
                    DiagnosticOrigin::UnicodeExtension,
                    false,
                ) {
                    write_unicode_ext_const::<N, ALLOW_UNDERSCORE>(out, block_bytes, parsed_u);
                }
            } else if s == b't' {
                if let Ok(parsed_t) = scan_transform_extension_sep::<ALLOW_UNDERSCORE>(
                    block_bytes,
                    DiagnosticOrigin::TransformExtension,
                    false,
                ) {
                    write_transform_ext_const::<N, ALLOW_UNDERSCORE>(out, block_bytes, parsed_t);
                }
            } else {
                out.push_lower::<ALLOW_UNDERSCORE>(block_bytes);
            }
            emitted = true;
        }
        idx = idx.saturating_add(1);
    }
}

/// Writes a validated `ParsedTagTail` in canonical form into `FixedBuf<N>`.
pub(crate) const fn write_tag_tail_const<const N: usize>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    parsed: ParsedTagTail,
) {
    let mut need_sep = false;
    if let Some(vars) = parsed.variants {
        write_sorted_segments_const::<N, false>(out, bytes, vars, parsed.variant_count);
        need_sep = true;
    }
    if let Some(exts) = parsed.extensions {
        if need_sep {
            out.push_byte(b'-');
        }
        write_extension_list_const::<N, false>(out, bytes, exts);
        need_sep = true;
    }
    if let Some(priv_ext) = parsed.private_ext {
        if need_sep {
            out.push_byte(b'-');
        }
        out.push_lower::<false>(priv_ext.slice_bytes(bytes));
    }
}

/// Writes a validated `ParsedLanguageTag` in canonical form into `FixedBuf<N>`.
pub(crate) const fn write_language_tag_const<const N: usize>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    parsed: ParsedLanguageTag,
) {
    write_language_id_const::<N, false>(out, bytes, parsed.language_id, false);
    if let Some(exts) = parsed.extensions {
        out.push_byte(b'-');
        write_extension_list_const::<N, false>(out, bytes, exts);
    }
    if let Some(priv_ext) = parsed.private_ext {
        out.push_byte(b'-');
        out.push_lower::<false>(priv_ext.slice_bytes(bytes));
    }
}

/// Writes a validated CLDR legacy tag in canonical form into `FixedBuf<N>`.
pub(crate) const fn write_cldr_language_tag_const<const N: usize>(
    out: &mut FixedBuf<N>,
    bytes: &[u8],
    parsed: ParsedCldrLanguageTag,
) {
    match parsed.lead {
        ParsedCldrLead::Language(lang_id) => {
            write_language_id_const::<N, true>(out, bytes, lang_id, false);
        }
        ParsedCldrLead::Root => {
            out.push_bytes_exact(b"und");
        }
        ParsedCldrLead::Script {
            script,
            region,
            variants,
            variant_count,
        } => {
            out.push_bytes_exact(b"und-");
            out.push_title4(script.slice_bytes(bytes));
            if let Some(r) = region {
                out.push_byte(b'-');
                out.push_upper(r.slice_bytes(bytes));
            }
            if let Some(vars) = variants {
                out.push_byte(b'-');
                write_sorted_segments_const::<N, true>(out, bytes, vars, variant_count);
            }
        }
    }
    if let Some(exts) = parsed.extensions {
        out.push_byte(b'-');
        write_extension_list_const::<N, true>(out, bytes, exts);
    }
    if let Some(priv_ext) = parsed.private_ext {
        out.push_byte(b'-');
        out.push_lower::<true>(priv_ext.slice_bytes(bytes));
    }
}

// ============================================================================
// 4. `O(n + k log k)` workspace duplicate-check and canonicalizing writers (shared by stack workspace and `alloc`)
// ============================================================================

#[inline]
const fn need_slots(count: usize) -> usize {
    if count > 1 { count } else { 0 }
}

#[inline]
const fn max_usize(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

pub(crate) const fn required_slots_unicode_ext(parsed: ParsedUnicodeExt) -> usize {
    max_usize(
        need_slots(parsed.attribute_count),
        need_slots(parsed.keyword_count),
    )
}

pub(crate) const fn required_slots_transform_ext(parsed: ParsedTransformExt) -> usize {
    let tlang_vars = match parsed.tlang {
        Some(tl) => need_slots(tl.variant_count),
        None => 0,
    };
    max_usize(tlang_vars, need_slots(parsed.tfield_count))
}

pub(crate) const fn required_slots_for_opt_u_t(
    bytes: &[u8],
    unicode_ext: Option<ByteSpan>,
    transform_ext: Option<ByteSpan>,
) -> usize {
    let mut req = 0;
    if let Some(u_sp) = unicode_ext
        && let Ok(pu) = scan_unicode_extension_sep::<false>(
            u_sp.slice_bytes(bytes),
            DiagnosticOrigin::UnicodeExtension,
            false,
        )
    {
        req = max_usize(req, required_slots_unicode_ext(pu));
    }
    if let Some(t_sp) = transform_ext
        && let Ok(pt) = scan_transform_extension_sep::<false>(
            t_sp.slice_bytes(bytes),
            DiagnosticOrigin::TransformExtension,
            false,
        )
    {
        req = max_usize(req, required_slots_transform_ext(pt));
    }
    req
}

pub(crate) const fn required_slots_extension_list(
    bytes: &[u8],
    parsed: ParsedExtensionList,
) -> usize {
    required_slots_for_opt_u_t(bytes, parsed.unicode_ext, parsed.transform_ext)
}

pub(crate) const fn required_slots_tag_tail(bytes: &[u8], parsed: ParsedTagTail) -> usize {
    max_usize(
        need_slots(parsed.variant_count),
        required_slots_for_opt_u_t(bytes, parsed.unicode_ext, parsed.transform_ext),
    )
}

pub(crate) const fn required_slots_language_tag(bytes: &[u8], parsed: ParsedLanguageTag) -> usize {
    max_usize(
        need_slots(parsed.language_id.variant_count),
        required_slots_for_opt_u_t(bytes, parsed.unicode_ext, parsed.transform_ext),
    )
}

/// Verifies that the workspace slice meets the exact minimum slot requirement.
#[inline]
pub(crate) const fn ensure_workspace(
    required: usize,
    available: usize,
) -> Result<(), WorkspaceError> {
    if available < required {
        Err(WorkspaceError::new(required, available))
    } else {
        Ok(())
    }
}

fn fill_segment_slots(bytes: &[u8], span: ByteSpan, slots: &mut [NormalizationSlot]) {
    let mut pos = span.start;
    let mut idx = 0;
    while pos < span.end && idx < slots.len() {
        let (end, has_next) = next_segment_sep::<false>(bytes, pos);
        slots[idx] = NormalizationSlot::new(pos, end, end);
        idx = idx.saturating_add(1);
        if !has_next || end >= span.end {
            break;
        }
        pos = end.saturating_add(1);
    }
}

fn fill_keyed_slots(bytes: &[u8], span: ByteSpan, slots: &mut [NormalizationSlot]) {
    let mut pos = span.start;
    let mut idx = 0;
    while pos < span.end && idx < slots.len() {
        let (key_end, val_end, next_pos) = next_keyed_item::<false>(bytes, pos, span.end);
        slots[idx] = NormalizationSlot::new(pos, key_end, val_end);
        idx = idx.saturating_add(1);
        pos = next_pos;
    }
}

pub(crate) fn check_segment_duplicates_ws(
    bytes: &[u8],
    span: ByteSpan,
    count: usize,
    workspace: &mut [NormalizationSlot],
    kind: ParseErrorKind,
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    if count <= 1 {
        return Ok(());
    }
    let slots = &mut workspace[..count];
    fill_segment_slots(bytes, span, slots);
    sort_slots(bytes, slots);
    if let Some(dup) = find_earliest_duplicate(bytes, slots) {
        return Err(ParseError::with_span(
            kind,
            origin,
            dup.key_start,
            dup.key_end,
        ));
    }
    Ok(())
}

fn check_keyed_duplicates_ws(
    bytes: &[u8],
    span: ByteSpan,
    count: usize,
    workspace: &mut [NormalizationSlot],
    kind: ParseErrorKind,
    origin: DiagnosticOrigin,
) -> Result<(), ParseError> {
    if count <= 1 {
        return Ok(());
    }
    let slots = &mut workspace[..count];
    fill_keyed_slots(bytes, span, slots);
    sort_slots(bytes, slots);
    if let Some(dup) = find_earliest_duplicate(bytes, slots) {
        return Err(ParseError::with_span(
            kind,
            origin,
            dup.key_start,
            dup.key_end,
        ));
    }
    Ok(())
}

pub(crate) fn validate_unicode_ext_dups_ws(
    bytes: &[u8],
    parsed: ParsedUnicodeExt,
    origin: DiagnosticOrigin,
    workspace: &mut [NormalizationSlot],
) -> Result<(), ParseError> {
    if let Some(attrs) = parsed.attributes {
        check_segment_duplicates_ws(
            bytes,
            attrs,
            parsed.attribute_count,
            workspace,
            ParseErrorKind::DuplicateUnicodeAttribute,
            origin,
        )?;
    }
    if let Some(kws) = parsed.keywords {
        check_keyed_duplicates_ws(
            bytes,
            kws,
            parsed.keyword_count,
            workspace,
            ParseErrorKind::DuplicateUnicodeKey,
            origin,
        )?;
    }
    Ok(())
}

pub(crate) fn validate_transform_ext_dups_ws(
    bytes: &[u8],
    parsed: ParsedTransformExt,
    origin: DiagnosticOrigin,
    workspace: &mut [NormalizationSlot],
) -> Result<(), ParseError> {
    if let Some(tlang) = parsed.tlang
        && let Some(vars) = tlang.variants
    {
        check_segment_duplicates_ws(
            bytes,
            vars,
            tlang.variant_count,
            workspace,
            ParseErrorKind::DuplicateVariant,
            origin,
        )?;
    }
    if let Some(fields) = parsed.tfields {
        check_keyed_duplicates_ws(
            bytes,
            fields,
            parsed.tfield_count,
            workspace,
            ParseErrorKind::DuplicateTransformKey,
            origin,
        )?;
    }
    Ok(())
}

/// Checks duplicates inside `-u-` and `-t-` blocks in source appearance order (earliest block reported first) to stay isomorphic with the workspace-free path.
pub(crate) fn validate_opt_u_t_dups_ws(
    bytes: &[u8],
    unicode_ext: Option<ByteSpan>,
    transform_ext: Option<ByteSpan>,
    origin: DiagnosticOrigin,
    workspace: &mut [NormalizationSlot],
) -> Result<(), ParseError> {
    let check_u = |ws: &mut [NormalizationSlot]| -> Result<(), ParseError> {
        if let Some(u_sp) = unicode_ext {
            let u_bytes = u_sp.slice_bytes(bytes);
            if let Ok(pu) = scan_unicode_extension_sep::<false>(
                u_bytes,
                DiagnosticOrigin::UnicodeExtension,
                false,
            ) && let Err(e) =
                validate_unicode_ext_dups_ws(u_bytes, pu, DiagnosticOrigin::UnicodeExtension, ws)
            {
                return Err(e.rebase(origin, u_sp.start));
            }
        }
        Ok(())
    };

    let check_t = |ws: &mut [NormalizationSlot]| -> Result<(), ParseError> {
        if let Some(t_sp) = transform_ext {
            let t_bytes = t_sp.slice_bytes(bytes);
            if let Ok(pt) = scan_transform_extension_sep::<false>(
                t_bytes,
                DiagnosticOrigin::TransformExtension,
                false,
            ) && let Err(e) = validate_transform_ext_dups_ws(
                t_bytes,
                pt,
                DiagnosticOrigin::TransformExtension,
                ws,
            ) {
                return Err(e.rebase(origin, t_sp.start));
            }
        }
        Ok(())
    };

    match (unicode_ext, transform_ext) {
        (Some(u_sp), Some(t_sp)) if t_sp.start < u_sp.start => {
            check_t(workspace)?;
            check_u(workspace)?;
        }
        _ => {
            check_u(workspace)?;
            check_t(workspace)?;
        }
    }
    Ok(())
}

fn write_sorted_segments_ws(
    out: &mut impl ByteSink,
    bytes: &[u8],
    span: ByteSpan,
    count: usize,
    workspace: &mut [NormalizationSlot],
) {
    if count <= 1 {
        out.push_lower(span.slice_bytes(bytes));
        return;
    }
    let slots = &mut workspace[..count];
    fill_segment_slots(bytes, span, slots);
    sort_slots(bytes, slots);
    for (i, slot) in slots.iter().enumerate() {
        if i > 0 {
            out.push_byte(b'-');
        }
        out.push_lower(&bytes[slot.key_start..slot.key_end]);
    }
}

fn write_sorted_keyed_ws<const OMIT_TRUE: bool>(
    out: &mut impl ByteSink,
    bytes: &[u8],
    span: ByteSpan,
    count: usize,
    workspace: &mut [NormalizationSlot],
) {
    if count == 0 {
        return;
    }
    if count == 1 {
        let (key_end, val_end, _) = next_keyed_item::<false>(bytes, span.start, span.end);
        out.push_lower(&bytes[span.start..key_end]);
        if val_end > key_end {
            let val_bytes = &bytes[key_end.saturating_add(1)..val_end];
            if !(OMIT_TRUE && is_true_ignore_case(val_bytes)) {
                out.push_byte(b'-');
                out.push_lower(val_bytes);
            }
        }
        return;
    }
    let slots = &mut workspace[..count];
    fill_keyed_slots(bytes, span, slots);
    sort_slots(bytes, slots);
    for (i, slot) in slots.iter().enumerate() {
        if i > 0 {
            out.push_byte(b'-');
        }
        out.push_lower(&bytes[slot.key_start..slot.key_end]);
        if slot.val_end > slot.key_end {
            let val_bytes = &bytes[slot.key_end.saturating_add(1)..slot.val_end];
            if !(OMIT_TRUE && is_true_ignore_case(val_bytes)) {
                out.push_byte(b'-');
                out.push_lower(val_bytes);
            }
        }
    }
}

pub(crate) fn write_language_id_ws(
    out: &mut impl ByteSink,
    bytes: &[u8],
    parsed: ParsedLanguageId,
    all_lowercase: bool,
    workspace: &mut [NormalizationSlot],
) {
    out.push_lower(parsed.language.slice_bytes(bytes));
    if let Some(s) = parsed.script {
        out.push_byte(b'-');
        if all_lowercase {
            out.push_lower(s.slice_bytes(bytes));
        } else {
            out.push_title4(s.slice_bytes(bytes));
        }
    }
    if let Some(r) = parsed.region {
        out.push_byte(b'-');
        if all_lowercase {
            out.push_lower(r.slice_bytes(bytes));
        } else {
            out.push_upper(r.slice_bytes(bytes));
        }
    }
    if let Some(vars) = parsed.variants {
        out.push_byte(b'-');
        write_sorted_segments_ws(out, bytes, vars, parsed.variant_count, workspace);
    }
}

pub(crate) fn write_unicode_ext_ws(
    out: &mut impl ByteSink,
    bytes: &[u8],
    parsed: ParsedUnicodeExt,
    workspace: &mut [NormalizationSlot],
) {
    out.push_byte(b'u');
    if let Some(attrs) = parsed.attributes {
        out.push_byte(b'-');
        write_sorted_segments_ws(out, bytes, attrs, parsed.attribute_count, workspace);
    }
    if let Some(kws) = parsed.keywords {
        out.push_byte(b'-');
        write_sorted_keyed_ws::<true>(out, bytes, kws, parsed.keyword_count, workspace);
    }
}

pub(crate) fn write_transform_ext_ws(
    out: &mut impl ByteSink,
    bytes: &[u8],
    parsed: ParsedTransformExt,
    workspace: &mut [NormalizationSlot],
) {
    out.push_byte(b't');
    if let Some(tlang) = parsed.tlang {
        out.push_byte(b'-');
        write_language_id_ws(out, bytes, tlang, true, workspace);
    }
    if let Some(fields) = parsed.tfields {
        out.push_byte(b'-');
        write_sorted_keyed_ws::<false>(out, bytes, fields, parsed.tfield_count, workspace);
    }
}

pub(crate) fn write_extension_list_ws(
    out: &mut impl ByteSink,
    bytes: &[u8],
    exts_span: ByteSpan,
    workspace: &mut [NormalizationSlot],
) {
    let mut buckets: [Option<ByteSpan>; 36] = [None; 36];
    let mut pos = exts_span.start;

    while pos < exts_span.end {
        let (s_end, _) = next_segment_sep::<false>(bytes, pos);
        let singleton = bytes[pos];
        let mut scan = s_end.saturating_add(1);
        let mut block_end = s_end;
        while scan < exts_span.end {
            let (seg_end, has_next) = next_segment_sep::<false>(bytes, scan);
            if seg_end.saturating_sub(scan) == 1 {
                break;
            }
            block_end = seg_end;
            if !has_next || seg_end >= exts_span.end {
                scan = exts_span.end;
                break;
            }
            scan = seg_end.saturating_add(1);
        }
        buckets[singleton_index(singleton)] = Some(ByteSpan::new(pos, block_end));
        pos = scan;
    }

    let mut emitted = false;
    for block_span in buckets.into_iter().flatten() {
        if emitted {
            out.push_byte(b'-');
        }
        let block_bytes = block_span.slice_bytes(bytes);
        let s = block_bytes[0].to_ascii_lowercase();
        if s == b'u' {
            if let Ok(pu) = scan_unicode_extension_sep::<false>(
                block_bytes,
                DiagnosticOrigin::UnicodeExtension,
                false,
            ) {
                write_unicode_ext_ws(out, block_bytes, pu, workspace);
            }
        } else if s == b't' {
            if let Ok(pt) = scan_transform_extension_sep::<false>(
                block_bytes,
                DiagnosticOrigin::TransformExtension,
                false,
            ) {
                write_transform_ext_ws(out, block_bytes, pt, workspace);
            }
        } else {
            out.push_lower(block_bytes);
        }
        emitted = true;
    }
}

pub(crate) fn write_tag_tail_ws(
    out: &mut impl ByteSink,
    bytes: &[u8],
    parsed: ParsedTagTail,
    workspace: &mut [NormalizationSlot],
) {
    let mut need_sep = false;
    if let Some(vars) = parsed.variants {
        write_sorted_segments_ws(out, bytes, vars, parsed.variant_count, workspace);
        need_sep = true;
    }
    if let Some(exts) = parsed.extensions {
        if need_sep {
            out.push_byte(b'-');
        }
        write_extension_list_ws(out, bytes, exts, workspace);
        need_sep = true;
    }
    if let Some(priv_ext) = parsed.private_ext {
        if need_sep {
            out.push_byte(b'-');
        }
        out.push_lower(priv_ext.slice_bytes(bytes));
    }
}

pub(crate) fn write_language_tag_ws(
    out: &mut impl ByteSink,
    bytes: &[u8],
    parsed: ParsedLanguageTag,
    workspace: &mut [NormalizationSlot],
) {
    write_language_id_ws(out, bytes, parsed.language_id, false, workspace);
    if let Some(exts) = parsed.extensions {
        out.push_byte(b'-');
        write_extension_list_ws(out, bytes, exts, workspace);
    }
    if let Some(priv_ext) = parsed.private_ext {
        out.push_byte(b'-');
        out.push_lower(priv_ext.slice_bytes(bytes));
    }
}

/// Provides a temporary workspace under `alloc`: uses a stack array for `<= 16` slots, falling back to a heap `Vec` above that to prevent `O(k^2)` blowup.
#[cfg(feature = "alloc")]
pub(crate) fn with_alloc_workspace<R>(
    required: usize,
    f: impl FnOnce(&mut [NormalizationSlot]) -> R,
) -> R {
    if required <= 16 {
        let mut stack = [NormalizationSlot::EMPTY; 16];
        f(&mut stack[..required])
    } else {
        let mut heap = alloc::vec![NormalizationSlot::EMPTY; required];
        f(&mut heap)
    }
}

/// Safely converts a `Vec<u8>` written by the canonicalizing writer into a `String`.
///
/// # Safety
///
/// The caller must guarantee that every byte in `buf` is valid UTF-8 (typically 7-bit ASCII).
#[cfg(feature = "alloc")]
#[inline]
pub(crate) unsafe fn finish_ascii_string(buf: alloc::vec::Vec<u8>) -> alloc::string::String {
    // SAFETY: Caller contract guarantees `buf` is valid UTF-8.
    unsafe { alloc::string::String::from_utf8_unchecked(buf) }
}
