//! CLDR 49.1 subtag validity status enum [`SubtagValidityStatus`] and read-only `const` binary-search queries.

#![forbid(unsafe_code)]

use core::cmp::Ordering;

use fy_i18n_lang_tag_core::RefinedStrExt;
use fy_i18n_lang_tag_core::subtag::{
    HasCanonicalLanguage, HasCanonicalRegion, HasCanonicalScript, HasCanonicalVariant,
};

use crate::generated::validity::{LANGUAGES, REGIONS, SCRIPTS, SUBDIVISIONS, VARIANTS};

/// Subtag registration status defined in Unicode CLDR `common/validity/*.xml` (faithful mapping of `idStatus`).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubtagValidityStatus {
    /// Standard registered subtag (`regular`).
    Regular,
    /// Special code with explicit CLDR semantics (`special`, e.g. `mul`/`zxx`/`mis`, `Zyyy`/`Zsye`, `XA`/`XB`).
    Special,
    /// Undetermined/unknown sentinel code (`unknown`, e.g. `und`, `Zzzz`, `ZZ`, `uszzzz`).
    Unknown,
    /// Macroregion code (`macroregion`, e.g. `001`, `419`, `EU`, `UN`).
    Macroregion,
    /// Deprecated code (`deprecated`; replace with modern code via `canonicalize`).
    Deprecated,
    /// Private-use range code (`private_use`, e.g. `qaa..=qtz`, `Qaaq..=Qabx`, `XC..=XZ`).
    PrivateUse,
    /// Reserved for future CLDR assignment (`reserved`).
    Reserved,
}

impl SubtagValidityStatus {
    #[inline]
    pub(crate) const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Regular,
            1 => Self::Special,
            2 => Self::Unknown,
            3 => Self::Macroregion,
            4 => Self::Deprecated,
            5 => Self::PrivateUse,
            _ => Self::Reserved,
        }
    }

    /// Returns `true` if this status satisfies the strict modern validity contract (`Regular | Special | Unknown | Macroregion`).
    #[must_use]
    #[inline]
    pub const fn is_valid_modern(self) -> bool {
        matches!(
            self,
            Self::Regular | Self::Special | Self::Unknown | Self::Macroregion
        )
    }
}

/// Packs a 2..=3-byte ASCII subtag into a 24-bit unsigned integer key.
///
/// Invariant: CLDR 49.1 `validity/language.xml` and `validity/region.xml` contain only 2..=3-byte
/// registered codes (no 5..=8-letter registered language codes), enforced at generation time by
/// `tools/cldr-gen`; any syntactically valid 5..=8-letter language subtag returns `None` here
/// (treated as unregistered).
#[inline]
const fn pack3(bytes: &[u8]) -> Option<u32> {
    if bytes.len() == 2 {
        Some(((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8))
    } else if bytes.len() == 3 {
        Some(((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8) | (bytes[2] as u32))
    } else {
        None
    }
}

#[inline]
const fn pack6(bytes: &[u8]) -> Option<u64> {
    if bytes.len() < 3 || bytes.len() > 6 {
        return None;
    }
    let mut val: u64 = 0;
    let mut i = 0;
    while i < 6 {
        let b = if i < bytes.len() { bytes[i] } else { 0 };
        val = (val << 8) | (b as u64);
        i = i.saturating_add(1);
    }
    Some(val)
}

#[inline]
const fn binary_search_packed3(table: &[u32], key24: u32) -> Option<SubtagValidityStatus> {
    let mut lo: usize = 0;
    let mut hi: usize = table.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        let entry = table[mid];
        let k = entry >> 8;
        if k < key24 {
            lo = mid.saturating_add(1);
        } else if k > key24 {
            hi = mid;
        } else {
            return Some(SubtagValidityStatus::from_code((entry & 0xFF) as u8));
        }
    }
    None
}

#[inline]
const fn binary_search_packed6(table: &[u64], key48: u64) -> Option<SubtagValidityStatus> {
    let mut lo: usize = 0;
    let mut hi: usize = table.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        let entry = table[mid];
        let k = entry >> 8;
        if k < key48 {
            lo = mid.saturating_add(1);
        } else if k > key48 {
            hi = mid;
        } else {
            return Some(SubtagValidityStatus::from_code((entry & 0xFF) as u8));
        }
    }
    None
}

#[inline]
pub(crate) const fn cmp_bytes(a: &[u8], b: &[u8]) -> Ordering {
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

/// Internal byte-level primary language validity status lookup (expects canonical lowercase ASCII).
#[must_use]
#[inline]
pub(crate) const fn language_status_bytes(bytes: &[u8]) -> Option<SubtagValidityStatus> {
    let Some(k) = pack3(bytes) else {
        return None;
    };
    binary_search_packed3(LANGUAGES, k)
}

/// Internal byte-level script validity status lookup (expects canonical 4-byte title-case ASCII).
#[must_use]
pub(crate) const fn script_status_bytes(bytes: &[u8]) -> Option<SubtagValidityStatus> {
    if bytes.len() != 4 {
        return None;
    }
    let mut lo: usize = 0;
    let mut hi: usize = SCRIPTS.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        let (code, st) = SCRIPTS[mid];
        match cmp_bytes(&code, bytes) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(SubtagValidityStatus::from_code(st)),
        }
    }
    None
}

/// Internal byte-level region validity status lookup (expects canonical uppercase 2-letter or 3-digit ASCII).
#[must_use]
#[inline]
pub(crate) const fn region_status_bytes(bytes: &[u8]) -> Option<SubtagValidityStatus> {
    let Some(k) = pack3(bytes) else {
        return None;
    };
    binary_search_packed3(REGIONS, k)
}

/// Internal byte-level variant validity status lookup (expects canonical lowercase ASCII).
#[must_use]
pub(crate) const fn variant_status_bytes(bytes: &[u8]) -> Option<SubtagValidityStatus> {
    let mut lo: usize = 0;
    let mut hi: usize = VARIANTS.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        let (code, st) = VARIANTS[mid];
        match cmp_bytes(code.as_bytes(), bytes) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(SubtagValidityStatus::from_code(st)),
        }
    }
    None
}

/// Internal byte-level subdivision code (`sd` / `rg`) validity status lookup (expects canonical lowercase ASCII).
#[must_use]
#[inline]
pub(crate) const fn subdivision_status_bytes(bytes: &[u8]) -> Option<SubtagValidityStatus> {
    let Some(k) = pack6(bytes) else {
        return None;
    };
    binary_search_packed6(SUBDIVISIONS, k)
}

/// Queries the CLDR 49.1 validity status of a canonical primary language subtag (any carrier or view; returns `None` if unregistered).
#[must_use]
#[inline]
pub fn language_validity_status(
    language: &(impl ?Sized + HasCanonicalLanguage),
) -> Option<SubtagValidityStatus> {
    language_status_bytes(language.as_str().as_bytes())
}

/// Queries the CLDR 49.1 validity status of a canonical script subtag (any carrier or view; returns `None` if unregistered).
#[must_use]
#[inline]
pub fn script_validity_status(
    script: &(impl ?Sized + HasCanonicalScript),
) -> Option<SubtagValidityStatus> {
    script_status_bytes(script.as_str().as_bytes())
}

/// Queries the CLDR 49.1 validity status of a canonical region subtag (any carrier or view; returns `None` if unregistered).
#[must_use]
#[inline]
pub fn region_validity_status(
    region: &(impl ?Sized + HasCanonicalRegion),
) -> Option<SubtagValidityStatus> {
    region_status_bytes(region.as_str().as_bytes())
}

/// Queries the CLDR 49.1 validity status of a canonical variant subtag (any carrier or view; returns `None` if unregistered).
#[must_use]
#[inline]
pub fn variant_validity_status(
    variant: &(impl ?Sized + HasCanonicalVariant),
) -> Option<SubtagValidityStatus> {
    variant_status_bytes(variant.as_str().as_bytes())
}

/// Queries the CLDR 49.1 validity status of a canonical lowercase subdivision code (e.g. `"usca"`, `"gbsct"`, `"uszzzz"`).
#[must_use]
#[inline]
pub const fn subdivision_validity_status(subdivision: &str) -> Option<SubtagValidityStatus> {
    subdivision_status_bytes(subdivision.as_bytes())
}
