//! Integration tests for knowledge-free structural matching (`StructuralMatcher`),
//! structural fallback chains (`StructuralFallbackIter` / `StructuralCoreFallbackIter`),
//! and RFC 4647 language range refined types, Basic Filtering, Extended Filtering, and Lookup (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use fy_refine::func::len::LenGe;
use fy_refine::subset::Subset;

use fy_i18n_lang_tag_core::{
    BasicLanguageRange, BasicLanguageRangeExt, BasicLanguageRangeStr, CapacityError, CoreTag,
    DiagnosticOrigin, ExtendedLanguageRange, ExtendedLanguageRangeExt, ExtendedLanguageRangeStr,
    ExtensionMatchScore, LanguageHeaderExt, LanguageMatcher, PreferenceStrategy, RangeError,
    RangeErrorKind, RangeParseError, RefinedStrExt, StructuralMatcher, SubtagMatchLevel,
    VariantMatchScore, basic_filter, basic_lookup, basic_lookup_steps, basic_lookup_with_default,
    basic_range_matches, const_parse_basic_language_range, const_parse_extended_language_range,
    const_parse_language_tag, extended_filter, extended_range_matches,
    extended_range_to_basic_range, extended_range_to_basic_range_fixed, parse_basic_language_range,
    parse_basic_language_range_fixed, parse_extended_language_range, parse_language,
    parse_language_tag, parse_language_tag_fixed, parse_raw_basic_language_range,
    parse_raw_extended_language_range, parse_region, structural_fallback_chain,
    structural_fallback_chain_core_tag,
};

#[cfg(feature = "alloc")]
use fy_i18n_lang_tag_core::{
    LanguageTag, MatchResult, StructuralScore, basic_filter_vec, extended_filter_vec,
    extended_range_to_basic_range_string, parse_basic_language_range_cow,
    parse_basic_language_range_string, parse_extended_language_range_cow,
    parse_extended_language_range_string, parse_language_tag_string,
};

const CONST_BASIC_RANGE: BasicLanguageRange = match parse_basic_language_range("DE-ch-1996") {
    Ok(v) => v,
    Err(_) => panic!("valid basic range"),
};

const CONST_BASIC_RANGE_REF: &BasicLanguageRangeStr =
    match const_parse_basic_language_range("de-ch-1996") {
        Ok(v) => v,
        Err(_) => panic!("valid canonical basic range"),
    };

const CONST_EXTENDED_RANGE: ExtendedLanguageRange = match parse_extended_language_range("DE-*-DE") {
    Ok(v) => v,
    Err(_) => panic!("valid extended range"),
};

const CONST_EXTENDED_RANGE_REF: &ExtendedLanguageRangeStr =
    match const_parse_extended_language_range("de-*-de") {
        Ok(v) => v,
        Err(_) => panic!("valid canonical extended range"),
    };

#[test]
fn structural_matcher_hierarchy_script_conflict_and_options() {
    let matcher = StructuralMatcher::new();
    assert!(!matcher.allows_script_mismatch());
    assert!(matcher.allows_region_mismatch());
    assert!(!matcher.ignores_extensions());

    let req = parse_language_tag("zh-Hans-CN").expect("req");
    let zh_hans_cn = parse_language_tag("zh-Hans-CN").expect("exact");
    let zh_hans = parse_language_tag("zh-Hans").expect("hans");
    let zh_hans_sg = parse_language_tag("zh-Hans-SG").expect("hans sg");
    let zh_cn = parse_language_tag("zh-CN").expect("cn");
    let zh = parse_language_tag("zh").expect("zh");
    let zh_trad_cn = parse_language_tag("zh-Hant-CN").expect("hant");
    let cmn_hans_cn = parse_language_tag("cmn-Hans-CN").expect("cmn");

    assert_eq!(matcher.score(&req, &cmn_hans_cn), None);
    assert_eq!(matcher.score(&req, &zh_trad_cn), None);

    let s_exact = matcher.score(&req, &zh_hans_cn).expect("exact");
    let s_hans = matcher.score(&req, &zh_hans).expect("hans");
    let s_hans_sg = matcher.score(&req, &zh_hans_sg).expect("hans sg");
    let s_cn = matcher.score(&req, &zh_cn).expect("cn");
    let s_zh = matcher.score(&req, &zh).expect("zh");
    assert_eq!(s_exact.script, SubtagMatchLevel::Match);
    assert_eq!(s_exact.region, SubtagMatchLevel::Match);
    assert!(s_exact.variants.is_exact());
    assert!(s_exact.extensions.is_exact());
    assert!(s_exact > s_hans);
    assert!(s_hans > s_hans_sg);
    assert!(s_hans_sg > s_cn);
    assert!(s_cn > s_zh);

    let permissive = matcher.with_allow_script_mismatch(true);
    let s_trad = permissive.score(&req, &zh_trad_cn).expect("permissive");
    assert_eq!(s_trad.script, SubtagMatchLevel::Mismatch);
    assert!(s_zh > s_trad);

    let strict_region = matcher.with_allow_region_mismatch(false);
    assert_eq!(strict_region.score(&req, &zh_hans_sg), None);
    assert!(strict_region.score(&req, &zh_hans).is_some());

    // Also supports `CoreTag` matching.
    let core_req = CoreTag::new(
        parse_language("en").expect("en"),
        None,
        Some(parse_region("GB").expect("GB")),
    );
    let core_us = CoreTag::new(
        parse_language("en").expect("en"),
        None,
        Some(parse_region("US").expect("US")),
    );
    let core_en = CoreTag::new(parse_language("en").expect("en"), None, None);
    assert!(
        matcher.score(&core_req, &core_en).expect("en")
            > matcher.score(&core_req, &core_us).expect("us")
    );
    assert!(strict_region.score(&core_req, &core_us).is_none());
}

#[test]
fn structural_matcher_variants_extensions_private_reward_and_best_overall_fairness() {
    let matcher = StructuralMatcher::new();

    // 1. Two-pointer variant scoring: Exact > more shared > fewer extras.
    let req_v = parse_language_tag("sl-1994-biske").expect("req_v");
    let c_exact = parse_language_tag("sl-1994-biske").expect("exact");
    let c_partial = parse_language_tag("sl-1994").expect("partial");
    let c_partial_extra = parse_language_tag("sl-1994-rozaj").expect("partial_extra");
    let c_bare = parse_language_tag("sl").expect("bare");
    let c_diff = parse_language_tag("sl-rozaj").expect("diff");
    assert_eq!(
        VariantMatchScore::compare(req_v.variant_list(), c_exact.variant_list()),
        VariantMatchScore::Exact
    );
    assert!(matcher.score(&req_v, &c_exact) > matcher.score(&req_v, &c_partial));
    assert!(matcher.score(&req_v, &c_partial) > matcher.score(&req_v, &c_partial_extra));
    assert!(matcher.score(&req_v, &c_partial_extra) > matcher.score(&req_v, &c_bare));
    assert!(matcher.score(&req_v, &c_bare) > matcher.score(&req_v, &c_diff));

    // 2. Extension scoring, private-use positive match reward, and `ignore_extensions`.
    let req_ext = parse_language_tag("de-DE-u-ca-gregory-co-phonebk").expect("req_ext");
    let avail_both = parse_language_tag("de-DE-u-ca-gregory-co-phonebk").expect("both");
    let avail_partial = parse_language_tag("de-DE-u-co-phonebk").expect("partial");
    let avail_bare = parse_language_tag("de-DE").expect("bare");
    assert_eq!(
        ExtensionMatchScore::compare(&req_ext, &avail_both),
        ExtensionMatchScore::Exact
    );
    assert!(matcher.score(&req_ext, &avail_both) > matcher.score(&req_ext, &avail_partial));
    assert!(matcher.score(&req_ext, &avail_partial) > matcher.score(&req_ext, &avail_bare));

    // Positive reward for matching private-use extension: `en-u-ca-gregory-x-foo` prefers `en-x-foo` over `en` and `en-x-bar`.
    let req_priv = parse_language_tag("en-u-ca-gregory-x-foo").expect("req_priv");
    let cand_same_priv = parse_language_tag("en-x-foo").expect("same priv");
    let cand_diff_priv = parse_language_tag("en-x-bar").expect("diff priv");
    let cand_no_ext = parse_language_tag("en").expect("no ext");
    assert!(matcher.score(&req_priv, &cand_same_priv) > matcher.score(&req_priv, &cand_no_ext));
    assert!(matcher.score(&req_priv, &cand_no_ext) > matcher.score(&req_priv, &cand_diff_priv));

    let ignore_ext = matcher.with_ignore_extensions(true);
    assert_eq!(
        ignore_ext.score(&req_ext, &avail_both),
        ignore_ext.score(&req_ext, &avail_bare)
    );

    // 3. No cross-preference score inflation under `BestOverallScore`:
    // an exact primary preference `en` must never lose to a mismatched secondary preference `fr-Latn-FR` vs `fr-Latn-CA`.
    let prefs_no_inflate = [
        parse_language_tag("en").expect("en"),
        parse_language_tag("fr-Latn-FR").expect("fr-Latn-FR"),
    ];
    let avail_no_inflate = [
        parse_language_tag("en").expect("en"),
        parse_language_tag("fr-Latn-CA").expect("fr-Latn-CA"),
    ];
    let pick_en = matcher
        .select_best_for_preferences(
            &prefs_no_inflate,
            &avail_no_inflate,
            PreferenceStrategy::BestOverallScore,
        )
        .expect("en exact must win");
    assert_eq!(pick_en.requested_index, 0);
    assert_eq!(pick_en.candidate.as_str(), "en");

    // Exact primary `en` and exact richer secondary `fr-1996-u-ca-gregory` tie for top score; primary preference wins.
    let prefs_tie_exact = [
        parse_language_tag("en").expect("en"),
        parse_language_tag("fr-1996-u-ca-gregory").expect("fr rich"),
    ];
    let avail_tie_exact = [
        parse_language_tag("fr-1996-u-ca-gregory").expect("fr rich"),
        parse_language_tag("en").expect("en"),
    ];
    let pick_first_exact = matcher
        .select_best_for_preferences(
            &prefs_tie_exact,
            &avail_tie_exact,
            PreferenceStrategy::BestOverallScore,
        )
        .expect("first exact preference wins tie");
    assert_eq!(pick_first_exact.requested_index, 0);
    assert_eq!(pick_first_exact.candidate.as_str(), "en");

    // Contrast multi-preference negotiation strategies: [fr-CA, en-US] vs [fr-FR, en-US].
    let prefs = [
        parse_language_tag("fr-CA").expect("fr-CA"),
        parse_language_tag("en-US").expect("en-US"),
    ];
    let avail = [
        parse_language_tag("fr-FR").expect("fr-FR"),
        parse_language_tag("en-US").expect("en-US"),
    ];
    let first_hit = matcher
        .select_best_for_preferences(&prefs, &avail, PreferenceStrategy::FirstMatchingPreference)
        .expect("first hit");
    assert_eq!(first_hit.requested_index, 0);
    assert_eq!(first_hit.candidate.as_str(), "fr-FR");

    let best_overall = matcher
        .select_best_for_preferences(&prefs, &avail, PreferenceStrategy::BestOverallScore)
        .expect("best overall");
    assert_eq!(best_overall.requested_index, 1);
    assert_eq!(best_overall.candidate.as_str(), "en-US");

    // Deterministic tie-breaking: first candidate in the slice wins.
    let tie_avail = [
        parse_language_tag("en-GB").expect("en-GB"),
        parse_language_tag("en-AU").expect("en-AU"),
    ];
    let tie_req = const_parse_language_tag("en-US").expect("en-US");
    let tie_best = matcher.select_best(tie_req, &tie_avail).expect("tie best");
    assert_eq!(tie_best.candidate_index, 0);
    assert_eq!(tie_best.candidate.as_str(), "en-GB");
}

#[test]
fn structural_fallback_chain_zero_copy_core_tag_and_und_toggle() {
    let rich = parse_language_tag_fixed::<128>("zh-Hans-CN-1996-fonipa-a-bb-u-co-pinyin-x-p1-p2")
        .expect("rich tag");

    let expected = [
        "zh-Hans-CN-1996-fonipa-a-bb-u-co-pinyin-x-p1-p2",
        "zh-Hans-CN-1996-fonipa-a-bb-u-co-pinyin",
        "zh-Hans-CN-1996-fonipa",
        "zh-Hans-CN-1996",
        "zh-Hans-CN",
        "zh-Hans",
        "zh",
    ];
    let mut iter = structural_fallback_chain(&rich);
    for exp in expected {
        let step = iter.next().expect("expected fallback step");
        assert_eq!(step.as_str(), exp);
        assert_eq!(step.as_str().as_ptr(), rich.as_str().as_ptr());
    }
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next(), None);

    // Verify `with_und_fallback(true / false)` toggle.
    let zh_cn = parse_language_tag("zh-CN").expect("zh-CN");
    let mut with_und = structural_fallback_chain(&zh_cn).with_und_fallback(true);
    assert_eq!(with_und.next().map(RefinedStrExt::as_str), Some("zh-CN"));
    assert_eq!(with_und.next().map(RefinedStrExt::as_str), Some("zh"));
    assert_eq!(with_und.next().map(RefinedStrExt::as_str), Some("und"));
    assert_eq!(with_und.next(), None);

    let mut without_und = structural_fallback_chain(&zh_cn)
        .with_und_fallback(true)
        .with_und_fallback(false);
    assert_eq!(without_und.next().map(RefinedStrExt::as_str), Some("zh-CN"));
    assert_eq!(without_und.next().map(RefinedStrExt::as_str), Some("zh"));
    assert_eq!(without_und.next(), None);

    let und_u = parse_language_tag("und-u-cu-usd").expect("und-u");
    let mut und_iter = structural_fallback_chain(&und_u).with_und_fallback(true);
    assert_eq!(
        und_iter.next().map(RefinedStrExt::as_str),
        Some("und-u-cu-usd")
    );
    assert_eq!(und_iter.next().map(RefinedStrExt::as_str), Some("und"));
    assert_eq!(und_iter.next(), None);

    // `structural_fallback_chain_core_tag` (pure `CoreTag` fallback chain).
    let core_zh = CoreTag::parse("zh-Hans-CN").expect("core");
    let mut core_iter = structural_fallback_chain_core_tag(core_zh).with_und_fallback(true);
    assert_eq!(
        core_iter.next(),
        Some(CoreTag::parse("zh-Hans-CN").unwrap())
    );
    assert_eq!(core_iter.next(), Some(CoreTag::parse("zh-Hans").unwrap()));
    assert_eq!(core_iter.next(), Some(CoreTag::parse("zh").unwrap()));
    assert_eq!(core_iter.next(), Some(CoreTag::UND));
    assert_eq!(core_iter.next(), None);
}

#[test]
fn rfc4647_range_parsing_const_monotonicity_and_conversion() {
    assert_eq!(CONST_BASIC_RANGE.as_str(), "de-ch-1996");
    assert_eq!(CONST_BASIC_RANGE, *CONST_BASIC_RANGE_REF);
    assert_eq!(CONST_EXTENDED_RANGE.as_str(), "de-*-de");
    assert_eq!(CONST_EXTENDED_RANGE, *CONST_EXTENDED_RANGE_REF);

    assert_eq!(
        parse_basic_language_range(""),
        Err(RangeError::Parse(RangeParseError::without_span(
            RangeErrorKind::EmptyInput
        )))
    );
    assert_eq!(
        parse_basic_language_range("*-US"),
        Err(RangeError::Parse(RangeParseError::with_span(
            RangeErrorKind::InvalidPrimarySubtag,
            DiagnosticOrigin::BasicLanguageRange,
            0,
            1,
        )))
    );
    assert_eq!(
        parse_basic_language_range("en-*"),
        Err(RangeError::Parse(RangeParseError::with_span(
            RangeErrorKind::InvalidSubtag,
            DiagnosticOrigin::BasicLanguageRange,
            3,
            4,
        )))
    );
    // Multi-byte UTF-8 non-ASCII span must slice cleanly on char boundaries.
    let non_ascii = "en-中";
    let err = match parse_basic_language_range(non_ascii) {
        Err(RangeError::Parse(e)) => e,
        other => panic!("expected NonAscii, got {other:?}"),
    };
    assert_eq!(err.kind, RangeErrorKind::NonAscii);
    let sp = err.span.expect("span");
    assert_eq!(&non_ascii[sp.start..sp.end], "中");

    assert_eq!(
        const_parse_basic_language_range("de-DE")
            .expect_err("uppercase")
            .kind,
        RangeErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_extended_language_range("de-*-DE")
            .expect_err("uppercase")
            .kind,
        RangeErrorKind::NotCanonical
    );
    assert_eq!(
        parse_extended_language_range("123-*"),
        Err(RangeError::Parse(RangeParseError::with_span(
            RangeErrorKind::InvalidPrimarySubtag,
            DiagnosticOrigin::ExtendedLanguageRange,
            0,
            3,
        )))
    );
    assert_eq!(
        parse_extended_language_range("en-**"),
        Err(RangeError::Parse(RangeParseError::with_span(
            RangeErrorKind::InvalidSubtag,
            DiagnosticOrigin::ExtendedLanguageRange,
            3,
            5,
        )))
    );
    assert_eq!(
        parse_basic_language_range_fixed::<4>("de-ch"),
        Err(RangeError::Capacity(CapacityError::new(5, 4)))
    );
}

#[test]
fn rfc4647_range_monotonicity_and_downgrade_conversion() {
    let raw_basic = parse_raw_basic_language_range("DE-CH").expect("raw basic");
    let raw_ext = parse_raw_extended_language_range("DE-*-DE").expect("raw ext");
    assert!(!raw_basic.is_wildcard_range());
    assert!(
        parse_basic_language_range("*")
            .expect("*")
            .is_wildcard_range()
    );
    assert!(raw_basic.matches_basic(const_parse_language_tag("de-CH-1996").expect("tag")));
    assert!(raw_basic.matches_extended(const_parse_language_tag("de-Latn-CH").expect("tag")));
    assert!(raw_ext.matches_extended(const_parse_language_tag("de-Latn-DE").expect("tag")));
    assert_eq!(raw_ext.to_basic_range().expect("method").as_str(), "de-de");
    assert_eq!(
        raw_ext
            .to_basic_range_fixed::<5>()
            .expect("fixed 5")
            .as_str(),
        "de-de"
    );

    let refined_range: Subset<LenGe<2>, BasicLanguageRange> =
        Subset::try_from_val(CONST_BASIC_RANGE).expect("len >= 2");
    assert!(refined_range.matches_basic(const_parse_language_tag("de-CH-1996").expect("tag")));
    assert!(
        refined_range.matches_extended(const_parse_language_tag("de-Latn-CH-1996").expect("t"))
    );
    assert_eq!(refined_range.lookup_steps().count(), 3);

    assert_eq!(
        extended_range_to_basic_range_fixed::<5>(
            &parse_extended_language_range("en-*-US").expect("en-*-US")
        )
        .expect("fits in 5")
        .as_str(),
        "en-us"
    );
    assert_eq!(
        extended_range_to_basic_range_fixed::<4>(
            &parse_extended_language_range("en-*-US").expect("en-*-US")
        ),
        Err(CapacityError::new(5, 4))
    );
    assert_eq!(
        extended_range_to_basic_range(&parse_extended_language_range("*-CH").expect("*-CH"))
            .expect("*")
            .as_str(),
        "*"
    );
    assert_eq!(
        extended_range_to_basic_range(
            &parse_extended_language_range("zh-*-Hans-*-CN-*").expect("z")
        )
        .expect("zh-hans-cn")
        .as_str(),
        "zh-hans-cn"
    );
}

#[test]
fn rfc4647_basic_and_extended_filtering_conformance() {
    let r_de_de = parse_basic_language_range("de-de").expect("de-de");
    let r_en = parse_basic_language_range("en").expect("en");
    let r_star = parse_basic_language_range("*").expect("*");

    assert!(basic_range_matches(
        &r_de_de,
        const_parse_language_tag("de-DE").expect("t")
    ));
    assert!(basic_range_matches(
        &r_de_de,
        const_parse_language_tag("de-DE-1996").expect("t")
    ));
    assert!(!basic_range_matches(
        &r_de_de,
        const_parse_language_tag("de-Deva").expect("t")
    ));
    assert!(!basic_range_matches(
        &r_de_de,
        const_parse_language_tag("de-Latn-DE").expect("t")
    ));
    assert!(!basic_range_matches(
        &r_en,
        const_parse_language_tag("eng").expect("t")
    ));
    assert!(basic_range_matches(
        &r_star,
        const_parse_language_tag("zh-Hans-CN").expect("t")
    ));

    // Zero-allocation deduplicating priority-list Basic Filtering (including `"*"` early termination and `size_hint` upper bound).
    let basic_prio = [
        parse_basic_language_range("de-DE").expect("de-DE"),
        parse_basic_language_range("de").expect("de"),
        parse_basic_language_range("*").expect("*"),
        parse_basic_language_range("fr").expect("fr"),
    ];
    let tags = [
        parse_language_tag("en-US").expect("en-US"),
        parse_language_tag("de-AT").expect("de-AT"),
        parse_language_tag("de-DE-1996").expect("de-DE-1996"),
        parse_language_tag("fr").expect("fr"),
    ];
    let mut bf = basic_filter(&basic_prio, &tags);
    assert_eq!(bf.size_hint(), (0, Some(4)));
    assert_eq!(bf.next().map(RefinedStrExt::as_str), Some("de-DE-1996"));
    assert_eq!(bf.next().map(RefinedStrExt::as_str), Some("de-AT"));
    assert_eq!(bf.next().map(RefinedStrExt::as_str), Some("en-US"));
    assert_eq!(bf.next().map(RefinedStrExt::as_str), Some("fr"));
    assert_eq!(bf.next(), None);
    assert_eq!(bf.size_hint(), (0, Some(0)));
}

#[test]
fn rfc4647_extended_filtering_conformance() {
    // RFC 4647 §3.3.2 Extended Filtering
    let r_ext = parse_extended_language_range("de-*-DE").expect("de-*-DE");
    for should_match in [
        "de-DE",
        "de-Latn-DE",
        "de-Latf-DE",
        "de-DE-x-goethe",
        "de-Latn-DE-1996",
        "de-Deva-DE",
    ] {
        let tag = parse_language_tag(should_match).expect("valid tag");
        assert!(
            extended_range_matches(&r_ext, &tag),
            "de-*-DE should match {should_match}"
        );
    }
    for should_reject in ["de", "de-x-DE", "de-Deva"] {
        let tag = parse_language_tag(should_reject).expect("valid tag");
        assert!(
            !extended_range_matches(&r_ext, &tag),
            "de-*-DE must NOT match {should_reject}"
        );
    }

    let r_star_ch = parse_extended_language_range("*-CH").expect("*-CH");
    assert!(extended_range_matches(
        &r_star_ch,
        const_parse_language_tag("de-CH").expect("t")
    ));
    assert!(extended_range_matches(
        &r_star_ch,
        const_parse_language_tag("de-Latn-CH").expect("t")
    ));
    assert!(!extended_range_matches(
        &r_star_ch,
        const_parse_language_tag("en-x-ch").expect("t")
    ));

    let ext_prio = [
        parse_extended_language_range("de-*-DE").expect("de-*-DE"),
        parse_extended_language_range("*-CH").expect("*-CH"),
    ];
    let ext_tags = [
        parse_language_tag("fr-CH").expect("fr-CH"),
        parse_language_tag("de-Latn-DE").expect("de-Latn-DE"),
        parse_language_tag("de-x-DE").expect("de-x-DE"),
        parse_language_tag("de-CH").expect("de-CH"),
    ];
    let mut ef = extended_filter(&ext_prio, &ext_tags);
    assert_eq!(ef.size_hint(), (0, Some(4)));
    assert_eq!(ef.next().map(RefinedStrExt::as_str), Some("de-Latn-DE"));
    assert_eq!(ef.next().map(RefinedStrExt::as_str), Some("fr-CH"));
    assert_eq!(ef.next().map(RefinedStrExt::as_str), Some("de-CH"));
    assert_eq!(ef.next(), None);
    assert_eq!(ef.size_hint(), (0, Some(0)));

    // Early termination on all-wildcard `*-*`.
    let all_star = [
        parse_extended_language_range("*-*").expect("*-*"),
        parse_extended_language_range("fr").expect("fr"),
    ];
    assert_eq!(extended_filter(&all_star, &ext_tags).count(), 4);
}

#[test]
fn rfc4647_lookup_steps_and_lookup_conformance() {
    // 1. RFC 4647 §3.4 official example: singleton `x` is stripped together with the trailing subtag.
    let range = parse_basic_language_range("zh-Hant-CN-x-private1-private2").expect("range");
    let expected_steps = [
        "zh-hant-cn-x-private1-private2",
        "zh-hant-cn-x-private1",
        "zh-hant-cn",
        "zh-hant",
        "zh",
    ];
    let mut steps = basic_lookup_steps(&range);
    for exp in expected_steps {
        assert_eq!(steps.next().map(RefinedStrExt::as_str), Some(exp));
    }
    assert_eq!(steps.next(), None);

    // 2. RFC 4647 §3.4 leading singleton termination: never yield a dangling `"x"` / `"i"` / `"a"`.
    let priv_range = parse_basic_language_range("x-private1-private2").expect("priv");
    let mut priv_steps = priv_range.lookup_steps();
    assert_eq!(
        priv_steps.next().map(RefinedStrExt::as_str),
        Some("x-private1-private2")
    );
    assert_eq!(
        priv_steps.next().map(RefinedStrExt::as_str),
        Some("x-private1")
    );
    assert_eq!(priv_steps.next(), None);

    let i_range = parse_basic_language_range("i-klingon").expect("i-klingon");
    let mut i_steps = i_range.lookup_steps();
    assert_eq!(i_steps.next().map(RefinedStrExt::as_str), Some("i-klingon"));
    assert_eq!(i_steps.next(), None);

    let chain_singletons = parse_basic_language_range("a-b-c").expect("a-b-c");
    let mut cs = chain_singletons.lookup_steps();
    assert_eq!(cs.next().map(RefinedStrExt::as_str), Some("a-b-c"));
    assert_eq!(cs.next(), None);

    // Consecutive interior singletons are stripped together (`en-a-b-foo` -> `en`).
    let multi_singleton = parse_basic_language_range("en-a-b-foo").expect("multi");
    let mut ms = basic_lookup_steps(&multi_singleton);
    assert_eq!(ms.next().map(RefinedStrExt::as_str), Some("en-a-b-foo"));
    assert_eq!(ms.next().map(RefinedStrExt::as_str), Some("en"));
    assert_eq!(ms.next(), None);

    let star = parse_basic_language_range("*").expect("*");
    assert_eq!(basic_lookup_steps(&star).next(), None);

    // 3. RFC 4647 §3.4 Lookup table matching.
    let prio = [
        parse_basic_language_range("*").expect("*"),
        parse_basic_language_range("de-CH").expect("de-CH"),
        parse_basic_language_range("ja-JP").expect("ja-JP"),
    ];
    let avail_only_specific = [
        parse_language_tag("de-CH-1996").expect("de-CH-1996"),
        parse_language_tag("ja").expect("ja"),
    ];
    let hit = basic_lookup(&prio, &avail_only_specific).expect("ja hit");
    assert_eq!(hit.as_str(), "ja");

    let avail_with_de = [
        parse_language_tag("de").expect("de"),
        parse_language_tag("de-CH-1996").expect("de-CH-1996"),
    ];
    let hit_de = basic_lookup(&prio, &avail_with_de).expect("de hit");
    assert_eq!(hit_de.as_str(), "de");

    let default_tag = parse_language_tag("en").expect("en");
    let miss_prio = [parse_basic_language_range("ko-KR").expect("ko-KR")];
    assert_eq!(basic_lookup(&miss_prio, &avail_with_de), None);
    assert_eq!(
        basic_lookup_with_default(&miss_prio, &avail_with_de, &default_tag).as_str(),
        "en"
    );
}

#[cfg(feature = "alloc")]
#[test]
fn alloc_rank_copy_match_result_filter_vec_and_cow_range_parsers() {
    extern crate alloc;
    use alloc::borrow::Cow;
    use alloc::string::String;
    use alloc::vec::Vec;

    let matcher = StructuralMatcher::new();
    let req = parse_language_tag_string("zh-Hans-CN").expect("req");
    let avail_strings: [LanguageTag<String>; 2] = [
        parse_language_tag_string("zh-Hans-CN").expect("cn"),
        parse_language_tag_string("zh-Hans").expect("hans"),
    ];
    // `MatchResult<'_, LanguageTag<String>, StructuralScore>` implements `Copy` even when `A` is not `Copy`.
    let best: MatchResult<'_, LanguageTag<String>, StructuralScore> =
        matcher.select_best(&req, &avail_strings).expect("hit");
    let best_copy = best;
    assert_eq!(best.candidate.as_str(), best_copy.candidate.as_str());

    let avail = [
        parse_language_tag("zh").expect("zh"),
        parse_language_tag("zh-Hant-TW").expect("hant"),
        parse_language_tag("zh-Hans-SG").expect("sg"),
        parse_language_tag("zh-Hans").expect("hans"),
        parse_language_tag("zh-Hans-CN").expect("cn"),
        parse_language_tag("en-US").expect("en"),
    ];
    let ranked = matcher.rank(&req, &avail);
    let ranked_strs: Vec<&str> = ranked.iter().map(|r| r.candidate.as_str()).collect();
    assert_eq!(ranked_strs, ["zh-Hans-CN", "zh-Hans", "zh-Hans-SG", "zh"]);

    let b_str = parse_basic_language_range_string("ZH-Hans").expect("b_str");
    assert_eq!(b_str.as_str(), "zh-hans");
    let b_cow_b = parse_basic_language_range_cow("zh-hans").expect("b_cow_b");
    assert!(matches!(b_cow_b.as_inner(), Cow::Borrowed(_)));
    let b_cow_o = parse_basic_language_range_cow("ZH-Hans").expect("b_cow_o");
    assert!(matches!(b_cow_o.as_inner(), Cow::Owned(_)));

    let e_str = parse_extended_language_range_string("ZH-*-CN").expect("e_str");
    assert_eq!(e_str.as_str(), "zh-*-cn");
    let e_cow_b = parse_extended_language_range_cow("zh-*-cn").expect("e_cow_b");
    assert!(matches!(e_cow_b.as_inner(), Cow::Borrowed(_)));
    let e_cow_o = parse_extended_language_range_cow("ZH-*-CN").expect("e_cow_o");
    assert!(matches!(e_cow_o.as_inner(), Cow::Owned(_)));
    assert_eq!(
        extended_range_to_basic_range_string(&e_str).as_str(),
        "zh-cn"
    );
    assert_eq!(e_str.to_basic_range_string().as_str(), "zh-cn");

    let bf: Vec<&str> = basic_filter_vec(&[b_str], &avail)
        .into_iter()
        .map(RefinedStrExt::as_str)
        .collect();
    assert_eq!(bf, ["zh-Hans-SG", "zh-Hans", "zh-Hans-CN"]);

    let ef: Vec<&str> = extended_filter_vec(&[e_str], &avail)
        .into_iter()
        .map(RefinedStrExt::as_str)
        .collect();
    assert_eq!(ef, ["zh-Hans-CN"]);
}
