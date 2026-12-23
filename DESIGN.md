# rustmd 技术设计方案

> **维护者**：影子（Yingzi）  
> **文档版本**：v1.0 Final  
> **说明**：本文件为 rustmd 的唯一现行设计基线（由迭代版收敛而来）；早期版本已归档于 `docs/archive/`。  
> **定位**：本地优先、跨平台、轻量化的 Markdown 编辑预览与多格式转换工作台  
> **技术底座**：Rust + Tauri 2 + 系统 WebView + CodeMirror 6  
> **平台策略**：Windows 10/11 首发完整支持，macOS / Linux 同步支持  
> **核心原则**：复用系统 WebView、主包极简、重型能力插件化、纯 `.md` 文件为真相、无广告、主动修复同类软件已知缺陷

---

## 0. 最终建议与产品边界

### 0.1 竞品范式结论

| 项目 | 范式 | 对 rustmd 的启示/警示 |
|---|---|---|
| mdput | Tauri 轻量、编辑+预览+导出 | 主包小是功能边界收窄换来的；需修复其路径闪退、设置需重启、大文档卡顿、Linux PDF 中文方块 |
| VNote | C++/Qt + Markdown 笔记平台 | Typst 集成工程可行；插件 Hook/生命周期与扩展点值得借鉴 |
| CherryTree | Python/GTK + 富文本树状容器 | 导入生态广度可借鉴；容器加密与富文本会牺牲 `.md` 可移植性，rustmd 不采用 |

### 0.2 核心目标

1. 双击 `.md` / `.markdown` 快速打开，无白屏，支持应用内修复文件关联。
2. 阅读模式 / 编辑模式 / 源码模式；编辑↔预览双向定点跳转不漂移。
3. 支持 `.txt` 纯文本模式、`.pdf` 只读预览、文件夹懒加载打开。
4. 首页工作台：最近文档、快捷入口、转换中心（`MD 转换文件` / `文件转 MD`）、设置。
5. 主包内置基础 Word / 矢量 PDF / 自包含 HTML 导出；重型能力插件按需安装。
6. 修复已知缺陷：特殊路径闪退、设置修改需重启、超大文档输入卡顿、Linux PDF 中文方块。
7. 纯 `.md` 文件为真相：Git diff 友好，不采用私有容器格式；加密若未来支持，作为可选存储层包装，不做临时解密副本。

### 0.3 主包与插件分层策略

**第一层：主包内置（安装即用）**
- Markdown 编辑/预览/双向定位/目录/多标签
- TXT 纯文本模式、PDF.js 只读预览
- 文件夹懒加载文件树（`swdir`）
- 首页/最近文档/转换中心 UI
- MathJax / Mermaid / Emoji 懒加载
- 自包含 HTML 导出（差异化能力，不依赖 Typst HTML）
- Windows WebView2 打印 PDF
- 浏览器端基础 Word（无 OMML）

**第二层：Typst 统一插件（`typst_export`）**
- 一次安装，多格式输出：`pdf` / `svg` / `png` 稳定开放；`html` 标记 `experimental: true`，仅作高级选项并附警告。
- 不按格式拆碎插件。
- 与 `cjk_fonts` 联动解决中文 PDF。
- 用于跨平台高质量排版；Linux/macOS 的推荐 PDF 路径。

**第三层：独立重型插件**
- `cjk_fonts`：Noto CJK 子集字体
- `omml_word`：高保真原生 OMML Word（封装 `tex2word-math`）
- `convert_md`：文件转 MD（`kakemono` / `pdf-oxide` / `ferrodoc` 选型封装）；可扩展笔记格式导入（Tomboy/Zim/KeepNote）作为轻量适配器
- `shell_integration`：右键 Shell 集成（后置可选）

> **不静默下载大体积插件。** 设置页“插件管理”是显式主入口；场景内首次触发仅弹安装提示。

### 0.4 能力矩阵

| 能力 | 主包 | 插件 | 说明 |
|---|---|---|---|
| Markdown 核心链路 | ✅ | — | 解析、预览、双向定位、目录、多标签 |
| TXT / PDF 只读 / 文件夹树 | ✅ | — | PDF.js 懒加载；`swdir` 单层 |
| 自包含 HTML | ✅ | — | 预览 DOM + AssetStore 胶水 |
| 基础 PDF | ✅ | — | Windows WebView2 打印，强制浅色 |
| 基础 Word | ✅ | — | 浏览器端轻量 OOXML |
| 高质量 PDF/SVG/PNG（Typst） | — | `typst_export` | HTML 为实验性 |
| CJK 字体 | — | `cjk_fonts` | Linux PDF 中文 |
| 高保真 OMML Word | — | `omml_word` | 原生可编辑公式 |
| 文件转 MD | — | `convert_md` | 多格式批量 |
| 右键 Shell | — | `shell_integration` | 后置 |
| 广告 | ❌ | — | 不做 |

---

## 1. 体积与内存预算

### 1.1 安装包体积

| 形态 | 目标 | 说明 |
|---|---:|---|
| Windows NSIS/MSI 主包 | **5–12 MB** | Tauri 2 + 前端主包 + 轻量 Rust；不内嵌 Chromium |
| Windows 完整增强（含插件） | 20–45 MB | 用户选择安装或按需下载 |
| macOS `.dmg` 主包 | **8–20 MB** | 复用 WKWebView |
| Linux deb/rpm 主包 | **6–18 MB** | 依赖系统 WebKitGTK |
| Linux AppImage | 20 MB+ | 可选，优先 deb/rpm |

### 1.2 运行内存预期

| 场景 | 工作集 |
|---|---:|
| 冷启动首页 | 80–150 MB |
| 常规编辑+预览 | 120–220 MB |
| 500KB–1MB 大文档 | 200–350 MB |
| PDF.js 只读 | +50–150 MB |
| 导出/转换瞬时 | +50–300 MB，完成后回落 |

约束：重型插件以独立 sidecar 或 WASM 运行，不把第三方动态库直接载入主进程；导出/转换任务串行或限并发。

---

## 2. 架构设计与技术选型

### 2.1 分层架构

```text
┌────────────────────────────────────────────────────────────┐
│ 操作系统：双击/拖拽/argv/RunEvent::Opened/系统主题事件      │
└───────────────┬────────────────────────────────────────────┘
                │ Tauri 2 IPC (invoke / event)
┌───────────────▼────────────────────────────────────────────┐
│ Rust 宿主主包 (src-tauri)                                  │
│ main.rs / commands.rs / state.rs                           │
│ md/        parser、LineIndex、anchor、toc                  │
│ io/        encoding、path、watch                           │
│ export/    html_selfcontained、pdf_webview、docx_light     │
│ convert/   队列、进度、插件引擎调用                         │
│ plugins/   清单、下载、签名/SHA256、原子安装、卸载、运行隔离 │
│ platform/  file_assoc、print、updater                      │
└───────────────┬────────────────────────────────────────────┘
                │
┌───────────────▼────────────────────────────────────────────┐
│ 前端 WebView (TypeScript + CodeMirror 6)                   │
│ router/    home / editor / convert / settings              │
│ editor/    CM6、高亮、工具栏                               │
│ preview/   HTML 挂载、MathJax/Mermaid/Emoji、PDF.js         │
│ sync/      双向滚动同步                                    │
│ tree/      文件树懒加载                                    │
│ toc/       目录大纲与 ScrollSpy                            │
│ settings/  通用设置、插件管理、快捷键、关于                 │
└────────────────────────────────────────────────────────────┘
```

### 2.2 主包 Rust 依赖

| 模块 | 选型 | 用途 |
|---|---|---|
| 桌面壳 | `tauri` 2.x | IPC、打包、权限 |
| 单实例 | `tauri-plugin-single-instance` | 路径转发；Linux 失败降级新窗口 |
| Markdown | `pulldown-cmark` | CommonMark/GFM + `into_offset_iter()` |
| 编码 | `chardetng` + `encoding_rs` | GBK/GB18030 探测与保真写回 |
| 路径 | 自研 `io/path.rs` + `dunce` | Windows 长路径、UNC、规范化 |
| 目录树 | `swdir` | 单层懒加载 |
| 文件监视 | `notify` | 外部修改提示重载 |
| XSS 净化 | `ammonia` | 预览 HTML 净化 |
| 序列化 | `serde` / `serde_json` | 配置、最近文件、插件状态 |
| 资源内联 | `base64` | 自包含 HTML |
| 校验 | `sha2` / 签名校验库 | 插件完整性 |

### 2.3 前端依赖与懒加载

- CodeMirror 6 + `@codemirror/lang-markdown` + 常用代码块语言包
- TypeScript + Vite
- DOMPurify（前端二次净化兜底）
- 动态 `import()`：`pdfjs-dist`、MathJax/KaTeX、Mermaid、Emoji 映射
- 基础 Word：浏览器端轻量 OOXML 组装（或轻量 JS docx 库），不进入初始包

### 2.4 Typst 输出能力与插件约定

Typst 支持四种输出：`PDF`（最成熟、默认、字体嵌入、PDF/A & PDF/UA）、`SVG`（稳定，逐页，多页打包 ZIP）、`PNG`（稳定，可指定 PPI，多页 ZIP）、`HTML`（实验性，需 `--features html`，语义化而非像素级还原，不推荐生产）。

`typst_export` 插件清单：

```json
{
  "id": "typst_export",
  "name": "Typst 排版导出",
  "category": "export",
  "formats": [
    {"format": "pdf", "experimental": false},
    {"format": "svg", "experimental": false},
    {"format": "png", "experimental": false},
    {"format": "html", "experimental": true}
  ],
  "requires": ["cjk_fonts(optional)"]
}
```

- 导出界面：PDF/SVG/PNG 稳定开放；HTML 仅在高级选项中显示“实验性 Typst HTML（不推荐常规使用）”，并说明与主包自包含 HTML 的区别。
- 多页 SVG/PNG 输出按 Typst 规则打包 ZIP；导出结果需提供打开输出目录与解压查看。

---

## 3. 工程目录结构

```text
rustmd/
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json          # bundle.fileAssociations(含 mimeType)、capabilities
│   ├── capabilities/
│   ├── icons/
│   └── src/
│       ├── main.rs
│       ├── commands.rs
│       ├── state.rs
│       ├── md/
│       │   ├── parser.rs
│       │   ├── line_index.rs
│       │   ├── anchor.rs
│       │   └── toc.rs
│       ├── io/
│       │   ├── encoding.rs
│       │   ├── path.rs
│       │   └── watch.rs
│       ├── export/
│       │   ├── html.rs
│       │   ├── pdf_webview.rs
│       │   └── docx_light.rs
│       ├── convert/
│       │   ├── mod.rs
│       │   └── engine_manager.rs
│       ├── plugins/
│       │   ├── manifest.rs
│       │   ├── installer.rs
│       │   └── runtime.rs
│       └── platform/
│           ├── mod.rs
│           ├── file_assoc.rs
│           ├── updater.rs
│           └── print.rs
├── src/
│   ├── main.ts
│   ├── router.ts
│   ├── views/
│   │   ├── HomeView.ts
│   │   ├── EditorView.ts
│   │   ├── ConvertView.ts
│   │   └── SettingsView.ts
│   ├── editor/
│   │   ├── cm.ts
│   │   ├── highlight.ts
│   │   └── toolbar.ts
│   ├── preview/
│   │   ├── render.ts
│   │   ├── plugins.ts
│   │   └── pdfViewer.ts
│   ├── sync/
│   │   ├── scroll.ts
│   │   └── mapper.ts
│   ├── tree/FileTree.ts
│   ├── toc/TocPanel.ts
│   ├── settings/
│   │   ├── GeneralSettings.ts
│   │   ├── PluginManager.ts
│   │   ├── Shortcuts.ts
│   │   └── About.ts
│   ├── theme/theme.ts
│   └── style.css
├── index.html
├── package.json
└── vite.config.ts
```

---

## 4. 视图状态机与 UI 交互

### 4.1 一级视图

```ts
type AppView = 'home' | 'editor' | 'convert' | 'settings';
```

- 冷启动无参数 → `home`。
- 带 `.md` / `.markdown` / `.txt` → `editor`。
- 带文件夹 → `editor` 并展开文件树。
- 带 `.pdf` → `editor` 只读 PDF 模式。
- 带不支持格式 → 提示或进入转换中心对应 Tab。

### 4.2 首页工作台

**左侧栏**
- Logo、产品名、副标题
- `打开文件`、`新建文档`
- 快捷链接：打开样例文件、绑定关联 `.md`、切换主题、访问官网/隐私政策、检查更新

**右侧主区**
- 顶部双 Tab：`MD 转换文件` | `文件转 MD`；右上角设置齿轮
- 转换拖拽区：自动识别格式；未安装插件时引导安装，不静默下载
- 最近打开的文档：文件名 | 路径（中间省略）| 时间 | 大小 | `×`；右上角 `清除记录`
- 最近文档模型：去重、上限 50、缺失文件灰显并提示移除或重定位

### 4.3 转换中心

- `MD 转换文件`：MD → Word / PDF / HTML，支持多选与批量
- `文件转 MD`：Word / Excel / PPT / RTF / EPUB / CSV / ODT / ODS / ODP / 旧版 Office / HTML / PDF / TXT / Markdown；拖入自动识别；可扩展 Tomboy/Zim/KeepNote 等笔记格式适配器
- 队列状态：等待中 / 转换中 / 成功 / 失败 / 已取消
- 单文件失败隔离，不中断整批；支持重试、打开输出目录、取消
- 未安装 `convert_md` 时显示插件安装引导

### 4.4 工作区模式

```ts
type WorkMode = 'reading' | 'split' | 'source';
```

| 模式 | 布局 | 说明 |
|---|---|---|
| 阅读模式 | 左侧目录 + 右侧预览 | 隐藏源码编辑器与顶部编辑工具栏 |
| 编辑模式(split) | 左侧目录/文件树 + 中源码 + 右预览 | 显示工具栏、预览源码行号边距 |
| 源码模式 | 左侧目录 + 源码单栏 | 大文档降级/纯编辑 |

规则：按标签独立记忆模式；全局设置提供默认模式；切换保留滚动位置（记录顶部行号）；`.pdf` 只读；`.txt` 纯文本模式；面板开关/窗口重排/初次渲染不触发双向联动。

### 4.5 多标签页

```ts
interface DocumentTab {
  id: string;
  path: string | null;
  title: string;
  content: string;
  encoding: string;
  eol: 'LF' | 'CRLF';
  dirty: boolean;
  mode: WorkMode;
  scrollTop: number;
  cursorLine: number;
  anchors: BlockAnchor[];
  toc: TocItem[];
  readOnly: boolean;
}
```

- 顶部标签栏：图标 + 文件名 + `×`，末尾 `+` 新建
- 同路径复用现有标签；关闭脏标签弹保存/放弃/取消；退出统一检查
- 中键关闭；溢出横向滚动

### 4.6 左侧栏：目录与文件树

- `目录 / 文件` 切换；单文件默认目录，文件夹模式可切文件树
- 目录数据：

```rust
pub struct TocItem {
    pub level: u8,
    pub text: String,
    pub source_line: usize,
    pub anchor_id: String,
}
```

- 点击目录：编辑模式跳源码行并高亮；阅读模式滚到预览锚点
- ScrollSpy：滚动时高亮当前章节并自动跟随目录滚动
- 文件树通过 `list_dir` 单层懒加载（`swdir`）

### 4.7 顶部工具栏与底部状态栏

**顶部工具栏（split/source）**
- 文件：打开、保存、另存、打印、导出
- 编辑：撤销、重做、剪切、复制、粘贴、查找
- 插入：标题 H1–H6、文本样式、列表、引用、代码块、表格、分割线、链接、图片、公式
- 右侧：设置齿轮

**底部状态栏**
- 行数、字数（防抖计算）
- 模式切换：阅读 / 编辑
- 目录开关、主题切换、状态消息
- 缩放滑块 100%（`Ctrl+滚轮` / `Ctrl±`，偏好持久化）
- 编码/换行、保存状态
- 不包含广告位

### 4.8 快捷键

`Ctrl/Cmd+E` 切换阅读/编辑；`Ctrl/Cmd+S` 保存；`Ctrl/Cmd+Shift+S` 另存；`Ctrl/Cmd+F` 查找；`Ctrl/Cmd+T` 插入工具栏；`Ctrl/Cmd+W` 关闭标签；`Ctrl/Cmd+,` 设置；`Ctrl/Cmd+滚轮` 缩放。

---

## 5. 设置系统与插件管理

### 5.1 设置入口与导航

入口：首页/编辑器齿轮、`Ctrl/Cmd+,`。左侧导航：`通用设置 / 插件管理 / 快捷键 / 关于我们`。配置通过 `Arc<RwLock<Config>>` + Tauri `config-changed` 事件热更新，无需重启。

### 5.2 通用设置项

- **语言**：简体中文 / English，热切换；原生系统弹窗下次启动生效并提示
- **外观**：浅色 / 深色 / 跟随系统；监听系统主题变化；打印强制浅色
- **界面字体大小**：五档（小/一般/大/中大/特大）+ 实时示例卡片；映射根字号/CSS 变量；独立于编辑器字体与预览缩放
- **界面风格**：默认阅读模式（仅预览，隐藏编辑栏与工具栏）/ 编辑模式（显示编辑栏与工具栏）
- **启动时显示目录栏**：开关
- **编辑器源码高亮**：开关；关闭后纯文本显示但保留行号/编辑/双向定位
- **预览刷新方式**：停笔后刷新（默认）/ 实时刷新 / 手动刷新
- **停笔延迟**：200–3000 ms，默认 800 ms；仅停笔模式启用；大文档阈值自动降级并提示
- **快捷键**：默认表展示 + 恢复默认；后续支持自定义录制与冲突检测
- **关于我们**：版本、构建信息、检查更新、官网、隐私政策、开源许可证

### 5.3 插件管理页

分类：PDF/排版与字体（`typst_export`、`cjk_fonts`）、Word 增强（`omml_word`）、文件转换（`convert_md`）、系统集成（`shell_integration`）、本地导入/离线包。

卡片展示：名称、说明、能力标签、版本、发布日期、下载/安装体积、适用平台架构、状态（未安装/已安装/有更新/下载中/校验中/失败/不兼容）、操作（安装/更新/卸载/重试/详情）、详情（来源、许可证、SHA256、签名、依赖、更新通道、支持的格式及实验性标记）。

页面顶部：已安装总占用 + 清理未使用缓存、检查更新、镜像源/代理、导入本地插件包。

交互：显式安装为主；场景首次触发弹出 `安装并继续 / 仅打开插件管理 / 取消`；主包内置能力不弹插件提示；下载支持进度/暂停/取消/失败重试/断点续传；卸载后降级并提示，不影响用户文档。

### 5.4 插件清单、状态与安装安全

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub version: String,
    pub api_version: u32,
    pub platforms: Vec<String>,
    pub download_url: String,
    pub size_bytes: u64,
    pub installed_size_bytes: u64,
    pub sha256: String,
    pub signature: Option<String>,
    pub license: String,
    pub source_url: Option<String>,
    pub formats: Option<Vec<PluginFormat>>, // typst_export 用
}

#[derive(Serialize, Deserialize, Clone)]
pub struct PluginFormat {
    pub format: String,
    pub experimental: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum PluginStatus {
    NotInstalled,
    Downloading { progress: u8 },
    Verifying,
    Installed { version: String, path: String },
    UpdateAvailable { latest: String },
    Failed { message: String },
}
```

- 仅 HTTPS；SHA256 + 签名双重校验
- 流程：下载 `.tmp` → 校验 → 解压临时目录 → 文件清单校验 → 原子重命名 → 更新 `plugins.json`
- 存储：`用户数据目录/plugins/<id>/<version>/`；元数据 `plugins.json`
- 执行隔离：sidecar / WASM；限制超时、内存、并发；不兼容 `api_version` 禁止运行
- 离线导入同样校验；卸载清理插件目录与缓存，保留用户输出文档

### 5.5 配置模型

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct AppConfig {
    pub language: Language,                  // ZhCn | En
    pub theme: ThemeMode,                    // Light | Dark | System
    pub ui_font_scale: UiFontScale,          // Small | Normal | Large | XLarge | XXLarge
    pub default_work_mode: WorkMode,         // Reading | Split
    pub show_toc_on_startup: bool,
    pub editor_syntax_highlight: bool,
    pub preview_refresh_mode: RefreshMode,   // Debounce | Realtime | Manual
    pub preview_debounce_ms: u32,            // 200..=3000, default 800
    pub editor_font_size: u32,
    pub preview_zoom: f32,
    pub default_export_dir: Option<String>,
    pub large_doc_threshold_kb: u32,         // default 500
    pub default_pdf_engine: PdfEngine,       // WebView | Typst
    pub default_word_mode: WordMode,         // Basic | Omml
    pub default_typst_format: TypstFormat,   // Pdf | Svg | Png
    pub plugin_update_channel: UpdateChannel,// Stable | Beta
    pub plugin_mirror: Option<String>,
    pub auto_check_plugin_updates: bool,
}
```

校验：延迟夹取 `200..=3000`；未知枚举回退默认；配置损坏备份重建。

---

## 6. 核心模块详细设计

### 6.1 最近文档

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct RecentFile {
    pub path: String,
    pub name: String,
    pub opened_at: i64,
    pub size: u64,
}
```

`recent.json` 持久化；按路径去重保留最新；上限 50；打开前校验存在性；单条删除与全部清除。

### 6.2 启动、文件关联与单实例

- `tauri.conf.json` 声明 `bundle.fileAssociations`，必须填写 `mimeType: "text/markdown"`
- Windows/Linux：`std::env::args()`；macOS：`RunEvent::Opened { urls }`
- `tauri-plugin-single-instance` 转发路径；主窗口不存在降级新窗口
- 应用内 `绑定关联 .md` 调用 `platform::file_assoc::register()`；失败返回错误并引导系统设置
- `tauri dev` 不触发关联与 macOS `Opened`；必须 build 安装包或 `open -a` 联调

### 6.3 路径与编码安全

- `io/path.rs`：入口路径统一规范化；Windows 长路径 `\\?\`；UNC/特殊字符处理；避免裸接 `std::fs` 闪退
- `io/encoding.rs`：`chardetng` 探测 → `encoding_rs` 解码；记录原编码与换行符；写回保持原编码与原换行，避免 diff 爆炸

### 6.4 Markdown 解析、LineIndex、锚点与 TOC

```rust
pub trait MarkdownParser {
    fn parse(&self, src: &str) -> ParsedDoc;
}

pub struct ParsedDoc {
    pub html: String,
    pub anchors: Vec<BlockAnchor>,
    pub toc: Vec<TocItem>,
}

pub struct BlockAnchor {
    pub start_line: usize,
    pub end_line: usize,
    pub html_id: String,
}
```

- 解析前构建 `LineIndex`，`line_of(byte)` 二分 O(log n)
- 块级覆盖：Paragraph / Heading / CodeBlock / Table / BlockQuote / List / FootnoteDefinition / HtmlBlock
- 仅顶层块 Start/End 注入容器；内层元素可挂 `data-source-line`，避免 DOM 过深
- 预览前 `ammonia` 净化；前端 `DOMPurify` 兜底

### 6.5 双向定点跳转与滚动同步

- 按源码行号锚定，不按比例联动
- 编辑→预览：取视口顶部行号，锚点间单调插值到预览 Y 坐标
- 预览→编辑：点击元素向上找最近 `data-source-line`，`scrollToLine` 并高亮
- 防抖动：`isProgrammatic` 标志；`scrollend` 复位（不用固定 `setTimeout`）；方向锁与时间戳阈值；面板开关/窗口重排/初次渲染/高度变化不触发；`requestAnimationFrame` 节流
- `.pdf` / `.txt` 不启用双向定位

### 6.6 编辑器与预览

- CM6 gutter 增量更新行号栏
- 高亮：行内/块公式、Mermaid 围栏、锚点 `[[#heading]]`、加粗、15+ 语言代码块
- MathJax / Mermaid / Emoji 动态 `import()`
- YAML frontmatter 渲染为顶部键值表并带入导出
- 预览左侧行号边距：编辑模式显示块起始行，点击反跳；导出剥离

### 6.7 导出子系统

**自包含 HTML（主包）**：复用预览 DOM，移除 `data-source-*`、`id="blk-*"`、行号边距；内联 CSS；图片经 `AssetStore` 转 data URI；MathJax 保留；Mermaid SVG 内联并处理 ID/style scope 冲突。

**PDF（分层）**：Windows 默认 WebView2 打印（强制 `color-scheme: light`、关页眉页脚、导出前全量刷新）；安装 `typst_export` 后提供“高质量 PDF（Typst）”；Linux 推荐 Typst + `cjk_fonts`；无插件时 Linux 标实验性并提示。

**Typst 多格式（插件）**：`pdf` / `svg` / `png` 稳定；`html` 实验性仅高级选项；多页 SVG/PNG 按 Typst 规则打包 ZIP；导出结果提供打开目录/解压查看；调用 sidecar，限超时与内存，完成后释放。

**Word（分层）**：主包浏览器端轻量 `.docx`（标题/段落/列表/表格/图片/代码块/链接）；安装 `omml_word` 后公式转原生 OMML，Mermaid 栅格化为 2x PNG；不自研 OMML。

### 6.8 转换中心与文件转 MD

- `convert/` 负责队列、进度、失败隔离、输出目录配置
- 实际转换由 `convert_md` 插件执行；未安装引导安装
- 批量串行/限并发；支持重试、打开输出目录、取消
- 可扩展笔记格式导入适配器（Tomboy/Zim/KeepNote）作为低迁移成本入口

### 6.9 性能与降级

- 超 500KB 自动从实时刷新降级为停笔/手动并提示
- 增量渲染：只重绘改动块；未变公式/图表/表格不重复渲染
- 导出前强制全量刷新
- 行号栏增量；长文档定位二分+插值
- 导出/转换任务串行，避免多引擎常驻
- 主包首屏不加载 MathJax/Mermaid/PDF.js

---

## 7. IPC 命令、事件与数据模型

| 命令 | 说明 |
|---|---|
| `read_text_file` / `write_text_file` | 编码探测、保真写回 |
| `parse_markdown` | 返回 HTML、anchors、toc |
| `list_dir` | 单层懒加载文件树 |
| `get_recent_files` / `remove_recent` / `clear_recent` | 最近文档 |
| `get_config` / `update_config` | 配置热更新 |
| `register_file_assoc` | 绑定 `.md` |
| `export_html` / `export_pdf_webview` / `export_docx_light` | 主包导出 |
| `list_plugins` | 合并清单与本地状态 |
| `install_plugin` / `uninstall_plugin` / `update_plugin` | 插件管理 |
| `import_plugin_package` / `check_plugin_updates` | 离线导入与更新 |
| `export_typst` | 调用 `typst_export`，参数含格式（pdf/svg/png/html） |
| `convert_to_md` | 批量转换，返回 job_id |
| `check_update` / `open_external` | 更新与外部链接 |

事件：`open-path`、`config-changed`、`export-progress`、`convert-progress`、`plugin-progress`、`plugin-installed`、`plugin-failed`、`plugin-uninstalled`、`file-changed-externally`。

---

## 8. 跨平台适配矩阵

| 能力 | Windows | macOS | Linux |
|---|---|---|---|
| 文件关联 | 注册表 + 应用内修复 | Info.plist + LaunchServices | `.desktop` + `mimeType` + `update-desktop-database` |
| 打开事件 | argv + 单实例 | `RunEvent::Opened`（需安装/注册后生效） | argv + 单实例，失败降级新窗口 |
| PDF | 默认 WebView2 打印 | WKWebView 打印；推荐 Typst | 推荐 `typst_export` + `cjk_fonts` |
| 中文字体 | 系统字体 | 系统字体 | `cjk_fonts` 子集 |
| 打印浅色 | `@media print` + `color-scheme: light` | 同上，`!important` 覆盖 | 同上 |
| 打包 | NSIS/MSI，5–12MB | `.dmg`，8–20MB | deb/rpm 优先，依赖 WebKitGTK |

---

## 9. 安全与隐私

- 纯本地；除更新、官网、插件下载外不联网
- 预览 HTML：`ammonia` + `DOMPurify` 双重净化；禁 script/事件属性/`javascript:`
- 远程图片限制体积与超时
- Tauri 2 `capabilities` 最小权限
- 插件仅 HTTPS + SHA256 + 签名；独立目录、可卸载；不兼容禁止运行
- 插件执行隔离：sidecar/WASM，限超时、内存、并发
- 纯 `.md` 文件为真相；若未来加密，采用可选存储层包装，不复制“临时目录解密副本”的隐患

---

## 10. 测试策略与验收标准

### 10.1 自动化
- CommonMark/GFM 解析、LineIndex 边界、锚点/TOC 一致性
- 双向定位：不均匀高度长文档不漂移
- 编码往返：UTF-8/GBK/CRLF/LF 一致
- 最近文档：去重、上限、缺失文件
- 导出快照：自包含 HTML、基础 Word、WebView PDF 文本可选
- 插件：清单解析、SHA256/签名校验、原子安装、卸载清理、不兼容拒绝
- Typst 插件：PDF/SVG/PNG 输出、多页 ZIP、实验性 HTML 标记

### 10.2 人工/集成
- Windows 主包 ≤12MB；双击 `.md` 可打开；应用内绑定关联修复可用
- 阅读/编辑/源码模式切换不丢位置；目录跳转与 ScrollSpy 正常
- 多标签脏检查、同路径复用正确
- 预览行号边距点击反跳，导出自动剥离
- 设置项全热生效并持久化
- 插件管理可安装/更新/卸载/离线导入；场景内首次触发有提示；断网已安装插件可用
- Linux 安装 `typst_export` + `cjk_fonts` 后中文 PDF 正常；未安装提示明确
- 文件转 MD 批量进度可见、失败隔离、可重试

---

## 11. 分阶段开发路线图

### 阶段 1 · 轻量主包 MVP（2–3 周）
Tauri 壳、视图状态机、首页/最近文档、文件关联双通道与单实例；md/txt/文件夹打开；编码与路径安全；CM6 + pulldown-cmark + LineIndex + 双向定位 + 目录 + 多标签；三种工作模式、状态栏、缩放；基础设置项；WebView PDF + 自包含 HTML + 基础 Word。  
验收：Windows NSIS 主包 ≤12MB；长文档不漂移；GBK 不乱码；特殊路径不闪退。

### 阶段 2 · 体验完善（2–4 周）
完整工具栏、预览行号边距、ScrollSpy；MathJax/Mermaid/Emoji 懒加载；frontmatter；外部文件修改监视；设置完整化（三态主题、示例卡片、快捷键、关于）；插件管理框架（清单、下载、校验、原子安装、卸载、离线导入）。  
验收：设置全热生效；首屏不被重型插件拖慢；插件安装/卸载安全可回退。

### 阶段 3 · 可选增强插件（按需）
`typst_export`（PDF/SVG/PNG 稳定，HTML 实验性）+ `cjk_fonts`；`omml_word` 封装 `tex2word-math`；`convert_md` 封装 `kakemono`/`pdf-oxide`/`ferrodoc` 选型 + 批量队列 + 笔记格式适配器。  
验收：插件可下载/校验/卸载；转换失败隔离；Linux 中文 PDF 正常；Typst SVG/PNG 与 ZIP 行为符合约定。

### 阶段 4 · 跨平台与发布打磨
macOS `.app`/`.dmg`、`Opened` 联调、签名公证；Linux deb/rpm、关联验证、字体策略；`shell_integration` 可选、i18n 完善、检查更新。  
验收：三平台双击打开与导出可用；包体和内存指标达标。

---

## 12. 踩坑清单

| # | 坑 | 应对 |
|---|---|---|
| 1 | 双向滚动无限抖动 | 程序滚动标志 + `scrollend` + 方向锁 + 仅真实用户滚动联动 |
| 2 | 中文乱码/写回 diff 爆炸 | 编码探测 + 原编码原换行写回 |
| 3 | 特殊路径闪退 | 路径统一规范化、长路径/UNC |
| 4 | 设置需重启 | `RwLock<Config>` + 事件热更新 |
| 5 | 超大文档卡顿 | 500KB 阈值降级 + 防抖/手动 |
| 6 | 文件关联 dev 不生效 | 必须 build 安装包测；macOS 需 `open -a` |
| 7 | Linux 单实例失败 | 降级新窗口 |
| 8 | PDF 黑底/带页眉页脚 | 打印强制浅色、关页眉页脚、全量刷新 |
| 9 | Linux 中文方块 | `typst_export` + `cjk_fonts` |
| 10 | Word 公式变图片/主包膨胀 | 基础浏览器端生成；OMML 放插件，不自研 |
| 11 | 预览 XSS | ammonia + DOMPurify |
| 12 | 首屏被重型库拖慢 | 动态 import |
| 13 | 文件夹递归卡死 | swdir 单层懒加载 |
| 14 | PDF 套双向定位无意义 | PDF 只读，禁用锚点 |
| 15 | Mermaid 内联 ID 冲突 | 导出重写 ID/提升样式 |
| 16 | 插件碎片化 | Typst 统一 `typst_export`，按 format 分层开放 |
| 17 | Typst HTML 误当生产 | 标记 experimental，仅高级选项并警告；主包自包含 HTML 不替代 |
| 18 | 插件被篡改/静默下载 | 显式插件页 + 签名/SHA256 + 原子安装 |
| 19 | 品牌/闭源源码 | 自起名图标，不抄 mdput；参考开源注意 License |

---

## 13. 关键代码骨架

### 13.1 LineIndex

```rust
pub struct LineIndex { starts: Vec<usize> }

impl LineIndex {
    pub fn new(src: &str) -> Self {
        let mut starts = vec![0];
        for (i, b) in src.bytes().enumerate() {
            if b == b'\n' { starts.push(i + 1); }
        }
        Self { starts }
    }

    pub fn line_of(&self, byte: usize) -> usize {
        match self.starts.binary_search(&byte) {
            Ok(i) => i + 1,
            Err(i) => i.max(1),
        }
    }
}
```

### 13.2 编码读取

```rust
pub fn read_text(bytes: &[u8]) -> (String, &'static encoding_rs::Encoding) {
    let mut det = chardetng::EncodingDetector::new();
    det.feed(bytes, true);
    let enc = det.guess(None, true);
    let (s, _, _) = enc.decode(bytes);
    (s.into_owned(), enc)
}
```

### 13.3 滚动同步

```ts
let programmatic = false;

function syncEditorToPreview(topLine: number) {
  if (programmatic) return;
  const idx = findAnchor(topLine);
  const a = anchors[idx];
  const b = anchors[idx + 1];
  const ratio = b && b.line > a.line ? (topLine - a.line) / (b.line - a.line) : 0;
  const y = a.el.offsetTop + (b ? (b.el.offsetTop - a.el.offsetTop) * ratio : 0);
  programmatic = true;
  preview.scrollTo({ top: y });
  preview.addEventListener('scrollend', () => { programmatic = false; }, { once: true });
}
```

### 13.4 插件状态与 Typst 格式

```rust
#[derive(Serialize, Deserialize, Clone)]
pub enum PluginStatus {
    NotInstalled,
    Downloading { progress: u8 },
    Verifying,
    Installed { version: String, path: String },
    UpdateAvailable { latest: String },
    Failed { message: String },
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct InstalledPlugins {
    pub items: std::collections::HashMap<String, PluginStatus>,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum TypstExportFormat {
    Pdf,
    Svg,
    Png,
    HtmlExperimental,
}
```

### 13.5 启动路由与单实例

```rust
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(path) = extract_target_path(&args) {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.eval(format!(
                        "window.dispatchEvent(new CustomEvent('open-path',{{detail:{}}}))",
                        serde_json::to_string(&path).unwrap()
                    ));
                }
            }
        }))
        .setup(|app| {
            let args: Vec<String> = std::env::args().collect();
            // 路由 md/txt/目录/pdf 到前端
            Ok(())
        })
        .run(|_app, event| {
            if let tauri::RunEvent::Opened { urls } = event {
                for url in urls {
                    if let Ok(path) = url.to_file_path() {
                        // 转发给前端
                    }
                }
            }
        });
}
```

---

## 14. 总结性建议

1. **主包守边界**：只内置编辑、预览、双向定位、基础导出与工作台；保持 Windows 主包 5–12 MB。
2. **Typst 收拢为一个 `typst_export` 插件**：PDF/SVG/PNG 稳定，HTML 实验性且不替代主包自包含 HTML。
3. **重型转换与 OMML 独立插件**：`convert_md`、`omml_word`、`cjk_fonts`、`shell_integration` 按需安装；显式插件页 + 场景首次提示；不静默下载。
4. **纯 `.md` 为真相**：不采用 CherryTree 式容器锁定；借鉴其导入广度，用 `convert_md` 适配器承接迁移。
5. **工程化稳健性优先**：`LineIndex`、热更新配置、路径规范化、原编码写回、`scrollend` 防抖、插件签名校验，均为硬性验收项。

**文档结束**。可直接作为仓库 `DESIGN.md` 使用，开发按第 11 节阶段推进，以第 10 节为验收标准。