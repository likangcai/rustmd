# 更新日志

本项目采用 [语义化版本](https://semver.org/lang/zh-CN/)。主版本号与上游技术迭代保持一致，当前为 `0.13.3`。

## [0.13.3] - 2026-12-26

### 修复
- **标签栏 mdput 式弹性均分**：doc-tab 由「收缩到 40px 下限后溢出滚动」改为弹性均分（flex:1 1 auto + min-width:0），标签随数量依次收缩、标题省略号截断，标签栏在任意标签数量下恰好填满，不产生横向溢出
- **路径前缀清理**：剥离 `\\?\` 长路径前缀与 file:// URI，消除最近列表路径中的 `//?/` 多余符号（Rust 源头条件化前缀 + 前端入口剥离 + 展示层兼容旧条目三层收口）
- **safe_join 加固**：先解析 `..` 再做包含校验，`base/../escape.md` 判为越界

### 优化
- **PDF 导出选项文案**：改为「另存PDF」（英文 Save as PDF），与无头直出行为一致
- **滚动守卫可见诊断**：拦截布局偏移时弹出提示（节流 2 秒），复现无需 F12

## [0.13.2] - 2026-12-25

### 修复
- **MD 转 PDF 不再绑定打印对话框**：新增无头 Edge/Chrome `--print-to-pdf` 直接产出 PDF 文件（Windows 必装 Edge 天然可用）；「打印」保留为独立显式功能
- **无头导出不再冻结 UI**：导出命令异步化（spawn_blocking）、无头浏览器使用独立 user-data-dir、30 秒超时强杀兜底
- **整窗右移根治**：body 物理锁定为视口大小（App 外壳）+ 各级容器 overflow-x: clip + 滚动守卫全容器侦测归零与控制台取证
- **添加社区源失败提示可操作化**：404 时提示推送 tag 触发发布或改用离线导入

### 优化
- **插件类命令全面异步化**：export_typst / invoke_plugin / preview_file_with_plugin 的外部进程生成移至后台线程，主线程不再被阻塞

## [0.13.1] - 2026-12-25

### 修复
- **添加社区源确认按钮改为「保存」语义**：输入框确认按钮由「下一步」改为「保存」，与操作结果（确认即持久化添加）一致
- **多社区源能力核查确认**：add_plugin_source 为追加语义（自动去重），合并目录与源条 UI 均支持任意数量的社区源

## [0.13.0] - 2026-12-25

### 新增
- **内置图片预览**：双击 png/jpg/jpeg/gif/webp/bmp/ico/avif 直接居中预览（data URI 装载、限高不溢出），借鉴 mdput 的设计——高频常用格式内置主程序，低频/专业格式走插件扩展；图片扩展名同时从预览插件路由中排除，避免重复绑定
- **预览插件契约落地**：清单新增 `preview: ["ext"...]` 字段；宿主启动/安装/卸载时自动重建「扩展名 → 预览插件」路由表（借鉴 VSCode 扩展与 Obsidian 社区插件）；内置处理器永远优先，未装插件时提示「安装 X 插件可预览该格式 / 以文本方式打开」二选一
- **新增 epub_preview 社区插件**（聚合仓库）：纯 Rust 跨平台实现，EPUB → 自包含 HTML（按 spine 拼接、CSS 内联、图片转 data URI、剥离脚本），pack.mjs 透传 preview 字段至 index.json
- **新增 image_preview 社区插件**（聚合仓库）：图片（png/jpg/gif/webp/bmp/ico/avif）→ 自包含 HTML 只读预览，data URI 内联、中性棋盘背景，冒烟测试验证脚本剥离与输出目录自建
- **严格校验兜底**：preview 扩展名规范化（非法项丢弃并告警）、render_preview 输出 50MB 护栏、临时目录用完即清、产出 HTML 一律沙箱 iframe 展示

### 修复
- **新建文档落在阅读模式**：新建文档默认进入编辑模式（split），不再受阅读类默认配置影响
- **左上角入口文案固定「编辑」**：随当前工作模式动态显示「预览/编辑」（阅读模式显示预览，编辑/源码显示编辑）
- **路径显示混合分隔符**：openPath 入口统一归一化路径分隔符，修复最近列表/标签去重/提示展示出现两种混合格式的问题

## [0.12.2] - 2026-12-25

### 修复
- **源码/阅读单栏模式残留分栏 flex-basis 只显示一半窗口**：applyMode 在非 split 模式清除编辑面板的固定 flex-basis（恢复 CSS flex:1 占满整窗），split 模式恢复持久化分栏比例

## [0.12.1] - 2026-12-25

### 修复
- **换行模式未随标签切换**：lineWrap 改为 Compartment 动态配置并新增 setLineWrap，编辑器跨标签复用时换行模式随文件类型切换（Markdown 换行 / 代码横向滚动）
- **目录按钮高亮过期**：renderStatus 移至 sidebarVisible 更新之后，状态栏「目录」按钮高亮跟随最新侧栏状态

## [0.12.0] - 2026-12-24

### 新增
- **Mermaid 桑基图模板**：插入菜单新增 sankey 桑基图（能源流向示例），并全面审计 17 种图表模板的 CJK 兼容性
- **Mermaid 中文自动加引号**：`xychart-beta` 的词法器不接受未加引号的中文（报 Lexical error），渲染前自动为 title/x-axis/y-axis 行中含中文的裸 token 补双引号（已加引号与数字/箭头表达式不受影响），新增 3 项单测
- **数学公式菜单扩充**：新增方括号矩阵、行列式、二项式系数、导数、偏导数、范数、绝对值、梯度、正负号 9 项模板（16 → 25 项）

### 修复
- **多行 $$ 公式块被裸 = 行腰斩**：块内裸 = / - 行触发 CommonMark setext 标题解析，把公式段落腰斩成「标题 + 残留文本」（示例文档《矩阵表示》实际写法）；解析前对多行公式块做占位保护（行数/字节数不变，源码行映射不受影响），渲染后还原为公式 span，新增 2 项单测
- **内联 SVG 图形被净化器剥离**：`rect`/`line`/`path`/`g`/`ellipse`/`polyline`/`polygon`/`tspan` 等元素与 `fill`/`stroke` 等属性加入白名单，示例文档「引用式图形」的颜色渲染恢复
- **分栏宽度**：拖拽比例基准经查证无偏差（相对编辑区容器），新增**双击分隔条复位 50/50**（拖拽比例持久化后的快速还原入口）
- **Mermaid xychart 中文渲染失败**：示例文档《矩阵表示》与插入模板中 `x-axis [周一, 周二]` 等裸中文写法触发词法错误，渲染前经 `quoteCjkInXychart` 预处理自动补引号
- **Mermaid 桑基图中文节点名渲染失败**：sankey 的 CSV 词法器不支持中文节点名（裸写/加引号均失败），渲染时自动生成 ASCII 别名（N1/N2…）并在渲染完成后把 SVG 标签替换回原文
- **多标签页过多超出窗口边框**：标签改为等比收缩（flex 收缩 + 文字省略，最小 40px），极多时再走横向滚动
- **PDF 预览超出窗口大小**：渲染缩放改为按容器可用宽度自适应（fit-width），窗口 resize 后防抖重渲染；用户缩放作为乘数保留
- **顶部模式选择与底部状态栏高亮不一致**：模式变更后状态栏强制刷新，Ctrl+E 快捷键统一走 `setMode` 接口
- **彩色语言徽标样式重做**（mdput 风格）：固定 36×20px、白字居中、颜色饱满不透明（修复 opacity .8 发灰与宽度随内容变化）
- **彩色语言徽标真根因**：buildMainMenu 顶层叶子条目用裸 entry.icon 渲染，iconSpan 只在二级子菜单分支生效，导致代码块下拉永远灰色纯文本图标；顶层叶子条目改走 iconSpan，新增 DOM 级回归测试
- **多标签溢出后整窗右移**：TOC 定位等 scrollIntoView 会连带滚动隐藏溢出的 body；增加根滚动复位守卫（捕获阶段归零根节点横向偏移）
- **公式占位保护误伤代码围栏**：protect_math_blocks 扫描时跳过 ``` / ~~~ 围栏代码块，围栏内出现的 $$ 行不再被误当作公式占位，新增单测
- **关闭全部标签后侧边栏残留旧文档目录**：无激活标签时清空 TOC 面板并收起侧边栏
- **添加社区源弹窗间距优化**：输入框与按钮不再堆叠（16px 间距、按钮最小宽度）；清理 commands.rs 未使用导入，消除构建警告

## [0.11.0] - 2026-12-24

### 新增
- **宿主侧配套调整落地**（社区插件生态）：社区插件更新检测扩展至合并目录；`plugin_offline_urls` 支持社区插件（按 downloadUrl 推导）；同 id 冲突策略（官方优先，社区同 id 跳过并告警）；社区源清单 TTL 缓存（5 分钟）
- **添加社区源交互重做**：新增 `preview_plugin_source` 命令与确认页；`window.prompt` 改为应用内输入对话框（支持回车确认/Esc 取消）
- **编辑器可拖拽分栏**：编辑/预览区之间新增可拖拽分隔条，宽度比例持久化到配置（0.2–0.8），任意窗口宽度自适应；split 模式外自动隐藏
- **公式样式补齐**：display 公式块级居中、横向溢出滚动、字号增强，对齐 mdput 的阅读体验
- **打包命令文档补齐**：PLUGIN_PROTOCOL 第 5 节与社区插件仓库 README 增加命令速查（打包/跳过构建/单插件调试/单测/CI 触发）

### 修复
- **代码块菜单彩色语言图标未生效**：工具栏构建代码块下拉时硬编码 `icon: '</>'` 丢弃了各语言的彩色 monogram 徽标定义，改为保留 icon/iconBg/iconColor
- **Emoji/特殊字符拾取面板落在左上角**：拾取面板的点击处理器先 `closePanel()`（主菜单被移出 DOM）再取行位置，rect 全为 0；改为先捕获行位置再关闭主菜单
- **文件树并发渲染重复条目**：打开文件夹时两次 `load()` 交错触发异步渲染，目录行被重复追加；引入渲染代数守卫，过期渲染在每次 await 后放弃

## [0.10.0] - 2026-12-24

### 新增
- **HTML 文件网页预览**：.html/.htm 文件打开默认显示渲染后的网页效果（沙箱 iframe，脚本在隔离 origin 中执行），状态栏「网页预览/源码模式」可切换
- **真实插件本体**：新增 `plugins/` 目录，实现三个符合 v2 契约的 sidecar 插件并可发布安装——
  - `convert_md`：Word(.docx) / EPUB / HTML → Markdown（标题、粗斜体、列表、表格、超链接）；
  - `typst_export`：Markdown → Typst 源文件，检测到 Typst CLI 时编译 PDF/SVG/PNG（多页 PNG 打包 ZIP，frontmatter 自动剥离）；
  - `shell_integration`：Windows 资源管理器右键菜单「用 rustmd 打开」（add/remove/status）；
  - `node plugins/pack.mjs` 打包 zip + 输出 sha256/体积，官方清单哈希校验启用（typst_export / convert_md / shell_integration），cjk_fonts 与 omml_word 待后续版本发布
- 借鉴 mdput 新增完整「插入」菜单体系（编辑/源码模式工具栏）：
  - 插入 ▾：链接/图片（10 项）、音视频（3 项）、HTML 布局（容器/多列/居中/卡片网格/进度条/环形图 SVG）、数学公式（16 项模板）、Mermaid 图表（16 种）、Emoji 图（13 分类 300+ 字符面板）、特殊字符（3 类拾取面板 + 7 项直插）、目录 TOC（自动目录 [TOC] / 静态目录 / 锚点链接）、标注 Badge（徽章 + 四级提示）
  - H ▾ 标题（H1–H6）、A ▾ 文本样式（12 项，含高亮/下划线/上下标/居中/文字颜色）、列表 ▾（6 项）、代码块 ▾（18 种语言，彩色语言徽标）、表格下拉（4 种）
- 文件关联大幅扩展：设置页「配置关联…」对话框（4 组 44 种扩展名复选 + 自定义后缀 + 清空 + 应用），注册/注销只清理自身 ProgID，不破坏其他软件关联
- 非 Markdown 文本/代码文件（json/py/rs/js/yaml…）以源码模式打开并按扩展名语法高亮，不再误按 Markdown 渲染
- 语法样例文档更新为《Markdown 语法样例大全》（随应用内置）
- 状态栏「目录」按钮改为文字按钮并展开/收缩左侧目录面板（平滑展开/收缩动画）；文件树新增「返回上一级」；多标签栏横向滚动交互
- 检查更新接入默认更新源（GitHub Releases，`RUSTMD_UPDATE_URL` 可覆盖）
- 设置页内容自适应居中（关于我们等区块原为固定 720px 左对齐，右侧留白）

### 修复（插入菜单）
- **二级子菜单生命周期缺陷**：子菜单因悬停离开被移除后仍残留在 `openPanels` 中，再次悬停时 `includes` 误判为"仍在展示"而不重新挂载，导致二级选项不是每次都能展示；现在移除面板时同步清理记录，并在每次悬停前过滤已脱离 DOM 的失效面板
- 二级子菜单挂到 body 层并按视口坐标定位（主菜单为 overflow-y 滚动容器，挂内部会被裁剪而无法飞出）：右缘飞出/左翻/底部防溢出，`openPanels` 多面板跟踪统一生命周期

### 修复（UI 体验反馈）
- 首页窄窗口下横向溢出被裁切：#app / viewHost / .home-shell 补 min-width:0，最近文档表格 table-layout:fixed 固定列宽（长路径省略号）
- 非 Markdown 文件（xlsx/pdf/txt 等）状态栏不再显示阅读/编辑/源码模式按钮组；text 文件显示静态「源码模式」，修复阅读模式下编辑区空白的隐患
- 移除窗口 Moved 事件监听：拖动窗口时「收缩+居中」与用户拖动冲突，高频 resize 可能导致 WebView2 渲染错乱；屏幕适配仅在启动时执行
- 修复保存设置失败 `unknown variant xxlarge`：界面字体档位前后端序列化统一为小写（alias 兼容历史 camelCase 值）
- 插件下载 404 时给出明确提示「插件包尚未发布：请使用插件管理页导入离线包」
- 修复窗口超出屏幕导致底部状态栏与右侧内容被截断：屏幕适配「当前显示器 → 主显示器」回退并加大任务栏余量，最小尺寸下调为 720×520
- 修复小屏设备上默认窗口高度 820px 导致状态栏被任务栏遮挡：启动时自动收缩适配
- H ▾ 标题菜单图标改为 H1–H6，修复 ##### 与文字挤在一起
- 修复缩放滑块拖动后状态栏不再刷新（增加全局 pointerup 兜底）；缩放由 font-size 改为 CSS `zoom`，修复 Mermaid/KaTeX 固定宽度元素错位；拖动期间不再逐次触发 IPC 与全局事件
- 修复状态栏缩放百分比始终显示 100%（改为动态绑定）
- 修复打开 PDF 报「PDF 渲染失败: getOrInsertComputed is not a function」：pdfjs-dist 改用 legacy 构建（内置 core-js polyfill），worker 改为 `?url` 显式资源引用
- Windows 11 下通过 DWM API 强制启用圆角窗口；修复深色主题下设置页选中状态不可见、主题切换按钮图标不随配置刷新
- 模式切换后强制刷新预览与编辑器测量；预览区 `overflow-wrap`/`max-width` 约束防长 URL/代码块撑宽布局
- 设置页各开关/选项状态随配置热更新即时刷新；新增设置页选中状态渲染回归测试
- 修复打开 PDF 报 getOrInsertComputed 错误（legacy 构建）等多标签页横向滚动细节

### 修复（打包）
- 默认启用 `custom-protocol` feature：`cargo build --release` 产出可双击运行的独立可执行文件（内嵌前端资源），修复运行时报「localhost 拒绝连接」的问题；已知权衡：`tauri dev` 不再使用 Vite HMR，改为加载 `dist/`
- 重新打包插件并同步官方清单哈希：zip 时间戳元数据导致重打包后哈希必然变化，`builtin_catalog` 需同步更新；`pack.mjs` 生成的 manifest.json 补全必填字段 `sizeBytes`/`installedSizeBytes`（缺失导致离线导入报错）并加字段完整性自检；插件版本升 0.1.1

### 修复（插件）
- 在线安装插件必报 404：`builtin_catalog` 与 pack 生成的 `manifest.json` 下载地址使用了 `子目录/文件名` 形式的 URL，而 GitHub Release 资产为扁平命名不允许子目录；统一修正为 `插件名-v版本-包名.zip` 连字符扁平文件名（与 `plugins/dist/` 产物逐一对应），`pack.mjs` 的 `downloadUrl` 生成同步修正；README 与 PLUGIN_PROTOCOL 第 5 节补充资产命名关键警告与仓库未公开说明
- **多源回退下载**：在线安装按候选源依次尝试——自定义镜像（`plugin_mirror`，可选）→ GitHub 官方源 → Gitee 镜像（`gitee.com/yingzi_shadow/rustmd`）自动降级；某源 404/网络错误自动尝试下一源，全部失败才提示离线导入，并附带各源失败原因
- **插件系统增强**：
  - 多版本聚合：同 id 多版本取最新版展示，历史版本（版本/日期/变更说明）在卡片「历史版本」只读展示
  - 社区插件源：手动添加社区源 `index.json`（HTTPS 强制、添加时验证），来源筛选（全部/官方/社区/已安装）与「社区」徽标；社区插件 SHA256 必填否则拒绝在线安装
  - 结构化错误提示：API 版本不匹配 / 平台不支持 / 完整性校验失败 / 运行期错误，分类给出可操作建议
  - 离线优先：离线导入为纯本地校验（manifest 结构/apiVersion/平台/包内 SHA256/路径穿越防护），不访问任何在线仓库，断网可用；官方插件卡片新增「离线包 ↗」下载入口
  - 平台化资产：打包产物命名 `<crate>-v<version>-<os>-<arch>.zip`，宿主按当前平台构造候选 URL、历史扁平命名兜底；不兼容当前平台的插件禁用安装并说明原因
  - **新增官方插件本体**：`cjk_fonts`（Noto CJK 字体子集 sidecar，打包时下载字体随包分发，与 typst_export 联动）与 `omml_word`（LaTeX→OMML 基础子集转换器：分数/上下标/根号/希腊字母/常用符号，含单测）；pack.mjs 升级为暂存目录打包模式，支持 fonts/ 子目录资产随包分发
  - 设计文档补齐：`docs/archive/DESIGN.md` 新增第 15 节插件系统增强设计，`docs/PLUGIN_PROTOCOL.md` 新增第 7 节社区源 index.json 契约
- **社区插件生态拆分规划**：新增 `docs/COMMUNITY_PLUGINS_PLAN.md`（规划稿）——官方自带插件留主仓库，社区插件拆分至聚合仓库的收录模式（A/B/C 演进路径）、共享打包设施、分阶段迁移路线，以及宿主侧配套调整明细（社区插件更新检测/离线包入口/同 id 冲突策略三项缺口 + 源缓存/确认页/签名校验三项优化）；并追加第 8 节「预览类插件扩展设计」：`render_preview` 契约 + 扩展名路由表 + 沙箱挂载，格式支持经可选插件无限扩展

## [0.9.0] - 2026-12-23

### 新增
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

### 说明
- 插件官方下载源与安装包发布渠道待配置；当前可通过插件管理页导入离线包，或从源码构建。

[0.11.0]: https://github.com/likangcai/rustmd/releases/tag/v0.11.0
[0.10.0]: https://github.com/likangcai/rustmd/releases/tag/v0.10.0
[0.9.0]: https://github.com/likangcai/rustmd/releases/tag/v0.9.0
