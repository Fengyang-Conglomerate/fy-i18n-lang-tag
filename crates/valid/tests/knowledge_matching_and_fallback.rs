//! Integration tests for CLDR 49.1 `parentLocales` (including `nonlikelyScript` rules),
//! vertical knowledge fallback chains (`KnowledgeFallbackIter`), and `KnowledgeMatcher` (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use fy_i18n_lang_tag_core::{
    CoreTag, LanguageMatcher, PreferenceStrategy, RefinedStrExt, parse_language_id,
    parse_language_tag,
};
use fy_i18n_lang_tag_valid::{
    KnowledgeLanguageMatch, KnowledgeMatcher, KnowledgeRegionMatch, KnowledgeScriptMatch,
    ResolvedCoreTag, ResolvedLanguageTag, knowledge_fallback_chain,
    knowledge_fallback_chain_core_tag, parent_locale, validate_language_tag,
};

fn collect_chain(core: CoreTag) -> [Option<CoreTag>; 8] {
    let mut out = [None; 8];
    for (idx, item) in knowledge_fallback_chain_core_tag(core).enumerate() {
        out[idx] = Some(item);
    }
    out
}

fn core(s: &str) -> CoreTag {
    CoreTag::parse(s).unwrap_or_else(|e| panic!("core `{s}`: {e}"))
}

const CONST_PARENT_MO: Option<CoreTag> = parent_locale(match CoreTag::parse("zh-Hant-MO") {
    Ok(v) => v,
    Err(_) => panic!("zh-Hant-MO"),
});

const CONST_PARENT_RU_LATN: Option<CoreTag> = parent_locale(match CoreTag::parse("ru-Latn") {
    Ok(v) => v,
    Err(_) => panic!("ru-Latn"),
});

// ============================================================================
// 1. `const fn parent_locale` and `KnowledgeFallbackIter` cross-script-isolated fallback chains
// ============================================================================

#[test]
fn parent_locale_lookup_cldr49_entries_and_nonlikely_script() {
    assert_eq!(CONST_PARENT_MO, Some(core("zh-Hant-HK")));
    assert_eq!(CONST_PARENT_RU_LATN, Some(CoreTag::UND));
    assert_eq!(parent_locale(core("zh-Hant")), Some(core("und")));
    assert_eq!(parent_locale(core("sr-Latn")), Some(core("und")));
    assert_eq!(parent_locale(core("en-AT")), Some(core("en-150")));
    assert_eq!(parent_locale(core("en-150")), Some(core("en-001")));
    assert_eq!(parent_locale(core("en-GB")), Some(core("en-001")));
    assert_eq!(parent_locale(core("es-AR")), Some(core("es-419")));
    assert_eq!(parent_locale(core("pt-AO")), Some(core("pt-PT")));
    assert_eq!(parent_locale(core("nb")), Some(core("no")));
    assert_eq!(parent_locale(core("hi-Latn")), Some(core("en-IN")));
    assert_eq!(parent_locale(core("en-US")), None);
    assert_eq!(parent_locale(core("zh-Hans-CN")), None);

    // UTS #35 §4.4 `localeRules="nonlikelyScript"` general non-default script isolation.
    assert_eq!(parent_locale(core("ja-Latn")), Some(CoreTag::UND));
    assert_eq!(parent_locale(core("zh-Latn")), Some(CoreTag::UND));
    assert_eq!(parent_locale(core("en-Cyrl")), Some(CoreTag::UND));
    assert_eq!(parent_locale(core("zh-Hans")), None);
    assert_eq!(parent_locale(core("ru-Cyrl")), None);
}

#[test]
fn knowledge_fallback_chain_chinese_and_cross_script_protection() {
    // `zh-TW` -> `zh-Hant-TW` -> `zh-Hant` -> `und` (never falls back to Simplified `zh`).
    assert_eq!(
        collect_chain(core("zh-TW")),
        [
            Some(core("zh-TW")),
            Some(core("zh-Hant-TW")),
            Some(core("zh-Hant")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );

    // `zh-Hans-TW` / `zh-Hans-HK` / `sr-Cyrl-ME` must preserve their explicit script rather than collapsing into opposite-script `zh-TW` / `sr-ME`.
    assert_eq!(
        collect_chain(core("zh-Hans-TW")),
        [
            Some(core("zh-Hans-TW")),
            Some(core("zh-Hans")),
            Some(core("zh")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        collect_chain(core("zh-Hans-HK")),
        [
            Some(core("zh-Hans-HK")),
            Some(core("zh-Hans")),
            Some(core("zh")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        collect_chain(core("sr-Cyrl-ME")),
        [
            Some(core("sr-Cyrl-ME")),
            Some(core("sr-Cyrl")),
            Some(core("sr")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );

    // `nonlikelyScript` covers `ru-Latn` / `en-Cyrl-AT` not enumerated explicitly in the static table.
    assert_eq!(
        collect_chain(core("ru-Latn")),
        [
            Some(core("ru-Latn")),
            Some(core("und")),
            None,
            None,
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        collect_chain(core("en-Cyrl-AT")),
        [
            Some(core("en-Cyrl-AT")),
            Some(core("en-Cyrl")),
            Some(core("und")),
            None,
            None,
            None,
            None,
            None,
        ]
    );

    // `zh-MO` -> `zh-Hant-MO` -> `zh-Hant-HK` -> `zh-Hant` -> `und`.
}

#[test]
fn knowledge_fallback_chain_macau_and_english_parent_locales() {
    assert_eq!(
        collect_chain(core("zh-MO")),
        [
            Some(core("zh-MO")),
            Some(core("zh-Hant-MO")),
            Some(core("zh-Hant-HK")),
            Some(core("zh-Hant")),
            Some(core("und")),
            None,
            None,
            None,
        ]
    );

    assert_eq!(
        collect_chain(core("zh-Hant-MO")),
        [
            Some(core("zh-Hant-MO")),
            Some(core("zh-Hant-HK")),
            Some(core("zh-Hant")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );

    assert_eq!(
        collect_chain(core("en-AT")),
        [
            Some(core("en-AT")),
            Some(core("en-150")),
            Some(core("en-001")),
            Some(core("en")),
            Some(core("und")),
            None,
            None,
            None,
        ]
    );

    assert_eq!(
        collect_chain(core("en-Latn-GB")),
        [
            Some(core("en-Latn-GB")),
            Some(core("en-GB")),
            Some(core("en-001")),
            Some(core("en")),
            Some(core("und")),
            None,
            None,
            None,
        ]
    );
}

#[test]
fn knowledge_fallback_chain_romance_serbian_nordic_hinglish_and_und_toggle() {
    assert_eq!(
        collect_chain(core("es-AR")),
        [
            Some(core("es-AR")),
            Some(core("es-419")),
            Some(core("es")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        collect_chain(core("pt-AO")),
        [
            Some(core("pt-AO")),
            Some(core("pt-PT")),
            Some(core("pt")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        collect_chain(core("sr-Latn-RS")),
        [
            Some(core("sr-Latn-RS")),
            Some(core("sr-Latn")),
            Some(core("und")),
            None,
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        collect_chain(core("nb-NO")),
        [
            Some(core("nb-NO")),
            Some(core("nb")),
            Some(core("no")),
            Some(core("und")),
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        collect_chain(core("hi-Latn-IN")),
        [
            Some(core("hi-Latn-IN")),
            Some(core("hi-Latn")),
            Some(core("en-IN")),
            Some(core("en-001")),
            Some(core("en")),
            Some(core("und")),
            None,
            None,
        ]
    );

    // `with_und_fallback(false)` disables the trailing `und`.
    let mut no_und = knowledge_fallback_chain_core_tag(core("zh-TW")).with_und_fallback(false);
    assert_eq!(no_und.next(), Some(core("zh-TW")));
    assert_eq!(no_und.next(), Some(core("zh-Hant-TW")));
    assert_eq!(no_und.next(), Some(core("zh-Hant")));
    assert_eq!(no_und.next(), None);

    // Bare `und` yields only itself and satisfies `FusedIterator`.
    let mut und_iter = knowledge_fallback_chain_core_tag(CoreTag::UND);
    assert_eq!(und_iter.next(), Some(CoreTag::UND));
    assert_eq!(und_iter.next(), None);
    assert_eq!(und_iter.next(), None);

    let valid_tag = validate_language_tag(parse_language_tag("zh-TW-u-ca-roc").unwrap()).unwrap();
    let mut iter = knowledge_fallback_chain(&valid_tag);
    assert_eq!(iter.next(), Some(core("zh-TW")));
    assert_eq!(iter.next(), Some(core("zh-Hant-TW")));
    assert_eq!(iter.next(), Some(core("zh-Hant")));
    assert_eq!(iter.next(), Some(core("und")));
    assert_eq!(iter.next(), None);
}

// ============================================================================
// 2. `KnowledgeMatcher` ranking, `und` clues, alias+subdivision retention, cross-language isolation, and cross-type hot paths
// ============================================================================

#[test]
fn knowledge_matcher_script_isolation_inference_and_best_overall_fairness() {
    let matcher = KnowledgeMatcher::new();
    let zh_tw = parse_language_tag("zh-TW").unwrap();
    let zh_cn = parse_language_tag("zh-CN").unwrap();
    let zh_hant = parse_language_tag("zh-Hant").unwrap();
    let zh_hant_tw = parse_language_tag("zh-Hant-TW").unwrap();
    let zh = parse_language_tag("zh").unwrap();

    assert!(matcher.score(&zh_tw, &zh_cn).is_none());
    assert!(matcher.score(&zh_tw, &zh).is_none());

    let lenient = matcher.with_allow_script_mismatch(true);
    let s_mismatch = lenient.score(&zh_tw, &zh_cn).expect("lenient allows");
    assert_eq!(s_mismatch.script, KnowledgeScriptMatch::Mismatch);
    let s_same = lenient.score(&zh_tw, &zh_hant).expect("same Hant");
    assert_eq!(s_same.script, KnowledgeScriptMatch::EffectiveMatch);
    assert!(s_same > s_mismatch);

    // `zh-TW` against `[zh-CN, zh-Hant, zh-Hant-TW]` prefers `zh-Hant-TW` (`Match` > `InferredMatch`).
    let avail = [zh_cn, zh_hant, zh_hant_tw];
    let best = matcher.select_best(&zh_tw, &avail).expect("hit");
    assert_eq!(best.candidate.as_str(), "zh-Hant-TW");
    assert_eq!(best.score.region, KnowledgeRegionMatch::Match);

    let avail_zh = [parse_language_tag("zh-CN").unwrap(), zh];
    let best_zh = matcher.select_best(&zh, &avail_zh).expect("hit zh");
    assert_eq!(best_zh.candidate.as_str(), "zh");
    assert_eq!(best_zh.score.region, KnowledgeRegionMatch::Match);
    assert!(best_zh.score.exact_core_match);

    // No cross-preference inflation under `BestOverallScore`: exact primary `en` ties exact secondary `fr-FR` at `Match`, so primary wins.
    let prefs = [
        parse_language_tag("en").unwrap(),
        parse_language_tag("fr-FR").unwrap(),
    ];
    let pool = [
        parse_language_tag("fr-FR").unwrap(),
        parse_language_tag("en").unwrap(),
    ];
    let pick = matcher
        .select_best_for_preferences(&prefs, &pool, PreferenceStrategy::BestOverallScore)
        .expect("en wins tie");
    assert_eq!(pick.requested_index, 0);
    assert_eq!(pick.candidate.as_str(), "en");
}

#[test]
fn knowledge_matcher_und_clues_subdivision_alias_and_territory_exception() {
    let matcher = KnowledgeMatcher::new();

    // 1. `und-US` resolves to `en-Latn-US`: matches `en-US` and rejects `und-FR` (French).
    let und_us = parse_language_tag("und-US").unwrap();
    let und_fr = parse_language_tag("und-FR").unwrap();
    let en_us = parse_language_tag("en-US").unwrap();
    assert!(matcher.score(&und_us, &und_fr).is_none());
    let und_candidates = [und_fr, en_us];
    let best_und = matcher
        .select_best(&und_us, &und_candidates)
        .expect("hit en-US");
    assert_eq!(best_und.candidate.as_str(), "en-US");
    assert_eq!(
        best_und.score.language,
        KnowledgeLanguageMatch::AliasEquivalent
    );
    assert_eq!(best_und.score.region, KnowledgeRegionMatch::Match);

    // Bare `und` matches only bare `und`, not `und-FR`.
    let bare_und = parse_language_tag("und").unwrap();
    assert!(matcher.score(&bare_und, &bare_und).is_some());
    assert!(matcher.score(&bare_und, &und_fr).is_none());

    // 2. After alias rewrite `cmn -> zh`, `cmn-u-sd-twtpe` preserves `Hant` + `TW` inferred from `-u-sd-twtpe`.
    let cmn_tpe = parse_language_tag("cmn-u-sd-twtpe").unwrap();
    let zh_hant_tw = parse_language_tag("zh-Hant-TW").unwrap();
    let zh_hans_cn = parse_language_tag("zh-Hans-CN").unwrap();
    assert!(matcher.score(&cmn_tpe, &zh_hans_cn).is_none());
    let hit_tpe = matcher.score(&cmn_tpe, &zh_hant_tw).expect("Hant TW hit");
    assert_eq!(hit_tpe.language, KnowledgeLanguageMatch::AliasEquivalent);
    assert_eq!(hit_tpe.script, KnowledgeScriptMatch::EffectiveMatch);
    assert_eq!(hit_tpe.region, KnowledgeRegionMatch::InferredMatch);

    // 3. `hi-Latn-US` vs. `hi-Latn-IN` must not falsely trigger `ParentLocaleRegion` via ancestor `en-IN`.
    let hi_us = parse_language_tag("hi-Latn-US").unwrap();
    let hi_in = parse_language_tag("hi-Latn-IN").unwrap();
    let hi_pair = matcher.score(&hi_us, &hi_in).expect("same lang + script");
    assert!(
        !matches!(
            hi_pair.region,
            KnowledgeRegionMatch::ParentLocaleRegion { .. }
        ),
        "hi-Latn-US vs hi-Latn-IN must not trigger ParentLocaleRegion via en-IN, got {:?}",
        hi_pair.region
    );

    // 4. Multi-target `territoryAlias` (Territory Exception): `sr-CS` -> `sr-RS`, `hy-SU` -> `hy-AM`.
    let sr_cs = parse_language_tag("sr-CS").unwrap();
    let sr_pool = [
        parse_language_tag("sr-ME").unwrap(),
        parse_language_tag("sr-RS").unwrap(),
    ];
    let best_sr = matcher.select_best(&sr_cs, &sr_pool).expect("sr-RS");
    assert_eq!(best_sr.candidate.as_str(), "sr-RS");
    assert_eq!(best_sr.score.region, KnowledgeRegionMatch::Match);

    let hy_su = parse_language_tag("hy-SU").unwrap();
    let hy_pool = [
        parse_language_tag("hy-RU").unwrap(),
        parse_language_tag("hy-AM").unwrap(),
    ];
    let best_hy = matcher.select_best(&hy_su, &hy_pool).expect("hy-AM");
    assert_eq!(best_hy.candidate.as_str(), "hy-AM");
    assert_eq!(best_hy.score.region, KnowledgeRegionMatch::Match);
}

#[test]
fn knowledge_matcher_parent_locale_regions_and_sibling_groups() {
    let matcher = KnowledgeMatcher::new();

    let en_at = parse_language_tag("en-AT").unwrap();
    let s_150 = matcher
        .score(&en_at, &parse_language_tag("en-150").unwrap())
        .unwrap();
    let s_001 = matcher
        .score(&en_at, &parse_language_tag("en-001").unwrap())
        .unwrap();
    let s_de = matcher
        .score(&en_at, &parse_language_tag("en-DE").unwrap())
        .unwrap();
    let s_au = matcher
        .score(&en_at, &parse_language_tag("en-AU").unwrap())
        .unwrap();
    let s_en = matcher
        .score(&en_at, &parse_language_tag("en").unwrap())
        .unwrap();
    let s_us = matcher
        .score(&en_at, &parse_language_tag("en-US").unwrap())
        .unwrap();

    assert_eq!(
        s_150.region,
        KnowledgeRegionMatch::ParentLocaleRegion { distance: 1 }
    );
    assert_eq!(
        s_001.region,
        KnowledgeRegionMatch::ParentLocaleRegion { distance: 2 }
    );
    assert_eq!(
        s_de.region,
        KnowledgeRegionMatch::SameParentRegion { distance: 2 }
    );
    assert_eq!(
        s_au.region,
        KnowledgeRegionMatch::SameParentRegion { distance: 3 }
    );
    assert_eq!(s_en.region, KnowledgeRegionMatch::OneSideRegionUnspecified);
    assert_eq!(s_us.region, KnowledgeRegionMatch::Different);
    assert!(s_150 > s_001 && s_001 > s_de && s_de > s_au && s_au > s_en && s_en > s_us);

    let es_ar = parse_language_tag("es-AR").unwrap();
    let avail_es = [
        parse_language_tag("es-ES").unwrap(),
        parse_language_tag("es").unwrap(),
        parse_language_tag("es-MX").unwrap(),
        parse_language_tag("es-419").unwrap(),
    ];
    assert_eq!(
        matcher
            .select_best(&es_ar, &avail_es)
            .unwrap()
            .candidate
            .as_str(),
        "es-419"
    );
    assert_eq!(
        matcher
            .select_best(&es_ar, &avail_es[..3])
            .unwrap()
            .candidate
            .as_str(),
        "es-MX"
    );

    let zh_mo = parse_language_tag("zh-MO").unwrap();
    let avail_zh = [
        parse_language_tag("zh-CN").unwrap(),
        parse_language_tag("zh-Hant-TW").unwrap(),
        parse_language_tag("zh-Hant").unwrap(),
        parse_language_tag("zh-Hant-HK").unwrap(),
    ];
    let best_mo = matcher.select_best(&zh_mo, &avail_zh).unwrap();
    assert_eq!(best_mo.candidate.as_str(), "zh-Hant-HK");
    assert_eq!(
        best_mo.score.region,
        KnowledgeRegionMatch::ParentLocaleRegion { distance: 1 }
    );

    let en_scot = parse_language_tag("en-u-sd-gbsct").unwrap();
    let english_candidates = [
        parse_language_tag("en-US").unwrap(),
        parse_language_tag("en-GB").unwrap(),
    ];
    let best_scot = matcher.select_best(&en_scot, &english_candidates).unwrap();
    assert_eq!(best_scot.candidate.as_str(), "en-GB");
    assert_eq!(best_scot.score.region, KnowledgeRegionMatch::InferredMatch);
}

#[test]
fn knowledge_matcher_aliases_families_cross_type_and_resolved_hot_path() {
    let matcher = KnowledgeMatcher::new();

    let iw_score = matcher
        .score(
            &parse_language_tag("iw-IL").unwrap(),
            &parse_language_tag("he-IL").unwrap(),
        )
        .unwrap();
    assert_eq!(iw_score.language, KnowledgeLanguageMatch::AliasEquivalent);
    assert_eq!(iw_score.region, KnowledgeRegionMatch::Match);

    let nb_no = matcher
        .score(
            &parse_language_tag("nb").unwrap(),
            &parse_language_tag("no").unwrap(),
        )
        .unwrap();
    assert_eq!(nb_no.language, KnowledgeLanguageMatch::ParentLocaleFamily);

    let hi_en = matcher
        .score(
            &parse_language_tag("hi-Latn-IN").unwrap(),
            &parse_language_tag("en-IN").unwrap(),
        )
        .unwrap();
    assert_eq!(hi_en.language, KnowledgeLanguageMatch::ParentLocaleFamily);
    assert_eq!(hi_en.script, KnowledgeScriptMatch::EffectiveMatch);
    assert_eq!(hi_en.region, KnowledgeRegionMatch::Match);

    assert!(
        matcher
            .score(
                &parse_language_tag("hi-IN").unwrap(),
                &parse_language_tag("en-IN").unwrap()
            )
            .is_none()
    );

    // Both-sided `ResolvedLanguageTag` and cross-type `LanguageId` / `LanguageTag` cached hot paths.
    let req_prefs = [
        ResolvedLanguageTag::from_language_tag(parse_language_tag("zh-MO").unwrap()),
        ResolvedLanguageTag::from_language_tag(parse_language_tag("en-GB").unwrap()),
    ];
    let avail_resolved = [
        ResolvedLanguageTag::from_language_tag(parse_language_tag("zh-CN").unwrap()),
        ResolvedLanguageTag::from_language_tag(parse_language_tag("zh-Hant-HK").unwrap()),
        ResolvedLanguageTag::from_language_tag(parse_language_tag("en-GB").unwrap()),
    ];
    let first_pref = matcher
        .select_best_for_preferences(
            &req_prefs,
            &avail_resolved,
            PreferenceStrategy::FirstMatchingPreference,
        )
        .unwrap();
    assert_eq!(first_pref.requested_index, 0);
    assert_eq!(first_pref.candidate.as_tag_str().as_str(), "zh-Hant-HK");

    let best_overall = matcher
        .select_best_for_preferences(
            &req_prefs,
            &avail_resolved,
            PreferenceStrategy::BestOverallScore,
        )
        .unwrap();
    assert_eq!(best_overall.requested_index, 1);
    assert_eq!(best_overall.candidate.as_tag_str().as_str(), "en-GB");

    // Cross-type hot paths: `&LanguageId` against `&[ResolvedLanguageTag]` and `&ResolvedLanguageTag` against `&[LanguageTag]`.
    let req_id = parse_language_id("zh-MO").unwrap();
    let cross_hit = matcher
        .select_best(&req_id, &avail_resolved)
        .expect("cross-type LanguageId -> ResolvedLanguageTag");
    assert_eq!(cross_hit.candidate.as_str(), "zh-Hant-HK");
    let raw_tags = [
        parse_language_tag("zh-CN").unwrap(),
        parse_language_tag("zh-Hant-HK").unwrap(),
    ];
    let rev_hit = matcher
        .select_best(&req_prefs[0], &raw_tags)
        .expect("cross-type ResolvedLanguageTag -> LanguageTag");
    assert_eq!(rev_hit.candidate.as_str(), "zh-Hant-HK");

    // Direct `CoreTag` scoring agrees identically with the cached `ResolvedCoreTag` hot path.
    let avail_cores = [core("pt-BR"), core("pt-PT"), core("pt")];
    let best_core = matcher
        .select_best_core_tag(core("pt-AO"), &avail_cores)
        .unwrap();
    assert_eq!(best_core.candidate_index, 1);

    let avail_res_cores = [
        ResolvedCoreTag::from_core_tag(core("pt-BR")),
        ResolvedCoreTag::from_core_tag(core("pt-PT")),
        ResolvedCoreTag::from_core_tag(core("pt")),
    ];
    let best_res_core = matcher
        .select_best(
            &ResolvedCoreTag::from_core_tag(core("pt-AO")),
            &avail_res_cores,
        )
        .unwrap();
    assert_eq!(best_res_core.candidate_index, 1);
    assert_eq!(best_res_core.score, best_core.score);
}

#[test]
fn knowledge_matcher_multi_field_and_single_variant_aliases() {
    let matcher = KnowledgeMatcher::new();

    // `CoreTag`, `ResolvedCoreTag`, and `LanguageTag` all reduce multi-field `sgn-<REGION>` sign language aliases.
    let sgn_us_core = matcher
        .score_core_tag(core("sgn-US"), core("ase"))
        .expect("sgn-US must match ase");
    assert_eq!(
        sgn_us_core.language,
        KnowledgeLanguageMatch::AliasEquivalent
    );
    assert_eq!(sgn_us_core.region, KnowledgeRegionMatch::Match);

    let sgn_gb_res = matcher
        .score(
            &ResolvedCoreTag::from_core_tag(core("sgn-GB")),
            &ResolvedCoreTag::from_core_tag(core("bfi")),
        )
        .expect("sgn-GB must match bfi");
    assert_eq!(sgn_gb_res.language, KnowledgeLanguageMatch::AliasEquivalent);

    // Multi-field `lang-variant` and chained single-language + multi-field alias reduction.
    let alias_pairs = [
        ("sgn-US", "ase"),
        ("hy-arevmda", "hyw"),
        ("hye-arevmda", "hyw"),
        ("no-bokmal", "nb"),
        ("nor-bokmal", "nb"),
        ("no-nynorsk", "nn"),
        ("zh-hakka", "hak"),
        ("cmn-hakka", "hak"),
        ("art-lojban", "jbo"),
        ("aa-saaho", "ssy"),
        ("cel-gaulish", "xtg"),
    ];
    for (req_s, avail_s) in alias_pairs {
        let req = parse_language_tag(req_s).unwrap();
        let avail = parse_language_tag(avail_s).unwrap();
        let score = matcher
            .score(&req, &avail)
            .unwrap_or_else(|| panic!("`{req_s}` must match `{avail_s}`"));
        assert_eq!(
            score.language,
            KnowledgeLanguageMatch::AliasEquivalent,
            "expected AliasEquivalent for `{req_s}` <-> `{avail_s}`"
        );
    }

    // Single-variant rule `und-aaland` -> `und-AX` -> resolves via `likelySubtags` to `sv-Latn-AX`.
    let und_aaland = parse_language_tag("und-aaland").unwrap();
    let und_ax = parse_language_tag("und-AX").unwrap();
    let sv_ax = parse_language_tag("sv-AX").unwrap();
    let score_und = matcher
        .score(&und_aaland, &und_ax)
        .expect("und-aaland must match und-AX");
    assert_eq!(score_und.region, KnowledgeRegionMatch::Match);
    let score_sv = matcher
        .score(&und_aaland, &sv_ax)
        .expect("und-aaland must match sv-AX");
    assert_eq!(score_sv.language, KnowledgeLanguageMatch::AliasEquivalent);
    assert_eq!(score_sv.region, KnowledgeRegionMatch::Match);
}

#[test]
fn knowledge_matcher_subdivision_region_intent_in_region_matching() {
    let matcher = KnowledgeMatcher::new();

    // `en-u-sd-gbsct` conveys `GB` subdivision intent, so it should prefer `en-AU` (shared `en-001` parent) over `en-US`.
    let en_scot = parse_language_tag("en-u-sd-gbsct").unwrap();
    let en_us = parse_language_tag("en-US").unwrap();
    let en_au = parse_language_tag("en-AU").unwrap();
    let en_generic = parse_language_tag("en").unwrap();
    let en_gb = parse_language_tag("en-GB").unwrap();

    let s_au = matcher.score(&en_scot, &en_au).unwrap();
    let s_us = matcher.score(&en_scot, &en_us).unwrap();
    let s_en = matcher.score(&en_scot, &en_generic).unwrap();
    let s_gb = matcher.score(&en_scot, &en_gb).unwrap();

    assert_eq!(
        s_au.region,
        KnowledgeRegionMatch::SameParentRegion { distance: 2 }
    );
    assert_eq!(s_us.region, KnowledgeRegionMatch::Different);
    assert_eq!(s_en.region, KnowledgeRegionMatch::OneSideRegionUnspecified);
    assert_eq!(s_gb.region, KnowledgeRegionMatch::InferredMatch);
    assert!(s_gb > s_au && s_au > s_en && s_en > s_us);

    let pool = [en_us, en_au];
    let best = matcher
        .select_best(&en_scot, &pool)
        .expect("en-AU must beat en-US");
    assert_eq!(best.candidate.as_str(), "en-AU");

    // Both sides specify region via `-u-sd-`: `gbsct` <-> `aunsw` share `en-001` (`SameParentRegion`).
    let en_nsw = parse_language_tag("en-u-sd-aunsw").unwrap();
    let en_ca_us = parse_language_tag("en-u-sd-usca").unwrap();
    let s_both_sd = matcher.score(&en_scot, &en_nsw).unwrap();
    let s_diff_sd = matcher.score(&en_scot, &en_ca_us).unwrap();
    assert_eq!(
        s_both_sd.region,
        KnowledgeRegionMatch::SameParentRegion { distance: 2 }
    );
    assert_eq!(s_diff_sd.region, KnowledgeRegionMatch::Different);

    // `-u-sd-` subdivision intent also participates in direct `ParentLocaleRegion` (`pt-AO` -> `pt-PT`).
    let pt_ao = parse_language_tag("pt-AO").unwrap();
    let pt_lisbon = parse_language_tag("pt-u-sd-pt11").unwrap();
    let s_pt = matcher.score(&pt_ao, &pt_lisbon).unwrap();
    assert_eq!(
        s_pt.region,
        KnowledgeRegionMatch::ParentLocaleRegion { distance: 1 }
    );
}
