# 更新日志

[English](CHANGELOG.md) | 简体中文

本文件记录 `fy-i18n-lang-tag` 各版本的重要变更。格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循 [语义化版本 2.0.0](https://semver.org/lang/zh-CN/)。

## [0.4.0] - 2026-12-27

本版本将底层精化依赖升级至 [`fy-refine 0.4`](https://crates.io/crates/fy-refine)，收紧 RFC 5646 §2.1 遗留标签契约，修复纯 `no_std` 超多变体规范化与知识匹配边界问题，并以独立纯 Rust 工具 `tools/cldr-gen` 取代 Python 数据生成脚本。

### 破坏性变更

- **升级底层依赖至 `fy-refine 0.4`**：工作区同步升级公有重导出依赖 `fy-refine = "0.4"`；下游使用标准库字符串（如 `&str`、`String`）与 `Subset` 比较时，需以 `Subset` 置于左侧（如 `tag == "zh-Hans-CN"`）或通过 `PureEq::pure_eq` 进行对称比较。
- **严格遵循 RFC 5646 §2.1 遗留整标契约**：在 `BCP47_LEGACY_RULES` 中通过数据驱动字段 `allow_extensions` 严格区分合法 `extlang` 前缀与不规则 `grandfathered` 整标；`canonicalize_bcp47_language_tag*` 现严格拒绝为不规则 `grandfathered` 整标附加后缀扩展或私用段。

### 新增

- **独立纯 Rust CLDR 49.1 数据生成器（`tools/cldr-gen`）**：以工作区 `exclude` 隔离的独立 Rust 工具替代 Python 生成脚本，完整复现冻结数据源 SHA-256 校验、CLDR 49.1 XML / IANA 注册表解析，支持默认写入与 `--check` 离线漂移校验并接入 CI。
- **扩展 `serde_normalize` 载体适配器**：新增 `language_tag_small`、`language_id_small`、`language_id_cow`、`language_id_box` 与 `language_id_arc` 宽容规范化反序列化模块；同时将 `language_tag_cow` 切换至 `deserialize_str`，在输入已处于规范形态时保留零拷贝借用路径。
- **过程宏独立 `core` 路径与门面导出补齐**：在 `fy-i18n-lang-tag-core` 中新增隐藏自重导出，使纯语法过程宏配合 `crate = fy_i18n_lang_tag_core` 开箱即用；在门面包根命名空间补齐 `ExtensionMatchScore` 以及扩展类 `validate_*` 构造入口。
- **载体安全比较与特性转发完善**：为 `FixedAsciiStr<N>` 与 `SmallAscii` 补齐对 `str` / `String` / `Box<str>` / `Cow<'_, str>` / `Subset` 的安全正向比较及 `String` 反向等值比较；在 `fy-i18n-lang-tag-valid` 中补齐 `serde?/alloc` 与 `serde?/std` 特性转发。

### 修复

- **纯 `no_std` 超过 128 个变体的规范化修复**：在 `canonicalize` 的无堆溢出分支实现零分配字典序最小选择输出与自动去重，并追踪已被多字段别名消耗的变体集合，确保别名替换后严格有序、无重复且不触发 panic。
- **`KnowledgeMatcher` 多字段别名与 `-u-sd-` 地区归约**：在 `SideSnapshot` 中接入多字段与单变体 `languageAlias` 归约（覆盖 `sgn-<REGION>`、`hy-arevmda`、`no-bokmal`、`und-aaland` 等场景）并正确标记 `AliasEquivalent`；通过 `specified_region` 合并显式地区与 `-u-sd-` 细分意图，修复同父区与父子区匹配偏差。

### 质量与测试

- 为过程宏新增全量单元与 `trybuild` 编译诊断 UI 测试（覆盖非法语法、零容量、参数顺序、非规范化建议、CLDR 49.1 拒绝项与独立 `core` 路径），补充 `core` / `valid` 边界与 `serde_normalize` 覆盖测试，全工作区行覆盖率提升至 91%+。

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
