# fy-i18n-lang-tag

[English](README.md) | 简体中文

[![Crates.io](https://img.shields.io/crates/v/fy-i18n-lang-tag.svg)](https://crates.io/crates/fy-i18n-lang-tag)
[![docs.rs](https://img.shields.io/docsrs/fy-i18n-lang-tag)](https://docs.rs/fy-i18n-lang-tag)
[![Downloads](https://img.shields.io/crates/d/fy-i18n-lang-tag.svg)](https://crates.io/crates/fy-i18n-lang-tag)
[![CI](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag/actions/workflows/ci.yml)
[![Coverage](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag/graph/badge.svg)](https://codecov.io/gh/Fengyang-Conglomerate/fy-i18n-lang-tag)
[![MSRV](https://img.shields.io/badge/MSRV-1.88%2B%20(Edition%202024)-orange?logo=rust)](https://blog.rust-lang.org/)
[![no_std](https://img.shields.io/badge/no__std-supported-brightgreen)](#特性矩阵)
[![CLDR 49.1](https://img.shields.io/badge/CLDR-49.1%20%2F%20UTS%20%2335-blue)](https://unicode.org/reports/tr35/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#许可证)
[![GitHub Stars](https://img.shields.io/github/stars/Fengyang-Conglomerate/fy-i18n-lang-tag?style=flat&logo=github)](https://github.com/Fengyang-Conglomerate/fy-i18n-lang-tag)

基于 [`fy-refine`](https://github.com/Fengyang-Conglomerate/fy-refine-code) 与现代 Unicode UTS #35（Rev. 79 / `unicode_bcp47_locale_id` / CLDR 49.1）构建的 `no_std` 语言与区域标签精化类型库。

## 核心特性

- **纯现代 UTS #35 快路径**：主解析路径严格遵循现代 `unicode_bcp47_locale_id`（仅 `-` 分隔、`2*3ALPHA / 5*8ALPHA`、规范大小写与子段有序）；历史 BCP 47（grandfathered、`extlang`、孤立 `x-`）与 CLDR 下划线/`root` 明确隔离在 `legacy` 与 `canonicalize` 适配边界。
- **`fy-refine 0.4` 依赖精化与零成本抽象**：
  - 原子子标签、基础序列与 Unicode `-u-` 扩展（`IsRawUnicodeExtension` / `IsCanonicalUnicodeExtension`）采用 100% 白盒精化谓词（零 `unsafe`）；
  - 完整标签、扩展、RFC 4647 范围与 CLDR 49.1 注册有效性基于视图锚定双层单调继承标记（`HasRaw*` ← `HasCanonical*` ← `HasValid*`，含 `LanguageId ⊂ LanguageTag` 与 `BasicLanguageRange ⊂ ExtendedLanguageRange`），外层任意 `Subset<UserPred, _>` 叠加均自动继承全部扩展方法、匹配与回退能力；
  - 严格定长紧凑栈载体 `FixedAsciiStr<N>`（1 字节对齐、`Copy`，支持跨容量及与 `str` 对称比较）：`Language` 8B、`Script` 4B、`Region` 3B、`CoreTag` / `ValidCoreTag` 17B、`LanguageTag` / `ValidLanguageTag` 32B；`alloc` 下额外提供 24 字节小串优化（SSO）载体 `SmallAscii`（`<= 23` 字节零堆分配、超长自动溢堆永不容量报错）及 `String`、`Box<str>`、`Arc<str>`、`Cow<'_, str>` 堆解析入口；全部满足 `PureBorrow<str>` 的栈/SSO/堆载体与多层嵌套 `ValidLanguageTag` 均开箱支持 `&str`、`&LanguageTagStr` 与 `&ValidLanguageTagStr` 零分配查表。
- **确定性知识层（`valid` 特性，纯 `no_std`）**：固化 CLDR 49.1 与 IANA 注册表快照并经独立纯 Rust 工具 `tools/cldr-gen` 确定性生成零重定位静态表；提供严格现代注册校验（含 `-u-sd-` 与显式地区前缀一致性与精确跨度 `ValidationError`）、只读状态查询、IANA 变体 `Prefix` 建议性诊断、`#[refine(opaque)]` + `#[refine(cross_carrier)]` 构造期推断缓存（`ResolvedCoreTag` / `ResolvedLanguageTag<C>`，支持跨载体对称比较及 `Borrow<str>` / `Borrow<LanguageTagStr>` 查表）、UTS #35 §4.3 `const fn` `maximize`/`minimize`、Annex C 语义别名规范化、以及遵循 `parentLocales`（含 `nonlikelyScript` 规则）的 `KnowledgeFallbackIter` 与 `KnowledgeMatcher`。
- **零 `unsafe` 编译期过程宏（`macro` / `valid-macro` 特性）**：要求源码字面量处于严格规范形式（非规范输入编译期报错并提示规范写法），展开为目标侧零 `unsafe` 的卫生 `const { ... }` 复验表达式，兼容 `#![forbid(unsafe_code)]`、`const` / `static` 求值与 `crate = alias` 重命名依赖。

## 工作区结构

| Crate | 路径 | 职责 |
| --- | --- | --- |
| `fy-i18n-lang-tag` | `crates/facade` | 统一门面包：按特性矩阵重导出 `core` / `valid` / `macro` 与 `prelude`（`#![forbid(unsafe_code)]`） |
| `fy-i18n-lang-tag-core` | `crates/core` | 最小无知识内核（默认 `no_std` 无堆）：`FixedAsciiStr<N>`、白盒/FSM 语法谓词、规范化引擎、隔离历史适配、结构匹配与 RFC 4647 |
| `fy-i18n-lang-tag-valid` | `crates/valid` | CLDR 49.1 知识包（默认 `no_std` 无堆）：注册有效性精化、`Resolved*` 缓存、Likely Subtags、Annex C 别名规范化、知识回退与知识匹配 |
| `fy-i18n-lang-tag-macro` | `crates/macro` | 编译期受检字面量过程宏（`#![forbid(unsafe_code)]`）；默认纯语法零 CLDR 依赖，`valid` 特性额外开启知识宏 |

## 特性矩阵

门面 `fy-i18n-lang-tag` 默认 `default = []`（纯 `no_std`、无堆分配、零知识表）：

| Feature | 说明 |
| --- | --- |
| `alloc` | 启用 24 字节 SSO 载体 `SmallAscii` 及 `String`、`Box<str>`、`Arc<str>`、`Cow<'_, str>` 解析/组合/过滤入口与 `serde_normalize` `O(n + k log k)` 反序列化保护（同时兼容 `fy-refine` 内置的 `Rc<str>` 等 `HasView<View = str>` 载体） |
| `std` | 启用标准库支持（自动隐含 `alloc`） |
| `serde` | 启用透明序列化、严格规范/注册有效反序列化与 `serde_normalize` 宽容规范化适配器 |
| `valid` | 启用 CLDR 49.1 注册有效性、推断缓存、Likely Subtags、Annex C 别名规范化、知识回退与知识匹配 |
| `macro` | 启用 18 个纯语法编译期受检过程宏（不引入 `fy-i18n-lang-tag-valid`） |
| `valid-macro` | 启用 11 个 CLDR 49.1 注册有效编译期受检过程宏（自动开启 `valid` 与 `macro`） |

## 快速示例

在 `Cargo.toml` 中添加依赖：

```toml
[dependencies]
# 默认纯 no_std、无堆分配、零知识表
fy-i18n-lang-tag = "0.4"

# 如需 CLDR 49.1 注册校验、知识匹配与编译期过程宏：
# fy-i18n-lang-tag = { version = "0.4", features = ["valid-macro"] }
```

```rust
use fy_i18n_lang_tag::prelude::*;
use fy_i18n_lang_tag::{
    GetRegion, parse_language_tag, structural_fallback_chain,
};

// 1. 零堆分配规范化解析（32 字节栈值，Copy）
let tag = parse_language_tag("ZH-hans-cn-u-co-PINYIN-kn-TRUE").unwrap();
assert_eq!(tag.as_str(), "zh-Hans-CN-u-co-pinyin-kn");
assert_eq!(tag.language().as_str(), "zh");
assert_eq!(tag.script().map(RefinedStrExt::as_str), Some("Hans"));
assert_eq!(tag.region().map(RefinedStrExt::as_str), Some("CN"));

// 2. 下游零 unsafe 组合高阶业务约束，单调继承全部标签能力
type TagWithRegion = Subset<
    fy_i18n_lang_tag::fy_refine::then!(GetRegion, fy_i18n_lang_tag::fy_refine::func::branch::IsSome),
    LanguageTag,
>;
let refined = TagWithRegion::try_from_val(tag).unwrap();
assert_eq!(structural_fallback_chain(&refined).count(), 4);
```

启用 `valid-macro` 后的编译期校验与 CLDR 49.1 知识协商：

```rust
use fy_i18n_lang_tag::prelude::*;

const ZH_MO: ValidLanguageTag = valid_language_tag!("zh-MO");
let available = [
    valid_language_tag!("zh-Hans-CN"),
    valid_language_tag!("zh-Hant-HK"),
    valid_language_tag!("zh-Hant-TW"),
];

// `zh-MO` 经 CLDR 49.1 likelySubtags + parentLocales 精准命中 `zh-Hant-HK`，绝不跨文字匹配简体 `zh-Hans-CN`
let matcher = KnowledgeMatcher::new();
let best = matcher.select_best(&ZH_MO, &available).unwrap();
assert_eq!(best.candidate.as_str(), "zh-Hant-HK");
```

## 本地验证与数据复现

```bash
# 重新校验冻结数据源 SHA-256 并确定性再生（或仅离线校验）静态表
cargo run --manifest-path tools/cldr-gen/Cargo.toml
cargo run --manifest-path tools/cldr-gen/Cargo.toml -- --check

# 代码格式、静态检查、文档与全特性测试
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
cargo test --workspace --all-features

# 裸机无堆交叉检查与 Miri 内存安全验证
cargo check -p fy-i18n-lang-tag --no-default-features --features valid-macro --target thumbv7m-none-eabi
cargo +nightly miri test -p fy-i18n-lang-tag-core --all-features
cargo +nightly miri test -p fy-i18n-lang-tag-valid --all-features
```

## Star 与下载趋势

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Fengyang-Conglomerate/fy-i18n-lang-tag/star-history/charts/star-chart.zh-CN.dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Fengyang-Conglomerate/fy-i18n-lang-tag/star-history/charts/star-chart.zh-CN.light.svg" />
    <img alt="fy-i18n-lang-tag Star 与 crates.io 下载趋势" width="100%" src="https://raw.githubusercontent.com/Fengyang-Conglomerate/fy-i18n-lang-tag/star-history/charts/star-chart.zh-CN.light.svg" />
  </picture>
</p>

## 许可证

双许可协议，任选其一：[Apache-2.0](LICENSE-APACHE) 或 [MIT](LICENSE-MIT)。
