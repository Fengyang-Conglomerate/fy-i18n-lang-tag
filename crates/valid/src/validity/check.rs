//! Pure `const` CLDR 49.1 registry validation kernel (single source of truth backing `IsValid*` predicates, `validate_*`, `validate_*_fixed`, and `validate_*_ref`).

#![forbid(unsafe_code)]

use core::cmp::Ordering;

use fy_i18n_lang_tag_core::DiagnosticOrigin;

use crate::generated::bcp47::{
    ExtensionKeySpec, IndirectType, TRANSFORM_KEYS, UNICODE_KEYS, ValueKind,
};

use super::error::{ValidationError, ValidationErrorKind};
use super::status::{
    SubtagValidityStatus, cmp_bytes, language_status_bytes, region_status_bytes,
    script_status_bytes, subdivision_status_bytes, variant_status_bytes,
};

#[inline]
const fn slice_bytes(bytes: &[u8], start: usize, end: usize) -> &[u8] {
    let (_, rest) = bytes.split_at(start);
    let (seg, _) = rest.split_at(end.saturating_sub(start));
    seg
}

#[inline]
const fn next_segment(bytes: &[u8], start: usize) -> (usize, bool) {
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'-' {
            return (i, true);
        }
        i = i.saturating_add(1);
    }
    (bytes.len(), false)
}

#[inline]
const fn find_key_spec(
    table: &'static [ExtensionKeySpec],
    key: &[u8],
) -> Option<&'static ExtensionKeySpec> {
    if key.len() != 2 {
        return None;
    }
    let mut lo: usize = 0;
    let mut hi: usize = table.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(&table[mid].key, key) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(&table[mid]),
        }
    }
    None
}

#[inline]
const fn find_key_value(values: &[(&str, bool)], target: &[u8]) -> Option<bool> {
    let mut lo: usize = 0;
    let mut hi: usize = values.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(values[mid].0.as_bytes(), target) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(values[mid].1),
        }
    }
    None
}

/// Validates a single canonical primary language subtag against CLDR 49.1 registry tables.
pub(crate) const fn check_language_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let kind = match language_status_bytes(bytes) {
        Some(st) if st.is_valid_modern() => return Ok(()),
        Some(SubtagValidityStatus::Deprecated) => ValidationErrorKind::DeprecatedLanguage,
        Some(SubtagValidityStatus::PrivateUse) => ValidationErrorKind::PrivateUseLanguage,
        Some(SubtagValidityStatus::Reserved) => ValidationErrorKind::ReservedLanguage,
        _ => ValidationErrorKind::UnknownLanguage,
    };
    Err(ValidationError::with_span(kind, origin, 0, bytes.len()))
}

/// Validates a single canonical title-case script subtag against CLDR 49.1 registry tables.
pub(crate) const fn check_script_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let kind = match script_status_bytes(bytes) {
        Some(st) if st.is_valid_modern() => return Ok(()),
        Some(SubtagValidityStatus::Deprecated) => ValidationErrorKind::DeprecatedScript,
        Some(SubtagValidityStatus::PrivateUse) => ValidationErrorKind::PrivateUseScript,
        Some(SubtagValidityStatus::Reserved) => ValidationErrorKind::ReservedScript,
        _ => ValidationErrorKind::UnknownScript,
    };
    Err(ValidationError::with_span(kind, origin, 0, bytes.len()))
}

/// Validates a lowercase 4-letter script subtag (used in `-u-dx`/`-u-kr` and `-t-` `tlang`).
const fn check_lowercase_script_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    if bytes.len() != 4 {
        return Err(ValidationError::with_span(
            ValidationErrorKind::UnknownScript,
            origin,
            0,
            bytes.len(),
        ));
    }
    let title = [
        bytes[0].to_ascii_uppercase(),
        bytes[1].to_ascii_lowercase(),
        bytes[2].to_ascii_lowercase(),
        bytes[3].to_ascii_lowercase(),
    ];
    check_script_bytes(&title, origin)
}

/// Validates a single canonical uppercase/numeric region subtag against CLDR 49.1 registry tables.
pub(crate) const fn check_region_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let kind = match region_status_bytes(bytes) {
        Some(st) if st.is_valid_modern() => return Ok(()),
        Some(SubtagValidityStatus::Deprecated) => ValidationErrorKind::DeprecatedRegion,
        Some(SubtagValidityStatus::PrivateUse) => ValidationErrorKind::PrivateUseRegion,
        Some(SubtagValidityStatus::Reserved) => ValidationErrorKind::ReservedRegion,
        _ => ValidationErrorKind::UnknownRegion,
    };
    Err(ValidationError::with_span(kind, origin, 0, bytes.len()))
}

/// Validates a lowercase 2-letter or 3-digit region subtag (used in `-t-` `tlang`).
const fn check_lowercase_region_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    if bytes.len() == 2 {
        let up = [bytes[0].to_ascii_uppercase(), bytes[1].to_ascii_uppercase()];
        check_region_bytes(&up, origin)
    } else if bytes.len() == 3 {
        let up = [
            bytes[0].to_ascii_uppercase(),
            bytes[1].to_ascii_uppercase(),
            bytes[2].to_ascii_uppercase(),
        ];
        check_region_bytes(&up, origin)
    } else {
        Err(ValidationError::with_span(
            ValidationErrorKind::UnknownRegion,
            origin,
            0,
            bytes.len(),
        ))
    }
}

/// Validates a single canonical variant subtag against CLDR 49.1 registry tables.
pub(crate) const fn check_variant_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let kind = match variant_status_bytes(bytes) {
        Some(st) if st.is_valid_modern() => return Ok(()),
        Some(SubtagValidityStatus::Deprecated) => ValidationErrorKind::DeprecatedVariant,
        _ => ValidationErrorKind::UnknownVariant,
    };
    Err(ValidationError::with_span(kind, origin, 0, bytes.len()))
}

/// Validates all variant subtags in a canonical variant list.
pub(crate) const fn check_variant_list_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let mut pos = 0;
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if let Err(e) = check_variant_bytes(seg, origin) {
            return Err(e.rebase(origin, pos));
        }
        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }
    Ok(())
}

/// Validates that a canonical Unicode `-u-` key is registered and not deprecated in CLDR 49.1.
pub(crate) const fn check_unicode_key_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let Some(spec) = find_key_spec(UNICODE_KEYS, bytes) else {
        return Err(ValidationError::with_span(
            ValidationErrorKind::UnknownUnicodeKey,
            origin,
            0,
            bytes.len(),
        ));
    };
    if spec.deprecated {
        return Err(ValidationError::with_span(
            ValidationErrorKind::DeprecatedUnicodeKey,
            origin,
            0,
            bytes.len(),
        ));
    }
    Ok(())
}

/// Validates that a canonical Transform `-t-` key is registered and not deprecated in CLDR 49.1.
pub(crate) const fn check_transform_key_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let Some(spec) = find_key_spec(TRANSFORM_KEYS, bytes) else {
        return Err(ValidationError::with_span(
            ValidationErrorKind::UnknownTransformKey,
            origin,
            0,
            bytes.len(),
        ));
    };
    if spec.deprecated {
        return Err(ValidationError::with_span(
            ValidationErrorKind::DeprecatedTransformKey,
            origin,
            0,
            bytes.len(),
        ));
    }
    Ok(())
}

const fn has_duplicate_subtag_before(bytes: &[u8], cur_start: usize, cur_seg: &[u8]) -> bool {
    let mut pos = 0;
    while pos < cur_start {
        let (end, _) = next_segment(bytes, pos);
        if matches!(
            cmp_bytes(slice_bytes(bytes, pos, end), cur_seg),
            Ordering::Equal
        ) {
            return true;
        }
        pos = end.saturating_add(1);
    }
    false
}

const fn check_script_list_value(
    spec: &ExtensionKeySpec,
    val_bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let mut pos = 0;
    while pos < val_bytes.len() {
        let (end, has_next) = next_segment(val_bytes, pos);
        let seg = slice_bytes(val_bytes, pos, end);
        if let Err(e) = check_lowercase_script_bytes(seg, origin) {
            let kind = if matches!(e.kind, ValidationErrorKind::DeprecatedScript) {
                ValidationErrorKind::DeprecatedUnicodeValue
            } else {
                ValidationErrorKind::InvalidUnicodeValue
            };
            return Err(ValidationError::with_span(kind, origin, pos, end));
        }
        if matches!(spec.value_kind, ValueKind::Multiple)
            && has_duplicate_subtag_before(val_bytes, pos, seg)
        {
            return Err(ValidationError::with_span(
                ValidationErrorKind::DuplicateUnicodeValueSubtag,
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

const fn check_reorder_list_value(
    spec: &ExtensionKeySpec,
    val_bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let mut pos = 0;
    while pos < val_bytes.len() {
        let (end, has_next) = next_segment(val_bytes, pos);
        let seg = slice_bytes(val_bytes, pos, end);
        let explicit_lookup = find_key_value(spec.values, seg);
        if matches!(explicit_lookup, Some(true)) {
            return Err(ValidationError::with_span(
                ValidationErrorKind::DeprecatedUnicodeValue,
                origin,
                pos,
                end,
            ));
        }
        let is_explicit = matches!(explicit_lookup, Some(false));
        let is_others = matches!(cmp_bytes(seg, b"others"), Ordering::Equal);
        if !is_explicit
            && !is_others
            && let Err(e) = check_lowercase_script_bytes(seg, origin)
        {
            let kind = if matches!(e.kind, ValidationErrorKind::DeprecatedScript) {
                ValidationErrorKind::DeprecatedUnicodeValue
            } else {
                ValidationErrorKind::InvalidUnicodeValue
            };
            return Err(ValidationError::with_span(kind, origin, pos, end));
        }
        if matches!(spec.value_kind, ValueKind::Multiple)
            && has_duplicate_subtag_before(val_bytes, pos, seg)
        {
            return Err(ValidationError::with_span(
                ValidationErrorKind::DuplicateUnicodeValueSubtag,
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

const fn check_unicode_keyword_value(
    spec: &ExtensionKeySpec,
    val_bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    match spec.indirect {
        IndirectType::None => match find_key_value(spec.values, val_bytes) {
            Some(false) => Ok(()),
            Some(true) => Err(ValidationError::with_span(
                ValidationErrorKind::DeprecatedUnicodeValue,
                origin,
                0,
                val_bytes.len(),
            )),
            None => Err(ValidationError::with_span(
                ValidationErrorKind::InvalidUnicodeValue,
                origin,
                0,
                val_bytes.len(),
            )),
        },
        IndirectType::SubdivisionCode => match subdivision_status_bytes(val_bytes) {
            Some(SubtagValidityStatus::Regular) => Ok(()),
            Some(SubtagValidityStatus::Deprecated) => Err(ValidationError::with_span(
                ValidationErrorKind::DeprecatedUnicodeValue,
                origin,
                0,
                val_bytes.len(),
            )),
            _ => Err(ValidationError::with_span(
                ValidationErrorKind::InvalidUnicodeValue,
                origin,
                0,
                val_bytes.len(),
            )),
        },
        IndirectType::RgKeyValue => match subdivision_status_bytes(val_bytes) {
            Some(SubtagValidityStatus::Regular | SubtagValidityStatus::Unknown) => Ok(()),
            Some(SubtagValidityStatus::Deprecated) => Err(ValidationError::with_span(
                ValidationErrorKind::DeprecatedUnicodeValue,
                origin,
                0,
                val_bytes.len(),
            )),
            _ => Err(ValidationError::with_span(
                ValidationErrorKind::InvalidUnicodeValue,
                origin,
                0,
                val_bytes.len(),
            )),
        },
        IndirectType::ScriptCode => check_script_list_value(spec, val_bytes, origin),
        IndirectType::ReorderCode => check_reorder_list_value(spec, val_bytes, origin),
        IndirectType::PrivateUse => Ok(()),
        IndirectType::Codepoints => Err(ValidationError::with_span(
            ValidationErrorKind::InvalidUnicodeValue,
            origin,
            0,
            val_bytes.len(),
        )),
    }
}

/// Validates a canonical Unicode `-u-` extension (input already satisfies `IsCanonicalUnicodeExtension`).
pub(crate) const fn check_unicode_extension_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    check_unicode_extension_bytes_with_region(bytes, origin, None)
}

/// Validates a canonical Unicode `-u-` extension, enforcing UTS #35 §3.6.5.1 `-u-sd-` region-prefix consistency when an outer explicit `region` is provided.
const fn check_unicode_extension_bytes_with_region(
    bytes: &[u8],
    origin: DiagnosticOrigin,
    explicit_region: Option<&[u8]>,
) -> Result<(), ValidationError> {
    let mut pos = 2; // Skip `u-`.
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if seg.len() != 2 {
            // CLDR 49.1 defines no valid `-u-` attributes.
            return Err(ValidationError::with_span(
                ValidationErrorKind::UnknownUnicodeAttribute,
                origin,
                pos,
                end,
            ));
        }

        let Some(spec) = find_key_spec(UNICODE_KEYS, seg) else {
            return Err(ValidationError::with_span(
                ValidationErrorKind::UnknownUnicodeKey,
                origin,
                pos,
                end,
            ));
        };
        if spec.deprecated {
            return Err(ValidationError::with_span(
                ValidationErrorKind::DeprecatedUnicodeKey,
                origin,
                pos,
                end,
            ));
        }

        // Collect all value segments following the current key up to the next 2-character key or end of slice.
        if !has_next {
            if !spec.allows_true {
                return Err(ValidationError::with_span(
                    ValidationErrorKind::InvalidUnicodeValue,
                    origin,
                    pos,
                    end,
                ));
            }
            break;
        }

        let val_start = end.saturating_add(1);
        let mut scan = val_start;
        let mut val_end = end;
        let mut next_key_pos = bytes.len();
        while scan < bytes.len() {
            let (seg_end, more) = next_segment(bytes, scan);
            if seg_end.saturating_sub(scan) == 2 {
                next_key_pos = scan;
                break;
            }
            val_end = seg_end;
            if !more {
                break;
            }
            scan = seg_end.saturating_add(1);
        }

        if val_end < val_start {
            if !spec.allows_true {
                return Err(ValidationError::with_span(
                    ValidationErrorKind::InvalidUnicodeValue,
                    origin,
                    pos,
                    end,
                ));
            }
        } else {
            let val_bytes = slice_bytes(bytes, val_start, val_end);
            if let Err(e) = check_unicode_keyword_value(spec, val_bytes, origin) {
                return Err(e.rebase(origin, val_start));
            }
            // UTS #35 §3.6.5.1: `-u-sd-` subdivision codes are valid only when their 2-letter region prefix matches
            // the explicit region subtag (or no explicit region is present); `-u-rg-` is a region override and may
            // intentionally differ from the explicit region (e.g. `en-US-u-rg-gbzzzz`).
            if matches!(spec.indirect, IndirectType::SubdivisionCode)
                && let Some(reg) = explicit_region
            {
                let matches_region = reg.len() == 2
                    && val_bytes.len() >= 2
                    && val_bytes[0].eq_ignore_ascii_case(&reg[0])
                    && val_bytes[1].eq_ignore_ascii_case(&reg[1]);
                if !matches_region {
                    return Err(ValidationError::with_span(
                        ValidationErrorKind::SubdivisionRegionMismatch,
                        origin,
                        val_start,
                        val_end,
                    ));
                }
            }
        }

        pos = next_key_pos;
    }
    Ok(())
}

/// Validates a canonical language ID prefix (supporting both main-tag casing and all-lowercase `-t-` `tlang`),
/// returning the next section offset and optional explicit region byte span.
const fn check_language_id_slice(
    bytes: &[u8],
    start: usize,
    origin: DiagnosticOrigin,
    stop_at_singleton: bool,
    stop_at_tkey: bool,
    all_lowercase: bool,
) -> Result<(usize, Option<(usize, usize)>), ValidationError> {
    let (lang_end, has_more) = next_segment(bytes, start);
    let lang_seg = slice_bytes(bytes, start, lang_end);
    if let Err(e) = check_language_bytes(lang_seg, origin) {
        return Err(e.rebase(origin, start));
    }
    if !has_more {
        return Ok((bytes.len(), None));
    }

    let mut pos = lang_end.saturating_add(1);
    let mut phase: u8 = 0; // 0 = script/region/variant, 1 = region/variant, 2 = variant
    let mut explicit_region: Option<(usize, usize)> = None;
    while pos < bytes.len() {
        let (end, has_next) = next_segment(bytes, pos);
        let seg = slice_bytes(bytes, pos, end);
        if stop_at_singleton && seg.len() == 1 {
            return Ok((pos, explicit_region));
        }
        if stop_at_tkey && seg.len() == 2 && seg[0].is_ascii_alphabetic() && seg[1].is_ascii_digit()
        {
            return Ok((pos, explicit_region));
        }

        if phase == 0 && seg.len() == 4 && seg[0].is_ascii_alphabetic() {
            let res = if all_lowercase {
                check_lowercase_script_bytes(seg, origin)
            } else {
                check_script_bytes(seg, origin)
            };
            if let Err(e) = res {
                return Err(e.rebase(origin, pos));
            }
            phase = 1;
        } else if phase <= 1
            && ((seg.len() == 2 && seg[0].is_ascii_alphabetic())
                || (seg.len() == 3 && seg[0].is_ascii_digit()))
        {
            let res = if all_lowercase {
                check_lowercase_region_bytes(seg, origin)
            } else {
                check_region_bytes(seg, origin)
            };
            if let Err(e) = res {
                return Err(e.rebase(origin, pos));
            }
            explicit_region = Some((pos, end));
            phase = 2;
        } else {
            if let Err(e) = check_variant_bytes(seg, origin) {
                return Err(e.rebase(origin, pos));
            }
            phase = 2;
        }

        if !has_next {
            break;
        }
        pos = end.saturating_add(1);
    }
    Ok((bytes.len(), explicit_region))
}

/// Validates a canonical Transform `-t-` extension (input already satisfies `IsCanonicalTransformExtension`).
pub(crate) const fn check_transform_extension_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let first_pos = 2; // Skip `t-`.
    let (first_end, _) = next_segment(bytes, first_pos);
    let first_seg = slice_bytes(bytes, first_pos, first_end);

    let mut pos = if first_seg.len() == 2
        && first_seg[0].is_ascii_alphabetic()
        && first_seg[1].is_ascii_digit()
    {
        first_pos
    } else {
        match check_language_id_slice(bytes, first_pos, origin, false, true, true) {
            Ok((next_pos, _)) => next_pos,
            Err(e) => return Err(e),
        }
    };

    while pos < bytes.len() {
        let (key_end, _) = next_segment(bytes, pos);
        let key_seg = slice_bytes(bytes, pos, key_end);
        let Some(spec) = find_key_spec(TRANSFORM_KEYS, key_seg) else {
            return Err(ValidationError::with_span(
                ValidationErrorKind::UnknownTransformKey,
                origin,
                pos,
                key_end,
            ));
        };
        if spec.deprecated {
            return Err(ValidationError::with_span(
                ValidationErrorKind::DeprecatedTransformKey,
                origin,
                pos,
                key_end,
            ));
        }

        let val_start = key_end.saturating_add(1);
        let mut scan = val_start;
        let mut val_end = val_start;
        let mut next_key_pos = bytes.len();
        while scan < bytes.len() {
            let (seg_end, more) = next_segment(bytes, scan);
            if seg_end.saturating_sub(scan) == 2 {
                next_key_pos = scan;
                break;
            }
            val_end = seg_end;
            if !more {
                break;
            }
            scan = seg_end.saturating_add(1);
        }

        if !matches!(spec.indirect, IndirectType::PrivateUse) {
            let val_bytes = slice_bytes(bytes, val_start, val_end);
            match find_key_value(spec.values, val_bytes) {
                Some(false) => {}
                Some(true) => {
                    return Err(ValidationError::with_span(
                        ValidationErrorKind::DeprecatedTransformValue,
                        origin,
                        val_start,
                        val_end,
                    ));
                }
                None => {
                    return Err(ValidationError::with_span(
                        ValidationErrorKind::InvalidTransformValue,
                        origin,
                        val_start,
                        val_end,
                    ));
                }
            }
        }

        pos = next_key_pos;
    }

    Ok(())
}

/// Validates a canonical `LanguageId` (input already satisfies `IsCanonicalLanguageId`).
pub(crate) const fn check_language_id_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    match check_language_id_slice(bytes, 0, origin, false, false, false) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Validates a canonical full `LanguageTag` (input already satisfies `IsCanonicalLanguageTag`):
/// recursively validates the primary `LanguageId`, optional `-u-` extension (including `-u-sd-` region-prefix consistency),
/// and optional `-t-` extension; other standard extensions and `-x-` private-use subtags pass through per UTS #35.
pub(crate) const fn check_language_tag_bytes(
    bytes: &[u8],
    origin: DiagnosticOrigin,
) -> Result<(), ValidationError> {
    let (mut pos, explicit_region_span) =
        match check_language_id_slice(bytes, 0, origin, true, false, false) {
            Ok(res) => res,
            Err(e) => return Err(e),
        };
    let explicit_region = match explicit_region_span {
        Some((rs, re)) => Some(slice_bytes(bytes, rs, re)),
        None => None,
    };

    while pos < bytes.len() {
        let singleton = bytes[pos];
        if singleton == b'x' {
            break;
        }
        let mut scan = pos.saturating_add(2);
        let mut block_end = pos;
        let mut next_block = bytes.len();
        while scan < bytes.len() {
            let (seg_end, more) = next_segment(bytes, scan);
            if seg_end.saturating_sub(scan) == 1 {
                next_block = scan;
                break;
            }
            block_end = seg_end;
            if !more {
                break;
            }
            scan = seg_end.saturating_add(1);
        }

        let block_bytes = slice_bytes(bytes, pos, block_end);
        if singleton == b'u' {
            if let Err(e) = check_unicode_extension_bytes_with_region(
                block_bytes,
                DiagnosticOrigin::UnicodeExtension,
                explicit_region,
            ) {
                return Err(e.rebase(origin, pos));
            }
        } else if singleton == b't'
            && let Err(e) =
                check_transform_extension_bytes(block_bytes, DiagnosticOrigin::TransformExtension)
        {
            return Err(e.rebase(origin, pos));
        }

        pos = next_block;
    }

    Ok(())
}
