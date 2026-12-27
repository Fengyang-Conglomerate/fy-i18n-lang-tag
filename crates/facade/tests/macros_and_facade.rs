//! Integration tests for the facade and compile-time procedural macros (with `#![forbid(unsafe_code)]`):
//! covers all 18 pure-syntax macros, 11 CLDR 49.1 knowledge macros, pattern-binding hygiene,
//! zero module leakage from `prelude`, `const`/`static` evaluation, custom capacities,
//! renamed facade paths, and standalone `valid` crate paths.

#![forbid(unsafe_code)]

#[cfg(feature = "macro")]
mod prelude_isolation {
    use fy_i18n_lang_tag::prelude::*;

    // Enabling the `macro` feature must not leak the `core_tag` projection module from `prelude` into the type/module namespace.
    mod core_tag {
        pub(super) const LOCAL_SENTINEL: u8 = 7;
    }

    #[test]
    fn prelude_does_not_leak_core_tag_module() {
        assert_eq!(core_tag::LOCAL_SENTINEL, 7);
        let c = core_tag!("zh-Hans-CN");
        assert_eq!(c.language().as_str(), "zh");
    }
}

#[cfg(feature = "macro")]
mod syntax_macros {
    use core::mem::size_of;

    use fy_i18n_lang_tag as renamed_facade;
    use fy_i18n_lang_tag::prelude::*;

    const CONST_LANG: Language = language!("zh");
    const CONST_SCRIPT: Script = script!("Hans");
    const CONST_REGION: Region = region!("CN");
    const CONST_VARIANT: Variant = variant!("fonipa");
    const CONST_UKEY: UnicodeKey = unicode_key!("ca");
    static STATIC_UKEY_STR: &UnicodeKeyStr = unicode_key_str!("kn");
    const CONST_TKEY: TransformKey = transform_key!("m0");
    static STATIC_TKEY_STR: &TransformKeyStr = transform_key_str!("s0");
    const CONST_CORE: CoreTag = core_tag!("zh-Hans-CN");
    const CONST_ID: LanguageId = language_id!("sl-1994-biske-rozaj");
    const CONST_ID_48: LanguageId<FixedAsciiStr<48>> =
        language_id!("sl-Latn-SI-1994-biske-rozaj", 48);
    static STATIC_ID_STR: &LanguageIdStr = language_id_str!("sl-1994-biske-rozaj");
    static STATIC_TAIL_STR: &TagTailStr = tag_tail_str!("1994-u-ca-gregory-x-priv");
    const CONST_TAG: LanguageTag = language_tag!("zh-Hans-CN-u-ca-chinese");
    const CONST_TAG_64: LanguageTag<FixedAsciiStr<64>> =
        language_tag!("zh-Hans-CN-u-ca-chinese-co-pinyin-kn-x-private", 64);
    static STATIC_TAG_STR: &LanguageTagStr =
        language_tag_str!("zh-Hans-CN-u-ca-chinese-co-pinyin-kn-x-very-long-private-subtag");
    const CONST_BASIC_RANGE: BasicLanguageRange = basic_language_range!("zh-hans");
    static STATIC_BASIC_RANGE_STR: &BasicLanguageRangeStr = basic_language_range_str!("*");
    const CONST_EXT_RANGE: ExtendedLanguageRange = extended_language_range!("zh-*-cn");
    static STATIC_EXT_RANGE_STR: &ExtendedLanguageRangeStr =
        extended_language_range_str!("de-*-1996");

    #[test]
    fn pure_syntax_macros_const_and_runtime() {
        assert_eq!(CONST_LANG.as_str(), "zh");
        assert_eq!(CONST_SCRIPT.as_str(), "Hans");
        assert_eq!(CONST_REGION.as_str(), "CN");
        assert_eq!(CONST_VARIANT.as_str(), "fonipa");
        assert_eq!(CONST_UKEY.as_str(), "ca");
        assert_eq!(STATIC_UKEY_STR.as_str(), "kn");
        assert_eq!(CONST_TKEY.as_str(), "m0");
        assert_eq!(STATIC_TKEY_STR.as_str(), "s0");
        assert_eq!(
            CONST_CORE,
            CoreTag::new(CONST_LANG, Some(CONST_SCRIPT), Some(CONST_REGION))
        );
        assert_eq!(CONST_ID.as_str(), "sl-1994-biske-rozaj");
        assert_eq!(CONST_ID_48.as_str(), "sl-Latn-SI-1994-biske-rozaj");
        assert_eq!(STATIC_ID_STR.as_str(), "sl-1994-biske-rozaj");
        assert_eq!(STATIC_TAIL_STR.as_str(), "1994-u-ca-gregory-x-priv");
        assert_eq!(CONST_TAG.as_str(), "zh-Hans-CN-u-ca-chinese");
        assert_eq!(size_of::<LanguageTag>(), 32);
        assert_eq!(
            CONST_TAG_64.as_str(),
            "zh-Hans-CN-u-ca-chinese-co-pinyin-kn-x-private"
        );
        assert_eq!(
            STATIC_TAG_STR.as_str(),
            "zh-Hans-CN-u-ca-chinese-co-pinyin-kn-x-very-long-private-subtag"
        );
        assert_eq!(CONST_BASIC_RANGE.as_str(), "zh-hans");
        assert_eq!(STATIC_BASIC_RANGE_STR.as_str(), "*");
        assert_eq!(CONST_EXT_RANGE.as_str(), "zh-*-cn");
        assert_eq!(STATIC_EXT_RANGE_STR.as_str(), "de-*-1996");

        // Query `-u-` extensions directly using proc-macro-constructed keys.
        let u_ext = CONST_TAG.unicode_extension().expect("u ext");
        assert_eq!(
            u_ext.unicode_keyword_value(&CONST_UKEY),
            Some(Some("chinese"))
        );
        assert_eq!(u_ext.unicode_keyword_value(STATIC_UKEY_STR), None);

        // The `core_tag` macro and the `fy_i18n_lang_tag::core_tag` projection module coexist cleanly in separate namespaces.
        let t = core_tag!("en-GB");
        let _proj_check: Subset<
            fy_i18n_lang_tag::fy_refine::then!(
                fy_i18n_lang_tag::core_tag::Region,
                fy_i18n_lang_tag::fy_refine::func::branch::IsSome
            ),
            CoreTag,
        > = Subset::try_from_val(t).expect("GB is Some");
    }

    #[test]
    fn macro_hygiene_survives_const_v_and_enum_raw_in_caller_scope() {
        #[allow(non_upper_case_globals)]
        const v: u32 = 42;
        #[allow(non_camel_case_types)]
        enum Collision {
            raw,
        }
        use Collision::raw;

        let _ = (v, raw);
        let l = language!("en");
        let t = language_tag!("en-US");
        let id = language_id!("en-US");
        let uk = unicode_key!("ca");
        assert_eq!(l.as_str(), "en");
        assert_eq!(t.as_str(), "en-US");
        assert_eq!(id.as_str(), "en-US");
        assert_eq!(uk.as_str(), "ca");
    }

    #[test]
    fn renamed_crate_path_override() {
        let lang = language!("en", crate = renamed_facade);
        let scr = script!("Latn", crate = renamed_facade);
        let reg = region!("419", crate = renamed_facade);
        let var = variant!("1994", crate = renamed_facade);
        let ukey = unicode_key!("ca", crate = renamed_facade);
        let ukey_str = unicode_key_str!("ca", crate = renamed_facade);
        let tkey = transform_key!("m0", crate = renamed_facade);
        let tkey_str = transform_key_str!("m0", crate = renamed_facade);
        let core = core_tag!("es-419", crate = renamed_facade);
        let id = language_id!("es-419", 16, crate = renamed_facade);
        let id_str = language_id_str!("es-419", crate = renamed_facade);
        let tail_str = tag_tail_str!("u-ca-gregory", crate = renamed_facade);
        let tag = language_tag!("es-419", crate = renamed_facade);
        let tag48 = language_tag!(
            "es-419-u-ca-gregory-co-standard-x-custom",
            48,
            crate = renamed_facade
        );
        let tag_str = language_tag_str!("es-419", crate = renamed_facade);
        let basic_range = basic_language_range!("es-419", 16, crate = renamed_facade);
        let basic_str = basic_language_range_str!("es-419", crate = renamed_facade);
        let ext_range = extended_language_range!("es-*-419", 16, crate = renamed_facade);
        let ext_str = extended_language_range_str!("es-*-419", crate = renamed_facade);

        assert_eq!(lang.as_str(), "en");
        assert_eq!(scr.as_str(), "Latn");
        assert_eq!(reg.as_str(), "419");
        assert_eq!(var.as_str(), "1994");
        assert_eq!(ukey.as_str(), "ca");
        assert_eq!(ukey_str.as_str(), "ca");
        assert_eq!(tkey.as_str(), "m0");
        assert_eq!(tkey_str.as_str(), "m0");
        assert_eq!(core.language().as_str(), "es");
        assert_eq!(id.as_str(), "es-419");
        assert_eq!(id_str.as_str(), "es-419");
        assert_eq!(tail_str.as_str(), "u-ca-gregory");
        assert_eq!(tag.as_str(), "es-419");
        assert_eq!(tag48.as_str(), "es-419-u-ca-gregory-co-standard-x-custom");
        assert_eq!(tag_str.as_str(), "es-419");
        assert_eq!(basic_range.as_str(), "es-419");
        assert_eq!(basic_str.as_str(), "es-419");
        assert_eq!(ext_range.as_str(), "es-*-419");
        assert_eq!(ext_str.as_str(), "es-*-419");
    }

    #[test]
    fn standalone_core_crate_path_override() {
        use fy_i18n_lang_tag::core as standalone_core;

        let lang = language!("zh", crate = standalone_core);
        let scr = script!("Hans", crate = standalone_core);
        let reg = region!("CN", crate = standalone_core);
        let var = variant!("fonipa", crate = standalone_core);
        let ukey = unicode_key!("ca", crate = standalone_core);
        let ukey_str = unicode_key_str!("ca", crate = standalone_core);
        let tkey = transform_key!("m0", crate = standalone_core);
        let tkey_str = transform_key_str!("m0", crate = standalone_core);
        let core = core_tag!("zh-Hans-CN", crate = standalone_core);
        let id = language_id!("zh-Hans-CN", crate = standalone_core);
        let id_str = language_id_str!("zh-Hans-CN", crate = standalone_core);
        let tail_str = tag_tail_str!("u-ca-chinese", crate = standalone_core);
        let tag = language_tag!("zh-Hans-CN", crate = standalone_core);
        let tag_str = language_tag_str!("zh-Hans-CN", crate = standalone_core);
        let br = basic_language_range!("zh-hans", crate = standalone_core);
        let br_str = basic_language_range_str!("zh-hans", crate = standalone_core);
        let er = extended_language_range!("zh-*-cn", crate = standalone_core);
        let er_str = extended_language_range_str!("zh-*-cn", crate = standalone_core);

        assert_eq!(lang.as_str(), "zh");
        assert_eq!(scr.as_str(), "Hans");
        assert_eq!(reg.as_str(), "CN");
        assert_eq!(var.as_str(), "fonipa");
        assert_eq!(ukey.as_str(), "ca");
        assert_eq!(ukey_str.as_str(), "ca");
        assert_eq!(tkey.as_str(), "m0");
        assert_eq!(tkey_str.as_str(), "m0");
        assert_eq!(core.language().as_str(), "zh");
        assert_eq!(id.as_str(), "zh-Hans-CN");
        assert_eq!(id_str.as_str(), "zh-Hans-CN");
        assert_eq!(tail_str.as_str(), "u-ca-chinese");
        assert_eq!(tag.as_str(), "zh-Hans-CN");
        assert_eq!(tag_str.as_str(), "zh-Hans-CN");
        assert_eq!(br.as_str(), "zh-hans");
        assert_eq!(br_str.as_str(), "zh-hans");
        assert_eq!(er.as_str(), "zh-*-cn");
        assert_eq!(er_str.as_str(), "zh-*-cn");
    }
}

#[test]
fn facade_root_reexports_scores_and_extension_validators() {
    use fy_i18n_lang_tag::{
        ExtensionMatchScore, LanguageMatcher, StructuralMatcher, parse_language_tag,
    };

    let matcher = StructuralMatcher::new();
    let score = matcher
        .score(
            &parse_language_tag("zh-Hans-CN-u-ca-chinese").unwrap(),
            &parse_language_tag("zh-Hans-CN-u-ca-chinese").unwrap(),
        )
        .unwrap();
    assert_eq!(score.extensions, ExtensionMatchScore::Exact);

    #[cfg(feature = "valid")]
    {
        use fy_i18n_lang_tag::LanguageHeaderExt;
        use fy_i18n_lang_tag::subtag::{parse_transform_key, parse_unicode_key};
        use fy_i18n_lang_tag::{
            RefinedStrExt, parse_language_id, parse_transform_extension, parse_unicode_extension,
            validate_transform_extension, validate_transform_key, validate_unicode_extension,
            validate_unicode_key, validate_variant_list,
        };

        assert!(validate_unicode_key(parse_unicode_key("ca").unwrap()).is_ok());
        assert!(validate_transform_key(parse_transform_key("m0").unwrap()).is_ok());
        assert!(
            validate_unicode_extension(parse_unicode_extension("u-ca-gregory").unwrap()).is_ok()
        );
        assert!(
            validate_transform_extension(parse_transform_extension("t-en-m0-bgn").unwrap()).is_ok()
        );
        let id = parse_language_id("sl-1994-biske-rozaj").unwrap();
        let vl_owned = fy_i18n_lang_tag::VariantList::try_from_val(
            fy_i18n_lang_tag::FixedAsciiStr::<32>::try_from_str(
                id.variant_list().unwrap().as_str(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            validate_variant_list(vl_owned).unwrap().as_str(),
            "1994-biske-rozaj"
        );
    }
}

#[cfg(feature = "valid-macro")]
mod valid_macros {
    use core::mem::size_of;

    use fy_i18n_lang_tag as renamed_facade;
    use fy_i18n_lang_tag::knowledge_fallback_chain;
    use fy_i18n_lang_tag::prelude::*;
    use fy_i18n_lang_tag::valid as standalone_valid;

    const V_LANG: ValidLanguage = valid_language!("zh");
    const V_SCRIPT: ValidScript = valid_script!("Hant");
    const V_REGION: ValidRegion = valid_region!("TW");
    const V_VARIANT: ValidVariant = valid_variant!("oxendict");
    const V_UKEY: ValidUnicodeKey = valid_unicode_key!("ca");
    const V_TKEY: ValidTransformKey = valid_transform_key!("m0");
    const V_CORE: ValidCoreTag = valid_core_tag!("zh-Hant-TW");
    const V_ID: ValidLanguageId = valid_language_id!("zh-Hant-TW");
    static V_ID_STR: &ValidLanguageIdStr = valid_language_id_str!("sl-1994-biske-rozaj");
    const V_TAG: ValidLanguageTag = valid_language_tag!("zh-Hant-TW-u-ca-roc");
    const V_TAG_64: ValidLanguageTag<FixedAsciiStr<64>> =
        valid_language_tag!("en-u-ca-islamic-civil-kn-sd-usca-x-custom", 64);
    static V_TAG_STR: &ValidLanguageTagStr =
        valid_language_tag_str!("ja-a-foo-t-en-latn-us-m0-bgn-x0-custom-x-bar");

    #[test]
    fn valid_knowledge_macros_hygiene_and_standalone_valid_path() {
        #[allow(non_upper_case_globals)]
        const v: u32 = 1;
        #[allow(non_camel_case_types)]
        enum Collision {
            raw,
        }
        use Collision::raw;
        let _ = (v, raw);

        assert_eq!(size_of::<ValidLanguageTag>(), 32);
        assert_eq!(size_of::<ValidCoreTag>(), 17);
        assert_eq!(V_LANG.as_str(), "zh");
        assert_eq!(V_SCRIPT.as_str(), "Hant");
        assert_eq!(V_REGION.as_str(), "TW");
        assert_eq!(V_VARIANT.as_str(), "oxendict");
        assert_eq!(V_UKEY.as_str(), "ca");
        assert_eq!(V_TKEY.as_str(), "m0");
        assert_eq!(V_CORE.as_inner().language().as_str(), "zh");
        assert_eq!(V_ID.as_str(), "zh-Hant-TW");
        assert_eq!(V_ID_STR.as_str(), "sl-1994-biske-rozaj");
        assert_eq!(V_TAG.as_str(), "zh-Hant-TW-u-ca-roc");
        assert_eq!(
            V_TAG_64.as_str(),
            "en-u-ca-islamic-civil-kn-sd-usca-x-custom"
        );
        assert_eq!(
            V_TAG_STR.as_str(),
            "ja-a-foo-t-en-latn-us-m0-bgn-x0-custom-x-bar"
        );

        // Renamed facade path override across all 11 `valid_*!` macros
        assert_eq!(valid_language!("ja", crate = renamed_facade).as_str(), "ja");
        assert_eq!(
            valid_script!("Kana", crate = renamed_facade).as_str(),
            "Kana"
        );
        assert_eq!(valid_region!("JP", crate = renamed_facade).as_str(), "JP");
        assert_eq!(
            valid_variant!("hepburn", crate = renamed_facade).as_str(),
            "hepburn"
        );
        assert_eq!(
            valid_unicode_key!("co", crate = renamed_facade).as_str(),
            "co"
        );
        assert_eq!(
            valid_transform_key!("s0", crate = renamed_facade).as_str(),
            "s0"
        );
        assert_eq!(
            valid_core_tag!("ja-Kana-JP", crate = renamed_facade)
                .as_inner()
                .language()
                .as_str(),
            "ja"
        );
        assert_eq!(
            valid_language_id!("ja-Kana-JP", 16, crate = renamed_facade).as_str(),
            "ja-Kana-JP"
        );
        assert_eq!(
            valid_language_id_str!("ja-Kana-JP", crate = renamed_facade).as_str(),
            "ja-Kana-JP"
        );
        assert_eq!(
            valid_language_tag!("ja-Kana-JP", crate = renamed_facade).as_str(),
            "ja-Kana-JP"
        );
        assert_eq!(
            valid_language_tag_str!("ja-Kana-JP", crate = renamed_facade).as_str(),
            "ja-Kana-JP"
        );

        // Standalone `fy-i18n-lang-tag-valid` path (without the facade) for all `valid_*!` macros is tested below.
    }

    #[test]
    fn valid_macros_standalone_valid_crate_path_and_matching() {
        assert_eq!(
            valid_language!("zh", crate = standalone_valid).as_str(),
            "zh"
        );
        assert_eq!(
            valid_script!("Hans", crate = standalone_valid).as_str(),
            "Hans"
        );
        assert_eq!(valid_region!("CN", crate = standalone_valid).as_str(), "CN");
        assert_eq!(
            valid_variant!("fonipa", crate = standalone_valid).as_str(),
            "fonipa"
        );
        assert_eq!(
            valid_unicode_key!("ca", crate = standalone_valid).as_str(),
            "ca"
        );
        assert_eq!(
            valid_transform_key!("m0", crate = standalone_valid).as_str(),
            "m0"
        );
        assert_eq!(
            valid_core_tag!("zh-Hans-CN", crate = standalone_valid)
                .as_inner()
                .language()
                .as_str(),
            "zh"
        );
        assert_eq!(
            valid_language_id!("zh-Hans-CN", crate = standalone_valid).as_str(),
            "zh-Hans-CN"
        );
        assert_eq!(
            valid_language_id_str!("zh-Hans-CN", crate = standalone_valid).as_str(),
            "zh-Hans-CN"
        );
        assert_eq!(
            valid_language_tag!("zh-Hans-CN", crate = standalone_valid).as_str(),
            "zh-Hans-CN"
        );
        assert_eq!(
            valid_language_tag_str!("zh-Hans-CN", crate = standalone_valid).as_str(),
            "zh-Hans-CN"
        );

        let matcher = KnowledgeMatcher::new();
        let available = [
            valid_language_tag!("zh-Hans-CN"),
            valid_language_tag!("zh-Hant-HK"),
            valid_language_tag!("zh-Hant-TW"),
        ];
        let best = matcher
            .select_best(&valid_language_tag!("zh-MO"), &available)
            .expect("zh-MO should match zh-Hant-HK");
        assert_eq!(best.candidate.as_str(), "zh-Hant-HK");
        assert_eq!(knowledge_fallback_chain(&V_TAG).count(), 3);
    }
}
