//! Integration tests for `FixedAsciiStr<N>` carriers, white-box atomic/sequence grammar predicates,
//! lossless bidirectional proof decomposition, cross-carrier equality/ordering/hashing,
//! monotonic inheritance under downstream wrappers, `CoreTag` pure-view projections, and `const` / `serde` (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use core::borrow::Borrow;
use core::hash::{Hash, Hasher};
use core::mem::{align_of, size_of};

use fy_i18n_lang_tag_core::grammar::{
    IsCanonicalLanguage, IsCanonicalRegion, IsCanonicalScript, IsCanonicalVariantList,
};
use fy_i18n_lang_tag_core::subtag::RawUnicodeSubtagListStr;
use fy_i18n_lang_tag_core::subtag::{HasCanonicalLanguage, HasRawLanguage, core_tag};
use fy_i18n_lang_tag_core::{
    CapacityError, CoreTag, CoreTagParseError, Extension, ExtensionExt, ExtensionSingleton,
    ExtensionSingletonExt, ExtensionStr, ExtensionSubtag, ExtensionSubtagExt, ExtensionValueSubtag,
    ExtensionValueSubtagExt, FixedAsciiError, FixedAsciiStr, Language, LanguageExt, LanguageId,
    LanguageStr, LanguageTag, PrivateExtension, PrivateExtensionExt, PrivateExtensionStr,
    RawExtensionStr, RawLanguage, RawLanguageStr, RawPrivateExtensionStr, RawRegionStr,
    RawScriptStr, RawSubtagListStr, RawSubtagStr, RawTransformFieldListStr, RawTransformKeyStr,
    RawUnicodeKeyStr, RawVariantListStr, RawVariantStr, RefinedStrExt, Region, RegionExt,
    RegionStr, Script, ScriptExt, ScriptStr, Subtag, SubtagError, SubtagExt, SubtagList,
    SubtagListExt, SubtagListStr, TransformFieldListStr, TransformKey, TransformKeyExt, UnicodeKey,
    UnicodeKeyExt, Variant, VariantList, VariantListExt, VariantListStr, VariantStr,
    const_parse_extension_singleton, const_parse_extension_subtag,
    const_parse_extension_value_subtag, const_parse_language, const_parse_region,
    const_parse_script, const_parse_subtag, const_parse_transform_key, const_parse_unicode_key,
    const_parse_variant, parse_extension_singleton, parse_extension_subtag,
    parse_extension_value_subtag, parse_language, parse_region, parse_script, parse_subtag,
    parse_transform_key, parse_unicode_key, parse_variant,
};
use fy_refine::func::branch::IsSome;
use fy_refine::func::len::LenEq;
use fy_refine::prelude::{OrBranch, Subset, then};

struct Fnv1aHasher(u64);

impl Fnv1aHasher {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv1aHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

fn hash_of<T: Hash + ?Sized>(val: &T) -> u64 {
    let mut h = Fnv1aHasher::new();
    val.hash(&mut h);
    h.finish()
}

#[test]
fn fixed_ascii_and_scalar_exact_memory_layouts() {
    assert_eq!(size_of::<FixedAsciiStr<0>>(), 0);
    assert_eq!(size_of::<FixedAsciiStr<1>>(), 1);
    assert_eq!(size_of::<FixedAsciiStr<8>>(), 8);
    assert_eq!(size_of::<FixedAsciiStr<32>>(), 32);
    assert_eq!(size_of::<FixedAsciiStr<300>>(), 300);
    assert_eq!(align_of::<FixedAsciiStr<32>>(), 1);

    assert_eq!(size_of::<ExtensionSingleton>(), 1);
    assert_eq!(size_of::<UnicodeKey>(), 2);
    assert_eq!(size_of::<TransformKey>(), 2);
    assert_eq!(size_of::<Region>(), 3);
    assert_eq!(size_of::<Script>(), 4);
    assert_eq!(size_of::<Language>(), 8);
    assert_eq!(size_of::<Variant>(), 8);
    assert_eq!(size_of::<Subtag>(), 8);
    assert_eq!(size_of::<ExtensionSubtag>(), 8);
    assert_eq!(size_of::<ExtensionValueSubtag>(), 8);
    assert_eq!(size_of::<SubtagList>(), 32);
    assert_eq!(size_of::<VariantList>(), 32);
    assert_eq!(size_of::<Extension>(), 32);
    assert_eq!(size_of::<PrivateExtension>(), 32);
    assert_eq!(size_of::<CoreTag>(), 17);
    assert_eq!(align_of::<CoreTag>(), 1);
}

#[test]
fn fixed_ascii_str_invariants_capacity_resize_and_cross_comparisons() {
    let mut s = FixedAsciiStr::<8>::new();
    assert!(s.is_empty());
    assert_eq!(s.len(), 0);
    assert_eq!(s.capacity(), 8);
    assert_eq!(s.remaining(), 8);

    s.try_push_str("zh").expect("push zh");
    s.try_push_byte(b'-').expect("push hyphen");
    s.try_push_str("CN").expect("push CN");
    assert_eq!(s.as_str(), "zh-CN");
    assert_eq!(s.len(), 5);
    assert_eq!(s.remaining(), 3);
    assert_eq!(s.into_raw_array(), *b"zh-CN\0\0\0");

    // Failures are atomic: existing contents remain unmodified.
    assert_eq!(
        s.try_push_str("1234"),
        Err(FixedAsciiError::Capacity(CapacityError::new(9, 8)))
    );
    assert_eq!(s.as_str(), "zh-CN");
    assert_eq!(
        s.try_push_byte(0),
        Err(FixedAsciiError::ContainsNul { offset: 0 })
    );
    assert_eq!(
        s.try_push_str("a\0b"),
        Err(FixedAsciiError::ContainsNul { offset: 1 })
    );
    assert_eq!(
        s.try_push_str("a中"),
        Err(FixedAsciiError::NonAscii {
            offset: 1,
            byte: "中".as_bytes()[0]
        })
    );
    assert_eq!(s.as_str(), "zh-CN");

    // Character errors take precedence over capacity errors.
    assert_eq!(
        FixedAsciiStr::<2>::try_from_str("abc\0def"),
        Err(FixedAsciiError::ContainsNul { offset: 3 })
    );

    // `widen` and `try_resize`.
    let widened: FixedAsciiStr<16> = s.widen();
    assert_eq!(widened.as_str(), "zh-CN");
    let narrowed: FixedAsciiStr<5> = widened.try_resize().expect("exact fit");
    assert_eq!(narrowed.as_str(), "zh-CN");
    assert_eq!(narrowed.try_resize::<4>(), Err(CapacityError::new(5, 4)));

    // Symmetric comparisons across capacities and with `str` / `Subset`.
    assert_eq!(s, widened);
    assert_eq!(widened, narrowed);
    assert_eq!(s, "zh-CN");
    assert_eq!("zh-CN", s);
    assert!(s < FixedAsciiStr::<16>::try_from_str("zh-TW").unwrap());
    let zh_lang = parse_language("zh").unwrap();
    let zh_fixed16 = FixedAsciiStr::<16>::try_from_str("zh").unwrap();
    assert_eq!(zh_fixed16, zh_lang);
    assert_eq!(zh_lang, zh_fixed16);
    assert!(FixedAsciiStr::<16>::try_from_str("en").unwrap() < zh_lang);

    // Large capacities beyond 255 bytes do not truncate.
    let mut big = FixedAsciiStr::<300>::new();
    for _ in 0..30 {
        big.try_push_str("0123456789").expect("fits in 300");
    }
    assert_eq!(big.len(), 300);
    assert_eq!(big.remaining(), 0);

    // `Borrow<str>` and `str` have strictly congruent `Eq`/`Ord`/`Hash`.
    let a = FixedAsciiStr::<8>::try_from_str("en").expect("en");
    let b = FixedAsciiStr::<8>::try_from_str("en-US").expect("en-US");
    let c = FixedAsciiStr::<8>::try_from_str("zh").expect("zh");
    assert!(a < b && b < c);
    assert_eq!(a.cmp(&b), a.as_str().cmp(b.as_str()));
    assert_eq!(b.cmp(&c), b.as_str().cmp(c.as_str()));
    assert_eq!(hash_of(&a), hash_of(Borrow::<str>::borrow(&a)));
    assert_eq!(hash_of(&b), hash_of("en-US"));

    s.clear();
    assert!(s.is_empty());
    assert_eq!(s.into_raw_array(), [0; 8]);
}

#[test]
fn whitebox_atomic_grammars_and_exact_proof_decomposition() {
    // Language
    assert!(RawLanguageStr::try_from_ref("ZH").is_ok());
    assert!(RawLanguageStr::try_from_ref("cmn").is_ok());
    assert!(RawLanguageStr::try_from_ref("alpha").is_ok());
    assert!(RawLanguageStr::try_from_ref("abcdefgh").is_ok());
    assert!(RawLanguageStr::try_from_ref("abcd").is_err());
    assert!(RawLanguageStr::try_from_ref("a").is_err());
    assert!(RawLanguageStr::try_from_ref("abcdefghi").is_err());
    assert!(RawLanguageStr::try_from_ref("z1").is_err());

    assert!(LanguageStr::try_from_ref("zh").is_ok());
    // Exact error-path decomposition: `"ZH"` passes `IsRawLanguage` and fails only at step 2 (`NoAsciiUppercase`).
    let err = Subset::<IsCanonicalLanguage, str>::try_from_ref("ZH").expect_err("uppercase");
    match err.into_branch() {
        OrBranch::Second(raw_and_upper) => {
            assert_eq!(raw_and_upper.as_inner(), "ZH");
        }
        OrBranch::First(_) => panic!("expected IsRawLanguage to succeed for ZH"),
    }
    // Syntax errors short-circuit at step 1.
    let syntax_err =
        Subset::<IsCanonicalLanguage, str>::try_from_ref("abcd").expect_err("4-letter invalid");
    assert!(matches!(syntax_err.into_branch(), OrBranch::First(_)));

    // Script: distinguish invalid syntax from non-canonical casing.
    assert!(RawScriptStr::try_from_ref("hAnS").is_ok());
    assert!(ScriptStr::try_from_ref("Hans").is_ok());
    let script_case_err =
        Subset::<IsCanonicalScript, str>::try_from_ref("hans").expect_err("lowercase script");
    assert!(matches!(script_case_err.into_branch(), OrBranch::Second(_)));
    let script_syn_err =
        Subset::<IsCanonicalScript, str>::try_from_ref("Han1").expect_err("digit in script");
    assert!(matches!(script_syn_err.into_branch(), OrBranch::First(_)));

    // Region: positive proof distinguishes 2-ALPHA vs 3-DIGIT.
    assert!(RegionStr::try_from_ref("CN").is_ok());
    assert!(RegionStr::try_from_ref("419").is_ok());
    assert!(RegionStr::try_from_ref("cn").is_err());
    assert!(RawRegionStr::try_from_ref("cn").is_ok());
    assert!(RawRegionStr::try_from_ref("41").is_err());
    assert!(RawRegionStr::try_from_ref("USA").is_err());
    let region_proof =
        Subset::<IsCanonicalRegion, str>::try_prove_ref("419").expect("numeric region");
    assert_eq!(region_proof.as_inner(), "419");

    // Variant
    assert!(VariantStr::try_from_ref("fonipa").is_ok());
    assert!(VariantStr::try_from_ref("1996").is_ok());
    assert!(VariantStr::try_from_ref("1abc").is_ok());
    assert!(VariantStr::try_from_ref("Fonipa").is_err());
    assert!(RawVariantStr::try_from_ref("Fonipa").is_ok());
    assert!(RawVariantStr::try_from_ref("abcd").is_err());

    // ExtensionSingleton / Subtag / UnicodeKey / TransformKey
    assert!(RawSubtagStr::try_from_ref("a").is_ok());
    assert!(RawSubtagStr::try_from_ref("").is_err());
    assert!(RawUnicodeKeyStr::try_from_ref("CA").is_ok());
    assert!(RawUnicodeKeyStr::try_from_ref("1a").is_ok());
    assert!(RawUnicodeKeyStr::try_from_ref("a1").is_err());
    assert!(RawTransformKeyStr::try_from_ref("M0").is_ok());
    assert!(RawTransformKeyStr::try_from_ref("0m").is_err());
    assert!(RawTransformKeyStr::try_from_ref("ca").is_err());
}

#[test]
fn whitebox_sequence_grammars_and_extensions() {
    // SubtagList
    let raw_subtags = RawSubtagListStr::try_from_ref("Foo-BAR-1").expect("raw subtag list");
    assert_eq!(raw_subtags.subtag_count(), 3);
    assert_eq!(
        raw_subtags.raw_subtags().next().map(RefinedStrExt::as_str),
        Some("Foo")
    );
    let canon_subtags = SubtagListStr::try_from_ref("foo-bar-1").expect("canonical subtag list");
    assert_eq!(
        canon_subtags
            .canonical_subtags()
            .last()
            .map(RefinedStrExt::as_str),
        Some("1")
    );
    assert!(SubtagListStr::try_from_ref("Foo-bar").is_err());

    // VariantList (`Raw` preserves order while deduplicating; `Canonical` is strictly ascending and unique; `contains_variant` polymorphically accepts any variant carrier).
    let raw_vars = RawVariantListStr::try_from_ref("Scouse-fonipa").expect("unsorted raw variants");
    assert_eq!(raw_vars.variant_count(), 2);
    assert!(RawVariantListStr::try_from_ref("fonipa-FONIPA").is_err());
    let canon_vars =
        VariantListStr::try_from_ref("1996-fonipa-scouse").expect("sorted canonical variants");
    assert_eq!(canon_vars.variant_count(), 3);
    let target = parse_variant("FONIPA").expect("variant");
    let raw_target = RawVariantStr::try_from_ref("FONIPA").expect("raw variant");
    assert!(canon_vars.contains_variant(&target));
    assert!(canon_vars.contains_variant(raw_target));
    assert!(raw_vars.contains_variant(&target));
    // Unsorted canonical variants fail at step 2 (`IterIsSortedBy<LtRef>`) of `IsCanonicalVariantList`.
    let unsorted_err =
        Subset::<IsCanonicalVariantList, str>::try_from_ref("scouse-fonipa").expect_err("unsorted");
    assert!(matches!(unsorted_err.into_branch(), OrBranch::Second(_)));
    assert!(VariantListStr::try_from_ref("fonipa-fonipa").is_err());

    // Extension + ExtensionSubtagExt / ExtensionValueSubtagExt
    let raw_ext = RawExtensionStr::try_from_ref("A-Foo-12").expect("raw extension");
    assert_eq!(raw_ext.raw_extension_singleton().singleton_char(), 'A');
    assert_eq!(
        raw_ext.raw_extension_singleton().canonical_singleton_byte(),
        b'a'
    );
    assert_eq!(raw_ext.extension_payload(), "Foo-12");
    let mut raw_ext_subs = raw_ext.raw_extension_subtags();
    assert_eq!(
        raw_ext_subs
            .next()
            .expect("Foo")
            .to_canonical_extension_subtag()
            .as_str(),
        "foo"
    );
    assert_eq!(raw_ext_subs.next().map(RefinedStrExt::as_str), Some("12"));
    assert!(raw_ext_subs.next().is_none());

    assert!(RawExtensionStr::try_from_ref("x-priv").is_err());
    assert!(RawExtensionStr::try_from_ref("a-b").is_err());
    let ext = ExtensionStr::try_from_ref("a-foo-12").expect("canonical extension");
    assert_eq!(ext.extension_singleton().singleton_byte(), b'a');
    assert_eq!(ext.extension_payload(), "foo-12");
    let mut canon_ext_subs = ext.extension_subtags();
    assert_eq!(
        canon_ext_subs
            .next()
            .expect("foo")
            .as_canonical_extension_subtag()
            .as_str(),
        "foo"
    );
    assert_eq!(canon_ext_subs.next().map(RefinedStrExt::as_str), Some("12"));

    let ext_val = parse_extension_value_subtag("AbC").expect("ext val");
    assert_eq!(
        ext_val.as_canonical_extension_value_subtag().as_str(),
        "abc"
    );
    assert_eq!(ext_val.to_canonical_extension_value_subtag(), ext_val);

    // PrivateExtension
    let raw_priv = RawPrivateExtensionStr::try_from_ref("X-Foo-1").expect("raw private");
    assert_eq!(raw_priv.raw_private_payload().as_str(), "Foo-1");
    let priv_ext = PrivateExtensionStr::try_from_ref("x-foo-1").expect("canonical private");
    assert_eq!(priv_ext.private_payload().as_str(), "foo-1");
    assert!(PrivateExtensionStr::try_from_ref("X-foo-1").is_err());
    assert!(PrivateExtensionStr::try_from_ref("u-foo-1").is_err());

    // UnicodeSubtagList & TransformFieldList
    assert!(RawUnicodeSubtagListStr::try_from_ref("attr1-attr2-ca-gregory-kf-upper").is_ok());
    assert!(RawUnicodeSubtagListStr::try_from_ref("foo-FOO-ca-gregory").is_err());
    assert!(RawUnicodeSubtagListStr::try_from_ref("ca-gregory-CA-iso").is_err());

    assert!(RawTransformFieldListStr::try_from_ref("m0-ungegn-d0-ascii").is_ok());
    assert!(TransformFieldListStr::try_from_ref("d0-ascii-m0-true").is_ok());
    assert!(TransformFieldListStr::try_from_ref("m0-ungegn-d0-ascii").is_err());
    assert!(TransformFieldListStr::try_from_ref("d0-ASCII").is_err());
    assert!(RawTransformFieldListStr::try_from_ref("d0").is_err());
}

#[test]
fn const_parsers_and_normalizing_parsers_match_whitebox_predicates() {
    const LANG: Language = match parse_language("ZH") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };
    const LANG_STR: &LanguageStr = match const_parse_language("zh") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };
    const SCRIPT: Script = match parse_script("hAnS") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };
    const SCRIPT_STR: &ScriptStr = match const_parse_script("Hans") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };
    const REGION: Region = match parse_region("cn") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };
    const REGION_STR: &RegionStr = match const_parse_region("CN") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };
    const NUM_REGION: Region = match parse_region("419") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };

    assert_eq!(LANG, *LANG_STR);
    assert_eq!(SCRIPT, *SCRIPT_STR);
    assert_eq!(REGION, *REGION_STR);
    assert!(!REGION.is_numeric_region());
    assert!(NUM_REGION.is_numeric_region());

    assert_eq!(
        const_parse_language("ZH"),
        Err(SubtagError::InvalidLanguage)
    );
    assert_eq!(const_parse_script("hans"), Err(SubtagError::InvalidScript));
    assert_eq!(const_parse_region("cn"), Err(SubtagError::InvalidRegion));
    assert_eq!(parse_variant("FonIPA").expect("variant").as_str(), "fonipa");
    assert_eq!(
        const_parse_variant("fonipa").expect("var").as_str(),
        "fonipa"
    );
    assert_eq!(parse_subtag("AbC1").expect("subtag").as_str(), "abc1");
    assert_eq!(const_parse_subtag("abc1").expect("sub").as_str(), "abc1");
    assert_eq!(
        parse_extension_singleton("U").expect("u").singleton_char(),
        'u'
    );
    assert_eq!(
        const_parse_extension_singleton("u").expect("u").as_str(),
        "u"
    );
    assert_eq!(
        parse_extension_subtag("Ab").expect("ext subtag").as_str(),
        "ab"
    );
    assert_eq!(
        const_parse_extension_subtag("ab")
            .expect("ext subtag")
            .as_str(),
        "ab"
    );
    assert_eq!(
        parse_extension_value_subtag("AbC").expect("val").as_str(),
        "abc"
    );
    assert_eq!(
        const_parse_extension_value_subtag("abc")
            .expect("val")
            .as_str(),
        "abc"
    );
    assert_eq!(parse_unicode_key("CA").expect("ca").as_str(), "ca");
    assert_eq!(const_parse_unicode_key("ca").expect("ca").as_str(), "ca");
    assert_eq!(parse_transform_key("M0").expect("m0").as_str(), "m0");
    assert_eq!(const_parse_transform_key("m0").expect("m0").as_str(), "m0");
}

#[test]
fn cross_carrier_and_monotonic_downstream_refinement_work() {
    type TwoLetterLanguage = Subset<LenEq<2>, Language>;

    fn require_markers<T: ?Sized + HasRawLanguage + HasCanonicalLanguage>(v: &T) -> &LanguageStr {
        v.as_canonical_language()
    }

    let fixed8: Language = parse_language("ZH").expect("zh");
    let fixed16: Language<FixedAsciiStr<16>> =
        Language::<FixedAsciiStr<16>>::try_from_val(FixedAsciiStr::try_from_str("zh").expect("zh"))
            .expect("canonical");
    let borrowed: &LanguageStr = LanguageStr::try_from_ref("zh").expect("zh");
    let raw_fixed: RawLanguage =
        RawLanguage::try_from_val(FixedAsciiStr::try_from_str("ZH").expect("ZH")).expect("raw");

    // Automatic cross-carrier `Eq` / `Ord` / `Hash`.
    assert_eq!(fixed8, fixed16);
    assert_eq!(fixed8, *borrowed);
    assert_eq!(hash_of(&fixed8), hash_of(borrowed));
    assert_eq!(hash_of(&fixed16), hash_of("zh"));

    // Raw-tier normalization to canonical tier (covering all atomic `Ext` traits).
    assert_eq!(raw_fixed.to_canonical_language(), fixed8);
    assert_eq!(raw_fixed.as_raw_language().as_str(), "ZH");
    assert_eq!(
        RawScriptStr::try_from_ref("hAnS")
            .expect("raw script")
            .to_canonical_script()
            .as_canonical_script()
            .as_str(),
        "Hans"
    );
    assert_eq!(
        RawSubtagStr::try_from_ref("AbC1")
            .expect("raw subtag")
            .to_canonical_subtag()
            .as_canonical_subtag()
            .as_str(),
        "abc1"
    );
    assert_eq!(
        RawUnicodeKeyStr::try_from_ref("CA")
            .expect("raw ukey")
            .to_canonical_unicode_key()
            .as_canonical_unicode_key()
            .as_str(),
        "ca"
    );
    assert_eq!(
        RawTransformKeyStr::try_from_ref("M0")
            .expect("raw tkey")
            .to_canonical_transform_key()
            .as_canonical_transform_key()
            .as_str(),
        "m0"
    );
    // Zero-cost weakening from canonical tier to raw tier.
    let weakened: &RawLanguageStr = borrowed.promise_as_drop_second();
    assert_eq!(weakened.as_str(), "zh");
    assert_eq!(fixed8.as_raw_language().as_str(), "zh");

    // Monotonic inheritance: downstream wraps `Language` in `Subset<LenEq<2>, Language>`.
    let iso639_1: TwoLetterLanguage = Subset::try_from_val(fixed8).expect("len == 2");
    assert_eq!(require_markers(&iso639_1).as_str(), "zh");
    assert_eq!(iso639_1.as_str(), "zh");
    assert_eq!(iso639_1, fixed8);
    assert_eq!(iso639_1, *borrowed);

    let three_letter = parse_language("cmn").expect("cmn");
    assert!(TwoLetterLanguage::try_from_val(three_letter).is_err());

    #[cfg(feature = "alloc")]
    {
        extern crate alloc;
        use alloc::borrow::Cow;
        use alloc::boxed::Box;
        use alloc::rc::Rc;
        use alloc::string::String;
        use alloc::sync::Arc;

        let owned_str: Language<String> =
            Language::<String>::try_from_val(String::from("zh")).expect("string");
        let boxed: Box<LanguageStr> =
            LanguageStr::try_from_box(Box::<str>::from("zh")).expect("box");
        let arced: Arc<LanguageStr> =
            LanguageStr::try_from_arc(Arc::<str>::from("zh")).expect("arc");
        let rced: Rc<LanguageStr> = LanguageStr::try_from_rc(Rc::<str>::from("zh")).expect("rc");
        let cow: Language<Cow<'_, str>> =
            Language::<Cow<'_, str>>::try_from_val(Cow::Borrowed("zh")).expect("cow");

        assert_eq!(fixed8, owned_str);
        assert_eq!(fixed8, *boxed);
        assert_eq!(fixed8, *arced);
        assert_eq!(fixed8, *rced);
        assert_eq!(fixed8, cow);
        assert_eq!(require_markers(&owned_str).as_str(), "zh");
        assert_eq!(require_markers(&boxed).as_str(), "zh");
        assert_eq!(require_markers(&*boxed).as_str(), "zh");
        assert_eq!(require_markers(&arced).as_str(), "zh");
        assert_eq!(require_markers(&*arced).as_str(), "zh");
    }
}

#[test]
fn core_tag_parsing_ordering_conversions_and_pure_view_refinement() {
    type LocalizedCoreTag = Subset<then!(core_tag::Region, IsSome), CoreTag>;

    const CORE: CoreTag = match CoreTag::parse("ZH-hans-cn") {
        Ok(v) => v,
        Err(_) => panic!("valid"),
    };
    assert_eq!(CORE.language().as_str(), "zh");
    assert_eq!(CORE.script().map(|s| s.as_str().len()), Some(4));
    assert_eq!(CORE.region().map(|r| r.as_str().len()), Some(2));
    assert_eq!(CoreTag::UND.language().as_str(), "und");

    let zh = CoreTag::from(parse_language("zh").expect("zh"));
    let zh_cn = CoreTag::parse("zh-CN").expect("zh-CN");
    let zh_hans = CoreTag::parse("zh-Hans").expect("zh-Hans");
    let zh_hans_cn = CoreTag::parse("zh-Hans-CN").expect("zh-Hans-CN");
    assert_eq!(CORE, zh_hans_cn);
    assert!(zh < zh_cn && zh_cn < zh_hans && zh_hans < zh_hans_cn);
    assert_eq!(zh.with_region(Some(parse_region("cn").expect("cn"))), zh_cn);
    assert_eq!(
        zh_cn.with_script(Some(parse_script("hans").expect("hans"))),
        zh_hans_cn
    );
    assert_eq!(
        zh_hans_cn.with_language(parse_language("yue").expect("yue")),
        CoreTag::parse("yue-Hans-CN").expect("yue-Hans-CN")
    );
    assert_eq!(LanguageTag::from(zh_hans_cn).as_str(), "zh-Hans-CN");
    assert_eq!(LanguageId::from(zh_hans_cn).as_str(), "zh-Hans-CN");

    // `parse_canonical` strictly distinguishes non-canonical casing (`NotCanonical`) from syntax errors.
    assert_eq!(CoreTag::parse_canonical("zh-Hans-CN"), Ok(zh_hans_cn));
    assert_eq!(
        CoreTag::parse_canonical("ZH-Hans-CN"),
        Err(CoreTagParseError::NotCanonical { offset: 0 })
    );
    assert_eq!(
        CoreTag::parse_canonical("zh-hans-CN"),
        Err(CoreTagParseError::NotCanonical { offset: 3 })
    );
    assert_eq!(
        CoreTag::parse_canonical("zh-Hans-cn"),
        Err(CoreTagParseError::NotCanonical { offset: 8 })
    );
    assert_eq!(
        CoreTag::parse_canonical("123-Hans-CN"),
        Err(CoreTagParseError::InvalidLanguage)
    );

    // Exact error offsets (including consecutive hyphens `--` after a complete triplet).
    assert_eq!(CoreTag::parse(""), Err(CoreTagParseError::EmptyInput));
    assert_eq!(
        CoreTag::parse("-en"),
        Err(CoreTagParseError::EmptySubtag { offset: 0 })
    );
    assert_eq!(
        CoreTag::parse("en-"),
        Err(CoreTagParseError::EmptySubtag { offset: 3 })
    );
    assert_eq!(
        CoreTag::parse("en--US"),
        Err(CoreTagParseError::EmptySubtag { offset: 3 })
    );
    assert_eq!(
        CoreTag::parse("zh-Hans-CN-"),
        Err(CoreTagParseError::EmptySubtag { offset: 11 })
    );
    assert_eq!(
        CoreTag::parse("zh-Hans-CN--"),
        Err(CoreTagParseError::EmptySubtag { offset: 11 })
    );
    assert_eq!(
        CoreTag::parse("en-US-fonipa"),
        Err(CoreTagParseError::UnexpectedSubtag { offset: 6 })
    );
    assert_eq!(
        CoreTag::parse("en-Latn-US-u-ca-gregory"),
        Err(CoreTagParseError::UnexpectedSubtag { offset: 11 })
    );

    // Compose downstream refined types using `core_tag::Region` exported by `#[derive(PureView)]`.
    let localized = LocalizedCoreTag::try_from_val(zh_cn).expect("has region");
    assert_eq!(
        localized.as_inner().region().expect("region").as_str(),
        "CN"
    );
    assert!(LocalizedCoreTag::try_from_val(zh_hans).is_err());
}

#[cfg(feature = "serde")]
#[test]
fn serde_roundtrip_and_strict_canonical_validation() {
    let lang = parse_language("ZH").expect("zh");
    let json = serde_json::to_string(&lang).expect("serialize");
    assert_eq!(json, "\"zh\"");
    let decoded: Language = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(decoded, lang);
    // Strict canonical deserialization rejects non-canonical uppercase and invalid inputs.
    assert!(serde_json::from_str::<Language>("\"ZH\"").is_err());
    assert!(serde_json::from_str::<Language>("\"abcd\"").is_err());
    assert!(serde_json::from_str::<Language>("\"abcdefghi\"").is_err());

    // Zero-copy borrowed deserialization.
    let borrowed: &LanguageStr = serde_json::from_str("\"zh\"").expect("borrowed");
    assert_eq!(*borrowed, lang);
    assert!(serde_json::from_str::<&LanguageStr>("\"ZH\"").is_err());

    // `CoreTag` `serde` round-trip.
    let core = CoreTag::parse("zh-Hans-CN").expect("core");
    let core_json = serde_json::to_string(&core).expect("serialize core");
    assert_eq!(core_json, "\"zh-Hans-CN\"");
    let core_decoded: CoreTag = serde_json::from_str(&core_json).expect("deserialize core");
    assert_eq!(core_decoded, core);
    assert!(serde_json::from_str::<CoreTag>("\"zh-hans-cn\"").is_err());
    assert!(serde_json::from_str::<CoreTag>("\"zh-CN-u-ca-gregory\"").is_err());
}

#[test]
fn whitebox_unicode_extension_matches_const_scanner_exhaustively() {
    use fy_i18n_lang_tag_core::{
        RawUnicodeExtensionStr, UnicodeExtensionStr, const_parse_unicode_extension,
        parse_raw_unicode_extension,
    };

    let cases = [
        // Valid canonical and well-formed cases
        "u-attr",
        "u-aaa-bbb",
        "u-true",
        "u-true-zzzz",
        "u-kn",
        "u-ca-chinese",
        "u-ca-chinese-co-pinyin-kn",
        "u-kn-true-foo",
        "u-kn-foo-true",
        "u-aaa-bbb-ca-gregory-kn-true-foo",
        "u-attr-ca-foo-attr",
        "u-0a",
        "u-0a-foo",
        "u-9z-bar-baz",
        // Well-formed but non-canonical cases
        "U-ca-chinese",
        "u-CA-chinese",
        "u-ca-CHINESE",
        "u-kn-true",
        "u-kn-TRUE",
        "u-kn-true-kf-upper",
        "u-ca-gregory-kn-true",
        "u-true-kn-true",
        "u-bbb-aaa",
        "u-co-pinyin-ca-chinese",
        "u-attr-co-pinyin-ca-chinese",
        // Invalid inputs (empty subtag, duplicates, out-of-range length, non-ASCII, invalid key)
        "",
        "u",
        "u-",
        "-u-kn",
        "u-kn-",
        "u--kn",
        "u-ca--gregory",
        "t-en",
        "a-foo",
        "u-a",
        "u-00-foo",
        "u-a0-foo",
        "u-123456789",
        "u-attr-attr",
        "u-attr-ATTR",
        "u-ca-foo-ca-bar",
        "u-ca-foo-CA-bar",
        "u-kn-\0",
        "u-kn-中文",
    ];

    for input in cases {
        let raw_wb = RawUnicodeExtensionStr::try_from_ref(input).is_ok();
        let raw_const = parse_raw_unicode_extension(input).is_ok();
        assert_eq!(
            raw_wb, raw_const,
            "IsRawUnicodeExtension white-box vs const mismatch on {input:?}"
        );

        let canon_wb = UnicodeExtensionStr::try_from_ref(input).is_ok();
        let canon_const = const_parse_unicode_extension(input).is_ok();
        assert_eq!(
            canon_wb, canon_const,
            "IsCanonicalUnicodeExtension white-box vs const mismatch on {input:?}"
        );

        // Monotonicity: every canonical white-box match must also satisfy the raw white-box predicate.
        if canon_wb {
            assert!(raw_wb, "canonical must imply raw on {input:?}");
        }
    }
}

#[cfg(feature = "alloc")]
#[test]
fn small_ascii_sso_layout_invariants_borrow_and_serde() {
    extern crate alloc;
    use alloc::collections::BTreeSet;
    use alloc::string::String;
    use core::mem::size_of;

    use fy_i18n_lang_tag_core::{
        LanguageIdStr, LanguageTag, LanguageTagStr, SmallAscii, parse_language_id_small,
        parse_language_tag_small,
    };

    // Exactly the same size as `String` on 64-bit targets (24 bytes).
    assert_eq!(size_of::<SmallAscii>(), size_of::<String>());

    let empty = SmallAscii::new();
    assert!(empty.is_empty());
    assert!(empty.is_inline());
    assert_eq!(empty.len(), 0);

    // Boundary: 23 bytes inline without heap allocation; 24 bytes spill to heap.
    let s23 = "zh-Hans-CN-u-ca-chinese";
    assert_eq!(s23.len(), SmallAscii::INLINE_CAPACITY);
    let inline = SmallAscii::try_from_str(s23).expect("23 bytes inline");
    assert!(inline.is_inline());
    assert_eq!(inline, s23);
    assert_eq!(s23, inline);

    let s24 = "zh-Hans-CN-u-ca-chinesex";
    assert_eq!(s24.len(), SmallAscii::INLINE_CAPACITY + 1);
    let heap = SmallAscii::try_from_str(s24).expect("24 bytes heap");
    assert!(!heap.is_inline());
    assert_eq!(heap, s24);
    assert!(inline < heap);

    // Invalid byte checks (including heap-spilled paths).
    assert_eq!(
        SmallAscii::try_from_str("abc\0def"),
        Err(FixedAsciiError::ContainsNul { offset: 3 })
    );
    assert_eq!(
        SmallAscii::try_from_str("aaaaaaaaaaaaaaaaaaaaaaaa\0"),
        Err(FixedAsciiError::ContainsNul { offset: 24 })
    );
    assert!(matches!(
        SmallAscii::try_from_str("aaaaaaaaaaaaaaaaaaaaaaaa中"),
        Err(FixedAsciiError::NonAscii { offset: 24, .. })
    ));

    // Infallible `FixedAsciiStr<N> -> SmallAscii` conversion (chooses inline or heap by actual length).
    let f32_short = FixedAsciiStr::<32>::try_from_str("en-US").unwrap();
    let from_short = SmallAscii::from(f32_short);
    assert!(from_short.is_inline());
    assert_eq!(from_short, f32_short);
    assert_eq!(f32_short, from_short);

    let f32_long = FixedAsciiStr::<32>::try_from_str("zh-Hans-CN-u-ca-chinese-kn").unwrap();
    let from_long = SmallAscii::from(f32_long);
    assert!(!from_long.is_inline());
    assert_eq!(from_long, f32_long);

    // `parse_language_tag_small` / `parse_language_id_small` combine inline zero-heap storage with unbounded length.
    let tag_short = parse_language_tag_small("ZH-hans-cn-u-ca-CHINESE").expect("short small");
    assert!(tag_short.as_inner().is_inline());
    assert_eq!(tag_short.as_str(), "zh-Hans-CN-u-ca-chinese");

    let tag_long =
        parse_language_tag_small("ZH-hans-cn-u-ca-CHINESE-co-PINYIN-kn-TRUE").expect("long small");
    assert!(!tag_long.as_inner().is_inline());
    assert_eq!(tag_long.as_str(), "zh-Hans-CN-u-ca-chinese-co-pinyin-kn");

    let lid_short = parse_language_id_small("SL-latn-si-1994").expect("short lid");
    assert!(lid_short.as_inner().is_inline());
    assert_eq!(lid_short.as_str(), "sl-Latn-SI-1994");
    let lid_long =
        parse_language_id_small("sl-Latn-SI-1994-biske-lipaw-njiva-osojs-rozaj").expect("long lid");
    assert!(!lid_long.as_inner().is_inline());

    // Via generalized `PureBorrow<str>` in `fy-refine` 0.3, look up directly by `&str` and `&LanguageTagStr`.
    let mut set: BTreeSet<LanguageTag<SmallAscii>> = BTreeSet::new();
    set.insert(tag_short.clone());
    set.insert(tag_long.clone());
    assert!(set.contains("zh-Hans-CN-u-ca-chinese"));
    assert!(set.contains("zh-Hans-CN-u-ca-chinese-co-pinyin-kn"));
    assert!(set.contains(LanguageTagStr::try_from_ref("zh-Hans-CN-u-ca-chinese").unwrap()));
    assert!(!set.contains("en-US"));
    let _lid_view: &LanguageIdStr = lid_short.as_view();

    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_string(&tag_short).expect("ser small");
        assert_eq!(json, "\"zh-Hans-CN-u-ca-chinese\"");
        let back: LanguageTag<SmallAscii> = serde_json::from_str(&json).expect("de small");
        assert_eq!(back, tag_short);
        assert!(back.as_inner().is_inline());
    }
}
