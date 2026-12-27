use fy_i18n_lang_tag::core as standalone_core;
use fy_i18n_lang_tag::{core_tag, language, language_tag};

fn main() {
    let _ = language!("zh", crate = standalone_core);
    let _ = core_tag!("zh-Hans-CN", crate = standalone_core);
    let _ = language_tag!("zh-Hans-CN-u-ca-chinese", crate = standalone_core);
}
