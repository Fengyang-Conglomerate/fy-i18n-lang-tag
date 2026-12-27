# 更新日志

[English](CHANGELOG.md) | 简体中文

本文件记录 `fy-i18n-lang-tag` 各版本的重要变更。格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循 [语义化版本 2.0.0](https://semver.org/lang/zh-CN/)。

## [0.3.0] - 2026-12-27

本版本基于 [`fy-refine 0.3`](https://crates.io/crates/fy-refine) 对全仓进行彻底架构重写，拆分为四包工作区（`fy-i18n-lang-tag`、`fy-i18n-lang-tag-core`、`fy-i18n-lang-tag-valid`、`fy-i18n-lang-tag-macro`），包含破坏性 API 变更。

### 破坏性变更

- **全新四包精化架构**：以 `fy-refine::Subset<P, C>` 连续规范字符串载体（默认 32 字节 1 字节对齐栈定长 `FixedAsciiStr<32>`，支持 `str`、`SmallAscii`、`String`、`Box<str>`、`Arc<str>`、`Rc<str>`、`Cow<'_, str>` 等多态载体）及紧凑 `Copy` 核心三元组 `CoreTag`（17 字节）取代原有的 `NormalTag<S>` / `PrivateUseTag<S>` / `Fixed<N>` / `Grow<N>` / `NormalTagView` 体系。
- **纯现代 UTS #35 快路径**：主解析入口严格遵循现代 UTS #35（`unicode_bcp47_locale_id`，仅 `-` 分隔、`2*3ALPHA / 5*8ALPHA`）；CLDR 下划线/`root` 与 RFC 5646 历史遗留形态（`grandfathered`、`extlang`、孤立 `x-`）隔离至 `legacy` 与 `valid::canonicalize_bcp47_*` 显式适配边界。
- **最低 Rust 版本（MSRV）**：升级至 Rust **1.88.0**（Edition 2024）。

### 新增

- **纯白盒零 `unsafe` 语法谓词体系**：原子子标签、基础序列与 Unicode `-u-` 扩展（`IsRawUnicodeExtension` / `IsCanonicalUnicodeExtension`，基于 `fy-refine 0.3` `IterSplitBefore` + `IterCountGe` + `IterCountNe` + `define_const_val!`）均为 100% 白盒纯组合谓词；配合单趟无分配 `const` 字节扫描器输出带精确字节跨度（`DiagnosticSpan`）的 `ParseError`。
- **视图锚定双层单调继承标记**：提供 `HasRaw*` ← `HasCanonical*` ← `HasValid*`（含 `LanguageId ⊂ LanguageTag`、`BasicLanguageRange ⊂ ExtendedLanguageRange`）及全套 `Get*` 纯字段投影算子，下游叠加任意自定义 `Subset<UserPred, _>` 均自动继承全部扩展方法、匹配与回退能力。
- **`SmallAscii` 24 字节 SSO 载体（`alloc` 特性）**：`<= 23` 字节零堆分配栈内联，超长自动溢出至 `Box<str>` 永不触发容量错误；配合 `fy-refine 0.3` 泛化 `PureBorrow<str>`，默认栈载体 `LanguageTag` / `ValidLanguageTag` 与 `SmallAscii` / 堆载体均直接支持 `&str`、`&LanguageTagStr` 与 `&ValidLanguageTagStr` 零分配容器查表。
- **确定性 CLDR 49.1 / IANA 知识包（`valid` 特性，纯 `no_std`）**：
  - 严格现代注册有效性精化（含 `-u-sd-` 与显式地区前缀一致性校验）、只读状态查询与 IANA 变体 `Prefix` 建议性诊断；
  - `#[refine(opaque)]` 构造期推断缓存 `ResolvedCoreTag` / `ResolvedLanguageTag<C>`（支持 `#[refine(cross_carrier)]` 跨载体对称比较及 `Borrow<str>` / `Borrow<LanguageTagStr>` / `Borrow<CoreTag>` 零分配查表）；
  - UTS #35 §4.3 `const fn` `maximize` / `minimize`、Annex C 语义别名规范化、遵循 `parentLocales`（含 `nonlikelyScript`）的 `KnowledgeFallbackIter` 与多级 `KnowledgeMatcher`（带 `Resolved*` 缓存热路径）。
- **零 `unsafe` 编译期过程宏（`macro` / `valid-macro` 特性）**：提供 18 个纯语法宏（零 CLDR 表依赖）与 11 个 CLDR 49.1 注册有效宏，非规范输入在编译期报错并给出规范写法提示，展开为目标侧 `#![forbid(unsafe_code)]` 纯安全 `const { ... }` 复验表达式。
- **完整 RFC 4647 支持与无重解析编辑**：提供 `BasicLanguageRange` / `ExtendedLanguageRange`、`basic_filter` / `extended_filter` / `basic_lookup`、`compose_language_tag*` / `with_core_tag*` / `with_tag_tail*` / `strip_tag_tail` 以及 `serde` 严格规范与 `serde_normalize` 宽容规范化适配器。

## [0.2.0] - 2026-10-16

- 重写为基于 `NormalTag<S>` / `PrivateUseTag<S>` 与 `NormalTagView` 的无 `alloc` 现代语言标签解析、规范化与结构匹配库（MSRV 1.86.0）。

## [0.1.0] - 2026-10-15

- 首次公开发布：提供基于 `alloc` 的现代语言标签解析、规范化与 `Tag` 枚举。
