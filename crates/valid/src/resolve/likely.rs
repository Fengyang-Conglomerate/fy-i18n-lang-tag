//! UTS #35 §4.3 Likely Subtags lookup, maximization (`maximize`), and minimization (`minimize` / `minimize_favor_script`).

#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
use alloc::string::String;

use core::cmp::Ordering;

use fy_i18n_lang_tag_core::tag::HasCanonicalLanguageTag;
use fy_i18n_lang_tag_core::{
    CapacityError, CoreTag, FixedAsciiStr, Language, LanguageHeaderExt, LanguageTag,
    LanguageTagExt, RefinedStrExt, Region, Script, TransformExtensionExt,
    compose_language_tag_fixed, parse_language, parse_language_tag_fixed, parse_region,
    parse_script,
};

#[cfg(feature = "alloc")]
use fy_i18n_lang_tag_core::{compose_language_tag_string, parse_language_tag_string};

use crate::generated::likely_subtags::LIKELY_SUBTAGS;
use crate::validity::status::cmp_bytes;

#[inline]
const fn pack_key_10(
    lang: &[u8],
    script: Option<&[u8]>,
    region: Option<&[u8]>,
) -> Option<[u8; 10]> {
    if lang.len() < 2 || lang.len() > 3 {
        return None;
    }
    let mut k = [0u8; 10];
    k[0] = lang[0];
    k[1] = lang[1];
    if lang.len() == 3 {
        k[2] = lang[2];
    }
    if let Some(s) = script {
        if s.len() != 4 {
            return None;
        }
        k[3] = s[0];
        k[4] = s[1];
        k[5] = s[2];
        k[6] = s[3];
    }
    if let Some(r) = region {
        if r.len() < 2 || r.len() > 3 {
            return None;
        }
        k[7] = r[0];
        k[8] = r[1];
        if r.len() == 3 {
            k[9] = r[2];
        }
    }
    Some(k)
}

#[inline]
const fn lookup_likely_raw(
    lang: &[u8],
    script: Option<&[u8]>,
    region: Option<&[u8]>,
) -> Option<[u8; 10]> {
    let Some(key) = pack_key_10(lang, script, region) else {
        return None;
    };
    let mut lo: usize = 0;
    let mut hi: usize = LIKELY_SUBTAGS.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(&LIKELY_SUBTAGS[mid].0, &key) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(LIKELY_SUBTAGS[mid].1),
        }
    }
    None
}

#[inline]
const fn trimmed_str(bytes: &[u8]) -> &str {
    let mut len = bytes.len();
    while len > 0 && bytes[len.saturating_sub(1)] == 0 {
        len = len.saturating_sub(1);
    }
    let (prefix, _) = bytes.split_at(len);
    match core::str::from_utf8(prefix) {
        Ok(s) => s,
        Err(_) => "",
    }
}

const fn unpack_core_10(val: [u8; 10]) -> Option<(Language, Script, Region)> {
    let (l_part, rest) = val.split_at(3);
    let (s_part, r_part) = rest.split_at(4);
    let Ok(lang) = parse_language(trimmed_str(l_part)) else {
        return None;
    };
    let Ok(script) = parse_script(trimmed_str(s_part)) else {
        return None;
    };
    let Ok(region) = parse_region(trimmed_str(r_part)) else {
        return None;
    };
    Some((lang, script, region))
}

#[inline]
pub(crate) const fn core_tag_eq(a: CoreTag, b: CoreTag) -> bool {
    if !matches!(
        cmp_bytes(
            a.language().as_inner().as_bytes(),
            b.language().as_inner().as_bytes(),
        ),
        Ordering::Equal
    ) {
        return false;
    }
    let script_eq = match (a.script(), b.script()) {
        (None, None) => true,
        (Some(sa), Some(sb)) => matches!(
            cmp_bytes(sa.as_inner().as_bytes(), sb.as_inner().as_bytes()),
            Ordering::Equal
        ),
        _ => false,
    };
    if !script_eq {
        return false;
    }
    match (a.region(), b.region()) {
        (None, None) => true,
        (Some(ra), Some(rb)) => matches!(
            cmp_bytes(ra.as_inner().as_bytes(), rb.as_inner().as_bytes()),
            Ordering::Equal
        ),
        _ => false,
    }
}

/// Looks up the most likely completion triple in CLDR 49.1 `likelySubtags` strictly following UTS #35 §4.3 step 2.
///
/// Queries the four-tier key order `lang_script_region` -> `lang_script` -> `lang_region` -> `lang`
/// only for the given `lang` (or `"und"` when `lang` is `None`), never falling back to `und_*` for unlisted concrete languages.
pub(crate) const fn find_likely_triple(
    lang: Option<Language>,
    script: Option<Script>,
    region: Option<Region>,
) -> Option<(Language, Script, Region)> {
    let lang_bytes = match &lang {
        Some(l) => l.as_inner().as_bytes(),
        None => b"und".as_slice(),
    };
    let script_bytes = match &script {
        Some(s) => Some(s.as_inner().as_bytes()),
        None => None,
    };
    let region_bytes = match &region {
        Some(r) => Some(r.as_inner().as_bytes()),
        None => None,
    };

    // Step 2.1: `lang_script_region`
    if script_bytes.is_some()
        && region_bytes.is_some()
        && let Some(v) = lookup_likely_raw(lang_bytes, script_bytes, region_bytes)
    {
        return unpack_core_10(v);
    }
    // Step 2.2: `lang_script`
    if script_bytes.is_some()
        && let Some(v) = lookup_likely_raw(lang_bytes, script_bytes, None)
    {
        return unpack_core_10(v);
    }
    // Step 2.3: `lang_region`
    if region_bytes.is_some()
        && let Some(v) = lookup_likely_raw(lang_bytes, None, region_bytes)
    {
        return unpack_core_10(v);
    }
    // Step 2.4: `lang`
    if let Some(v) = lookup_likely_raw(lang_bytes, None, None) {
        return unpack_core_10(v);
    }
    None
}

/// Fills missing subtags in a [`CoreTag`] per UTS #35 §4.3 `Add Likely Subtags` (`const fn`).
///
/// Contract:
/// - Strips undetermined sentinels `Zzzz` / `ZZ` (even if table lookup misses, the sentinel-cleaned core is returned);
/// - Bare `und` (with no script or region, including `und-Zzzz-ZZ`) remains `"und"` per UTS #35 §3.3 rather than turning into `"en-Latn-US"`;
/// - Unlisted or private-use languages (e.g. `qaa-CN`) never fall back to `und_*` to fabricate a script or region;
/// - Assumes canonical modern subtags; to resolve deprecated aliases (e.g. `iw`, `cmn`, `sr-CS`),
///   call [`canonicalize_core_tag`](crate::canonicalize::canonicalize_core_tag) first.
#[must_use]
pub const fn maximize_core_tag(core: CoreTag) -> CoreTag {
    let lang_s = if matches!(
        cmp_bytes(core.language().as_inner().as_bytes(), b"und"),
        Ordering::Equal
    ) {
        None
    } else {
        Some(core.language())
    };
    let script_s = match core.script() {
        Some(s) if !matches!(cmp_bytes(s.as_inner().as_bytes(), b"Zzzz"), Ordering::Equal) => {
            Some(s)
        }
        _ => None,
    };
    let region_s = match core.region() {
        Some(r) if !matches!(cmp_bytes(r.as_inner().as_bytes(), b"ZZ"), Ordering::Equal) => Some(r),
        _ => None,
    };

    // Preserve bare `und` (with no script or region clues) so `-t-und` and `und-u-ca-...` are not altered.
    if lang_s.is_none() && script_s.is_none() && region_s.is_none() {
        return CoreTag::UND;
    }

    let cleaned = CoreTag::new(core.language(), script_s, region_s);

    if let (Some(l), Some(s), Some(r)) = (lang_s, script_s, region_s) {
        return CoreTag::new(l, Some(s), Some(r));
    }

    let Some((m_lang, m_script, m_region)) = find_likely_triple(lang_s, script_s, region_s) else {
        return cleaned;
    };

    let out_lang = match lang_s {
        Some(l) => l,
        None => m_lang,
    };
    let out_script = match script_s {
        Some(s) => s,
        None => m_script,
    };
    let out_region = match region_s {
        Some(r) => r,
        None => m_region,
    };
    CoreTag::new(out_lang, Some(out_script), Some(out_region))
}

/// Minimizes a [`CoreTag`] per UTS #35 §4.3 `Remove Likely Subtags` (favoring region by default, e.g. `zh-Hant-TW` -> `zh-TW`, `const fn`).
#[must_use]
pub const fn minimize_core_tag(core: CoreTag) -> CoreTag {
    minimize_core_tag_impl(core, false)
}

/// Minimizes a [`CoreTag`] per UTS #35 §4.3 `Remove Likely Subtags, favoring script` (e.g. `zh-Hant-TW` -> `zh-Hant`, `const fn`).
#[must_use]
pub const fn minimize_core_tag_favor_script(core: CoreTag) -> CoreTag {
    minimize_core_tag_impl(core, true)
}

const fn minimize_core_tag_impl(core: CoreTag, favor_script: bool) -> CoreTag {
    let max = maximize_core_tag(core);
    let (Some(max_script), Some(max_region)) = (max.script(), max.region()) else {
        return max;
    };
    let max_lang = max.language();

    let trials = if favor_script {
        [
            CoreTag::new(max_lang, None, None),
            CoreTag::new(max_lang, Some(max_script), None),
            CoreTag::new(max_lang, None, Some(max_region)),
        ]
    } else {
        [
            CoreTag::new(max_lang, None, None),
            CoreTag::new(max_lang, None, Some(max_region)),
            CoreTag::new(max_lang, Some(max_script), None),
        ]
    };

    let mut i = 0;
    while i < trials.len() {
        if core_tag_eq(maximize_core_tag(trials[i]), max) {
            return trials[i];
        }
        i = i.saturating_add(1);
    }
    max
}

#[derive(Debug, Clone, Copy)]
enum CoreTransformMode {
    Maximize,
    MinimizeFavorRegion,
    MinimizeFavorScript,
}

#[inline]
const fn apply_mode(core: CoreTag, mode: CoreTransformMode) -> CoreTag {
    match mode {
        CoreTransformMode::Maximize => maximize_core_tag(core),
        CoreTransformMode::MinimizeFavorRegion => minimize_core_tag(core),
        CoreTransformMode::MinimizeFavorScript => minimize_core_tag_favor_script(core),
    }
}

/// Transforms the primary `CoreTag` and any embedded `-t-` `tlang` core triple while preserving all trailing subtags (fixed stack output, `no_std`).
fn transform_language_tag_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
    mode: CoreTransformMode,
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    let new_core = apply_mode(tag.core_tag(), mode);

    // Fast path: without `-t-` or an embedded `tlang`, rewrite the core and keep `TagTail` intact.
    let Some(t_ext) = tag.transform_extension() else {
        return compose_language_tag_fixed::<N>(new_core, tag.tag_tail());
    };
    let Some(t_core) = t_ext.transform_source_core_tag() else {
        return compose_language_tag_fixed::<N>(new_core, tag.tag_tail());
    };
    let new_t_core = apply_mode(t_core, mode);
    if new_t_core == t_core {
        return compose_language_tag_fixed::<N>(new_core, tag.tag_tail());
    }

    // `tlang` core changed: compute the exact final byte length first so `CapacityError::required` is accurate.
    let old_t_core_len = core_byte_len(t_core);
    let new_t_core_len = core_byte_len(new_t_core);
    let old_core_len = core_byte_len(tag.core_tag());
    let new_core_len = core_byte_len(new_core);
    let exact_len = tag
        .as_str()
        .len()
        .saturating_sub(old_core_len)
        .saturating_add(new_core_len)
        .saturating_sub(old_t_core_len)
        .saturating_add(new_t_core_len);
    if exact_len > N {
        return Err(CapacityError::new(exact_len, N));
    }

    let mut buf = FixedAsciiStr::<N>::new();
    let push_str = |b: &mut FixedAsciiStr<N>, s: &str| -> Result<(), CapacityError> {
        b.try_push_str(s)
            .map_err(|_| CapacityError::new(b.len().saturating_add(s.len()), N))
    };

    push_str(&mut buf, new_core.language().as_str())?;
    if let Some(s) = new_core.script() {
        push_str(&mut buf, "-")?;
        push_str(&mut buf, s.as_str())?;
    }
    if let Some(r) = new_core.region() {
        push_str(&mut buf, "-")?;
        push_str(&mut buf, r.as_str())?;
    }
    if let Some(vars) = tag.variant_list() {
        push_str(&mut buf, "-")?;
        push_str(&mut buf, vars.as_str())?;
    }
    for ext in tag.extensions() {
        push_str(&mut buf, "-")?;
        if ext.as_bytes()[0] == b't' {
            push_str(&mut buf, "t-")?;
            push_lower_core_fixed(&mut buf, new_t_core)?;
            // Append variants and `tfields` following `tlang`.
            let t_rest = &t_ext.as_str()[2..];
            let after_old_t_core = &t_rest[old_t_core_len..];
            if !after_old_t_core.is_empty() {
                push_str(&mut buf, after_old_t_core)?;
            }
        } else {
            push_str(&mut buf, ext.as_str())?;
        }
    }
    if let Some(priv_ext) = tag.private_extension() {
        push_str(&mut buf, "-")?;
        push_str(&mut buf, priv_ext.as_str())?;
    }

    match parse_language_tag_fixed::<N>(buf.as_str()) {
        Ok(res) => Ok(res),
        Err(_) => unreachable!("rebuilt maximized/minimized tag is guaranteed canonical"),
    }
}

#[inline]
const fn core_byte_len(core: CoreTag) -> usize {
    let mut len = core.language().as_inner().len();
    if core.script().is_some() {
        len = len.saturating_add(5);
    }
    if let Some(r) = core.region() {
        len = len.saturating_add(1).saturating_add(r.as_inner().len());
    }
    len
}

fn push_lower_core_fixed<const N: usize>(
    buf: &mut FixedAsciiStr<N>,
    core: CoreTag,
) -> Result<(), CapacityError> {
    let push_lower = |b: &mut FixedAsciiStr<N>, s: &str| -> Result<(), CapacityError> {
        for byte in s.bytes() {
            b.try_push_byte(byte.to_ascii_lowercase())
                .map_err(|_| CapacityError::new(b.len().saturating_add(1), N))?;
        }
        Ok(())
    };
    push_lower(buf, core.language().as_str())?;
    if let Some(s) = core.script() {
        push_lower(buf, "-")?;
        push_lower(buf, s.as_str())?;
    }
    if let Some(r) = core.region() {
        push_lower(buf, "-")?;
        push_lower(buf, r.as_str())?;
    }
    Ok(())
}

#[cfg(feature = "alloc")]
fn transform_language_tag_string(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
    mode: CoreTransformMode,
) -> LanguageTag<String> {
    let new_core = apply_mode(tag.core_tag(), mode);
    let Some(t_ext) = tag.transform_extension() else {
        return compose_language_tag_string(new_core, tag.tag_tail());
    };
    let Some(t_core) = t_ext.transform_source_core_tag() else {
        return compose_language_tag_string(new_core, tag.tag_tail());
    };
    let new_t_core = apply_mode(t_core, mode);
    if new_t_core == t_core {
        return compose_language_tag_string(new_core, tag.tag_tail());
    }

    let old_t_core_len = core_byte_len(t_core);
    let mut out = String::with_capacity(tag.as_str().len().saturating_add(20));
    out.push_str(new_core.language().as_str());
    if let Some(s) = new_core.script() {
        out.push('-');
        out.push_str(s.as_str());
    }
    if let Some(r) = new_core.region() {
        out.push('-');
        out.push_str(r.as_str());
    }
    if let Some(vars) = tag.variant_list() {
        out.push('-');
        out.push_str(vars.as_str());
    }
    for ext in tag.extensions() {
        out.push('-');
        if ext.as_bytes()[0] == b't' {
            out.push_str("t-");
            out.push_str(new_t_core.language().as_str());
            if let Some(s) = new_t_core.script() {
                out.push('-');
                out.push_str(&s.as_str().to_ascii_lowercase());
            }
            if let Some(r) = new_t_core.region() {
                out.push('-');
                out.push_str(&r.as_str().to_ascii_lowercase());
            }
            let t_rest = &t_ext.as_str()[2..];
            out.push_str(&t_rest[old_t_core_len..]);
        } else {
            out.push_str(ext.as_str());
        }
    }
    if let Some(priv_ext) = tag.private_extension() {
        out.push('-');
        out.push_str(priv_ext.as_str());
    }

    match parse_language_tag_string(&out) {
        Ok(res) => res,
        Err(_) => unreachable!("rebuilt maximized/minimized string tag is guaranteed canonical"),
    }
}

/// Maximizes a language tag per UTS #35 §4.3 `Add Likely Subtags` (completing both the primary core and any `-t-` `tlang`, custom fixed carrier).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact maximized byte length exceeds `N`.
#[inline]
pub fn maximize_language_tag_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    transform_language_tag_fixed::<N>(tag, CoreTransformMode::Maximize)
}

/// Maximizes a language tag per UTS #35 §4.3 `Add Likely Subtags` into the default 32-byte stack carrier.
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact maximized byte length exceeds 32.
#[inline]
pub fn maximize_language_tag(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag, CapacityError> {
    maximize_language_tag_fixed::<32>(tag)
}

/// Infallibly maximizes a language tag per UTS #35 §4.3 `Add Likely Subtags` into a `String` carrier.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
#[inline]
pub fn maximize_language_tag_string(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> LanguageTag<String> {
    transform_language_tag_string(tag, CoreTransformMode::Maximize)
}

/// Minimizes a language tag per UTS #35 §4.3 `Remove Likely Subtags` (favoring region, custom fixed carrier).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact minimized byte length exceeds `N`.
#[inline]
pub fn minimize_language_tag_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    transform_language_tag_fixed::<N>(tag, CoreTransformMode::MinimizeFavorRegion)
}

/// Minimizes a language tag per UTS #35 §4.3 `Remove Likely Subtags` into the default 32-byte stack carrier (favoring region).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact minimized byte length exceeds 32.
#[inline]
pub fn minimize_language_tag(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag, CapacityError> {
    minimize_language_tag_fixed::<32>(tag)
}

/// Infallibly minimizes a language tag per UTS #35 §4.3 `Remove Likely Subtags` into a `String` carrier (favoring region).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
#[inline]
pub fn minimize_language_tag_string(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> LanguageTag<String> {
    transform_language_tag_string(tag, CoreTransformMode::MinimizeFavorRegion)
}

/// Minimizes a language tag per UTS #35 §4.3 `Remove Likely Subtags, favoring script` (custom fixed carrier).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact minimized byte length exceeds `N`.
#[inline]
pub fn minimize_language_tag_favor_script_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    transform_language_tag_fixed::<N>(tag, CoreTransformMode::MinimizeFavorScript)
}

/// Minimizes a language tag per UTS #35 §4.3 `Remove Likely Subtags, favoring script` into the default 32-byte stack carrier.
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact minimized byte length exceeds 32.
#[inline]
pub fn minimize_language_tag_favor_script(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag, CapacityError> {
    minimize_language_tag_favor_script_fixed::<32>(tag)
}

/// Infallibly minimizes a language tag per UTS #35 §4.3 `Remove Likely Subtags, favoring script` into a `String` carrier.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
#[inline]
pub fn minimize_language_tag_favor_script_string(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> LanguageTag<String> {
    transform_language_tag_string(tag, CoreTransformMode::MinimizeFavorScript)
}
