# 社区插件生态拆分规划（宿主侧配套调整合并版）

> **状态**：规划稿（未实施） · **维护者**：影子（Yingzi） · **创建**：2026-12-24
> **边界先定死**：官方自带三插件（`typst_export` / `convert_md` / `shell_integration`）**永远留在主仓库**；拆分只针对社区/第三方插件的收录与构建体系。
> **契约真相源**：`docs/PLUGIN_PROTOCOL.md`（尤其第 7 节社区源 index.json 契约）。

---

## 一、总体架构与收录模式

```
rustmd（主仓库，现状不变）
├── 宿主 + 官方插件 + builtin_catalog
└── 插件契约（PLUGIN_PROTOCOL.md）——唯一真相源

rustmd-community-plugins（新建，社区插件聚合仓库）        ← 拆分的主体
├── plugins/<id>/          # 每个社区插件一个 crate 目录
├── index.json             # 社区源清单（sourceId / official:false / plugins[]）
├── pack.mjs               # 从主仓库 pack.mjs 提炼（平台感知版）
├── .github/workflows/     # 多平台打包（复用 plugins.yml 模式）
└── CONTRIBUTING.md        # 社区插件收录标准与审核流程
```

**收录模式三选一**：

| 模式 | 做法 | 优点 | 缺点 | 适用 |
|---|---|---|---|---|
| A. 统一聚合仓库 | 社区插件 PR 进 `rustmd-community-plugins` | 审核集中、CI 统一、入门最简单 | 官方承担审核 | **起步推荐** |
| B. 每插件独立仓库 | 作者自维护，发布自己的 index.json | 作者自治、零审核成本 | 质量参差、发现性差 | 成熟期 |
| C. 混合 | 聚合仓库的 index 引用外部 index | 平滑演进 | 管理复杂度最高 | 生态后期 |

**决策**：A 起步 → 生态成熟后演进到 C。与已定信任边界（用户手动添加 index.json 源）完全兼容——聚合仓库的 index.json 就是被用户添加的那个源。

## 二、拆分内容清单

| 项 | 动作 | 说明 |
|---|---|---|
| 插件源码 | 新建 crate 到聚合仓库 | 遵循 v2 契约：`plugin.json` + JSON lines 进度协议 |
| `pack.mjs` | **提炼共享**：打包逻辑抽成 reusable workflow（或共享脚本），聚合仓库直接复用 | 平台感知（os-arch 资产名、bin 扩展名、zip CLI）v0.10 已做好，天然可复用 |
| CI 打包 | 聚合仓库一套三平台矩阵（照抄 `plugins.yml`） | 三平台产物 + 自动发 Release |
| `index.json` | 聚合仓库维护，发布时由 CI 生成（扫描各插件目录 + 注入 sha256/体积） | 避免 hash 手工同步遗漏 |
| 宿主侧 | **架构零改动**：`invoke_plugin` 通用协议 + 社区源机制已就绪 | 见第五节：仍有 3 项功能缺口需先补 |

## 三、版本与发布流

- 插件独立 semver：`<id>-vX.Y.Z-<os>-<arch>.zip`，每插件独立 CHANGELOG
- 聚合仓库 tag 命名 `plugin-<id>-vX.Y.Z` 触发对应插件打包，避免全量重编
- 兼容矩阵：插件 `apiVersion` ≠ 宿主时，宿主按已有 `PluginIssue::ApiVersionMismatch` 结构化提示（已实现）
- 宿主更新宿主、插件更新插件，节奏彻底解耦

## 四、分阶段迁移路线（含宿主侧配套时点）

| 阶段 | 内容 | 宿主侧配套 |
|---|---|---|
| Phase 0 · 准备（半天） | 主仓库：pack.mjs 打包逻辑抽成 `.github/workflows/plugins-build.yml` reusable workflow，官方插件与聚合仓库共用 | 无 |
| Phase 1 · 骨架（1 天） | 创建聚合仓库：目录骨架 + index.json 生成脚本 + CI（从 plugins.yml 复制）+ 收录标准文档 | **补缺口 #1 社区插件更新检测**、**#3 同 id 冲突策略**（均为拆分前置条件，见第五节） |
| Phase 2 · 首插件验证（1 天） | 第一个社区插件走全流程：PR 审核 → CI 三平台打包 → Release 资产 → 用户添加源后卡片可见可安装 | **补缺口 #2 社区插件离线包入口**；优化 #4 源清单缓存、#5 添加源确认页 |
| Phase 3 · 收录运营 | CONTRIBUTING 收录标准、审核清单（能力最小化、权限声明、license）、生态运营 | 优化 #6 签名校验落地（可独立排期） |

Phase 0–2 合计约 2–3 个工作日，多为脚手架与 CI 工作；宿主代码改动集中在第五节的缺口项，合计约 1–1.5 天。

## 五、宿主侧配套调整明细

### 5.1 必须补的缺口（拆分前置条件）——✅ 已全部实现（v0.10）

| # | 缺口 | 现状 | 需要的调整 |
|---|---|---|---|
| 1 | **社区插件更新检测缺失** | ~~`check_plugin_updates` 只比对 `builtin_catalog`~~ → **已扩展为合并目录比对** | 扩展为「官方清单 + 已添加社区源」统一比对，社区插件的 `UpdateAvailable` 才能正常工作 |
| 2 | **社区插件离线包入口缺失** | ~~`plugin_offline_urls` 只查内置清单~~ → **已支持合并目录查找** | 从插件 `downloadUrl` 推导候选地址（聚合仓库 Release），社区插件卡片同样提供「离线包 ↗」 |
| 3 | **同 id 冲突策略未定义** | ~~聚合按 id 不区分来源~~ → **已实现官方优先** | 恶意源可用与官方相同的 `id` 覆盖展示/劫持安装。策略：**官方源优先，社区源同 id 条目跳过并告警**（实现最小、语义最安全） |

### 5.2 建议做的体验优化

| # | 优化点 | 理由 |
|---|---|---|
| 4 | **社区源清单缓存 + 后台刷新**（✅ 已实现：TTL 5 分钟缓存，来源列表变化即失效） | `list_plugins` 每次实时抓取全部社区源（30s 超时），源多/网络差时插件管理页会卡。本地缓存 + TTL + 失效后台刷新 |
| 5 | **添加源确认页**（✅ 已实现：`preview_plugin_source` 抓取元信息 → 确认对话框展示名称/来源 ID/插件数量/主页） | 当前直接 `window.prompt` 输地址。改为确认对话框：展示源名称、主页、插件数量、官方/社区声明，用户看清再添加 |
| 6 | **签名校验提前落地**（待实现） | 拆分后第三方分发面变大，原「预留」的签名体系（官方源公钥内嵌）建议提前实现，至少覆盖官方源 |

### 5.3 明确不需要动的

- **宿主命令与协议**：`invoke_plugin` 通用调用、v2 JSON lines 契约、`PluginSourceIndex` 抓取解析——已覆盖拆分后所有交互
- **安装/卸载/校验链路**：原子安装、哈希校验、路径穿越防护、`PluginIssue` 分类提示——原样复用
- **官方插件路径**：`builtin_catalog` 三插件留在主仓库，发布流程不变
- **主包体积**：社区插件全部 sidecar 隔离运行，不影响主包

## 六、风险与对策

| 风险 | 对策 |
|---|---|
| 社区插件含恶意行为 | 审核清单 + SHA256 必填 + 宿主能力校验（capabilities 已有）+ 卡片「社区」徽标明示非官方 |
| 双仓库契约漂移 | PLUGIN_PROTOCOL.md 唯一真相源 + apiVersion 强校验 + 聚合仓库 CI 契约测试（拉取主仓库协议文档 diff 检查） |
| index.json 被篡改 | HTTPS 强制 + 添加时确认页展示来源信息；签名校验落地后走签名 |
| 同 id 劫持 | 官方源优先策略（见 5.1 #3） |
| 审核负担增长 | 审核清单标准化；量大后转 C 模式分流 |

## 七、待确认项

- 聚合仓库名（已定：`rustmd-community-plugins`，Gitee/GitHub 双远程同名镜像）
- 收录模式是否同意 A 起步
- 签名校验（5.2 #6）的优先级与实现时机

## 八、预览类插件扩展设计（格式 → 自包含 HTML）

> 与社区插件生态同一条主线：主程序保持轻量，格式支持通过可选插件无限扩展。分三个层级——
> **转换类**（格式 → Markdown，如 docx/epub）**已支持零改动**；**预览类**（格式 → 自包含 HTML，如 epub/xlsx/pptx 只读预览）需要以下增强（**状态：待实现**，依赖 8.1/8.2 契约扩展先行落地）；**深度编辑类**（二进制格式可编辑）不做，违背轻量主包定位。
>
> **已落地的社区插件**（聚合仓库 `rustmd-community-plugins`，CI 三平台打包）：
>
> | 插件 | 类别 | 功能 | 状态 |
> |---|---|---|---|
> | `csv_to_md` | 转换类 | CSV → Markdown 表格（引号字段/竖线转义） | v0.1.0 已发布 |
> | `epub_preview` | 预览类 | EPUB → 自包含 HTML 只读预览 | v0.1.0 已发布 |
> | `image_preview` | 预览类 | 图片预览（内置后保留作为契约示例/旧版本兼容） | 已内置主程序 0.13.0 |
> | `hello_community` | 示例 | 全流程参考实现 | v0.1.0 已发布 |
> | 预览类（xlsx/pptx） | 预览类 | 依赖 8.1/8.2 契约扩展 | **待实现** |
>
> **分层原则**（参考 mdput）：高频常用格式（图片）内置主程序直接支持；低频/专业格式（epub/xlsx）走插件扩展，保持主包轻量。

### 8.1 契约扩展

- 插件清单（manifest.json / index.json 条目）新增可选字段 `preview: ["epub", "xlsx"]`：声明可预览的扩展名，宿主据此构建「扩展名 → 预览插件」路由表
- 新增标准动作 `render_preview`（能力 `preview:<ext>`）：`--input <文件> --output-dir <目录>` → 插件产出自包含 `preview.html`；宿主经通用 `invoke_plugin` 调用，无需每格式新增 IPC
- 产出的 HTML 视为不可信内容，一律走现有沙箱 iframe（隔离 origin）展示

### 8.2 宿主侧必须做的调整

| # | 调整 | 说明 |
|---|---|---|
| 1 | 扩展名 → 预览插件路由表 | `EditorView` 目前按扩展名硬编码判断 fileType；安装预览插件后构建映射表，未知扩展名先查表，未命中回退现有行为（文本打开/提示） |
| 2 | `render_preview` 动作接入 | 复用 `invoke_plugin` 与 sidecar 超时/能力校验；产出 HTML 复用 `html-frame` 沙箱挂载 |
| 3 | 降级提示 | 未安装对应插件时提示「安装 X 插件可预览该格式 / 以文本方式打开」二选一 |

### 8.3 建议的体验与安全优化

- 文件大小护栏：预览产出 HTML 设上限（如 >50MB 拒绝渲染），临时文件用完即清
- 渲染状态与取消：大文件渲染显示进度/取消入口（`timeoutSecs` 契约已有）
- 文件关联对话框联动：被预览插件覆盖的扩展名标注「通过插件预览」，避免误认为原生支持

### 8.4 在线安装/更新地址与预览插件的关系

- 地址无需手动维护：`download_url_candidates` 基于 `asset_platform_aware` 自动派生平台化候选（GitHub/Gitee 同名镜像），官方与社区预览插件同规则
- 发布后需同步的仍是 **sha256 与体积**（聚合仓库由 CI 生成 index.json 自动注入；官方插件按 pack 输出更新 `builtin_catalog`）
- 社区预览插件对用户可见的前提：聚合仓库的 `index.json` 已在插件管理页添加（源地址由 CI 发布到 `index` 标签）

### 8.5 落地路径

1. 主程序：路由表 + `render_preview` 契约 + 沙箱挂载（约 1 天）
2. 示例预览插件（如 epub → HTML）验证闭环
3. `preview` 字段写入 PLUGIN_PROTOCOL 契约文档，社区作者按需扩展格式

### 8.6 实施设计（借鉴 VSCode 扩展 / Obsidian 社区插件）

#### 文件格式自动绑定语义（回答「是否启动插件时自动绑定」）

- **绑定时机**：不绑定在插件进程启动时，而是**宿主每次启动与插件安装/卸载/升级后**重建「扩展名 → 预览插件」路由表。理由：路由表必须反映最新的安装状态与兼容性结论，进程级缓存会随卸载/升级失效。
- **路由表来源**：合并目录（官方 builtin_catalog + 已添加社区源 index.json）中 `preview` 字段非空的条目，且同时满足：`apiVersion` 兼容、`platforms` 含当前平台、**已安装**（`runtime::installed_version` 命中）。
- **优先级**：内置处理器（md/pdf/folder/文本-html）**永远优先**于插件路由；剩余未知扩展名先查路由表；未命中走现有文本打开/提示逻辑。
- **用户可预期**：安装 epub-preview 后无需任何配置，直接双击 .epub 即进入预览；卸载插件后路由自动失效，回到降级提示。

#### 严格校验兜底（多层防御）

| 层 | 校验 | 兜底行为 |
|---|---|---|
| 安装时 | sha256 强校验（已有）、`apiVersion == PLUGIN_API_VERSION`（已有 compatibility_issue）、平台匹配（已有） | 不兼容卡片禁用安装按钮并展示结构化原因 |
| 清单解析 | `preview` 扩展名规范化：小写、仅 `[a-z0-9]{1,8}`、去重、非法项**丢弃并告警**（不拒绝整个插件） | 非法项忽略，其余能力可用 |
| 运行时 | `invoke_plugin` 超时（已有 timeoutSecs）+ 能力白名单（已有） | 超时/失败显示错误卡片 |
| 输出护栏 | 预览 HTML > 50MB 拒绝渲染；临时输出目录用完即清 | 提示文件过大，可回退文本打开 |
| 展示层 | 预览 HTML 一律走现有沙箱 iframe（隔离 origin，脚本不可达主程序） | — |
| 降级 | 未安装对应插件：提示「安装 X 插件可预览该格式 / 以文本方式打开」二选一；插件运行失败：错误卡片 + 文本回退 | 永远保证文件可打开 |

#### 新增插件选型：epub-preview（社区仓库）

- 选 epub 的理由：纯 Rust 生态（`epub` + `zip` crate）跨平台无外部依赖；.epub 本质是 zip+XHTML，提取 spine 顺序拼接为自包含 `preview.html`（内联样式，去脚本）即可安全渲染。
- 契约：`preview: ["epub"]`，标准动作 `render_preview`（`--input <epub> --output-dir <dir>` → 产出 `preview.html`），`capabilities: ["preview:epub"]`。

### 8.7 离线包目录（offline_package）

- **目录结构**：`offline_package/<windows|mac|linux>/` 存放各平台最新版插件 zip；**只保留最新版本**，历史版本通过 GitHub Releases 的 tag `plugins` 获取。
- **双渠道**：Releases 仍是宿主在线安装渠道（index.json 的 downloadUrl 指向 Releases）；仓库目录快照供 Gitee 镜像直接下载（国内用户无需访问 GitHub Releases），人工离线导入亦走此目录。
- **回写机制**：CI（offline-package 任务）在 tag 推送后下载三平台 artifacts → `pack.mjs --sync-offline` 按平台分发 → 提交回仓库；本地 `node pack.mjs` 打包后同样自动同步当前平台目录。
- **主程序不增设该目录**：官方插件包已有 Releases + builtin_catalog 渠道，主包保持轻量。
- **体积治理**：目录只保留最新版，git 历史虽会累积但单版本仅数 MB；如需瘦身可低频执行历史清理（rebase/filter），不作为常规流程。
- **已知限制**：清单条目为单 downloadUrl，多平台 zip 各自发布到 Releases 后存在"最后一个 CI 平台覆盖 index.json"的竞态；后续增强为 `downloadUrls` 分平台映射 + 分平台 sha256（宿主按当前平台选择候选），并支持 Gitee raw 源地址作为国内备用渠道。添加社区源失败时（404 等）不落盘，属校验前置的正确行为。
