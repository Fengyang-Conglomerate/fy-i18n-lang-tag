//! End-to-end conformance regression and downstream consumer boundary tests (with `#![forbid(unsafe_code)]`).
//!
//! Compiles and runs under every facade feature combination (from pure `default` with no heap or
//! knowledge tables up to `--all-features`), verifying modern UTS #35 / CLDR 49.1 / RFC 4647
//! conformance, cross-carrier semantic parity, and downstream `fy-refine` monotonic composition contracts.

#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

use fy_i18n_lang_tag::fy_refine::prelude::*;
use fy_i18n_lang_tag::prelude::*;
use fy_i18n_lang_tag::{
    GetLanguage, GetRegion, GetScript, HasCanonicalLanguageTag, basic_filter, basic_lookup,
    basic_lookup_with_default, compose_language_tag, extended_filter, from_bcp47_language_tag,
    from_cldr_language_tag, parse_basic_language_range, parse_extended_language_range,
    parse_language, parse_language_id, parse_language_tag, parse_language_tag_fixed, parse_region,
    parse_script, structural_fallback_chain, to_cldr_language_tag, to_cldr_language_tag_fixed,
    with_core_tag,
};

#[cfg(feature = "alloc")]
use fy_i18n_lang_tag::{
    parse_language_tag_arc, parse_language_tag_box, parse_language_tag_cow,
    parse_language_tag_string, to_cldr_language_tag_string,
};

#[cfg(feature = "valid")]
use fy_i18n_lang_tag::{
    HasValidLanguageTag, canonicalize_bcp47_language_tag, canonicalize_language_tag,
    inspect_variant_prefixes, knowledge_fallback_chain, maximize_language_tag,
    minimize_language_tag, minimize_language_tag_favor_script, parent_locale,
    validate_language_tag,
};

fn accept_canonical_tag(tag: &(impl ?Sized + HasCanonicalLanguageTag)) -> &str {
    tag.as_str()
}

// ============================================================================
// 1. Pure-syntax and RFC 4647 end-to-end conformance (runs with zero features)
// ============================================================================

#[test]
fn facade_core_normalization_legacy_and_rfc4647() {
    let tag =
        parse_language_tag_fixed::<64>("ZH-hans-cn-u-co-PINYIN-kn-TRUE-ca-CHINESE-a-foo-x-bar")
            .expect("fits in 64 bytes");
    assert_eq!(
        tag.as_str(),
        "zh-Hans-CN-a-foo-u-ca-chinese-co-pinyin-kn-x-bar"
    );
    assert_eq!(accept_canonical_tag(&tag), tag.as_str());

    // `LanguageId ⊂ LanguageTag` passes seamlessly through the facade root `HasCanonicalLanguageTag`.
    let lid = parse_language_id("zh-Hans-CN").expect("lid");
    assert_eq!(accept_canonical_tag(&lid), "zh-Hans-CN");

    // Explicit CLDR underscore and `root` adaptation boundaries
    let cldr_in = from_cldr_language_tag("zh_Hant_TW").expect("cldr underscore");
    assert_eq!(cldr_in.as_str(), "zh-Hant-TW");
    assert_eq!(
        to_cldr_language_tag(&cldr_in).expect("fits").as_str(),
        "zh_Hant_TW"
    );
    assert_eq!(
        to_cldr_language_tag_fixed::<16>(&cldr_in)
            .expect("fits 16")
            .as_str(),
        "zh_Hant_TW"
    );
    let root_in = from_cldr_language_tag("root").expect("cldr root");
    assert_eq!(root_in.as_str(), "und");

    // Explicit BCP 47 standalone `x-` private-use adaptation boundary
    let bcp_priv = from_bcp47_language_tag("x-custom-tag").expect("standalone private");
    assert_eq!(bcp_priv.as_str(), "und-x-custom-tag");

    // Re-parse-free composition and editing round-trips
    let edited = with_core_tag(&cldr_in, CoreTag::parse("zh-Hans-SG").unwrap()).unwrap();
    assert_eq!(edited.as_str(), "zh-Hans-SG");
    let composed = compose_language_tag(
        CoreTag::new(
            parse_language("ja").unwrap(),
            Some(parse_script("Kana").unwrap()),
            Some(parse_region("JP").unwrap()),
        ),
        None,
    )
    .unwrap();
    assert_eq!(composed.as_str(), "ja-Kana-JP");

    // RFC 4647 filtering and lookup checks
    let pool = [
        parse_language_tag("de-DE").unwrap(),
        parse_language_tag("de-Latn-DE").unwrap(),
        parse_language_tag("de-Latf-DE").unwrap(),
        parse_language_tag("de-DE-1996").unwrap(),
        parse_language_tag("fr-FR").unwrap(),
    ];
    let basic_r = parse_basic_language_range("de-de").unwrap();
    assert_eq!(basic_filter(&[basic_r], &pool).count(), 2);

    let ext_r = parse_extended_language_range("de-*-de").unwrap();
    assert_eq!(extended_filter(&[ext_r], &pool).count(), 4);

    let lookup_r = parse_basic_language_range("de-de-1996").unwrap();
    assert_eq!(
        basic_lookup(&[lookup_r], &pool).map(RefinedStrExt::as_str),
        Some("de-DE-1996")
    );
    let fallback_default = parse_language_tag("en-US").unwrap();
    let miss_r = parse_basic_language_range("ja-jp").unwrap();
    assert_eq!(
        basic_lookup_with_default(&[miss_r], &pool, &fallback_default).as_str(),
        "en-US"
    );

    assert!(LanguageTagStr::try_from_ref("ZH-hans-cn").is_err());
    assert!(LanguageTagStr::try_from_ref("en-u-kn-true").is_err());
    assert!(LanguageTagStr::try_from_ref("en-u-co-pinyin-ca-gregory").is_err());
    assert!(LanguageTagStr::try_from_ref("zh-Hans-CN").is_ok());

    assert_eq!(structural_fallback_chain(&cldr_in).count(), 3);
}

// ============================================================================
// 2. Cross-carrier semantic parity and downstream custom refinements (all carriers under `alloc`)
// ============================================================================

#[cfg(feature = "alloc")]
#[test]
fn cross_carrier_semantic_parity_and_downstream_refinement() {
    let raw = "zh-Hans-CN-u-ca-chinese";
    let fixed32 = parse_language_tag(raw).unwrap();
    let fixed64 = parse_language_tag_fixed::<64>(raw).unwrap();
    let owned_str = parse_language_tag_string(raw).unwrap();
    let boxed = parse_language_tag_box(raw).unwrap();
    let arced = parse_language_tag_arc(raw).unwrap();
    let cow = parse_language_tag_cow(raw).unwrap();

    assert!(matches!(cow.as_inner(), alloc::borrow::Cow::Borrowed(_)));
    assert_eq!(fixed32.as_str(), fixed64.as_str());
    assert_eq!(fixed32.as_str(), owned_str.as_str());
    assert_eq!(fixed32.as_str(), boxed.as_str());
    assert_eq!(fixed32.as_str(), arced.as_str());
    assert_eq!(fixed32.as_str(), cow.as_str());
    assert_eq!(
        to_cldr_language_tag_string(&fixed32),
        "zh_Hans_CN_u_ca_chinese"
    );

    let matcher = StructuralMatcher::new();
    let s1 = matcher.score(&fixed32, &owned_str).unwrap();
    let s2 = matcher.score(&boxed, &arced).unwrap();
    let s3 = matcher.score(&cow, &fixed64).unwrap();
    assert_eq!(s1, s2);
    assert_eq!(s2, s3);
}

#[test]
fn downstream_custom_predicate_combinator_monotonicity() {
    type HasNumericRegion = then!(GetRegion, IsSomeAnd<LenEq<3>>);
    type TagWithNumericRegion = Subset<HasNumericRegion, LanguageTag>;
    type HasExplicitScript = then!(GetScript, IsSome);
    type HasTwoLetterLang = then!(GetLanguage, LenEq<2>);
    type RefinedTag = Subset<and_fork!(HasTwoLetterLang, HasExplicitScript), LanguageTag>;

    let es_419 = parse_language_tag("es-419").unwrap();
    let es_mx = parse_language_tag("es-MX").unwrap();

    let refined = TagWithNumericRegion::try_from_val(es_419).expect("419 has length 3");
    assert!(TagWithNumericRegion::try_from_val(es_mx).is_err());

    assert_eq!(refined.language().as_str(), "es");
    assert_eq!(refined.region().map(RefinedStrExt::as_str), Some("419"));

    let zh_hans = parse_language_tag("zh-Hans-CN").unwrap();
    let ok = RefinedTag::try_from_val(zh_hans).expect("zh (2) + Hans (Some)");
    assert_eq!(ok.as_str(), "zh-Hans-CN");
}

// ============================================================================
// 3. CLDR 49.1 / UTS #35 knowledge-layer end-to-end conformance (under `valid`)
// ============================================================================

#[cfg(feature = "valid")]
fn require_valid_tag(tag: &(impl ?Sized + HasValidLanguageTag)) -> &str {
    tag.as_str()
}

#[cfg(feature = "valid")]
#[test]
fn cldr49_end_to_end_conformance_and_monotonic_valid_refinement() {
    type ValidTagWithRegion = Subset<then!(GetRegion, IsSome), ValidLanguageTag>;

    assert!(validate_language_tag(parse_language_tag("iw").unwrap()).is_err());
    assert!(validate_language_tag(parse_language_tag("zzz").unwrap()).is_err());
    assert!(validate_language_tag(parse_language_tag("en-u-ca").unwrap()).is_err());
    assert!(validate_language_tag(parse_language_tag("en-u-sd-uszzzz").unwrap()).is_err());
    assert!(validate_language_tag(parse_language_tag("en-CA-u-sd-gbsct").unwrap()).is_err());

    let valid_tw = validate_language_tag(parse_language_tag("zh-Hant-TW").unwrap()).unwrap();
    let refined_valid = ValidTagWithRegion::try_from_val(valid_tw).expect("TW is Some");
    assert_eq!(require_valid_tag(&refined_valid), "zh-Hant-TW");
    assert_eq!(inspect_variant_prefixes(&refined_valid).count(), 0);
    assert_eq!(knowledge_fallback_chain(&refined_valid).count(), 3);
    assert_eq!(
        minimize_language_tag(&refined_valid).unwrap().as_str(),
        "zh-TW"
    );
    assert_eq!(
        minimize_language_tag_favor_script(&refined_valid)
            .unwrap()
            .as_str(),
        "zh-Hant"
    );
    assert_eq!(
        maximize_language_tag(&parse_language_tag("zh-TW").unwrap())
            .unwrap()
            .as_str(),
        "zh-Hant-TW"
    );
}

#[cfg(feature = "valid")]
#[test]
fn cldr49_annex_c_and_parent_locales_end_to_end() {
    let dirty_inputs = [
        ("iw-FX", "he-FR"),
        ("sh", "sr-Latn"),
        ("hy-SU", "hy-AM"),
        ("en-SU", "en-RU"),
        ("hye-arevmda", "hyw"),
        ("en-u-ca-islamicc-kb-yes", "en-u-ca-islamic-civil-kb"),
        ("en-u-rg-fi01-sd-cn11", "en-u-rg-axzzzz-sd-cnbj"),
        ("en-t-iw-m0-names", "en-t-he-m0-prprname"),
    ];
    for (input, expected) in dirty_inputs {
        let parsed = parse_language_tag(input).unwrap();
        let cleaned = canonicalize_language_tag(&parsed).unwrap();
        assert_eq!(cleaned.as_str(), expected);
        assert!(
            validate_language_tag(cleaned).is_ok(),
            "`{expected}` should pass CLDR 49.1 validation"
        );
    }

    let legacy_pairs = [
        ("i-klingon", "tlh"),
        ("i-enochian", "und-x-i-enochian"),
        ("zh-cmn-Hans-CN", "zh-Hans-CN"),
        ("zh-yue-HK", "yue-HK"),
        ("en-GB-oed", "en-GB-oxendict"),
    ];
    for (input, expected) in legacy_pairs {
        let cleaned = canonicalize_bcp47_language_tag(input).unwrap();
        assert_eq!(cleaned.as_str(), expected);
        assert!(validate_language_tag(cleaned).is_ok());
    }

    assert_eq!(
        parent_locale(CoreTag::parse("zh-Hant-MO").unwrap()),
        Some(CoreTag::parse("zh-Hant-HK").unwrap())
    );
    let matcher = KnowledgeMatcher::new();
    let req = ResolvedLanguageTag::from_language_tag(parse_language_tag("en-AT").unwrap());
    let pool = [
        ResolvedLanguageTag::from_language_tag(parse_language_tag("en-US").unwrap()),
        ResolvedLanguageTag::from_language_tag(parse_language_tag("en-AU").unwrap()),
        ResolvedLanguageTag::from_language_tag(parse_language_tag("en-DE").unwrap()),
        ResolvedLanguageTag::from_language_tag(parse_language_tag("en-001").unwrap()),
        ResolvedLanguageTag::from_language_tag(parse_language_tag("en-150").unwrap()),
    ];
    assert_eq!(
        matcher
            .select_best(&req, &pool)
            .unwrap()
            .candidate
            .as_tag_str()
            .as_str(),
        "en-150"
    );
    assert_eq!(
        matcher
            .select_best(&req, &pool[..4])
            .unwrap()
            .candidate
            .as_tag_str()
            .as_str(),
        "en-001"
    );
    assert_eq!(
        matcher
            .select_best(&req, &pool[..3])
            .unwrap()
            .candidate
            .as_tag_str()
            .as_str(),
        "en-DE"
    );
    assert_eq!(
        matcher
            .select_best(&req, &pool[..2])
            .unwrap()
            .candidate
            .as_tag_str()
            .as_str(),
        "en-AU"
    );
}
