# rustmd

> 本地优先、跨平台、轻量化的 Markdown 编辑预览与多格式转换工作台

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.8%2B-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24c8d8.svg)](https://tauri.app/)

rustmd 以 **纯 `.md` 文件为真相**（Git diff 友好，不采用私有容器格式），复用系统 WebView，主包极简，重型能力插件化，无广告、纯本地运行。

- **技术底座**：Rust + Tauri 2 + 系统 WebView + CodeMirror 6
- **平台支持**：Windows 10/11（首发完整支持）、macOS、Linux
- **作者**：影子（Yingzi）
- **许可证**：[MIT](LICENSE)
- **仓库**：[GitHub](https://github.com/likangcai/rustmd) · [Gitee 镜像](https://gitee.com/yingzi_shadow/rustmd)
- **版本规则**：[X.Y.Z 语义化版本与发布流程](docs/VERSIONING.md)

---

## 特性

### 编辑与预览
- 文件关联覆盖 44 种扩展名（文本/Markdown、数据与配置、网页与脚本、编程语言 + 自定义后缀），支持应用内配置与双击打开
- 阅读模式 / 编辑模式（左右分栏） / 源码模式，按标签独立记忆；非 Markdown 文件按扩展名语法高亮，`.html` 默认网页渲染预览
- 完整的「插入」菜单：链接/图片、音视频、HTML 布局、数学公式、16 种 Mermaid 图表、Emoji 与特殊字符拾取面板、目录 TOC、标注 Badge；文本样式/列表/代码块/表格下拉
- 编辑 ↔ 预览 **按源码行号锚定** 的双向定点跳转，不漂移
- 目录大纲与 ScrollSpy、多标签页（同路径复用、脏检查）、预览行号边距点击反跳
- `.pdf` 只读预览（PDF.js legacy 构建兼容旧 WebView2）、文件夹单层懒加载文件树、状态栏「目录」一键展开/收缩
- 编码探测（`chardetng` + `encoding_rs`），写回保持原编码与原换行，避免整文件 diff 爆炸
- UTF-8 / GBK / GB18030、CRLF / LF、Windows 长路径与 UNC 安全处理
- 设置热更新无需重启；三态主题、界面字体五档、预览刷新策略与停笔延迟、大文档自动降级

### 导出与转换
- **主包内置**：自包含 HTML（图片内联 data URI）、基础 Word（轻量 OOXML）、WebView2 打印 PDF（打印强制浅色）
- **懒加载增强**：KaTeX 公式、Mermaid 图表、Emoji 短码、YAML frontmatter 键值表
- **Typst 多格式**（`typst_export` 插件）：Markdown → Typst 源文件；检测到 Typst CLI 时编译 PDF / SVG / PNG（多页打包 ZIP），HTML 为实验性选项
- **文件转 MD**（`convert_md` 插件）：Word(.docx) / EPUB / HTML 批量转换为 Markdown（标题、粗斜体、列表、表格、超链接）

插件契约见 [docs/PLUGIN_PROTOCOL.md](docs/PLUGIN_PROTOCOL.md)；完整技术设计见本地 `docs/archive/DESIGN.md`（归档文档不入版本库）。

---

## 主包与插件分层

| 层级 | 能力 | 说明 |
|---|---|---|
| 主包内置 | 编辑/预览/双向定位/目录/多标签、TXT/PDF 只读、文件夹树、工作台、自包含 HTML、基础 Word、WebView2 PDF、KaTeX/Mermaid/Emoji 懒加载 | 安装即用，Windows 主包目标 5–12 MB |
| `typst_export` | PDF / SVG / PNG 稳定，HTML 实验性 | **已发布**：Typst 统一插件，检测到 Typst CLI 时编译；与 `cjk_fonts` 联动解决中文 PDF |
| `convert_md` | 文件转 MD 批量队列 | **已发布**：docx / EPUB / HTML → Markdown |
| `shell_integration` | 右键菜单集成 | **已发布**：资源管理器「用 rustmd 打开」 |
| `cjk_fonts` | Noto CJK 子集字体 | **已实现**：随包分发字体 sidecar，与 `typst_export` 联动解决 Linux 中文 PDF |
| `omml_word` | 原生可编辑 OMML 公式 | **已实现**：LaTeX 基础子集转换器（分数/上下标/根号/希腊字母/常用符号） |

> **不静默下载大体积插件**：设置页「插件管理」是显式主入口；场景内首次触发仅弹「安装并继续 / 仅打开插件管理 / 取消」提示。

---

## 插件

内置插件本体位于 [`plugins/`](plugins/) 目录（`convert-md` / `typst-export` / `shell-integration`），均为符合 v2 契约的独立 sidecar 程序。官方清单（`builtin_catalog`）已写入三款插件的 SHA256 与体积。在线安装支持**多源回退**：自定义镜像（设置 `plugin_mirror`，可选）→ GitHub 官方源 → Gitee 镜像（`gitee.com/yingzi_shadow/rustmd`）自动降级，全部失败才提示离线导入。

**插件系统增强（v0.10）**：

- **多版本聚合**：同一插件在清单中的多个版本自动聚合，卡片展示最新版 + 历史版本只读列表（版本 / 日期 / 变更说明）
- **社区插件源**：插件管理页可手动添加社区源的 `index.json`（HTTPS），社区插件带「社区」徽标，SHA256 必填否则拒绝在线安装；见 [docs/PLUGIN_PROTOCOL.md](docs/PLUGIN_PROTOCOL.md) 第 7 节
- **离线优先**：离线导入为纯本地校验（manifest 结构 / apiVersion / 平台 / 包内 SHA256 / 路径穿越防护），不访问任何在线仓库，断网环境可正常安装；官方插件卡片提供「离线包 ↗」下载入口
- **结构化错误提示**：API 版本不匹配 / 平台不支持 / 完整性校验失败 / 运行期错误，分类给出可操作建议
- **平台化资产**：打包产物命名为 `<crate>-v<version>-<os>-<arch>.zip`（如 `typst-export-v0.1.1-windows-x86_64-typst_export.zip`），宿主按当前平台构造候选 URL，历史扁平命名自动兜底；不兼容当前平台的插件在卡片上禁用安装并说明原因
- **跨平台打包**：本地仅 Windows 时，macOS/Linux 离线包由 GitHub Actions 三平台矩阵构建产出（`.github/workflows/plugins.yml`）：手动触发取 artifacts，或推送 tag `plugins` 自动发布到 Releases（详见 [docs/PLUGIN_PROTOCOL.md](docs/PLUGIN_PROTOCOL.md) 第 5 节）

**社区插件（[`rustmd-community-plugins`](https://github.com/likangcai/rustmd-community-plugins)）**：在插件管理页添加社区源 `index.json` 后在线安装，或直接导入离线包。

| 插件 | 功能 |
|---|---|
| `csv_to_md` | CSV → Markdown 表格（引号字段/竖线转义） |
| `epub_preview` | EPUB → 自包含 HTML 只读预览（`preview` 契约，沙箱展示） |
| `image_preview` | 图片只读预览（png/jpg/gif/webp 等，`preview` 契约） |
| `hello_community` | 社区插件参考实现 |

**预览插件契约**：清单声明 `preview: ["ext"...]` 后，宿主自动建立「扩展名 → 插件」路由表——装好即生效，无需配置；未安装时提示安装或以文本方式打开。详见 [docs/PLUGIN_PROTOCOL.md](docs/PLUGIN_PROTOCOL.md) 与 [docs/COMMUNITY_PLUGINS_PLAN.md](docs/COMMUNITY_PLUGINS_PLAN.md)。

**离线包下载**：仓库 `offline_package/<windows|mac|linux>/` 目录按平台存放最新版插件 zip（CI 打包后自动回写），Gitee 镜像同名结构可直接下载；下载后在「插件管理 → 导入离线包」离线安装，断网可用。

**重新打包与发布流程**：

```bash
node plugins/pack.mjs      # 清理旧 zip → cargo build → 打包 → 输出新 sha256/体积
```

1. 按 pack 输出更新 `src-tauri/src/plugins/manifest.rs` 的 `builtin_catalog`（`sha256` / `size_bytes` / `download_url`）——**zip 重新生成后因时间戳元数据哈希必然变化，不同步会导致在线安装被哈希校验拒绝**；
2. `cargo test --lib` 验证后提交；
3. 上传覆盖 GitHub Releases `plugins` 标签资产（网页删除重传，或 `gh release upload plugins "plugins/dist/*.zip" --clobber`）。

> **关键：资产命名必须扁平**。GitHub Release 资产不允许子目录，`builtin_catalog` 的 `download_url` 与 pack 生成的 `manifest.json` 均使用 `插件名-v版本-包名.zip` 的连字符扁平文件名（如 `typst-export-v0.1.1-typst_export.zip`），必须与 `plugins/dist/` 下产物文件名逐一对应，否则在线安装必报 404。注意当前 GitHub 仓库 `likangcai/rustmd` 为私有/未公开状态，公开前在线下载均不可用，可先用插件管理页「导入离线包」。

详见 [docs/PLUGIN_PROTOCOL.md](docs/PLUGIN_PROTOCOL.md) 第 5 节。

---

## 技术栈

| 层 | 选型 |
|---|---|
| 桌面壳 | Rust + Tauri 2 |
| Markdown | `pulldown-cmark`（CommonMark/GFM + `into_offset_iter()`） |
| 编码与路径 | `chardetng` + `encoding_rs`、`dunce` |
| 净化 | `ammonia`（Rust）+ DOMPurify（前端兜底） |
| 编辑器 | CodeMirror 6 + 常用语言包按需加载 |
| 前端 | TypeScript + Vite，PDF.js / KaTeX / Mermaid 动态 `import()` |

---

## 安装

### 从安装包
项目尚未发布正式安装包。可自行构建（见下节），或用已构建的 `src-tauri/target/release/rustmd.exe` 直接运行（Windows）。

> 安装包打包含 NSIS/WiX 工具链，首次构建需能访问 GitHub Releases 下载工具链。

### 从源码构建

**环境要求**
- Node.js 20+（推荐 24）、npm
- Rust 稳定版（推荐 1.80+）、Cargo
- Windows：WebView2 Runtime（Win10/11 多数已预装）+ 构建工具链
- macOS：Xcode Command Line Tools
- Linux：WebKitGTK 开发包（如 `libwebkit2gtk-4.1-dev`、`libgtk-3-dev`、`libsoup-3.0-dev`）

```bash
git clone https://github.com/likangcai/rustmd.git
# 或国内镜像
git clone https://gitee.com/yingzi_shadow/rustmd.git
cd rustmd
npm install
npm run build                                  # 构建前端（dist/）
cd src-tauri
cargo build --release                          # 直接产出可双击运行的 rustmd.exe（在 src-tauri/ 目录执行）
cd ..
npm run tauri:build                            # 构建 NSIS/MSI 安装包
npm run tauri:dev                              # 运行应用（加载 dist/，Rust 改动热重载）
```

> 说明：`custom-protocol` feature 默认启用，`cargo build --release` 直接产出内嵌前端资源的独立 exe；`tauri dev` 因此加载 `dist/` 而非 Vite HMR，前端样式迭代可临时运行 `npm run dev` 在浏览器中查看。

仅构建前端或后端：

```bash
npm run build                       # TypeScript 类型检查 + Vite 构建
cd src-tauri && cargo test          # Rust 单元测试
cd src-tauri && cargo build --release
```

---

## 快捷键

| 功能 | 按键 |
|---|---|
| 切换阅读 / 编辑 | `Ctrl/Cmd + E` |
| 保存 / 另存为 | `Ctrl/Cmd + S` / `Ctrl/Cmd + Shift + S` |
| 查找 | `Ctrl/Cmd + F` |
| 聚焦插入工具栏 | `Ctrl/Cmd + T` |
| 关闭标签 | `Ctrl/Cmd + W`（WebView2 若优先拦截为关闭窗口，可用鼠标中键关闭标签） |
| 设置 | `Ctrl/Cmd + ,` |
| 缩放预览 | `Ctrl/Cmd + 滚轮` / `Ctrl ±` / `Ctrl + 0` 复位 |
| 打开 / 新建 / 打印 | `Ctrl/Cmd + O` / `N` / `P` |

---

## 目录结构

```text
rustmd/
├── src-tauri/                 # Rust 宿主主包
│   ├── Cargo.toml
│   ├── tauri.conf.json        # 文件关联（含 mimeType）、打包配置
│   ├── capabilities/          # Tauri 2 最小权限
│   ├── icons/
│   └── src/
│       ├── main.rs / lib.rs / commands.rs / state.rs
│       ├── md/                # parser、LineIndex、anchor、toc
│       ├── io/                # encoding、path、watch
│       ├── export/            # html、pdf_webview、docx_light、typst
│       ├── convert/           # 队列管理与插件引擎调用
│       ├── plugins/           # 清单、下载、校验、原子安装、运行隔离
│       └── platform/          # file_assoc、print、updater
├── src/                       # 前端 WebView
│   ├── main.ts / router.ts / host.ts / api.ts / i18n.ts
│   ├── views/                 # Home / Editor / Convert / Settings
│   ├── editor/                # CM6、高亮、工具栏、语言包
│   ├── preview/               # 渲染、懒加载插件、PDF.js
│   ├── sync/                  # 双向滚动同步与锚点映射
│   ├── settings/              # 通用、插件管理、快捷键、关于
│   ├── tree/ · toc/ · theme/
│   └── style.css
├── plugins/                   # 官方插件本体（convert-md / typst-export / shell-integration + pack.mjs）
├── src/assets/                # 内置语法样例文档
├── docs/PLUGIN_PROTOCOL.md    # 插件 sidecar 契约与构建发布
├── docs/VERSIONING.md         # X.Y.Z 版本号规则
├── index.html · package.json · vite.config.ts · tsconfig.json
├── DESIGN.md · CHANGELOG.md · CONTRIBUTING.md · SECURITY.md
└── LICENSE · README.md
```

---

## 路线图

1. **阶段 1 · 轻量主包 MVP**：已完成（Tauri 壳、视图状态机、双向定位、编码与路径安全、基础导出）
2. **阶段 2 · 体验完善**：已完成（工具栏、行号边距、ScrollSpy、懒加载、设置热更新、插件管理框架）
3. **阶段 3 · 可选增强插件**：`typst_export` / `convert_md` / `shell_integration` 三个插件本体已实现并可发布，`cjk_fonts` / `omml_word` 待后续
4. **阶段 4 · 跨平台打磨**：macOS `.dmg` / `Opened` 联调、Linux deb/rpm、i18n 完善、检查更新

详见 [DESIGN.md](DESIGN.md) 第 11 节。

---

## 贡献

欢迎 Issue 与 Pull Request，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [行为准则](CODE_OF_CONDUCT.md)。安全问题请按 [SECURITY.md](SECURITY.md) 私下报告。

## 许可证

本项目采用 [MIT License](LICENSE) 开源。Copyright (c) 2026 影子（Yingzi）。

## 致谢

- [Tauri](https://tauri.app/)、[CodeMirror 6](https://codemirror.net/)、[pulldown-cmark](https://github.com/raphlinus/pulldown-cmark)
- [Typst](https://typst.app/)、[KaTeX](https://katex.org/)、[Mermaid](https://mermaid.js.org/)、[PDF.js](https://mozilla.github.io/pdf.js/)
