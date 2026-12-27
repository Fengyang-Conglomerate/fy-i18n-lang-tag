use fy_i18n_lang_tag::valid_language_tag;

fn main() {
    let _ = valid_language_tag!("iw");
    let _ = valid_language_tag!("zzz");
    let _ = valid_language_tag!("en-u-ca");
    let _ = valid_language_tag!("en-u-ca-islamicc");
    let _ = valid_language_tag!("en-CA-u-sd-gbsct");
}
