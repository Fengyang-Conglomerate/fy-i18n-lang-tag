//! Re-parse-free construction, composition, replacement, and stripping for canonical language tags (`CoreTag` x `TagTail` bijection).
//!
//! Because both [`CoreTag`] and [`TagTailStr`] are strictly canonical with unambiguous syntactic boundaries
//! (variants start with `5*8alphanum` or `DIGIT 3alphanum`, and extensions start with a 1-character singleton,
//! none of which can ever be misparsed as a `script` or `region`), joining them with a hyphen is mathematically
//! guaranteed to preserve unique canonical form without re-running the grammar state machine -- only target
//! capacity needs to be checked.

use fy_refine::pure::ty::HasBase;
use fy_refine::subset::Subset;

use crate::carrier::{CapacityError, FixedAsciiStr};
use crate::parse::DiagnosticOrigin;
use crate::parse::scanner::{scan_language_id_prefix, slice_str};
use crate::subtag::CoreTag;
use crate::tag::{
    HasCanonicalLanguageTag, LanguageHeaderExt, LanguageId, LanguageTag, LanguageTagExt,
    LanguageTagStr, TagTailStr,
};

use super::writer::FixedBuf;

#[inline]
const fn core_tag_byte_len(core: CoreTag) -> usize {
    let mut len = core.language().as_inner().len();
    if core.script().is_some() {
        len = len.saturating_add(5);
    }
    if let Some(r) = core.region() {
        len = len.saturating_add(1).saturating_add(r.as_inner().len());
    }
    len
}

const fn write_core_tag_to_fixed<const N: usize>(out: &mut FixedBuf<N>, core: CoreTag) {
    out.push_bytes_exact(core.language().as_inner().as_bytes());
    if let Some(s) = core.script() {
        out.push_byte(b'-');
        out.push_bytes_exact(s.as_inner().as_bytes());
    }
    if let Some(r) = core.region() {
        out.push_byte(b'-');
        out.push_bytes_exact(r.as_inner().as_bytes());
    }
}

/// Infallibly constructs a default 32-byte stack [`LanguageTag`] from a structured [`CoreTag`] triple (`const`).
///
/// A serialized [`CoreTag`] is at most 17 bytes (`8 + 1 + 4 + 1 + 3`), statically guaranteed to fit in 32 bytes.
#[must_use]
pub const fn language_tag_from_core_tag(core: CoreTag) -> LanguageTag {
    let mut out = FixedBuf::<32>::new();
    write_core_tag_to_fixed(&mut out, core);
    let fixed = out.finish();
    // SAFETY: Every component of `CoreTag` is a canonical subtag, so joining as `language[-script][-region]` strictly satisfies `IsCanonicalLanguageTag`.
    unsafe { Subset::from_val_unchecked(fixed) }
}

/// Infallibly constructs a default 32-byte stack [`LanguageId`] from a structured [`CoreTag`] triple (`const`).
#[must_use]
pub const fn language_id_from_core_tag(core: CoreTag) -> LanguageId {
    let mut out = FixedBuf::<32>::new();
    write_core_tag_to_fixed(&mut out, core);
    let fixed = out.finish();
    // SAFETY: Every component of `CoreTag` is a canonical subtag, so joining as `language[-script][-region]` strictly satisfies `IsCanonicalLanguageId`.
    unsafe { Subset::from_val_unchecked(fixed) }
}

impl From<CoreTag> for LanguageTag {
    #[inline]
    fn from(core: CoreTag) -> Self {
        language_tag_from_core_tag(core)
    }
}

impl From<CoreTag> for LanguageId {
    #[inline]
    fn from(core: CoreTag) -> Self {
        language_id_from_core_tag(core)
    }
}

/// Composes a canonical [`CoreTag`] triple and an optional canonical [`TagTailStr`] into a custom-capacity fixed stack [`LanguageTag`] (`const`).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact combined byte length exceeds `N`.
pub const fn compose_language_tag_fixed<const N: usize>(
    core: CoreTag,
    tail: Option<&TagTailStr>,
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    let core_len = core_tag_byte_len(core);
    let required = match tail {
        Some(t) => core_len
            .saturating_add(1)
            .saturating_add(t.as_inner().len()),
        None => core_len,
    };
    if required > N {
        return Err(CapacityError::new(required, N));
    }
    let mut out = FixedBuf::<N>::new();
    write_core_tag_to_fixed(&mut out, core);
    if let Some(t) = tail {
        out.push_byte(b'-');
        out.push_bytes_exact(t.as_inner().as_bytes());
    }
    let fixed = out.finish();
    // SAFETY: `core` is a canonical `language[-script][-region]` and `t` satisfies `IsCanonicalTagTail`;
    // the first segment of `t` is either a variant or a 1-character extension singleton, so their hyphen-joined concatenation strictly satisfies `IsCanonicalLanguageTag`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Composes a canonical [`CoreTag`] triple and an optional canonical [`TagTailStr`] into the default 32-byte stack [`LanguageTag`] (`const`).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact combined byte length exceeds 32.
#[inline]
pub const fn compose_language_tag(
    core: CoreTag,
    tail: Option<&TagTailStr>,
) -> Result<LanguageTag, CapacityError> {
    compose_language_tag_fixed::<32>(core, tail)
}

/// Infallibly composes a canonical [`CoreTag`] triple and an optional canonical [`TagTailStr`] into a heap-allocated `LanguageTag<String>`.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn compose_language_tag_string(
    core: CoreTag,
    tail: Option<&TagTailStr>,
) -> LanguageTag<alloc::string::String> {
    let core_len = core_tag_byte_len(core);
    let cap = match tail {
        Some(t) => core_len
            .saturating_add(1)
            .saturating_add(t.as_inner().len()),
        None => core_len,
    };
    let mut out = alloc::string::String::with_capacity(cap);
    out.push_str(core.language().as_inner().as_str());
    if let Some(s) = core.script() {
        out.push('-');
        out.push_str(s.as_inner().as_str());
    }
    if let Some(r) = core.region() {
        out.push('-');
        out.push_str(r.as_inner().as_str());
    }
    if let Some(t) = tail {
        out.push('-');
        out.push_str(t.as_inner());
    }
    // SAFETY: Joining a canonical `CoreTag` and a canonical `TagTailStr` strictly satisfies `IsCanonicalLanguageTag`.
    unsafe { Subset::from_val_unchecked(out) }
}

/// Preserves the existing tag tail (variants, standard extensions, and private-use extension) while replacing the [`CoreTag`] triple (custom fixed-capacity carrier).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact byte length after replacement exceeds `N`.
#[inline]
pub fn with_core_tag_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
    core: CoreTag,
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    compose_language_tag_fixed::<N>(core, tag.tag_tail())
}

/// Preserves the existing tag tail while replacing the [`CoreTag`] triple (default 32-byte stack carrier).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact byte length after replacement exceeds 32.
#[inline]
pub fn with_core_tag<T: ?Sized + HasCanonicalLanguageTag>(
    tag: &T,
    core: CoreTag,
) -> Result<LanguageTag, CapacityError> {
    with_core_tag_fixed::<32>(tag, core)
}

/// Preserves the existing tag tail while replacing the [`CoreTag`] triple (infallible heap `String` carrier).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
#[inline]
pub fn with_core_tag_string<T: ?Sized + HasCanonicalLanguageTag>(
    tag: &T,
    core: CoreTag,
) -> LanguageTag<alloc::string::String> {
    compose_language_tag_string(core, tag.tag_tail())
}

/// Preserves the existing [`CoreTag`] triple while replacing the optional canonical tag tail (custom fixed-capacity carrier).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact byte length after replacement exceeds `N`.
#[inline]
pub fn with_tag_tail_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
    tail: Option<&TagTailStr>,
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    compose_language_tag_fixed::<N>(tag.core_tag(), tail)
}

/// Preserves the existing [`CoreTag`] triple while replacing the optional canonical tag tail (default 32-byte stack carrier).
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact byte length after replacement exceeds 32.
#[inline]
pub fn with_tag_tail<T: ?Sized + HasCanonicalLanguageTag>(
    tag: &T,
    tail: Option<&TagTailStr>,
) -> Result<LanguageTag, CapacityError> {
    with_tag_tail_fixed::<32>(tag, tail)
}

/// Preserves the existing [`CoreTag`] triple while replacing the optional canonical tag tail (infallible heap `String` carrier).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
#[inline]
pub fn with_tag_tail_string<T: ?Sized + HasCanonicalLanguageTag>(
    tag: &T,
    tail: Option<&TagTailStr>,
) -> LanguageTag<alloc::string::String> {
    compose_language_tag_string(tag.core_tag(), tail)
}

/// Zero-copy strips the tag tail (variants, standard extensions, and private-use extension), keeping only the canonical core prefix `language[-script][-region]`.
#[must_use]
pub fn strip_tag_tail<T: ?Sized + HasCanonicalLanguageTag>(tag: &T) -> &LanguageTagStr {
    let s = tag.view().as_base();
    match scan_language_id_prefix(s.as_bytes(), 0, DiagnosticOrigin::Input, true, false, false) {
        Ok((lid, _)) => {
            let core_end = match lid.region {
                Some(r) => r.end,
                None => match lid.script {
                    Some(sc) => sc.end,
                    None => lid.language.end,
                },
            };
            let core_slice = slice_str(s, 0, core_end);
            // SAFETY: Stripping trailing variants and extensions from a canonical `LanguageTag` leaves `language[-script][-region]`, which strictly satisfies `IsCanonicalLanguageTag`.
            unsafe { Subset::from_ref_unchecked(core_slice) }
        }
        Err(_) => unreachable!("HasCanonicalLanguageTag guarantees valid tag"),
    }
}
