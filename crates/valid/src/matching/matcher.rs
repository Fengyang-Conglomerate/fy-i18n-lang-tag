//! CLDR 49.1 knowledge-based matcher [`KnowledgeMatcher`] and strongly typed hierarchical score [`KnowledgeScore`].

#![forbid(unsafe_code)]

use core::cmp::Ordering;

use fy_refine::pure::view::HasView;

use fy_i18n_lang_tag_core::tag::HasCanonicalLanguageTag;
use fy_i18n_lang_tag_core::{
    CoreTag, ExtensionMatchScore, Language, LanguageHeaderExt, LanguageMatcher, MatchResult,
    RefinedStrExt, Region, Script, VariantMatchScore, parse_language, parse_region, parse_script,
};

use crate::generated::aliases::{LANGUAGE_ALIASES, SCRIPT_ALIASES, TERRITORY_ALIASES};
use crate::resolve::{
    ResolvedCoreTag, ResolvedLanguageTag, maximize_core_tag, resolve_tag_effective,
};
use crate::validity::status::cmp_bytes;

use super::fallback::{normalize_cldr_fallback_key, step_knowledge_parent};

/// Primary language match tier (strictly ordered from weakest to strongest).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KnowledgeLanguageMatch {
    /// Related via direct CLDR `parentLocales` language-family inheritance (e.g. `nb` <-> `no`, `nn` <-> `no`, `hi-Latn` -> `en-IN`).
    ParentLocaleFamily = 1,
    /// Equivalent after CLDR `languageAlias` normalization or `und` clue resolution (e.g. `iw` == `he`, `cmn` == `zh`, `und-US` <-> `en-US`).
    AliasEquivalent = 2,
    /// Canonical primary language subtags are literally equal and resolve to the same effective language (e.g. `zh` == `zh`).
    Exact = 3,
}

/// Script match tier (strictly ordered from weakest to strongest, based on explicit or `likelySubtags`-inferred effective scripts).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KnowledgeScriptMatch {
    /// Both effective scripts are known and differ (e.g. `zh-TW` implying `Hant` vs. `zh-CN` implying `Hans`).
    Mismatch = 0,
    /// At least one effective script is unknown (e.g. bare `und` or an unlisted language).
    Unknown = 1,
    /// Both sides share the same effective script (e.g. `zh-TW` <-> `zh-Hant`, `zh-CN` <-> `zh`, `en-GB` <-> `en`).
    EffectiveMatch = 2,
}

/// Region match tier (strictly ordered from weakest to strongest, combining explicit regions, `-u-sd-` subdivision hints, `likelySubtags`, and `parentLocales` affinity).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KnowledgeRegionMatch {
    /// Both sides explicitly specify different regions with no shared regional parent (e.g. `en-GB` vs. `en-US`).
    Different,
    /// At least one effective region is unknown (e.g. bare `und`).
    Unknown,
    /// Effective regions differ, but at least one side did not explicitly specify a conflicting region (e.g. requesting `en-GB` against generic `en`).
    OneSideRegionUnspecified,
    /// Both sides share a regional ancestor in CLDR `parentLocales` (e.g. `en-GB` <-> `en-AU` under `en-001`,
    /// `en-AT` <-> `en-DE` under `en-150`, `es-AR` <-> `es-MX` under `es-419`); smaller total hop count ranks higher.
    SameParentRegion {
        /// Sum of hops from each side to their nearest common regional parent (minimum 2; smaller is better).
        distance: u8,
    },
    /// One side is a direct regional ancestor of the other in the CLDR `parentLocales` tree (e.g. `zh-MO` -> `zh-Hant-HK`,
    /// `es-AR` -> `es-419`, `en-AT` -> `en-150` -> `en-001`, `pt-AO` -> `pt-PT`); smaller hop count ranks higher.
    ParentLocaleRegion {
        /// Direct ancestor hop count (minimum 1; smaller is better).
        distance: u8,
    },
    /// One side specifies a region explicitly while the other infers the same effective region via `likelySubtags` or `-u-sd-`
    /// (e.g. `zh` <-> `zh-CN`, `zh-TW` <-> `zh-Hant`, `en-u-sd-gbsct` <-> `en-GB`).
    InferredMatch,
    /// Regions match identically (either both explicitly specify the same canonical region such as `zh-TW` <-> `zh-Hant-TW`,
    /// or both omit region and resolve to the same effective region such as `en` <-> `en`, `zh` <-> `zh`).
    ///
    /// Grouping both-implicit-same-default with both-explicit-equal at the top tier ensures that under
    /// `BestOverallScore` across preferences, a secondary preference with an explicit region never outranks a concise exact primary preference.
    Match,
}

impl KnowledgeRegionMatch {
    #[inline]
    const fn rank_key(self) -> (u8, u8) {
        match self {
            Self::Different => (0, 0),
            Self::Unknown => (1, 0),
            Self::OneSideRegionUnspecified => (2, 0),
            Self::SameParentRegion { distance } => (3, u8::MAX.saturating_sub(distance)),
            Self::ParentLocaleRegion { distance } => (4, u8::MAX.saturating_sub(distance)),
            Self::InferredMatch => (5, 0),
            Self::Match => (6, 0),
        }
    }
}

impl PartialOrd for KnowledgeRegionMatch {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for KnowledgeRegionMatch {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank_key().cmp(&other.rank_key())
    }
}

/// Hierarchical CLDR 49.1 knowledge match score (ordered strictly by `script -> language -> region -> variants -> extensions -> exact_core_match`, preventing cross-layer inversions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KnowledgeScore {
    /// Script match tier (highest priority so cross-script mismatches never outrank same-script regional affinity).
    pub script: KnowledgeScriptMatch,
    /// Primary language match tier (exact > alias/inferred equivalent > `parentLocales` family).
    pub language: KnowledgeLanguageMatch,
    /// Regional affinity tier (including `parentLocales` ancestor/sibling groups, `-u-sd-` subdivision hints, and `likelySubtags`).
    pub region: KnowledgeRegionMatch,
    /// Variant set match score.
    pub variants: VariantMatchScore,
    /// Extension and private-use extension match score.
    pub extensions: ExtensionMatchScore,
    /// Final tie-breaker when raw canonical core triples are literally identical (e.g. requesting `zh-TW` prefers `zh-TW` over `zh-Hant-TW`).
    pub exact_core_match: bool,
}

/// Language tag matcher backed by CLDR 49.1 `likelySubtags`, `parentLocales`, and alias knowledge (`no_std`, zero heap allocation).
///
/// Implements [`LanguageMatcher`] for all common combinations:
/// 1. Any canonical tag implementing [`HasCanonicalLanguageTag`] (including `LanguageId`, `LanguageTag`, `ValidLanguageTag`, and nested `Subset`);
/// 2. [`ResolvedLanguageTag<C>`] (both-cached hot path and cross-type combinations with uncached canonical tags, directly reusing `#[refine(opaque)]` construction-time caches);
/// 3. [`ResolvedCoreTag`] (zero-recomputation hot path).
///
/// Because Rust coherence rules prevent implementing [`LanguageMatcher`] for upstream [`CoreTag`] alongside the
/// blanket [`HasCanonicalLanguageTag`] impl, bare [`CoreTag`] values are matched via the zero-allocation direct methods
/// [`score_core_tag`](Self::score_core_tag) and [`select_best_core_tag`](Self::select_best_core_tag).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KnowledgeMatcher {
    allow_script_mismatch: bool,
    ignore_extensions: bool,
}

impl KnowledgeMatcher {
    /// Constructs a default CLDR 49.1 knowledge matcher (rejects effective script mismatches and scores extensions).
    #[must_use]
    #[inline]
    pub const fn new() -> Self {
        Self {
            allow_script_mismatch: false,
            ignore_extensions: false,
        }
    }

    /// Configures whether tags with different effective scripts may still match at a lower tier (default `false`).
    #[must_use]
    #[inline]
    pub const fn with_allow_script_mismatch(mut self, allow: bool) -> Self {
        self.allow_script_mismatch = allow;
        self
    }

    /// Configures whether standard and private-use extension differences are ignored during scoring (default `false`).
    #[must_use]
    #[inline]
    pub const fn with_ignore_extensions(mut self, ignore: bool) -> Self {
        self.ignore_extensions = ignore;
        self
    }

    /// Returns whether effective script mismatches are allowed to match at a lower tier.
    #[must_use]
    #[inline]
    pub const fn allows_script_mismatch(&self) -> bool {
        self.allow_script_mismatch
    }

    /// Returns whether extension differences are ignored during scoring.
    #[must_use]
    #[inline]
    pub const fn ignores_extensions(&self) -> bool {
        self.ignore_extensions
    }

    /// Scores two [`CoreTag`] values directly using CLDR 49.1 knowledge (for repeated negotiation against the same candidate set, prefer pre-building [`ResolvedCoreTag`]).
    #[must_use]
    pub fn score_core_tag(&self, requested: CoreTag, available: CoreTag) -> Option<KnowledgeScore> {
        let req_snap = SideSnapshot::from_core(requested);
        let avail_snap = SideSnapshot::from_core(available);
        score_snapshots(
            *self,
            &req_snap,
            &avail_snap,
            VariantMatchScore::Exact,
            ExtensionMatchScore::Exact,
        )
    }

    /// Selects the best CLDR 49.1 knowledge match from a [`CoreTag`] slice without heap allocation (ties prefer the smaller index).
    #[must_use]
    pub fn select_best_core_tag<'a>(
        &self,
        requested: CoreTag,
        available: &'a [CoreTag],
    ) -> Option<MatchResult<'a, CoreTag, KnowledgeScore>> {
        let req_snap = SideSnapshot::from_core(requested);
        let mut best: Option<MatchResult<'a, CoreTag, KnowledgeScore>> = None;
        for (idx, candidate) in available.iter().enumerate() {
            let avail_snap = SideSnapshot::from_core(*candidate);
            let Some(score) = score_snapshots(
                *self,
                &req_snap,
                &avail_snap,
                VariantMatchScore::Exact,
                ExtensionMatchScore::Exact,
            ) else {
                continue;
            };
            let is_better = match best {
                Some(ref cur) => score > cur.score,
                None => true,
            };
            if is_better {
                best = Some(MatchResult {
                    candidate,
                    candidate_index: idx,
                    score,
                });
            }
        }
        best
    }
}

impl Default for KnowledgeMatcher {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Internal lightweight alias reduction and affinity scoring kernel (stack-only, zero allocation)
// ============================================================================

fn lookup_simple_lang_alias(lang: &str) -> Option<&'static str> {
    let lb = lang.as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = LANGUAGE_ALIASES.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(LANGUAGE_ALIASES[mid].0.as_bytes(), lb) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(LANGUAGE_ALIASES[mid].1),
        }
    }
    None
}

fn canonical_primary_lang(lang: Language) -> (Language, Option<Script>, Option<Region>) {
    let Some(rep) = lookup_simple_lang_alias(lang.as_str()) else {
        return (lang, None, None);
    };
    let mut parts = rep.split('-');
    let new_lang = parts
        .next()
        .and_then(|s| parse_language(s).ok())
        .unwrap_or(lang);
    let mut bonus_script = None;
    let mut bonus_region = None;
    for seg in parts {
        if seg.len() == 4 && seg.as_bytes()[0].is_ascii_alphabetic() {
            bonus_script = parse_script(seg).ok();
        } else if (seg.len() == 2 && seg.as_bytes()[0].is_ascii_alphabetic())
            || (seg.len() == 3 && seg.as_bytes()[0].is_ascii_digit())
        {
            bonus_region = parse_region(seg).ok();
        }
    }
    (new_lang, bonus_script, bonus_region)
}

fn canonical_script(script: Script) -> Script {
    let bytes = script.as_inner().as_bytes();
    for (from, to) in SCRIPT_ALIASES {
        if from.as_slice() == bytes
            && let Ok(s) = core::str::from_utf8(to)
            && let Ok(parsed) = parse_script(s)
        {
            return parsed;
        }
    }
    script
}

/// Reduces deprecated region codes using UTS #35 Territory Exception (supports single and multi-target aliases such as `sr-CS` -> `RS`, `hy-SU` -> `AM`).
fn canonical_region_for(lang: Language, script: Option<Script>, region: Region) -> Region {
    let rb = region.as_str().as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = TERRITORY_ALIASES.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(TERRITORY_ALIASES[mid].0.as_bytes(), rb) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => {
                let reps = TERRITORY_ALIASES[mid].1;
                let chosen = if reps.len() == 1 {
                    reps[0]
                } else {
                    let likely = maximize_core_tag(CoreTag::new(lang, script, None));
                    let likely_region = likely.region();
                    let likely_r = likely_region.as_ref().map(RefinedStrExt::as_str);
                    reps.iter()
                        .copied()
                        .find(|&r| Some(r) == likely_r)
                        .unwrap_or(reps[0])
                };
                if let Ok(r) = parse_region(chosen) {
                    return r;
                }
                return region;
            }
        }
    }
    region
}

/// Normalized snapshot of one matching side (unifies uncached `CoreTag` with cached `ResolvedCoreTag` / `ResolvedLanguageTag`).
#[derive(Clone, Copy)]
struct SideSnapshot {
    raw_core: CoreTag,
    canon_lang: Language,
    explicit_region: Option<Region>,
    eff_script: Option<Script>,
    eff_region: Option<Region>,
    cldr_key: CoreTag,
}

impl SideSnapshot {
    fn from_resolved(
        core: CoreTag,
        eff_script: Option<Script>,
        eff_region: Option<Region>,
        subdivision_region: Option<Region>,
    ) -> Self {
        let (mut canon_lang, bonus_script, bonus_region) = canonical_primary_lang(core.language());
        let explicit_script = core
            .script()
            .filter(|s| s.as_str() != "Zzzz")
            .or(bonus_script)
            .map(canonical_script);
        let raw_explicit_region = core
            .region()
            .filter(|r| r.as_str() != "ZZ")
            .or(bonus_region);
        let explicit_region =
            raw_explicit_region.map(|r| canonical_region_for(canon_lang, explicit_script, r));
        let canon_sd_region =
            subdivision_region.map(|r| canonical_region_for(canon_lang, explicit_script, r));

        // If primary language is `und` with a script, region, or `-u-sd-` clue (e.g. `und-US`, `und-TW`), resolve the actual language via `likelySubtags`.
        let und_with_clue = canon_lang.as_str() == "und"
            && (explicit_script.is_some()
                || explicit_region.is_some()
                || canon_sd_region.is_some());

        let region_changed = raw_explicit_region != explicit_region;
        let lang_or_bonus_changed =
            canon_lang != core.language() || bonus_script.is_some() || bonus_region.is_some();

        let (final_script, final_region) = if und_with_clue {
            let region_hint = explicit_region.or(canon_sd_region);
            let max = maximize_core_tag(CoreTag::new(canon_lang, explicit_script, region_hint));
            canon_lang = max.language();
            (
                explicit_script.or(max.script()).map(canonical_script),
                region_hint
                    .or(max.region())
                    .map(|r| canonical_region_for(canon_lang, explicit_script, r)),
            )
        } else if lang_or_bonus_changed || region_changed {
            // When language/region alias substitution occurs (e.g. `iw` -> `he`, `cmn-u-sd-twtpe` -> `zh-Hant-TW`, `sr-CS` -> `sr-RS`),
            // preserve the `-u-sd-` subdivision region hint while recomputing effective script and region.
            let region_hint = explicit_region.or(canon_sd_region);
            let canon_core = CoreTag::new(canon_lang, explicit_script, region_hint);
            let max = maximize_core_tag(canon_core);
            (
                explicit_script.or(max.script()).map(canonical_script),
                region_hint
                    .or(max.region())
                    .map(|r| canonical_region_for(canon_lang, explicit_script, r)),
            )
        } else {
            (
                eff_script.map(canonical_script),
                eff_region.map(|r| canonical_region_for(canon_lang, explicit_script, r)),
            )
        };

        let cldr_key = normalize_cldr_fallback_key(CoreTag::new(
            canon_lang,
            explicit_script.or(final_script),
            explicit_region.or(final_region),
        ));

        Self {
            raw_core: core,
            canon_lang,
            explicit_region,
            eff_script: final_script,
            eff_region: final_region,
            cldr_key,
        }
    }

    fn from_core(core: CoreTag) -> Self {
        let resolved = ResolvedCoreTag::from_core_tag(core);
        Self::from_resolved(
            core,
            resolved.effective_script(),
            resolved.effective_region(),
            None,
        )
    }
}

/// Collects up to 8 upward ancestors of a CLDR fallback key (fixed stack array, zero allocation).
fn collect_ancestors(start: CoreTag) -> ([Option<CoreTag>; 8], usize) {
    let mut arr = [None; 8];
    let mut len = 0usize;
    let mut cur = start;
    while len < arr.len() {
        arr[len] = Some(cur);
        len = len.saturating_add(1);
        let Some(next) = step_knowledge_parent(cur) else {
            break;
        };
        if next.language().as_str() == "und" {
            break;
        }
        cur = next;
    }
    (arr, len)
}

fn match_language(
    req: &SideSnapshot,
    req_anc: &[Option<CoreTag>],
    avail: &SideSnapshot,
    avail_anc: &[Option<CoreTag>],
) -> Option<KnowledgeLanguageMatch> {
    if req.canon_lang == avail.canon_lang {
        if req.raw_core.language() == avail.raw_core.language() {
            return Some(KnowledgeLanguageMatch::Exact);
        }
        return Some(KnowledgeLanguageMatch::AliasEquivalent);
    }
    // Check for direct language-family inheritance in CLDR `parentLocales` (e.g. `nb` -> `no`, `hi-Latn` -> `en-IN`).
    let req_reaches_avail = req_anc
        .iter()
        .flatten()
        .skip(1)
        .any(|a| a.language() == avail.canon_lang);
    let avail_reaches_req = avail_anc
        .iter()
        .flatten()
        .skip(1)
        .any(|a| a.language() == req.canon_lang);
    if req_reaches_avail || avail_reaches_req {
        return Some(KnowledgeLanguageMatch::ParentLocaleFamily);
    }
    None
}

fn match_script(req: &SideSnapshot, avail: &SideSnapshot) -> KnowledgeScriptMatch {
    match (req.eff_script, avail.eff_script) {
        (Some(rs), Some(as_)) if rs == as_ => KnowledgeScriptMatch::EffectiveMatch,
        (Some(_), Some(_)) => KnowledgeScriptMatch::Mismatch,
        _ => KnowledgeScriptMatch::Unknown,
    }
}

#[allow(clippy::cast_possible_truncation)]
fn match_region(
    req: &SideSnapshot,
    req_anc: &[Option<CoreTag>],
    avail: &SideSnapshot,
    avail_anc: &[Option<CoreTag>],
) -> KnowledgeRegionMatch {
    if let (Some(rr), Some(ar)) = (req.explicit_region, avail.explicit_region)
        && rr == ar
    {
        return KnowledgeRegionMatch::Match;
    }

    match (req.eff_region, avail.eff_region) {
        (Some(rr), Some(ar)) if rr == ar => {
            if req.explicit_region.is_none() && avail.explicit_region.is_none() {
                return KnowledgeRegionMatch::Match;
            }
            return KnowledgeRegionMatch::InferredMatch;
        }
        (None, _) | (_, None) => return KnowledgeRegionMatch::Unknown,
        (Some(_), Some(_)) => {}
    }

    // 1. Direct regional parent-child relation: one side appears on the other's regional `parentLocales`
    //    ancestor chain with the same canonical primary language (preventing `hi-Latn-US` from falsely
    //    matching `hi-Latn-IN` as `ParentLocaleRegion` through `en-IN`).
    let mut best_direct: Option<u8> = None;
    if avail.explicit_region.is_some() {
        for (dist, anc) in req_anc.iter().flatten().enumerate().skip(1) {
            if anc.language() == avail.canon_lang
                && anc.region().is_some()
                && anc.region() == avail.explicit_region
            {
                let d = dist.min(usize::from(u8::MAX)) as u8;
                best_direct = Some(best_direct.map_or(d, |cur| cur.min(d)));
                break;
            }
        }
    }
    if req.explicit_region.is_some() {
        for (dist, anc) in avail_anc.iter().flatten().enumerate().skip(1) {
            if anc.language() == req.canon_lang
                && anc.region().is_some()
                && anc.region() == req.explicit_region
            {
                let d = dist.min(usize::from(u8::MAX)) as u8;
                best_direct = Some(best_direct.map_or(d, |cur| cur.min(d)));
                break;
            }
        }
    }
    if let Some(distance) = best_direct {
        return KnowledgeRegionMatch::ParentLocaleRegion { distance };
    }

    // 2. Shared regional parent group (e.g. `en-GB` & `en-AU` under `en-001`, `en-AT` & `en-DE` under `en-150`, `es-AR` & `es-MX` under `es-419`).
    if req.explicit_region.is_some() && avail.explicit_region.is_some() {
        let mut best_shared: Option<u8> = None;
        for (rd, ra) in req_anc.iter().flatten().enumerate().skip(1) {
            if ra.region().is_none() {
                continue;
            }
            for (ad, aa) in avail_anc.iter().flatten().enumerate().skip(1) {
                if aa.region().is_none() {
                    continue;
                }
                if ra.region() == aa.region() && ra.language() == aa.language() {
                    let sum = rd.saturating_add(ad).min(usize::from(u8::MAX)) as u8;
                    best_shared = Some(best_shared.map_or(sum, |cur| cur.min(sum)));
                }
            }
        }
        if let Some(distance) = best_shared {
            return KnowledgeRegionMatch::SameParentRegion { distance };
        }
    }

    // 3. At least one side has no explicit region (e.g. `en-GB` vs. generic `en`, or `zh-MO` vs. generic `zh-Hant`).
    if req.explicit_region.is_none() || avail.explicit_region.is_none() {
        return KnowledgeRegionMatch::OneSideRegionUnspecified;
    }

    KnowledgeRegionMatch::Different
}

fn score_snapshots(
    matcher: KnowledgeMatcher,
    req: &SideSnapshot,
    avail: &SideSnapshot,
    variants: VariantMatchScore,
    extensions: ExtensionMatchScore,
) -> Option<KnowledgeScore> {
    let (req_anc_buf, req_anc_len) = collect_ancestors(req.cldr_key);
    let (avail_anc_buf, avail_anc_len) = collect_ancestors(avail.cldr_key);
    let req_anc = &req_anc_buf[..req_anc_len];
    let avail_anc = &avail_anc_buf[..avail_anc_len];

    let language = match_language(req, req_anc, avail, avail_anc)?;
    let script = match_script(req, avail);
    if !matcher.allow_script_mismatch && script == KnowledgeScriptMatch::Mismatch {
        return None;
    }
    let region = match_region(req, req_anc, avail, avail_anc);

    Some(KnowledgeScore {
        script,
        language,
        region,
        variants,
        extensions,
        exact_core_match: req.raw_core == avail.raw_core,
    })
}

fn score_tag_pair<R, A>(
    matcher: KnowledgeMatcher,
    req_tag: &R,
    req_snap: &SideSnapshot,
    avail_tag: &A,
    avail_snap: &SideSnapshot,
) -> Option<KnowledgeScore>
where
    R: ?Sized + HasCanonicalLanguageTag,
    A: ?Sized + HasCanonicalLanguageTag,
{
    let variants = VariantMatchScore::compare(req_tag.variant_list(), avail_tag.variant_list());
    let extensions = if matcher.ignore_extensions {
        ExtensionMatchScore::Exact
    } else {
        ExtensionMatchScore::compare(req_tag, avail_tag)
    };
    score_snapshots(matcher, req_snap, avail_snap, variants, extensions)
}

// ============================================================================
// `LanguageMatcher` implementations (canonical tags, both-sided and cross-type `ResolvedLanguageTag`
// cached hot paths, and `ResolvedCoreTag`; bare `CoreTag` uses `score_core_tag` / `select_best_core_tag`
// due to Rust orphan/coherence rules)
// ============================================================================

impl<R, A> LanguageMatcher<R, A> for KnowledgeMatcher
where
    R: ?Sized + HasCanonicalLanguageTag,
    A: ?Sized + HasCanonicalLanguageTag,
{
    type Score = KnowledgeScore;

    fn score(&self, requested: &R, available: &A) -> Option<Self::Score> {
        let (rs, rr, rsd) = resolve_tag_effective(requested);
        let (as_, ar, asd) = resolve_tag_effective(available);
        let req_snap = SideSnapshot::from_resolved(requested.core_tag(), rs, rr, rsd);
        let avail_snap = SideSnapshot::from_resolved(available.core_tag(), as_, ar, asd);
        score_tag_pair(*self, requested, &req_snap, available, &avail_snap)
    }
}

impl<CR, CA> LanguageMatcher<ResolvedLanguageTag<CR>, ResolvedLanguageTag<CA>> for KnowledgeMatcher
where
    CR: HasView<View = str>,
    CA: HasView<View = str>,
{
    type Score = KnowledgeScore;

    fn score(
        &self,
        requested: &ResolvedLanguageTag<CR>,
        available: &ResolvedLanguageTag<CA>,
    ) -> Option<Self::Score> {
        let req_tag = requested.as_tag_str();
        let avail_tag = available.as_tag_str();
        let req_snap = SideSnapshot::from_resolved(
            req_tag.core_tag(),
            requested.effective_script(),
            requested.effective_region(),
            requested.subdivision_region_hint(),
        );
        let avail_snap = SideSnapshot::from_resolved(
            avail_tag.core_tag(),
            available.effective_script(),
            available.effective_region(),
            available.subdivision_region_hint(),
        );
        score_tag_pair(*self, req_tag, &req_snap, avail_tag, &avail_snap)
    }
}

impl<R, CA> LanguageMatcher<R, ResolvedLanguageTag<CA>> for KnowledgeMatcher
where
    R: ?Sized + HasCanonicalLanguageTag,
    CA: HasView<View = str>,
{
    type Score = KnowledgeScore;

    fn score(&self, requested: &R, available: &ResolvedLanguageTag<CA>) -> Option<Self::Score> {
        let (rs, rr, rsd) = resolve_tag_effective(requested);
        let req_snap = SideSnapshot::from_resolved(requested.core_tag(), rs, rr, rsd);
        let avail_tag = available.as_tag_str();
        let avail_snap = SideSnapshot::from_resolved(
            avail_tag.core_tag(),
            available.effective_script(),
            available.effective_region(),
            available.subdivision_region_hint(),
        );
        score_tag_pair(*self, requested, &req_snap, avail_tag, &avail_snap)
    }
}

impl<CR, A> LanguageMatcher<ResolvedLanguageTag<CR>, A> for KnowledgeMatcher
where
    CR: HasView<View = str>,
    A: ?Sized + HasCanonicalLanguageTag,
{
    type Score = KnowledgeScore;

    fn score(&self, requested: &ResolvedLanguageTag<CR>, available: &A) -> Option<Self::Score> {
        let req_tag = requested.as_tag_str();
        let req_snap = SideSnapshot::from_resolved(
            req_tag.core_tag(),
            requested.effective_script(),
            requested.effective_region(),
            requested.subdivision_region_hint(),
        );
        let (as_, ar, asd) = resolve_tag_effective(available);
        let avail_snap = SideSnapshot::from_resolved(available.core_tag(), as_, ar, asd);
        score_tag_pair(*self, req_tag, &req_snap, available, &avail_snap)
    }
}

impl LanguageMatcher<ResolvedCoreTag, ResolvedCoreTag> for KnowledgeMatcher {
    type Score = KnowledgeScore;

    fn score(
        &self,
        requested: &ResolvedCoreTag,
        available: &ResolvedCoreTag,
    ) -> Option<Self::Score> {
        let req_snap = SideSnapshot::from_resolved(
            requested.core_tag(),
            requested.effective_script(),
            requested.effective_region(),
            None,
        );
        let avail_snap = SideSnapshot::from_resolved(
            available.core_tag(),
            available.effective_script(),
            available.effective_region(),
            None,
        );
        score_snapshots(
            *self,
            &req_snap,
            &avail_snap,
            VariantMatchScore::Exact,
            ExtensionMatchScore::Exact,
        )
    }
}
