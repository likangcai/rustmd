# 更新日志

本项目采用 [语义化版本](https://semver.org/lang/zh-CN/)。主版本号与上游技术迭代保持一致，当前为 `0.9.0`。

## [0.9.0] - 2026-12-23

### 新增
- **HTML 文件网页预览**：.html/.htm 文件打开默认显示渲染后的网页效果（沙箱 iframe，脚本在隔离 origin 中执行），状态栏「网页预览/源码模式」可切换
- 设置页内容自适应居中（关于我们等区块原为固定 720px 左对齐，右侧留白）
- 修复首页在窄窗口下横向溢出被裁切：#app / viewHost / .home-shell 补 min-width:0 防止 flex 子项被 nowrap 表格撑破，最近文档表格改为 table-layout:fixed 固定列宽（长路径省略号）
- **真实插件本体**：新增 `plugins/` 目录，实现三个符合 v2 契约的 sidecar 插件并可发布安装——
  - `convert_md`：Word(.docx) / EPUB / HTML → Markdown（标题、粗斜体、列表、表格、超链接）；
  - `typst_export`：Markdown → Typst 源文件，检测到 Typst CLI 时编译 PDF/SVG/PNG（多页 PNG 打包 ZIP，frontmatter 自动剥离）；
  - `shell_integration`：Windows 资源管理器右键菜单「用 rustmd 打开」（add/remove/status）；
  - `node plugins/pack.mjs` 打包 zip + 输出 sha256/体积，官方清单哈希校验启用（typst_export / convert_md / shell_integration），cjk_fonts 与 omml_word 待后续版本发布
- Tauri 2 桌面壳、单实例路径转发、文件关联（含 `text/markdown` MIME）与应用内绑定修复
- 首页工作台：最近文档（去重/上限 50/缺失灰显）、快捷入口、转换中心、设置
- 编辑器：CodeMirror 6、阅读/编辑/源码三模式、多标签、目录与 ScrollSpy、文件树单层懒加载
- 按源码行号锚定的编辑 ↔ 预览双向定点跳转（防抖动、方向锁、`scrollend` 复位）
- 编码探测与保真写回、Windows 长路径/UNC 路径规范化、外部修改监视
- `ammonia` + DOMPurify 双重 XSS 净化；YAML frontmatter 渲染与导出
- 自包含 HTML、基础 Word（OOXML）、WebView2 打印 PDF（强制浅色）导出
- KaTeX / Mermaid / Emoji / PDF.js 懒加载与 `.txt` / `.pdf` / 文件夹打开
- 设置热更新：中英双语、三态主题、界面字体五档、刷新策略与大文档降级
- 插件管理框架：清单、HTTPS 下载、SHA256/签名校验、原子安装/卸载、离线导入
- 统一 `typst_export` 插件引擎（PDF/SVG/PNG 稳定，HTML 实验性，多页 ZIP，联动 `cjk_fonts`）
- `convert_md` 文件转 MD 批量队列（失败隔离、重试、取消）
- 完整快捷键、富文本插入工具栏、预览行号边距与缩放

### 文档
- 补齐开源文档：`README.md`、`DESIGN.md`、`LICENSE`、`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`、`CHANGELOG.md`、`docs/PLUGIN_PROTOCOL.md`、`docs/VERSIONING.md`
- 新增 GitHub Actions 三平台 tag 触发打包流程（`.github/workflows/release.yml`）与 X.Y.Z 版本号规则

### 修复（代码审查）
- 修复 `convert::retry` 重试任务时将输出误写到应用数据目录的问题（改为复用原始输出目录）
- 修复 Windows UNC 路径添加 `\\?\` 长路径前缀的格式错误（应为 `\\?\UNC\`）
- 修复外部文件修改监视中 `\\?\` 前缀导致的事件路径比较失败
- 将 DOCX 导出循环内重复编译的正则改为静态缓存，消除大文档导出性能隐患
- 修正 `SECURITY.md` 中关于插件签名校验的表述（当前仅启用 SHA256，签名校验预留）
- 清理 clippy 告警，`cargo clippy --all-targets` 零告警

### 修复（UI 体验反馈）
- 非 Markdown 文件（xlsx/php/txt 等）状态栏不再显示阅读/编辑/源码模式按钮组（此类文件强制单一视图，「阅读高亮 + 导航编辑」的假不一致误导用户），text 文件显示静态「源码模式」；修复 text 文件在阅读模式下编辑区空白的隐患
- 移除窗口 Moved 事件监听：拖动窗口时「收缩+居中」与用户拖动互相打架，高频 resize 可能导致 WebView2 渲染错乱（页面 chrome 元素消失）；屏幕适配仅在启动时执行
- 修复保存设置失败 `unknown variant xxlarge`：界面字体大小的超大/特大档位前后端序列化统一为小写（alias 兼容历史 camelCase 值）
- 插件下载 404 时给出明确提示「插件包尚未发布：请使用插件管理页导入离线包」，替代笼统的网络错误
- 修复插入菜单二/三级子菜单内嵌重叠：子菜单改为显式定位（默认贴主菜单右缘飞出，视口右侧空间不足时向左翻出），并补充悬停离开的延迟收起
- 代码块菜单图标升级为彩色语言徽标（JS/TS/PY/CSS/HTML/JSON/YAML/XML/GO/C++/C#/php，借鉴 mdput 的 monogram 图标），LeafItem 支持可选 iconBg/iconColor
- 修复窗口超出屏幕导致底部状态栏（行数/模式按钮/目录/主题/缩放）与右侧内容被截断：
  屏幕适配改为「当前显示器 → 主显示器」回退策略并加大任务栏余量，启动时自动适配；最小尺寸下调为 720×520
- H ▾ 标题菜单图标改为 H1–H6，修复 ##### 与文字挤在一起
- 修复缩放滑块拖动后状态栏不再刷新的问题（增加全局 pointerup 兜底）
- 借鉴 mdput 完善首页：左侧文案与按钮居中显示；最近文档列表超出可视高度时支持上下滚动
- 检查更新接入默认更新源（GitHub Releases，`RUSTMD_UPDATE_URL` 可覆盖）：解析 `tag_name` 并给出 Release 页面链接
- 文件关联大幅扩展：新增设置页「配置关联…」对话框（4 组 44 种扩展名复选 + 自定义后缀 + 清空 + 应用），注册/注销只清理自身 ProgID，不破坏其他软件关联
- 非 Markdown 文本/代码文件（json/py/rs/js/yaml…）以源码模式打开并按扩展名语法高亮，不再误按 Markdown 渲染导致变形
- 语法样例文档更新为《Markdown 语法样例大全》（随应用内置，覆盖基础/扩展/公式/图表/HTML 混合场景）
- 借鉴 mdput 新增完整「插入」菜单体系（编辑/源码模式工具栏）：
  - 插入 ▾：链接/图片（10 项）、音视频（3 项）、HTML 布局（容器/多列/居中/卡片网格/进度条/环形图 SVG）、数学公式（16 项模板）、Mermaid 图表（16 种）、Emoji 图（13 分类 300+ 字符面板）、特殊字符（3 类拾取面板 + 7 项直插）、目录 TOC（自动目录 [TOC] / 静态目录 / 锚点链接）、标注 Badge（徽章 + 四级提示）
  - H ▾ 标题（H1–H6）、A ▾ 文本样式（12 项，含高亮/下划线/上下标/居中/文字颜色）、列表 ▾（6 项）、代码块 ▾（18 种语言）、表格 ▾（4 种）
  - 预览支持 `[TOC]` 占位自动替换为静态目录列表；解析器白名单放行 style/align/video/audio/svg（见 SECURITY.md）
- 借鉴 mdput：状态栏「目录」按钮改为文字按钮并展开/收缩左侧目录面板，面板增加平滑展开/收缩动画（宽度 + 透明度过渡）
- 修复小屏设备（如 768px 高屏幕）上窗口默认高度 820px 导致状态栏被任务栏遮挡：启动时自动收缩窗口适配屏幕可用区域
- 修复打开 PDF 报「PDF 渲染失败: getOrInsertComputed is not a function」：pdfjs-dist 新式构建依赖较新 V8 内核的 `Map.prototype.getOrInsertComputed`，改用 legacy 构建（内置 core-js polyfill）并将 worker 改为 `?url` 显式资源引用，兼容旧版 WebView2 运行时
- Windows 11 下通过 DWM API 强制启用圆角窗口（Windows 10 不支持系统圆角，保持默认）
- 文件树新增「返回上一级」按钮，支持逐级向上导航
- 多标签页横向滚动交互：鼠标滚轮在标签栏横滚、溢出时两端显示 ‹ › 箭头按钮、激活标签自动滚入可见区、隐藏原生滚动条
- 修复设置页分段选中态在深色主题下几乎不可见的问题：选中样式改用强调色（浅/深主题均清晰可辨）
- 修复主题切换按钮（☾/☀）图标不随配置刷新的问题；切换逻辑改为按「当前生效主题」取反，跟随系统模式下每次点击都有可见变化
- 预览缩放由 font-size 缩放改为 CSS `zoom` 整体缩放，修复拖动滑块时 Mermaid/KaTeX 等固定宽度元素的渲染错位，滚动更顺滑
- 修复状态栏缩放百分比始终显示 100% 不变化的问题（改为动态绑定）
- 缩放滑块拖动期间不再逐次触发 IPC 与全局事件（松手后才持久化），拖动过程不再被状态栏重建打断
- 模式切换（阅读/编辑/源码）后强制刷新预览与编辑器测量，修复内容未自适应而向右扩展的问题
- 预览区增加 `overflow-wrap`/`max-width` 约束，长 URL、代码块、图表不再撑宽布局
- 设置页各开关/选项状态随配置热更新即时刷新（此前切换后按钮状态不变化）
- 新增设置页选中状态渲染回归测试

### 修复（打包）
- 默认启用 `custom-protocol` feature：直接 `cargo build --release` 即可产出可双击运行的独立可执行文件（内嵌前端资源），修复此前运行时报「localhost 拒绝连接 (ERR_CONNECTION_REFUSED)」的问题
- 已知权衡：`tauri dev` 不再使用 Vite HMR，改为加载 `dist/`（`beforeDevCommand` 已改为先执行 `npm run build`）；前端纯样式迭代可临时运行 `npm run dev` 在浏览器中查看

### 说明
- `typst_export` / `convert_md` / `shell_integration` 三款插件本体已实现（`node plugins/pack.mjs` 打包），将 `plugins/dist/*.zip` 上传至 GitHub Releases 的 `plugins` 标签后即可在线安装（官方清单已写入 SHA256 校验）；`cjk_fonts` / `omml_word` 待后续发布，当前亦可通过插件管理页导入离线包。

[0.9.0]: https://github.com/likangcai/rustmd/releases/tag/v0.9.0
