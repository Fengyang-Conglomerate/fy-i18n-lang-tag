//! [`ResolvedCoreTag`] and [`ResolvedLanguageTag`] with construction-time `#[refine(opaque)]` inference caches.
//!
//! Cache fields are isolated from logical equality, ordering, and hashing via `#[refine(opaque)]`:
//! - Logical identity (`Eq`, `Ord`, `Hash`, `Display`) matches the underlying canonical tag exactly;
//! - CLDR 49.1 `likelySubtags` and `-u-sd-` subdivision-region inference run once at construction time, making subsequent queries `O(1)`.

#![forbid(unsafe_code)]

use core::borrow::Borrow;
use core::cmp::Ordering;
use core::fmt;
use core::ops::Deref;

use fy_refine::pure::view::HasView;
use fy_refine::{PureClone, PureDrop, PureEq, PureHash, PureOrd, PureView};
#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use fy_i18n_lang_tag_core::tag::HasCanonicalLanguageTag;
use fy_i18n_lang_tag_core::{
    CoreTag, FixedAsciiStr, LanguageHeaderExt, LanguageTag, LanguageTagExt, LanguageTagStr,
    RefinedStrExt, Region, Script, UnicodeExtensionExt, const_parse_unicode_key, parse_region,
};

use crate::validity::status::{
    SubtagValidityStatus, cmp_bytes, region_status_bytes, subdivision_status_bytes,
};
use crate::validity::{ValidCoreTag, ValidLanguageTag};

use super::likely::find_likely_triple;

const KEY_SD: &fy_i18n_lang_tag_core::UnicodeKeyStr = match const_parse_unicode_key("sd") {
    Ok(v) => v,
    Err(_) => panic!("sd is a canonical unicode key"),
};

/// Three-state resolution result distinguishing explicitly specified, CLDR-inferred, and unknown subtags.
#[derive(Debug, Copy, PartialEq, Eq, Hash, PureDrop, PureClone)]
pub enum Resolution<T> {
    /// Explicitly specified on the original tag (and not an undetermined sentinel `Zzzz` / `ZZ`).
    Explicit(T),
    /// Inferred from CLDR 49.1 `likelySubtags` (or `-u-sd-` subdivision region context).
    Inferred(T),
    /// Cannot be determined (e.g. bare `und` or an unlisted combination).
    Unknown,
}

impl<T> Resolution<T> {
    /// Returns a reference to the effective value (explicit or inferred), or `None` when unknown.
    #[must_use]
    #[inline]
    pub const fn value(&self) -> Option<&T> {
        match self {
            Self::Explicit(v) | Self::Inferred(v) => Some(v),
            Self::Unknown => None,
        }
    }

    /// Consumes the wrapper and returns the effective value (explicit or inferred), or `None` when unknown.
    #[must_use]
    #[inline]
    pub fn into_value(self) -> Option<T> {
        match self {
            Self::Explicit(v) | Self::Inferred(v) => Some(v),
            Self::Unknown => None,
        }
    }

    /// Returns a copy of the effective value for `Copy` types, or `None` when unknown.
    #[must_use]
    #[inline]
    pub const fn copied(&self) -> Option<T>
    where
        T: Copy,
    {
        match *self {
            Self::Explicit(v) | Self::Inferred(v) => Some(v),
            Self::Unknown => None,
        }
    }

    /// Returns `true` if the value was explicitly specified on the original tag.
    #[must_use]
    #[inline]
    pub const fn is_explicit(&self) -> bool {
        matches!(self, Self::Explicit(_))
    }

    /// Returns `true` if the value was inferred from CLDR knowledge tables.
    #[must_use]
    #[inline]
    pub const fn is_inferred(&self) -> bool {
        matches!(self, Self::Inferred(_))
    }

    /// Returns `true` if the resolution state is unknown.
    #[must_use]
    #[inline]
    pub const fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown)
    }
}

/// Internal read-only inference cache (isolated from `Eq`/`Ord`/`Hash` via `#[refine(opaque)]`).
#[derive(Debug, Copy, PureDrop, PureClone)]
struct ResolvedCache {
    script: Resolution<Script>,
    region: Resolution<Region>,
    subdivision_region: Option<Region>,
}

/// Extracts the 2-letter region hint associated with a `-u-sd-` subdivision from any canonical tag view.
fn extract_sd_region<T: ?Sized + HasCanonicalLanguageTag>(tag: &T) -> Option<Region> {
    let u_ext = tag.unicode_extension()?;
    let sd_val = u_ext.unicode_keyword_value(KEY_SD)??;
    // Trust only registered `Regular` subdivision codes in CLDR 49.1.
    if !matches!(
        subdivision_status_bytes(sd_val.as_bytes()),
        Some(SubtagValidityStatus::Regular)
    ) {
        return None;
    }
    let bytes = sd_val.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1].is_ascii_alphabetic() {
        let up = [bytes[0].to_ascii_uppercase(), bytes[1].to_ascii_uppercase()];
        if matches!(
            region_status_bytes(&up),
            Some(st) if st.is_valid_modern()
        ) {
            return parse_region(&sd_val[..2]).ok();
        }
    }
    None
}

const fn compute_cache(core: CoreTag, subdivision_region: Option<Region>) -> ResolvedCache {
    let explicit_lang = if matches!(
        cmp_bytes(core.language().as_inner().as_bytes(), b"und"),
        Ordering::Equal
    ) {
        None
    } else {
        Some(core.language())
    };
    let explicit_script = match core.script() {
        Some(s) if !matches!(cmp_bytes(s.as_inner().as_bytes(), b"Zzzz"), Ordering::Equal) => {
            Some(s)
        }
        _ => None,
    };
    let explicit_region = match core.region() {
        Some(r) if !matches!(cmp_bytes(r.as_inner().as_bytes(), b"ZZ"), Ordering::Equal) => Some(r),
        _ => None,
    };

    // Bare `und` with no script, region, or subdivision clues remains explicitly `Unknown`.
    if explicit_lang.is_none()
        && explicit_script.is_none()
        && explicit_region.is_none()
        && subdivision_region.is_none()
    {
        return ResolvedCache {
            script: Resolution::Unknown,
            region: Resolution::Unknown,
            subdivision_region: None,
        };
    }

    let effective_region_hint = match explicit_region {
        Some(r) => Some(r),
        None => subdivision_region,
    };
    let inferred = if explicit_script.is_some() && effective_region_hint.is_some() {
        None
    } else {
        find_likely_triple(explicit_lang, explicit_script, effective_region_hint)
    };

    let script = match explicit_script {
        Some(s) => Resolution::Explicit(s),
        None => match inferred {
            Some((_, s, _)) => Resolution::Inferred(s),
            None => Resolution::Unknown,
        },
    };
    let region = match explicit_region {
        Some(r) => Resolution::Explicit(r),
        None => match subdivision_region {
            Some(r) => Resolution::Inferred(r),
            None => match inferred {
                Some((_, _, r)) => Resolution::Inferred(r),
                None => Resolution::Unknown,
            },
        },
    };

    ResolvedCache {
        script,
        region,
        subdivision_region,
    }
}

/// Computes `(effective_script, effective_region, sd_region_hint)` directly from a borrowed canonical tag for the internal knowledge matcher (zero copy).
pub(crate) fn resolve_tag_effective<T: ?Sized + HasCanonicalLanguageTag>(
    tag: &T,
) -> (Option<Script>, Option<Region>, Option<Region>) {
    let sd_region = extract_sd_region(tag);
    let cache = compute_cache(tag.core_tag(), sd_region);
    (
        cache.script.into_value(),
        cache.region.into_value(),
        cache.subdivision_region,
    )
}

/// Core triple carrying a construction-time CLDR 49.1 Likely Subtags inference cache (`Copy`, cache field marked `#[refine(opaque)]`).
#[derive(Debug, Copy, PureView, PureDrop, PureClone, PureEq, PureOrd, PureHash)]
pub struct ResolvedCoreTag {
    core: CoreTag,
    #[refine(opaque)]
    cache: ResolvedCache,
}

impl ResolvedCoreTag {
    /// Constructs a [`ResolvedCoreTag`] from a [`CoreTag`] with a one-time inference cache (`const fn`).
    #[must_use]
    pub const fn from_core_tag(core: CoreTag) -> Self {
        let cache = compute_cache(core, None);
        Self { core, cache }
    }

    /// Returns the underlying canonical [`CoreTag`].
    #[must_use]
    #[inline]
    pub const fn core_tag(&self) -> CoreTag {
        self.core
    }

    /// Returns the script resolution state in `O(1)` (explicit, inferred, or unknown).
    #[must_use]
    #[inline]
    pub const fn resolved_script(&self) -> Resolution<Script> {
        self.cache.script
    }

    /// Returns the region resolution state in `O(1)` (explicit, inferred, or unknown).
    #[must_use]
    #[inline]
    pub const fn resolved_region(&self) -> Resolution<Region> {
        self.cache.region
    }

    /// Returns the effective script in `O(1)` (explicit if present, otherwise inferred).
    #[must_use]
    #[inline]
    pub const fn effective_script(&self) -> Option<Script> {
        self.cache.script.copied()
    }

    /// Returns the effective region in `O(1)` (explicit if present, otherwise inferred).
    #[must_use]
    #[inline]
    pub const fn effective_region(&self) -> Option<Region> {
        self.cache.region.copied()
    }
}

impl From<CoreTag> for ResolvedCoreTag {
    #[inline]
    fn from(core: CoreTag) -> Self {
        Self::from_core_tag(core)
    }
}

impl From<ValidCoreTag> for ResolvedCoreTag {
    #[inline]
    fn from(core: ValidCoreTag) -> Self {
        Self::from_core_tag(core.into_inner())
    }
}

impl From<ResolvedCoreTag> for CoreTag {
    #[inline]
    fn from(resolved: ResolvedCoreTag) -> Self {
        resolved.core
    }
}

impl AsRef<CoreTag> for ResolvedCoreTag {
    #[inline]
    fn as_ref(&self) -> &CoreTag {
        &self.core
    }
}

impl Borrow<CoreTag> for ResolvedCoreTag {
    #[inline]
    fn borrow(&self) -> &CoreTag {
        &self.core
    }
}

impl Deref for ResolvedCoreTag {
    type Target = CoreTag;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.core
    }
}

impl fmt::Display for ResolvedCoreTag {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.core.fmt(f)
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl Serialize for ResolvedCoreTag {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.core.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de> Deserialize<'de> for ResolvedCoreTag {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        CoreTag::deserialize(deserializer).map(Self::from_core_tag)
    }
}

/// Full canonical language tag carrying a construction-time CLDR 49.1 Likely Subtags and `-u-sd-` subdivision region cache
/// (cache field marked `#[refine(opaque)]`; `#[refine(cross_carrier)]` enables symmetric cross-carrier comparisons;
/// logical `Eq`/`Ord`/`Hash` match the underlying [`LanguageTag`], with zero-allocation `Borrow<str>` and `Borrow<LanguageTagStr>` lookups).
#[derive(Debug, PureView, PureDrop, PureClone, PureEq, PureOrd, PureHash)]
#[refine(cross_carrier)]
pub struct ResolvedLanguageTag<C: HasView<View = str> = FixedAsciiStr<32>> {
    tag: LanguageTag<C>,
    #[refine(opaque)]
    cache: ResolvedCache,
}

impl<C: Copy + HasView<View = str> + PureClone> Copy for ResolvedLanguageTag<C> {}

impl<C: HasView<View = str>> ResolvedLanguageTag<C> {
    /// Constructs a [`ResolvedLanguageTag<C>`] from a canonical [`LanguageTag<C>`] with a one-time inference cache (incorporating `-u-sd-` subdivision context).
    #[must_use]
    pub fn from_language_tag(tag: LanguageTag<C>) -> Self {
        let sd_region = extract_sd_region(tag.as_view());
        let cache = compute_cache(tag.core_tag(), sd_region);
        Self { tag, cache }
    }

    /// Returns a reference to the underlying canonical [`LanguageTag<C>`].
    #[must_use]
    #[inline]
    pub const fn as_tag(&self) -> &LanguageTag<C> {
        &self.tag
    }

    /// Borrows the canonical [`LanguageTagStr`] view at zero cost.
    #[must_use]
    #[inline]
    pub fn as_tag_str(&self) -> &LanguageTagStr {
        self.tag.as_view()
    }

    /// Consumes the wrapper and returns the underlying canonical [`LanguageTag<C>`].
    #[must_use]
    #[inline]
    pub fn into_tag(self) -> LanguageTag<C> {
        self.tag
    }

    /// Returns the script resolution state in `O(1)` (explicit, inferred, or unknown).
    #[must_use]
    #[inline]
    pub const fn resolved_script(&self) -> Resolution<Script> {
        self.cache.script
    }

    /// Returns the region resolution state in `O(1)` (explicit, inferred, or unknown; uses `-u-sd-` hints when no explicit region is present).
    #[must_use]
    #[inline]
    pub const fn resolved_region(&self) -> Resolution<Region> {
        self.cache.region
    }

    /// Returns the region context hint derived from `-u-sd-` in `O(1)`, if the tag carries a valid `-u-sd-` subdivision code.
    #[must_use]
    #[inline]
    pub const fn subdivision_region_hint(&self) -> Option<Region> {
        self.cache.subdivision_region
    }

    /// Returns the effective script in `O(1)`.
    #[must_use]
    #[inline]
    pub const fn effective_script(&self) -> Option<Script> {
        self.cache.script.copied()
    }

    /// Returns the effective region in `O(1)`.
    #[must_use]
    #[inline]
    pub const fn effective_region(&self) -> Option<Region> {
        self.cache.region.copied()
    }
}

impl<C: HasView<View = str>> From<LanguageTag<C>> for ResolvedLanguageTag<C> {
    #[inline]
    fn from(tag: LanguageTag<C>) -> Self {
        Self::from_language_tag(tag)
    }
}

impl<C: HasView<View = str>> From<ValidLanguageTag<C>> for ResolvedLanguageTag<C> {
    #[inline]
    fn from(tag: ValidLanguageTag<C>) -> Self {
        Self::from_language_tag(tag.into_inner())
    }
}

impl<C: HasView<View = str>> From<ResolvedLanguageTag<C>> for LanguageTag<C> {
    #[inline]
    fn from(resolved: ResolvedLanguageTag<C>) -> Self {
        resolved.tag
    }
}

impl<C: HasView<View = str>> Deref for ResolvedLanguageTag<C> {
    type Target = LanguageTagStr;

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_tag_str()
    }
}

impl<C: HasView<View = str>> AsRef<LanguageTagStr> for ResolvedLanguageTag<C> {
    #[inline]
    fn as_ref(&self) -> &LanguageTagStr {
        self.as_tag_str()
    }
}

impl<C: HasView<View = str>> AsRef<str> for ResolvedLanguageTag<C> {
    #[inline]
    fn as_ref(&self) -> &str {
        self.tag.as_str()
    }
}

impl<C: HasView<View = str>> Borrow<LanguageTagStr> for ResolvedLanguageTag<C> {
    #[inline]
    fn borrow(&self) -> &LanguageTagStr {
        self.as_tag_str()
    }
}

impl<C: HasView<View = str>> Borrow<str> for ResolvedLanguageTag<C> {
    #[inline]
    fn borrow(&self) -> &str {
        self.tag.as_str()
    }
}

impl<C: HasView<View = str>> fmt::Display for ResolvedLanguageTag<C> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag.as_str())
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<C> Serialize for ResolvedLanguageTag<C>
where
    C: HasView<View = str>,
    LanguageTag<C>: Serialize,
{
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.tag.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de, C> Deserialize<'de> for ResolvedLanguageTag<C>
where
    C: HasView<View = str>,
    LanguageTag<C>: Deserialize<'de>,
{
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        LanguageTag::<C>::deserialize(deserializer).map(Self::from_language_tag)
    }
}
