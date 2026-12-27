//! UTS #35 Annex C semantic alias canonicalization (`canonicalize`) backed by CLDR 49.1 `supplementalMetadata.xml` and `bcp47/*.xml`.
//!
//! This module provides three explicit entry families:
//! 1. **Core triple canonicalization** ([`canonicalize_core_tag`]):
//!    applies language, script, and region (including Territory Exception) alias replacements to a compact [`CoreTag`];
//! 2. **Modern canonical tag canonicalization** (`canonicalize_language_tag*`):
//!    accepts any canonical [`HasCanonicalLanguageTag`], iteratively converges replacements strictly following
//!    UTS #35 Annex C precedence (multi-field `>= 2` -> single language `L` -> single script `S` ->
//!    single region `R` with Territory Exception -> single variant `V`), and canonicalizes `-u-`
//!    (including `-u-sd-`/`-u-rg-` and script aliases in `-u-dx-`/`-u-kr-`) and `-t-` (including recursive `tlang` canonicalization);
//! 3. **RFC 5646 BCP 47 legacy-compatible canonicalization** (`canonicalize_bcp47_language_tag*`):
//!    additionally applies grandfathered whole-tag replacements (e.g. `i-klingon` -> `tlh`, `i-enochian` -> `und-x-i-enochian`),
//!    `extlang` folding (e.g. `zh-cmn-TW` -> `zh-TW`, `zh-yue-HK` -> `yue-HK`), and standalone `x-...` -> `und-x-...`,
//!    rebasing any syntax error spans accurately back to the original input byte coordinates.
//!
//! Note: per UTS #35 Annex C `Processing LocaleIds` step 3, 2-letter `subdivisionAlias` targets
//! (e.g. `fi01` -> `ax`) are padded to `axzzzz` (which has `Unknown` status in CLDR `validity/subdivision.xml`,
//! valid for `-u-rg-`, whereas `-u-sd-` validation requires a `Regular` subdivision code; this is an inherent tension
//! between UTS #35 Annex C and §3.6.5.1).

#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
use alloc::string::String;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use core::cmp::Ordering;

use fy_i18n_lang_tag_core::tag::HasCanonicalLanguageTag;
use fy_i18n_lang_tag_core::{
    CapacityError, CoreTag, DiagnosticOrigin, FixedAsciiStr, Language, LanguageHeaderExt,
    LanguageTag, LanguageTagExt, ParseError, ParseErrorKind, RawLanguageIdStr, RefinedStrExt,
    Region, Script, TagError, TransformExtensionExt, UnicodeExtensionExt, Variant,
    from_bcp47_language_tag_fixed, parse_language, parse_language_tag_fixed, parse_region,
    parse_script, parse_variant,
};
#[cfg(feature = "alloc")]
use fy_i18n_lang_tag_core::{from_bcp47_language_tag_string, parse_language_tag_string};

use crate::generated::aliases::{
    BCP47_EXTLANG_PREFIXES, BCP47_LEGACY_RULES, ComplexLanguageAlias, LANGUAGE_ALIASES,
    MULTI_FIELD_LANGUAGE_ALIASES, SCRIPT_ALIASES, SINGLE_VARIANT_LANGUAGE_ALIASES,
    SUBDIVISION_ALIASES, TERRITORY_ALIASES, VARIANT_ALIASES,
};
use crate::generated::bcp47::{TRANSFORM_TYPE_ALIASES, UNICODE_TYPE_ALIASES};
use crate::resolve::maximize_core_tag;
use crate::validity::status::cmp_bytes;

// ============================================================================
// 1. O(log n) lookup primitives over sorted alias tables
// ============================================================================

fn lookup_str_pair(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    let kb = key.as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = table.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(table[mid].0.as_bytes(), kb) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(table[mid].1),
        }
    }
    None
}

fn lookup_script_alias(script: &[u8]) -> Option<&'static [u8; 4]> {
    if script.len() != 4 {
        return None;
    }
    for (from, to) in SCRIPT_ALIASES {
        if from.as_slice() == script {
            return Some(to);
        }
    }
    None
}

fn lookup_territory_alias(region: &str) -> Option<&'static [&'static str]> {
    let rb = region.as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = TERRITORY_ALIASES.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        match cmp_bytes(TERRITORY_ALIASES[mid].0.as_bytes(), rb) {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(TERRITORY_ALIASES[mid].1),
        }
    }
    None
}

fn lookup_ext_type_alias(
    table: &[(([u8; 2], &str), &'static str)],
    key: &[u8],
    val: &str,
) -> Option<&'static str> {
    if key.len() != 2 {
        return None;
    }
    let k2 = [key[0], key[1]];
    let vb = val.as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = table.len();
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        let ord =
            cmp_bytes(&table[mid].0.0, &k2).then_with(|| cmp_bytes(table[mid].0.1.as_bytes(), vb));
        match ord {
            Ordering::Less => lo = mid.saturating_add(1),
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(table[mid].1),
        }
    }
    None
}

// ============================================================================
// 2. UTS #35 Annex C `LanguageId` alias transformation core (unbounded with `alloc`; 128 stack slots + lossless overflow fallback in pure `no_std`)
// ============================================================================

#[cfg(feature = "alloc")]
struct VariantBag {
    items: Vec<Variant>,
}

#[cfg(feature = "alloc")]
impl VariantBag {
    const fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn len(&self) -> usize {
        self.items.len()
    }

    fn contains_str(&self, s: &str) -> bool {
        self.items.iter().any(|v| v.as_str() == s)
    }

    fn insert_unique(&mut self, v: Variant) -> bool {
        if self.contains_str(v.as_str()) {
            return true;
        }
        self.items.push(v);
        true
    }

    fn remove_str(&mut self, s: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|v| v.as_str() != s);
        self.items.len() != before
    }

    fn sort(&mut self) {
        self.items.sort_unstable();
    }

    fn iter(&self) -> impl Iterator<Item = Variant> + '_ {
        self.items.iter().copied()
    }

    fn iter_refs(&self) -> impl Iterator<Item = &Variant> + '_ {
        self.items.iter()
    }
}

#[cfg(not(feature = "alloc"))]
const MAX_STACK_VARIANTS: usize = 128;

#[cfg(not(feature = "alloc"))]
struct VariantBag {
    items: [Option<Variant>; MAX_STACK_VARIANTS],
    len: usize,
}

#[cfg(not(feature = "alloc"))]
impl VariantBag {
    const fn new() -> Self {
        Self {
            items: [None; MAX_STACK_VARIANTS],
            len: 0,
        }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn contains_str(&self, s: &str) -> bool {
        self.items[..self.len]
            .iter()
            .flatten()
            .any(|v| v.as_str() == s)
    }

    fn insert_unique(&mut self, v: Variant) -> bool {
        if self.contains_str(v.as_str()) {
            return true;
        }
        if self.len >= MAX_STACK_VARIANTS {
            return false;
        }
        self.items[self.len] = Some(v);
        self.len = self.len.saturating_add(1);
        true
    }

    fn remove_str(&mut self, s: &str) -> bool {
        let mut removed = false;
        let mut write = 0;
        for read in 0..self.len {
            if let Some(v) = self.items[read] {
                if v.as_str() == s {
                    removed = true;
                } else {
                    self.items[write] = Some(v);
                    write = write.saturating_add(1);
                }
            }
        }
        for slot in &mut self.items[write..self.len] {
            *slot = None;
        }
        self.len = write;
        removed
    }

    fn sort(&mut self) {
        let mut i = 1;
        while i < self.len {
            let mut j = i;
            while j > 0 {
                let prev = self.items[j.saturating_sub(1)];
                let cur = self.items[j];
                if cur < prev {
                    self.items.swap(j.saturating_sub(1), j);
                    j = j.saturating_sub(1);
                } else {
                    break;
                }
            }
            i = i.saturating_add(1);
        }
    }

    fn iter(&self) -> impl Iterator<Item = Variant> + '_ {
        self.items[..self.len].iter().flatten().copied()
    }

    fn iter_refs(&self) -> impl Iterator<Item = &Variant> + '_ {
        self.items[..self.len].iter().flatten()
    }
}

struct MutableLanguageId<'a> {
    lang: Language,
    script: Option<Script>,
    region: Option<Region>,
    variants: VariantBag,
    /// Used only in pure `no_std` when an extreme input carries > 128 variants; preserves the original sorted variant slice to avoid silent data loss.
    overflow_variants: Option<&'a str>,
    /// Original variants consumed by multi-field or single-variant language alias rules in pure `no_std` overflow mode (zero heap allocation).
    removed_overflow: [&'static str; 32],
    removed_overflow_len: usize,
}

impl<'a> MutableLanguageId<'a> {
    fn from_parts(core: CoreTag, variant_slice: Option<&'a str>) -> Self {
        let mut variants = VariantBag::new();
        let mut overflow = false;
        if let Some(vs) = variant_slice {
            for seg in vs.split('-') {
                if let Ok(v) = parse_variant(seg)
                    && !variants.insert_unique(v)
                {
                    overflow = true;
                    break;
                }
            }
            if overflow {
                variants = VariantBag::new();
            } else {
                variants.sort();
            }
        }
        Self {
            lang: core.language(),
            script: core.script(),
            region: core.region(),
            variants,
            overflow_variants: if overflow { variant_slice } else { None },
            removed_overflow: [""; 32],
            removed_overflow_len: 0,
        }
    }

    fn from_raw_tlang(tlang: &'a RawLanguageIdStr) -> Self {
        let s = tlang.as_str();
        let mut parts = s.split('-');
        let lang = parts
            .next()
            .and_then(|p| parse_language(p).ok())
            .unwrap_or(CoreTag::UND.language());
        let mut script = None;
        let mut region = None;
        let mut variants = VariantBag::new();
        let mut phase: u8 = 0;
        let mut first_var_offset: Option<usize> = None;
        let mut offset: usize = lang.as_str().len();
        let mut overflow = false;
        for seg in parts {
            offset = offset.saturating_add(1);
            if phase == 0 && seg.len() == 4 && seg.as_bytes()[0].is_ascii_alphabetic() {
                script = parse_script(seg).ok();
                phase = 1;
            } else if phase <= 1
                && ((seg.len() == 2 && seg.as_bytes()[0].is_ascii_alphabetic())
                    || (seg.len() == 3 && seg.as_bytes()[0].is_ascii_digit()))
            {
                region = parse_region(seg).ok();
                phase = 2;
            } else {
                if first_var_offset.is_none() {
                    first_var_offset = Some(offset);
                }
                if !overflow
                    && let Ok(v) = parse_variant(seg)
                    && !variants.insert_unique(v)
                {
                    overflow = true;
                }
                phase = 2;
            }
            offset = offset.saturating_add(seg.len());
        }
        let overflow_variants = if overflow {
            variants = VariantBag::new();
            first_var_offset.map(|start| &s[start..])
        } else {
            variants.sort();
            None
        };
        Self {
            lang,
            script,
            region,
            variants,
            overflow_variants,
            removed_overflow: [""; 32],
            removed_overflow_len: 0,
        }
    }

    fn is_removed_overflow(&self, s: &str) -> bool {
        self.removed_overflow[..self.removed_overflow_len].contains(&s)
    }

    fn has_variant(&self, s: &str) -> bool {
        if let Some(raw) = self.overflow_variants
            && !self.is_removed_overflow(s)
            && raw.split('-').any(|seg| seg == s)
        {
            return true;
        }
        self.variants.contains_str(s)
    }

    fn remove_variant(&mut self, s: &'static str) {
        let _ = self.variants.remove_str(s);
        if self.overflow_variants.is_some()
            && !self.is_removed_overflow(s)
            && self.removed_overflow_len < self.removed_overflow.len()
        {
            self.removed_overflow[self.removed_overflow_len] = s;
            self.removed_overflow_len = self.removed_overflow_len.saturating_add(1);
        }
    }

    /// Runs iterative UTS #35 Annex C `Processing LanguageIds` alias replacement with a dynamic convergence bound scaled by variant count for idempotence.
    fn canonicalize_aliases(&mut self) {
        let extra_budget = if self.overflow_variants.is_some() {
            32
        } else {
            self.variants.len().saturating_mul(2)
        };
        let max_passes = 8usize.saturating_add(extra_budget);
        for _ in 0..max_passes {
            if !self.apply_one_alias_pass() {
                break;
            }
        }
        self.variants.sort();
    }

    fn apply_complex_rule_list(&mut self, rules: &[ComplexLanguageAlias]) -> bool {
        for rule in rules {
            let lang_ok = rule.lang.is_empty() || self.lang.as_str() == rule.lang;
            let script_ok = rule.script.is_empty()
                || self.script.as_ref().map(RefinedStrExt::as_str) == Some(rule.script);
            let region_ok = rule.region.is_empty()
                || self.region.as_ref().map(RefinedStrExt::as_str) == Some(rule.region);
            let vars_ok = rule.variants.iter().all(|&v| self.has_variant(v));
            if !(lang_ok && script_ok && region_ok && vars_ok) {
                continue;
            }

            if !rule.lang.is_empty() {
                self.lang = if rule.rep_lang.is_empty() {
                    CoreTag::UND.language()
                } else {
                    parse_language(rule.rep_lang).unwrap_or(CoreTag::UND.language())
                };
            } else if self.lang.as_str() == "und" && !rule.rep_lang.is_empty() {
                self.lang = parse_language(rule.rep_lang).unwrap_or(CoreTag::UND.language());
            }

            if !rule.script.is_empty() {
                self.script = if rule.rep_script.is_empty() {
                    None
                } else {
                    parse_script(rule.rep_script).ok()
                };
            } else if self.script.is_none() && !rule.rep_script.is_empty() {
                self.script = parse_script(rule.rep_script).ok();
            }

            if !rule.region.is_empty() {
                self.region = if rule.rep_region.is_empty() {
                    None
                } else {
                    parse_region(rule.rep_region).ok()
                };
            } else if self.region.is_none() && !rule.rep_region.is_empty() {
                self.region = parse_region(rule.rep_region).ok();
            }

            for &v in rule.variants {
                self.remove_variant(v);
            }
            for &rv in rule.rep_variants {
                if let Ok(v) = parse_variant(rv) {
                    let _ = self.variants.insert_unique(v);
                }
            }
            return true;
        }
        false
    }

    fn apply_simple_language_alias(&mut self) -> bool {
        let Some(rep) = lookup_str_pair(LANGUAGE_ALIASES, self.lang.as_str()) else {
            return false;
        };
        let mut parts = rep.split('-');
        if let Some(rl) = parts.next().and_then(|s| parse_language(s).ok()) {
            self.lang = rl;
        }
        for seg in parts {
            if seg.len() == 4 && seg.as_bytes()[0].is_ascii_alphabetic() {
                if self.script.is_none() {
                    self.script = parse_script(seg).ok();
                }
            } else if (seg.len() == 2 && seg.as_bytes()[0].is_ascii_alphabetic())
                || (seg.len() == 3 && seg.as_bytes()[0].is_ascii_digit())
            {
                if self.region.is_none() {
                    self.region = parse_region(seg).ok();
                }
            } else if let Ok(v) = parse_variant(seg) {
                let _ = self.variants.insert_unique(v);
            }
        }
        true
    }

    /// Executes one matching pass strictly following UTS #35 Annex C Preprocessing precedence:
    /// 1. Multi-field rules (`field_count >= 2`, sorted by descending field count and `L > S > R > V`);
    /// 2. Single language `L` (`LANGUAGE_ALIASES`);
    /// 3. Single script `S` (`SCRIPT_ALIASES`);
    /// 4. Single region `R` (`TERRITORY_ALIASES`, including Territory Exception);
    /// 5. Single variant `V` (`VARIANT_ALIASES` and `SINGLE_VARIANT_LANGUAGE_ALIASES`).
    fn apply_one_alias_pass(&mut self) -> bool {
        if self.apply_complex_rule_list(MULTI_FIELD_LANGUAGE_ALIASES)
            || self.apply_simple_language_alias()
        {
            return true;
        }

        // Single script alias (`scriptAlias`, e.g. `Qaai` -> `Zinh`).
        if let Some(sc) = self.script
            && let Some(rep) = lookup_script_alias(sc.as_inner().as_bytes())
            && let Ok(s_str) = core::str::from_utf8(rep)
            && let Ok(new_s) = parse_script(s_str)
        {
            self.script = Some(new_s);
            return true;
        }

        // Single region alias (`territoryAlias`, including UTS #35 Territory Exception).
        if let Some(rg) = self.region
            && let Some(reps) = lookup_territory_alias(rg.as_str())
        {
            let chosen = if reps.len() == 1 {
                reps[0]
            } else {
                let likely = maximize_core_tag(CoreTag::new(self.lang, self.script, None));
                let likely_region = likely.region();
                let likely_r = likely_region.as_ref().map(RefinedStrExt::as_str);
                reps.iter()
                    .copied()
                    .find(|&r| Some(r) == likely_r)
                    .unwrap_or(reps[0])
            };
            if let Ok(new_r) = parse_region(chosen) {
                self.region = Some(new_r);
                return true;
            }
        }

        // Single variant alias (`variantAlias`, e.g. `polytoni` -> `polyton`, `heploc` -> `alalc97`).
        let mut replaced_var: Option<(Variant, Variant)> = None;
        for v in self.variants.iter() {
            if let Some(rep) = lookup_str_pair(VARIANT_ALIASES, v.as_str())
                && let Ok(new_v) = parse_variant(rep)
            {
                replaced_var = Some((v, new_v));
                break;
            }
        }
        if let Some((old_v, new_v)) = replaced_var {
            self.variants.remove_str(old_v.as_str());
            let _ = self.variants.insert_unique(new_v);
            return true;
        }

        // Single-variant `und-<variant>` rules (e.g. `und_aaland` -> `und_AX`, `und_arevmda` -> `und`).
        self.apply_complex_rule_list(SINGLE_VARIANT_LANGUAGE_ALIASES)
    }
}

// ============================================================================
// 3. Output buffer abstraction (shared by fixed `FixedAsciiStr<N>` and `alloc::String`)
// ============================================================================

trait TextOut {
    type Err;
    fn push_str(&mut self, s: &str) -> Result<(), Self::Err>;
    fn push_lower(&mut self, s: &str) -> Result<(), Self::Err>;
}

struct CountingOut {
    len: usize,
}

impl TextOut for CountingOut {
    type Err = core::convert::Infallible;

    #[inline]
    fn push_str(&mut self, s: &str) -> Result<(), Self::Err> {
        self.len = self.len.saturating_add(s.len());
        Ok(())
    }

    #[inline]
    fn push_lower(&mut self, s: &str) -> Result<(), Self::Err> {
        self.len = self.len.saturating_add(s.len());
        Ok(())
    }
}

struct FixedOut<const N: usize>(FixedAsciiStr<N>);

impl<const N: usize> TextOut for FixedOut<N> {
    type Err = CapacityError;

    #[inline]
    fn push_str(&mut self, s: &str) -> Result<(), Self::Err> {
        self.0
            .try_push_str(s)
            .map_err(|_| CapacityError::new(self.0.len().saturating_add(s.len()), N))
    }

    #[inline]
    fn push_lower(&mut self, s: &str) -> Result<(), Self::Err> {
        for b in s.bytes() {
            self.0
                .try_push_byte(b.to_ascii_lowercase())
                .map_err(|_| CapacityError::new(self.0.len().saturating_add(1), N))?;
        }
        Ok(())
    }
}

#[cfg(feature = "alloc")]
struct StringOut(String);

#[cfg(feature = "alloc")]
impl TextOut for StringOut {
    type Err = core::convert::Infallible;

    #[inline]
    fn push_str(&mut self, s: &str) -> Result<(), Self::Err> {
        self.0.push_str(s);
        Ok(())
    }

    #[inline]
    fn push_lower(&mut self, s: &str) -> Result<(), Self::Err> {
        for b in s.bytes() {
            self.0.push(b.to_ascii_lowercase() as char);
        }
        Ok(())
    }
}

fn emit_lang_id<O: TextOut>(
    out: &mut O,
    id: &MutableLanguageId<'_>,
    all_lowercase: bool,
) -> Result<(), O::Err> {
    out.push_str(id.lang.as_str())?;
    if let Some(s) = id.script {
        out.push_str("-")?;
        if all_lowercase {
            out.push_lower(s.as_str())?;
        } else {
            out.push_str(s.as_str())?;
        }
    }
    if let Some(r) = id.region {
        out.push_str("-")?;
        if all_lowercase {
            out.push_lower(r.as_str())?;
        } else {
            out.push_str(r.as_str())?;
        }
    }
    if let Some(raw_overflow) = id.overflow_variants {
        // Allocation-free lexicographic minimum selection with automatic deduplication: merges mapped
        // original variants and variants introduced by alias rules so output remains strictly sorted,
        // duplicate-free, and syntactically canonical even when variant counts exceed stack slots
        // and alias mapping introduces duplicates or inversions (e.g., `alalc97`+`heploc`, `baku1926`+`heploc`).
        let mut prev_emitted: Option<&str> = None;
        loop {
            let mut cur_min: Option<&str> = None;
            for seg in raw_overflow.split('-') {
                if seg.is_empty() || id.is_removed_overflow(seg) {
                    continue;
                }
                let mapped = lookup_str_pair(VARIANT_ALIASES, seg).unwrap_or(seg);
                if prev_emitted.is_none_or(|p| mapped > p) && cur_min.is_none_or(|m| mapped < m) {
                    cur_min = Some(mapped);
                }
            }
            for v in id.variants.iter_refs() {
                let s = v.as_str();
                if prev_emitted.is_none_or(|p| s > p) && cur_min.is_none_or(|m| s < m) {
                    cur_min = Some(s);
                }
            }
            let Some(best) = cur_min else {
                break;
            };
            out.push_str("-")?;
            out.push_str(best)?;
            prev_emitted = Some(best);
        }
    } else {
        for v in id.variants.iter() {
            out.push_str("-")?;
            out.push_str(v.as_str())?;
        }
    }
    Ok(())
}

/// Replaces deprecated 4-letter script codes in `-u-dx-` / `-u-kr-` values (e.g. `qaai` -> `zinh`) with canonical codes and deduplicates.
fn emit_script_or_reorder_value<O: TextOut>(out: &mut O, val: &str) -> Result<(), O::Err> {
    let mut idx: usize = 0;
    for seg in val.split('-') {
        let mapped_buf: [u8; 4];
        let mapped: &str = if seg.len() == 4 && seg.as_bytes().iter().all(u8::is_ascii_alphabetic) {
            let b = seg.as_bytes();
            let title = [
                b[0].to_ascii_uppercase(),
                b[1].to_ascii_lowercase(),
                b[2].to_ascii_lowercase(),
                b[3].to_ascii_lowercase(),
            ];
            if let Some(rep) = lookup_script_alias(&title) {
                mapped_buf = [
                    rep[0].to_ascii_lowercase(),
                    rep[1].to_ascii_lowercase(),
                    rep[2].to_ascii_lowercase(),
                    rep[3].to_ascii_lowercase(),
                ];
                core::str::from_utf8(&mapped_buf).unwrap_or(seg)
            } else {
                seg
            }
        } else {
            seg
        };

        // Skip duplicates introduced by replacement (e.g. `qaai-zinh` -> `zinh-zinh`).
        let mut seen_before = false;
        for prev in val.split('-').take(idx) {
            let prev_mapped_buf: [u8; 4];
            let prev_mapped: &str =
                if prev.len() == 4 && prev.as_bytes().iter().all(u8::is_ascii_alphabetic) {
                    let b = prev.as_bytes();
                    let title = [
                        b[0].to_ascii_uppercase(),
                        b[1].to_ascii_lowercase(),
                        b[2].to_ascii_lowercase(),
                        b[3].to_ascii_lowercase(),
                    ];
                    if let Some(rep) = lookup_script_alias(&title) {
                        prev_mapped_buf = [
                            rep[0].to_ascii_lowercase(),
                            rep[1].to_ascii_lowercase(),
                            rep[2].to_ascii_lowercase(),
                            rep[3].to_ascii_lowercase(),
                        ];
                        core::str::from_utf8(&prev_mapped_buf).unwrap_or(prev)
                    } else {
                        prev
                    }
                } else {
                    prev
                };
            if prev_mapped == mapped {
                seen_before = true;
                break;
            }
        }
        if !seen_before {
            out.push_str("-")?;
            out.push_str(mapped)?;
        }
        idx = idx.saturating_add(1);
    }
    Ok(())
}

fn emit_canonicalized_tag<O: TextOut>(
    out: &mut O,
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<(), O::Err> {
    let mut main_id = MutableLanguageId::from_parts(
        tag.core_tag(),
        tag.variant_list().map(RefinedStrExt::as_str),
    );
    main_id.canonicalize_aliases();
    emit_lang_id(out, &main_id, false)?;

    for ext in tag.extensions() {
        out.push_str("-")?;
        let s = ext.as_bytes()[0];
        if s == b'u' {
            if let Some(u_ext) = tag.unicode_extension() {
                out.push_str("u")?;
                for attr in u_ext.unicode_attributes() {
                    out.push_str("-")?;
                    out.push_str(attr.as_str())?;
                }
                for (key, opt_val) in u_ext.unicode_keywords() {
                    out.push_str("-")?;
                    out.push_str(key.as_str())?;
                    if let Some(val) = opt_val {
                        if key.as_str() == "dx" || key.as_str() == "kr" {
                            emit_script_or_reorder_value(out, val)?;
                        } else {
                            let replaced = if key.as_str() == "sd" || key.as_str() == "rg" {
                                lookup_str_pair(SUBDIVISION_ALIASES, val).unwrap_or(val)
                            } else {
                                lookup_ext_type_alias(UNICODE_TYPE_ALIASES, key.as_bytes(), val)
                                    .unwrap_or(val)
                            };
                            // Omit `"true"` after alias replacement (e.g. `kb-yes` -> `kb-true`) per UTS #35 canonical syntax.
                            if replaced != "true" {
                                out.push_str("-")?;
                                out.push_str(replaced)?;
                            }
                        }
                    }
                }
            }
        } else if s == b't' {
            if let Some(t_ext) = tag.transform_extension() {
                out.push_str("t")?;
                if let Some(raw_tlang) = t_ext.transform_source_language() {
                    out.push_str("-")?;
                    let mut t_id = MutableLanguageId::from_raw_tlang(raw_tlang);
                    t_id.canonicalize_aliases();
                    emit_lang_id(out, &t_id, true)?;
                }
                for (key, val) in t_ext.transform_fields() {
                    out.push_str("-")?;
                    out.push_str(key.as_str())?;
                    out.push_str("-")?;
                    let replaced =
                        lookup_ext_type_alias(TRANSFORM_TYPE_ALIASES, key.as_bytes(), val)
                            .unwrap_or(val);
                    out.push_str(replaced)?;
                }
            }
        } else {
            out.push_str(ext.as_str())?;
        }
    }

    if let Some(priv_ext) = tag.private_extension() {
        out.push_str("-")?;
        out.push_str(priv_ext.as_str())?;
    }
    Ok(())
}

// ============================================================================
// 4. Public UTS #35 Annex C semantic alias canonicalization entry points
// ============================================================================

/// Canonicalizes semantic aliases in a compact [`CoreTag`] per UTS #35 Annex C using CLDR 49.1 data.
///
/// Covers multi-field `languageAlias`, single-language `languageAlias` (e.g. `iw` -> `he`, `cmn` -> `zh`, `sh` -> `sr-Latn`),
/// `scriptAlias` (e.g. `Qaai` -> `Zinh`), and `territoryAlias` (including Territory Exception, e.g. `sr-CS` -> `sr-RS`, `hy-SU` -> `hy-AM`).
/// For the rare language alias that expands with a variant subtag, only the core triple is retained because
/// [`CoreTag`] carries no variants; use [`canonicalize_language_tag`] to preserve variants and extensions.
#[must_use]
pub fn canonicalize_core_tag(core: CoreTag) -> CoreTag {
    let mut id = MutableLanguageId::from_parts(core, None);
    id.canonicalize_aliases();
    CoreTag::new(id.lang, id.script, id.region)
}

/// Canonicalizes semantic aliases in a canonical modern language tag per UTS #35 Annex C using CLDR 49.1 data into a custom fixed stack carrier (`no_std`).
///
/// Covers `languageAlias`, `scriptAlias`, `territoryAlias` (including Territory Exception), `variantAlias`,
/// `subdivisionAlias` (including padding 2-letter region replacements with `zzzz`), `-u-`/`-t-` key/value aliases
/// (including script aliases in `-u-dx-`/`-u-kr-`), and recursive `tlang` canonicalization.
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact canonicalized byte length exceeds `N`.
pub fn canonicalize_language_tag_fixed<const N: usize>(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag<FixedAsciiStr<N>>, CapacityError> {
    let mut counter = CountingOut { len: 0 };
    let Ok(()) = emit_canonicalized_tag(&mut counter, tag);
    if counter.len > N {
        return Err(CapacityError::new(counter.len, N));
    }
    let mut out = FixedOut(FixedAsciiStr::<N>::new());
    emit_canonicalized_tag(&mut out, tag)?;
    match parse_language_tag_fixed::<N>(out.0.as_str()) {
        Ok(res) => Ok(res),
        Err(_) => unreachable!("canonicalized language tag is guaranteed canonical"),
    }
}

/// Canonicalizes semantic aliases in a canonical modern language tag per UTS #35 Annex C into the default 32-byte stack carrier.
///
/// # Errors
///
/// Returns [`CapacityError`] if the exact canonicalized byte length exceeds 32.
#[inline]
pub fn canonicalize_language_tag(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> Result<LanguageTag, CapacityError> {
    canonicalize_language_tag_fixed::<32>(tag)
}

/// Infallibly canonicalizes semantic aliases in a canonical modern language tag per UTS #35 Annex C into a `String` carrier.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn canonicalize_language_tag_string(
    tag: &(impl ?Sized + HasCanonicalLanguageTag),
) -> LanguageTag<String> {
    let mut out = StringOut(String::with_capacity(tag.as_str().len().saturating_add(16)));
    let Ok(()) = emit_canonicalized_tag(&mut out, tag);
    match parse_language_tag_string(&out.0) {
        Ok(res) => res,
        Err(_) => unreachable!("canonicalized string tag is guaranteed canonical"),
    }
}

// ============================================================================
// 5. RFC 5646 BCP 47 legacy preprocessing (grandfathered + `extlang` + standalone `x-`) + Annex C
// ============================================================================

/// Rejects NUL or non-7-bit ASCII bytes before any legacy prefix rewrite so errors are never swallowed or mis-spanned.
fn check_ascii_non_nul(s: &str) -> Result<(), ParseError> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0 || !b.is_ascii() {
            let mut end = i.saturating_add(1);
            if b >= 0x80 {
                while end < bytes.len() && (bytes[end] & 0xC0) == 0x80 {
                    end = end.saturating_add(1);
                }
            }
            return Err(ParseError::with_span(
                ParseErrorKind::NonAscii,
                DiagnosticOrigin::Input,
                i,
                end,
            ));
        }
        i = i.saturating_add(1);
    }
    Ok(())
}

/// Rebases a parse error span from the rewritten (`rep + rest`) buffer back to the original input `s`.
const fn rebase_legacy_parse_err(
    err: ParseError,
    rep_len: usize,
    legacy_prefix_len: usize,
) -> ParseError {
    let span = match err.span {
        Some(sp) => {
            if sp.start >= rep_len {
                let start = sp
                    .start
                    .saturating_sub(rep_len)
                    .saturating_add(legacy_prefix_len);
                let end = sp
                    .end
                    .saturating_sub(rep_len)
                    .saturating_add(legacy_prefix_len);
                Some(fy_i18n_lang_tag_core::DiagnosticSpan::new(
                    DiagnosticOrigin::Input,
                    start,
                    end,
                ))
            } else {
                Some(fy_i18n_lang_tag_core::DiagnosticSpan::new(
                    DiagnosticOrigin::Input,
                    0,
                    legacy_prefix_len,
                ))
            }
        }
        None => None,
    };
    ParseError {
        kind: err.kind,
        span,
    }
}

/// Matches a case-insensitive legacy whole-tag rule in `BCP47_LEGACY_RULES` (either full tag or language prefix before extensions).
fn match_bcp47_legacy_prefix(s: &str) -> Option<(&'static str, &str)> {
    // Locate the first 1-character extension/private-use singleton offset (excluding leading `i` in `i-...`).
    let bytes = s.as_bytes();
    let mut lang_end = bytes.len();
    let mut pos = 0;
    let mut seg_idx: usize = 0;
    while pos < bytes.len() {
        let mut end = pos;
        while end < bytes.len() && bytes[end] != b'-' {
            end = end.saturating_add(1);
        }
        if seg_idx > 0 && end.saturating_sub(pos) == 1 {
            lang_end = pos.saturating_sub(1);
            break;
        }
        seg_idx = seg_idx.saturating_add(1);
        if end >= bytes.len() {
            break;
        }
        pos = end.saturating_add(1);
    }

    let prefix = &s[..lang_end];
    let rest = &s[lang_end..];
    for rule in BCP47_LEGACY_RULES {
        if prefix.eq_ignore_ascii_case(rule.legacy_key) {
            // Strictly enforce RFC 5646 §2.1 ABNF: only `extlang` rules permit trailing modern extensions or `-x-` private-use subtags;
            // grandfathered whole tags (e.g., `i-klingon`, `en-GB-oed`, `sgn-BE-FR`, `no-bok`, `zh-min-nan`) reject any non-empty suffix.
            if !rule.allow_extensions && !rest.is_empty() {
                return None;
            }
            return Some((rule.replacement, rest));
        }
    }
    None
}

/// Checks and folds a valid RFC 5646 §4.5 `extlang` after the primary subtag (e.g. `zh-cmn-TW` -> `("cmn-TW", 3)`).
fn match_bcp47_extlang_fold(s: &str) -> Option<(&str, usize)> {
    let mut parts = s.splitn(3, '-');
    let lang = parts.next()?;
    let extlang = parts.next()?;
    if lang.len() < 2 || lang.len() > 3 || extlang.len() != 3 {
        return None;
    }
    let lower_ext = [
        extlang.as_bytes()[0].to_ascii_lowercase(),
        extlang.as_bytes()[1].to_ascii_lowercase(),
        extlang.as_bytes()[2].to_ascii_lowercase(),
    ];
    let Ok(ext_str) = core::str::from_utf8(&lower_ext) else {
        return None;
    };
    let expected_prefix = lookup_str_pair(BCP47_EXTLANG_PREFIXES, ext_str)?;
    if lang.eq_ignore_ascii_case(expected_prefix) {
        let dropped = lang.len().saturating_add(1);
        Some((&s[dropped..], dropped))
    } else {
        None
    }
}

/// Parses any raw RFC 5646 BCP 47 string (including grandfathered tags, `extlang`, and standalone `x-`)
/// and applies full UTS #35 Annex C semantic alias canonicalization into a custom fixed stack carrier (`no_std`).
///
/// # Errors
///
/// Returns [`TagError::Parse`] with byte spans in original input coordinates on invalid syntax,
/// or [`TagError::Capacity`] if the canonicalized length exceeds `N`.
pub fn canonicalize_bcp47_language_tag_fixed<const N: usize>(
    s: &str,
) -> Result<LanguageTag<FixedAsciiStr<N>>, TagError> {
    check_ascii_non_nul(s).map_err(TagError::Parse)?;

    // 1. Check grandfathered / legacy whole-tag rules first (e.g. `i-klingon`, `i-enochian`, `zh-yue`, `en-GB-oed`).
    if let Some((rep, rest)) = match_bcp47_legacy_prefix(s) {
        let legacy_prefix_len = s.len().saturating_sub(rest.len());
        let req = rep.len().saturating_add(rest.len());
        if req <= 128 {
            let mut scratch = FixedAsciiStr::<128>::new();
            // Input passed `check_ascii_non_nul` and `req <= 128`, so pushing always succeeds.
            scratch
                .try_push_str(rep)
                .map_err(|_| TagError::Capacity(CapacityError::new(req, 128)))?;
            scratch
                .try_push_str(rest)
                .map_err(|_| TagError::Capacity(CapacityError::new(req, 128)))?;
            let parsed =
                from_bcp47_language_tag_fixed::<128>(scratch.as_str()).map_err(|e| match e {
                    TagError::Parse(pe) => {
                        TagError::Parse(rebase_legacy_parse_err(pe, rep.len(), legacy_prefix_len))
                    }
                    TagError::Capacity(c) => TagError::Capacity(c),
                })?;
            return canonicalize_language_tag_fixed::<N>(&parsed).map_err(TagError::Capacity);
        }
        #[cfg(feature = "alloc")]
        {
            let mut combined = String::with_capacity(req);
            combined.push_str(rep);
            combined.push_str(rest);
            let parsed = from_bcp47_language_tag_string(&combined).map_err(|pe| {
                TagError::Parse(rebase_legacy_parse_err(pe, rep.len(), legacy_prefix_len))
            })?;
            return canonicalize_language_tag_fixed::<N>(&parsed).map_err(TagError::Capacity);
        }
        #[cfg(not(feature = "alloc"))]
        {
            if req > N {
                return Err(TagError::Capacity(CapacityError::new(req, N)));
            }
            let mut scratch = FixedAsciiStr::<N>::new();
            scratch
                .try_push_str(rep)
                .map_err(|_| TagError::Capacity(CapacityError::new(req, N)))?;
            scratch
                .try_push_str(rest)
                .map_err(|_| TagError::Capacity(CapacityError::new(req, N)))?;
            let parsed =
                from_bcp47_language_tag_fixed::<N>(scratch.as_str()).map_err(|e| match e {
                    TagError::Parse(pe) => {
                        TagError::Parse(rebase_legacy_parse_err(pe, rep.len(), legacy_prefix_len))
                    }
                    TagError::Capacity(c) => TagError::Capacity(c),
                })?;
            return canonicalize_language_tag_fixed::<N>(&parsed).map_err(TagError::Capacity);
        }
    }

    // 2. Check RFC 5646 `extlang` folding (e.g. `zh-cmn-TW` -> `cmn-TW`, then reduced to `zh-TW` by Annex C).
    let (candidate, dropped_prefix) = match match_bcp47_extlang_fold(s) {
        Some((folded, dropped)) => (folded, dropped),
        None => (s, 0),
    };

    // 3. Apply BCP 47 syntactic canonicalization (including standalone `x-...` -> `und-x-...`), then Annex C semantic canonicalization.
    let map_extlang_err = |e: TagError| match e {
        TagError::Parse(pe) if dropped_prefix > 0 => {
            TagError::Parse(pe.rebase(DiagnosticOrigin::Input, dropped_prefix))
        }
        other => other,
    };

    if candidate.len().saturating_add(4) <= 128 {
        let intermediate =
            from_bcp47_language_tag_fixed::<128>(candidate).map_err(map_extlang_err)?;
        canonicalize_language_tag_fixed::<N>(&intermediate).map_err(TagError::Capacity)
    } else {
        #[cfg(feature = "alloc")]
        {
            let intermediate = from_bcp47_language_tag_string(candidate).map_err(|pe| {
                if dropped_prefix > 0 {
                    TagError::Parse(pe.rebase(DiagnosticOrigin::Input, dropped_prefix))
                } else {
                    TagError::Parse(pe)
                }
            })?;
            canonicalize_language_tag_fixed::<N>(&intermediate).map_err(TagError::Capacity)
        }
        #[cfg(not(feature = "alloc"))]
        {
            let intermediate =
                from_bcp47_language_tag_fixed::<N>(candidate).map_err(map_extlang_err)?;
            canonicalize_language_tag_fixed::<N>(&intermediate).map_err(TagError::Capacity)
        }
    }
}

/// Parses any raw RFC 5646 BCP 47 string and applies full UTS #35 Annex C semantic alias canonicalization into the default 32-byte stack carrier.
///
/// # Errors
///
/// Returns [`TagError::Parse`] with byte spans in original input coordinates on invalid syntax,
/// or [`TagError::Capacity`] if the canonicalized length exceeds 32.
#[inline]
pub fn canonicalize_bcp47_language_tag(s: &str) -> Result<LanguageTag, TagError> {
    canonicalize_bcp47_language_tag_fixed::<32>(s)
}

/// Parses any raw RFC 5646 BCP 47 string and applies full UTS #35 Annex C semantic alias canonicalization into a `String` carrier (unbounded length).
///
/// # Errors
///
/// Returns [`ParseError`] with byte spans in original input coordinates if the input violates BCP 47 / modern UTS #35 syntax.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn canonicalize_bcp47_language_tag_string(s: &str) -> Result<LanguageTag<String>, ParseError> {
    check_ascii_non_nul(s)?;

    if let Some((rep, rest)) = match_bcp47_legacy_prefix(s) {
        let legacy_prefix_len = s.len().saturating_sub(rest.len());
        let mut combined = String::with_capacity(rep.len().saturating_add(rest.len()));
        combined.push_str(rep);
        combined.push_str(rest);
        let parsed = from_bcp47_language_tag_string(&combined)
            .map_err(|pe| rebase_legacy_parse_err(pe, rep.len(), legacy_prefix_len))?;
        return Ok(canonicalize_language_tag_string(&parsed));
    }

    let (candidate, dropped_prefix) = match match_bcp47_extlang_fold(s) {
        Some((folded, dropped)) => (folded, dropped),
        None => (s, 0),
    };
    let parsed = from_bcp47_language_tag_string(candidate).map_err(|pe| {
        if dropped_prefix > 0 {
            pe.rebase(DiagnosticOrigin::Input, dropped_prefix)
        } else {
            pe
        }
    })?;
    Ok(canonicalize_language_tag_string(&parsed))
}
