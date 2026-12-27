//! CLDR 49.1 `parentLocales` lookup and zero-allocation vertical knowledge fallback chain [`KnowledgeFallbackIter`].

#![forbid(unsafe_code)]

use core::cmp::Ordering;
use core::iter::FusedIterator;

use fy_i18n_lang_tag_core::tag::HasCanonicalLanguageHeader;
use fy_i18n_lang_tag_core::{CoreTag, LanguageHeaderExt};

use crate::generated::parent_locales::PARENT_LOCALES;
use crate::resolve::likely::{core_tag_eq, maximize_core_tag};
use crate::validity::status::cmp_bytes;

/// Safety upper bound on fallback steps to prevent infinite loops on malformed data.
const MAX_FALLBACK_STEPS: u8 = 16;

/// Formats a [`CoreTag`] into a 17-byte stack buffer in `const fn` for binary search in `PARENT_LOCALES`.
const fn format_core_bytes(core: CoreTag) -> ([u8; 17], usize) {
    let mut buf = [0u8; 17];
    let mut pos = 0;

    let lang = core.language();
    let lb = lang.as_inner().as_bytes();
    let mut i = 0;
    while i < lb.len() {
        buf[pos] = lb[i];
        pos = pos.saturating_add(1);
        i = i.saturating_add(1);
    }

    if let Some(script) = core.script() {
        buf[pos] = b'-';
        pos = pos.saturating_add(1);
        let sb = script.as_inner().as_bytes();
        let mut j = 0;
        while j < sb.len() {
            buf[pos] = sb[j];
            pos = pos.saturating_add(1);
            j = j.saturating_add(1);
        }
    }

    if let Some(region) = core.region() {
        buf[pos] = b'-';
        pos = pos.saturating_add(1);
        let rb = region.as_inner().as_bytes();
        let mut k = 0;
        while k < rb.len() {
            buf[pos] = rb[k];
            pos = pos.saturating_add(1);
            k = k.saturating_add(1);
        }
    }

    (buf, pos)
}

const fn lookup_parent_str(kb: &[u8]) -> Option<&'static str> {
    let mut lo: usize = 0;
    let mut hi: usize = PARENT_LOCALES.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(PARENT_LOCALES[mid].0.as_bytes(), kb) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(PARENT_LOCALES[mid].1),
        }
    }
    None
}

/// Looks up the explicit CLDR 49.1 `parentLocales` parent for the given [`CoreTag`] (`const fn`).
///
/// Covers both classes of explicit UTS #35 §4.4 rules (returning `None` when no explicit override applies):
/// 1. Static `parentLocales` entries (e.g. `zh-Hant-MO` -> `zh-Hant-HK`, `zh-Hant` -> `und`, `en-AT` -> `en-150`,
///    `en-150` -> `en-001`, `es-AR` -> `es-419`, `pt-AO` -> `pt-PT`, `sr-Latn` -> `und`, `nb` -> `no`, `hi-Latn` -> `en-IN`);
/// 2. The UTS #35 §4.4 `localeRules="nonlikelyScript"` rule: any regionless `lang-Script` whose explicit script
///    differs from the language's default script (e.g. `ru-Latn`, `ja-Latn`, `zh-Latn`, `en-Cyrl`) has explicit parent
///    `und`, never falling back across scripts to the default-script language.
#[must_use]
pub const fn parent_locale(core: CoreTag) -> Option<CoreTag> {
    let (buf, len) = format_core_bytes(core);
    let (key, _) = buf.split_at(len);
    if let Some(parent_str) = lookup_parent_str(key) {
        return match CoreTag::parse(parent_str) {
            Ok(p) => Some(p),
            Err(_) => None,
        };
    }

    // UTS #35 §4.4 `localeRules="nonlikelyScript"`:
    // Any regionless `lang-Script` not listed above with non-`und` language and non-default script has parent `und`.
    if let Some(script) = core.script()
        && core.region().is_none()
        && !matches!(
            cmp_bytes(core.language().as_inner().as_bytes(), b"und"),
            Ordering::Equal
        )
    {
        let likely = maximize_core_tag(CoreTag::new(core.language(), None, None));
        if let Some(default_script) = likely.script()
            && !matches!(
                cmp_bytes(
                    script.as_inner().as_bytes(),
                    default_script.as_inner().as_bytes(),
                ),
                Ordering::Equal
            )
        {
            return Some(CoreTag::UND);
        }
    }

    None
}

/// Computes the canonical CLDR fallback key form for a [`CoreTag`] (`const fn`):
/// - Strips undetermined sentinels `Zzzz` / `ZZ`;
/// - If `und` carries a script or region clue (e.g. `und-TW`), resolves the primary language via `likelySubtags`;
/// - Strips the script only when the effective script matches **both** the language's own default script and
///   the script inferred for `(lang, region)` without a script (e.g. `zh-Hans-CN` -> `zh-CN`, `en-Latn-GB` -> `en-GB`),
///   ensuring `zh-Hant-MO` retains `Hant` to match `parentLocales` while `zh-Hans-TW` / `sr-Cyrl-ME` keep their
///   explicit script and never fall back to the opposite-script `zh-TW` / `sr-ME`.
pub(crate) const fn normalize_cldr_fallback_key(core: CoreTag) -> CoreTag {
    let clean_script = match core.script() {
        Some(s) if !matches!(cmp_bytes(s.as_inner().as_bytes(), b"Zzzz"), Ordering::Equal) => {
            Some(s)
        }
        _ => None,
    };
    let clean_region = match core.region() {
        Some(r) if !matches!(cmp_bytes(r.as_inner().as_bytes(), b"ZZ"), Ordering::Equal) => Some(r),
        _ => None,
    };
    let cleaned = CoreTag::new(core.language(), clean_script, clean_region);

    let (eff_lang, eff_script, eff_region) = if matches!(
        cmp_bytes(cleaned.language().as_inner().as_bytes(), b"und"),
        Ordering::Equal
    ) {
        if clean_script.is_none() && clean_region.is_none() {
            return CoreTag::UND;
        }
        let max = maximize_core_tag(cleaned);
        if matches!(
            cmp_bytes(max.language().as_inner().as_bytes(), b"und"),
            Ordering::Equal
        ) {
            return cleaned;
        }
        (max.language(), max.script(), clean_region)
    } else {
        let s = match clean_script {
            Some(sc) => Some(sc),
            None => maximize_core_tag(cleaned).script(),
        };
        (cleaned.language(), s, clean_region)
    };

    let keep_script = match eff_script {
        Some(s) => {
            let lang_default = maximize_core_tag(CoreTag::new(eff_lang, None, None)).script();
            let region_implied =
                maximize_core_tag(CoreTag::new(eff_lang, None, eff_region)).script();
            let matches_lang_default = match lang_default {
                Some(ds) => matches!(
                    cmp_bytes(s.as_inner().as_bytes(), ds.as_inner().as_bytes()),
                    Ordering::Equal
                ),
                None => false,
            };
            let matches_region_implied = match region_implied {
                Some(rs) => matches!(
                    cmp_bytes(s.as_inner().as_bytes(), rs.as_inner().as_bytes()),
                    Ordering::Equal
                ),
                None => false,
            };
            if matches_lang_default && matches_region_implied {
                None
            } else {
                Some(s)
            }
        }
        None => None,
    };

    CoreTag::new(eff_lang, keep_script, eff_region)
}

/// Computes the direct next parent node for a [`CoreTag`] along the CLDR 49.1 knowledge fallback chain (`const fn`).
pub(crate) const fn step_knowledge_parent(current: CoreTag) -> Option<CoreTag> {
    if core_tag_eq(current, CoreTag::UND) {
        return None;
    }
    if let Some(explicit_parent) = parent_locale(current) {
        return Some(explicit_parent);
    }
    if current.region().is_some() {
        Some(CoreTag::new(current.language(), current.script(), None))
    } else if current.script().is_some() {
        Some(CoreTag::new(current.language(), None, None))
    } else {
        Some(CoreTag::UND)
    }
}

/// Zero-allocation iterator over the CLDR 49.1 vertical knowledge fallback chain (`Clone` + [`FusedIterator`]).
///
/// Iteration contract:
/// 1. First yields the original canonical core triple (so exact keys like `zh-TW` or `zh-Hans-CN` are never skipped);
/// 2. If it differs from the CLDR standard fallback key (e.g. `zh-TW` -> `zh-Hant-TW`, `en-Latn-GB` -> `en-GB`),
///    yields the CLDR standard fallback key next;
/// 3. Then steps strictly along CLDR 49.1 `parentLocales` (including `nonlikelyScript` rules) and progressive
///    subtag truncation down to the terminal `und`; includes trailing `und` by default, which can be disabled
///    via [`with_und_fallback(false)`](Self::with_und_fallback).
#[derive(Debug, Clone)]
pub struct KnowledgeFallbackIter {
    first_exact: Option<CoreTag>,
    current: Option<CoreTag>,
    steps_taken: u8,
    include_und: bool,
}

impl KnowledgeFallbackIter {
    #[must_use]
    const fn from_core(core: CoreTag) -> Self {
        let cldr_key = normalize_cldr_fallback_key(core);
        if core_tag_eq(core, cldr_key) {
            Self {
                first_exact: None,
                current: Some(cldr_key),
                steps_taken: 0,
                include_und: true,
            }
        } else {
            Self {
                first_exact: Some(core),
                current: Some(cldr_key),
                steps_taken: 0,
                include_und: true,
            }
        }
    }

    /// Configures whether the trailing root fallback [`CoreTag::UND`] is emitted (default `true`; if the starting tag is itself `und`, it is still yielded once).
    #[must_use]
    #[inline]
    pub const fn with_und_fallback(mut self, include_und: bool) -> Self {
        self.include_und = include_und;
        self
    }
}

impl Iterator for KnowledgeFallbackIter {
    type Item = CoreTag;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(exact) = self.first_exact.take() {
            if !self.include_und
                && let Some(cur) = self.current
                && core_tag_eq(cur, CoreTag::UND)
            {
                self.current = None;
            }
            return Some(exact);
        }
        let cur = self.current?;
        if self.steps_taken >= MAX_FALLBACK_STEPS {
            self.current = None;
            return None;
        }
        self.steps_taken = self.steps_taken.saturating_add(1);
        let next_parent = step_knowledge_parent(cur);
        self.current = match next_parent {
            Some(p) if !self.include_und && core_tag_eq(p, CoreTag::UND) => None,
            other => other,
        };
        Some(cur)
    }
}

impl FusedIterator for KnowledgeFallbackIter {}

/// Constructs a CLDR 49.1 vertical knowledge fallback chain for any canonical [`CoreTag`] (zero allocation, `const fn`).
#[must_use]
#[inline]
pub const fn knowledge_fallback_chain_core_tag(core: CoreTag) -> KnowledgeFallbackIter {
    KnowledgeFallbackIter::from_core(core)
}

/// Constructs a CLDR 49.1 vertical knowledge fallback chain for any canonical language ID or full language tag (any carrier or outer `Subset`, zero allocation).
#[must_use]
#[inline]
pub fn knowledge_fallback_chain<T: ?Sized + HasCanonicalLanguageHeader>(
    tag: &T,
) -> KnowledgeFallbackIter {
    KnowledgeFallbackIter::from_core(tag.core_tag())
}
