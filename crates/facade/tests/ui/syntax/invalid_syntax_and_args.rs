use fy_i18n_lang_tag::language_tag;

fn main() {
    let _ = language_tag!("zh_CN");
    let _ = language_tag!("zh-Hans-CN", 0);
    let _ = language_tag!("zh-Hans-CN", crate = fy_i18n_lang_tag, 64);
    let _ = language_tag!("zh-Hans-CN", 5);
}
