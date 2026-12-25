# 插件开发契约（v1 / v2）

> 维护者：影子（Yingzi） · 适用于 `PLUGIN_API_VERSION = 1`、`CONTRACT_VERSION = 2`

rustmd 的重型能力以独立插件（sidecar）形式按需安装，不载入主进程动态库。本文档描述宿主与插件之间的约定，供插件作者与第三方扩展参考。

- **v2（推荐）**：`plugin.json` 声明入口与能力 + JSON lines over stdin/stdout 报告进度与结果。新增插件无需修改宿主命令代码，可通过通用 `invoke_plugin` IPC 调用。
- **v1（兼容）**：无 `plugin.json` 时回退到 `--input/--output-dir/...` CLI 约定，stdout 输出路径。

## 1.1 v2 统一契约（plugin.json + JSON lines）

插件包根目录放置 `plugin.json`：

```json
{
  "protocolVersion": 2,
  "entry": "bin/typst_export.exe",
  "capabilities": ["export_typst", "export:pdf", "export:svg", "export:png"],
  "timeoutSecs": 180,
  "description": "Typst 排版导出"
}
```

- `protocolVersion`：当前宿主支持 `1–2`；`0` 或大于 `2` 将被拒绝。
- `entry`：相对插件目录的可执行入口（禁止绝对路径、`..`、`\` 与 `.` 段）。
- `capabilities`：可执行能力列表，`*` 表示全部；宿主据此校验 `action` 是否允许，未声明的能力拒绝执行。
- `timeoutSecs`：可选，默认 180 秒，上限 900 秒；超时强制结束子进程。
- `preview`：可选（仅清单 index.json 条目），声明可只读预览的扩展名列表（小写、不含点，如 `["epub"]`）。宿主在启动与插件安装/卸载时据此自动重建「扩展名 → 预览插件」路由表；内置处理器永远优先。规范化校验：非法项（含点/符号/超长）丢弃并告警，不拒绝整个插件。

**宿主 → 插件（stdin 单行 JSON）**：

```json
{
  "action": "export_typst",
  "input": "C:/doc/a.md",
  "outputDir": "C:/doc/out",
  "format": "pdf",
  "fontDir": "C:/.../cjk_fonts/0.1.0",
  "options": { "experimental": false }
}
```

`action` 取值：`export_typst`（`typst_export`）、`convert_to_md`（`convert_md`）、`render_preview`（预览类插件），或自定义插件自行声明的能力名；通用 `invoke_plugin` 命令可将 `action` 直接传给任意已安装插件。

**预览插件（`render_preview`）与自动绑定**：

- 清单条目声明 `preview: ["epub"]` 后，宿主在启动与插件安装/卸载时自动重建「扩展名 → 预览插件」路由表（内置处理器永远优先）。
- 用户打开对应扩展名的文件时，宿主以 `render_preview` 动作调用插件，产出**自包含 `preview.html`**（样式内联、图片转 data URI、剥离脚本），由沙箱 iframe 展示。
- 严格校验兜底：产出 HTML 超过 50MB 拒绝渲染；临时目录用完即清；未安装插件时提示「安装 X 插件可预览该格式 / 以文本方式打开」二选一；插件失败回退文本打开。

**插件 → 宿主（stdout 逐行 JSON，每行一个消息）**：

```json
{"kind":"progress","progress":45,"message":"渲染第 2 页"}
{"kind":"result","output":"C:/doc/out/a.pdf","files":["C:/doc/out/a-1.svg"],"message":"完成"}
{"kind":"error","message":"字体缺失"}
```

- `progress`：0–100，宿主发出 `plugin-progress` 与对应 `export-progress` / `convert-progress` 事件。
- `result`：`output` 为主输出路径，`files` 为附加输出；宿主优先取第一个实际存在的路径。
- `error`：视为执行失败，消息写入插件 stderr/错误信息。
- 非 JSON 行作为纯文本 stdout 保留（兼容输出路径的旧写法）。

**通用调用**：前端可通过 `invoke_plugin` IPC 直接调用任意已安装插件，传入 `plugin_id`、`action`、`input`、`output_dir`、`format`、`options`，无需为该插件新增宿主命令。

## 1. 插件包格式

插件包为 `.zip`，根目录（或子目录）必须包含 `manifest.json`，其余为可执行入口与资源文件。

```text
typst_export.zip
├── manifest.json
├── typst_export.exe        # 或 run.bat / run.sh / typst_export
└── ...                     # 依赖资源
```

- 清单字段见 `src-tauri/src/plugins/manifest.rs` 的 `PluginManifest`。
- 包名与安装位置由 `id` + `version` 决定：`<用户数据目录>/plugins/<id>/<version>/`，元数据写入 `<用户数据目录>/plugins.json`。
- 包内禁止绝对路径与 `..` 路径穿越；安装流程为「下载 `.tmp` → 校验 → 解压临时目录 → 原子重命名 → 更新 `plugins.json`」。

### manifest.json 示例

```json
{
  "id": "typst_export",
  "name": "Typst 排版导出",
  "description": "一次安装输出 PDF / SVG / PNG；HTML 为实验性。",
  "category": "export",
  "version": "0.1.0",
  "apiVersion": 1,
  "platforms": ["windows", "macos", "linux"],
  "downloadUrl": "https://.../typst_export.zip",
  "sizeBytes": 18874368,
  "installedSizeBytes": 44040192,
  "sha256": "",
  "signature": null,
  "license": "Apache-2.0",
  "sourceUrl": "https://github.com/typst/typst",
  "formats": [
    { "format": "pdf", "experimental": false },
    { "format": "svg", "experimental": false },
    { "format": "png", "experimental": false },
    { "format": "html", "experimental": true }
  ],
  "requires": ["cjk_fonts(optional)"]
}
```

`formats` 与 `requires`、`publishedAt` 为可选字段（`#[serde(default)]`）。`apiVersion` 必须与宿主 `PLUGIN_API_VERSION` 一致，否则禁止运行并提示更新。

## 2. 安全校验

- 仅允许 HTTPS 下载；下载过程发出 `plugin-progress` 事件。
- **多源回退下载**：在线安装按候选源依次尝试——① 自定义镜像（设置 `plugin_mirror`，可选）→ ② GitHub 官方源 → ③ Gitee 镜像（`gitee.com/yingzi_shadow/rustmd`，tag 与资产文件名与 GitHub 一致）。任一源返回 2xx 即采用；某源 404/网络错误自动尝试下一源，全部失败才提示使用离线包导入。
- 校验优先级：
  1. 若调用方提供 `expected_sha256`，必须匹配包体 SHA256；
  2. 若内置清单为该 `id` 声明了非空 `sha256`，必须以内置清单为准匹配；
  3. 离线导入同样走上述校验与 `apiVersion` 兼容性检查。
- 插件以独立进程运行（`run_sidecar`），工作目录为插件安装目录，默认超时 **180 秒**，超时后强制结束子进程。
- 说明：`manifest.json` 的 `signature` 字段目前为预留（待签名公钥体系落地后启用），当前完整性保障以 SHA256 + 官方清单声明的哈希为准；`plugin.json` 的 `entry`/`protocolVersion` 与 `apiVersion` 会强制校验。

## 3. 可执行入口约定

宿主按以下顺序查找入口文件（取第一个存在者）：

| 插件 | 候选入口 |
|---|---|
| `typst_export` | `typst_export.exe` / `typst-export.exe` / `typst_export` / `typst-export` / `run.bat` / `run.sh` |
| `convert_md` | `convert_md.exe` / `convert-md.exe` / `convert_md` / `convert-md` / `run.bat` / `run.sh` |

入口需可执行并接受下节定义的命令行参数，标准输出用于回传结果路径（可选）。

## 4. sidecar 调用参数

### 4.1 `typst_export` — `export_typst`

```bash
<entry> --input <markdown绝对路径> --output-dir <输出目录> --format <pdf|svg|png|html> [--font-dir <cjk_fonts目录>]
```

- `--format`：稳定格式 `pdf` / `svg` / `png`；`html` 为实验性，宿主会在调用前要求用户显式确认，且不会将实验性 HTML 设为默认。
- `--font-dir`：当 `cjk_fonts` 插件已安装时由宿主自动传入，用于解决 Linux 中文 PDF 方块。
- **输出约定**（宿主按优先级查找）：
  - `svg` / `png`：优先 `<输入文件名>.zip`（多页按 Typst 规则打包），其次 `<文件名>.<format>`、`<文件名>-1.<format>`；
  - `pdf` / `html`：`<文件名>.<format>`；
  - 兜底：若以上都不存在，则尝试将 stdout 去空白后视为输出文件路径（需实际存在）。
- 宿主返回 `TypstExportResult { output, format, experimental, isArchive, warning }`，前端据此提示「打开输出目录」或「解压查看」。

### 4.2 `convert_md` — `convert_to_md`

```bash
<entry> --input <源文件绝对路径> --output-dir <输出目录>
```

- 输出约定：优先 `<输入文件名（去扩展名）>.md`，否则将 stdout 去空白后视为输出路径（需实际存在）。
- 批量任务由 `convert/` 串行调度，单文件失败隔离，支持取消、重试与 `convert-progress` 事件。

### 4.3 通用建议

- 插件应把错误详情写到 **stderr**（宿主在失败时会优先返回 stderr），把结果路径写到 **stdout**（可选）。
- 插件不应常驻；单次调用完成后立即退出，由宿主释放资源。
- 插件读取输入、写出结果均应使用宿主传入的绝对路径；输出目录可能尚不存在，宿主会预先创建。

## 5. 事件与状态

宿主通过以下事件向前端同步插件状态：

- `plugin-progress`：`{ id, progress }`（下载进度 0–99）
- `plugin-installed`：`{ id, version }`
- `plugin-failed`：`{ id, message }`
- `plugin-uninstalled`：`{ id }`

插件状态持久化在 `plugins.json`，取值包括 `notInstalled / downloading / verifying / installed / updateAvailable / failed / incompatible`。

## 6. IPC 命令速查

| 命令 | 说明 |
|---|---|
| `list_plugins` | 合并内置清单、社区源与本地状态，返回 `PluginCard[]`（含 history 历史版本与 sourceKind 来源） |
| `list_plugin_sources` / `add_plugin_source` / `remove_plugin_source` | 社区源管理（HTTPS index.json 地址，添加时抓取验证） |
| `plugin_offline_urls` | 指定插件的离线包候选下载地址（GitHub → Gitee），用于手动下载后离线导入 |
| `install_plugin` / `update_plugin` | HTTPS 多源下载 + 校验 + 原子安装 |
| `uninstall_plugin` | 清理插件目录与状态，保留用户输出文档 |
| `import_plugin_package` | 导入本地 `.zip` 离线包（**纯本地校验，不访问任何在线仓库，断网可用**） |
| `check_plugin_updates` | 比对已安装版本与清单版本 |
| `export_typst` | 调用 `typst_export`，参数含 `format` 与 `allowExperimental` |
| `convert_to_md` | 批量转换队列，返回 `ConvertJob[]` |
| `open_output_dir` | 在系统文件管理器中打开输出文件或目录 |

## 7. 社区插件源（index.json 契约）

社区插件通过**源级清单 index.json** 收录，插件作者无需修改宿主代码即可发布。用户在插件管理页手动添加 HTTPS 地址后，宿主抓取解析并与官方源合并展示（卡片带「社区」徽标与来源标识）。

### 7.1 index.json 结构

```json
{
  "sourceId": "community-example",
  "name": "示例社区插件源",
  "homepage": "https://example.com/rustmd-plugins",
  "plugins": [
    {
      "id": "demo_plugin",
      "name": "示例插件",
      "description": "……",
      "category": "社区",
      "version": "0.1.0",
      "apiVersion": 1,
      "platforms": ["windows"],
      "downloadUrl": "https://example.com/downloads/demo_plugin-0.1.0.zip",
      "sizeBytes": 1024,
      "installedSizeBytes": 2048,
      "sha256": "<必填，64 位十六进制>",
      "license": "MIT"
    }
  ]
}
```

### 7.2 信任与校验规则

- 源地址仅允许 **HTTPS**；添加时宿主会先抓取验证可达与格式合法再持久化（`community_sources` 配置）。
- 社区插件的 `sha256` **必填**：在线安装时缺失 SHA256 直接拒绝；离线导入与安装全程执行哈希校验。
- `apiVersion` 与 `platforms` 校验与官方插件一致：不兼容时给出结构化原因（API 版本不匹配 / 平台不支持 / 完整性校验失败 / 运行期错误）。
- 插件源数量上限 200，防止恶意超载。
- **离线导入完全不依赖在线仓库**：不发起任何网络请求，仅校验包体自身（manifest 结构、apiVersion、平台、包内 SHA256、路径穿越防护），保证离线断网环境可正常安装使用；坏包会在安装前被拒绝，不影响宿主运行。
- 同一 `id` 多版本聚合：清单中同 id 多条目自动取最新版为展示主体，其余版本在「历史版本」中只读展示。

---

> 当前契约由宿主实现直接定义；后续计划收敛为统一的 `plugin.json` 入口与 JSON 进度协议，以减少新增插件时对宿主代码的改动。欢迎在 Issue 中提出改进建议。

## 5. 插件构建与发布（官方插件）

内置插件本体位于仓库 `plugins/` 目录，均为符合 v2 契约的独立可执行程序：

| 插件 | 能力 | 说明 |
|---|---|---|
| `convert-md` | `convert_to_md` | Word(.docx) / EPUB / HTML → Markdown（标题、粗斜体、列表、表格、超链接） |
| `typst-export` | `export_typst` | Markdown → Typst 源文件；检测到 Typst CLI 时编译 PDF / SVG / PNG（多页 PNG 打包 ZIP） |
| `shell-integration` | `shell_integration` | Windows 资源管理器右键菜单「用 rustmd 打开」（options.subAction = add/remove/status） |

### 打包与发布步骤

```bash
node plugins/pack.mjs          # 清理旧 zip → cargo build → 打包 → 输出新 sha256/体积
node plugins/pack.mjs --skip-build   # 跳过 cargo build，仅重打包（调清单后快速验证）
# 产物在 plugins/dist/*.zip
```

**命令速查**：

| 场景 | 命令 |
|---|---|
| 打包官方插件（当前平台） | `node plugins/pack.mjs` |
| 仅重打包（改清单后验证） | `node plugins/pack.mjs --skip-build` |
| 单插件构建调试 | `cd plugins/<crate> && cargo build --release` |
| 插件单测 | `cd plugins/<crate> && cargo test` |
| 主程序单测 | `cd src-tauri && cargo test --lib` |
| 三平台 CI 打包 | 推送 tag `plugins` 或在 Actions 手动触发（`.github/workflows/plugins.yml`） |

社区插件的打包命令见聚合仓库 `rustmd-community-plugins` 的 README（同款 pack 脚本，输出多平台 `index.json`）。

1. **同步官方清单（关键）**：zip 重新生成后因时间戳元数据，SHA256 必然变化——必须按 pack 脚本输出更新 `src-tauri/src/plugins/manifest.rs` 的 `builtin_catalog`（`sha256` 与 `size_bytes`），否则在线安装会被官方哈希校验拒绝；
2. `cargo test --lib` 验证后提交；
3. 将 `plugins/dist/` 下全部 zip 上传覆盖 GitHub Releases（tag 必须为 `plugins`）：网页删除旧资产重传，或 `gh release upload plugins "plugins/dist/*.zip" --clobber`；
   **资产命名必须扁平且带平台后缀**：GitHub Release 资产不支持子目录，打包产物为 `<crate>-v<version>-<os>-<arch>.zip`（如 `typst-export-v0.1.1-windows-x86_64-typst_export.zip`），宿主按当前平台构造候选 URL（平台化资产 → 历史扁平命名兜底），任何 `子目录/文件名` 形式的 URL 在线安装必报 404；
4. 重新构建主程序后，插件管理页即可在线安装（官方清单哈希校验自动启用）。

### 跨平台打包矩阵（本地仅 Windows 时）

本地只能构建当前系统的插件包；macOS/Linux 离线包由 GitHub Actions 产出（`.github/workflows/plugins.yml`，三平台矩阵构建）：

1. **手动触发**：GitHub 仓库 Actions 页选择 "Plugins" 工作流 → `Run workflow`，各平台 zip 在 workflow artifacts 中下载（用于验证或离线导入）；
2. **正式发布**：推送 tag `plugins`（`git tag plugins && git push origin plugins`），CI 自动构建三平台资产并发布/覆盖到 Releases 的 `plugins` 标签；
3. 资产命名 `<crate>-v<version>-<os>-<arch>.zip`（如 `typst-export-v0.1.1-macos-aarch64-typst_export.zip`），与 `download_url_candidates` 平台化候选一一对应；
4. 平台支持声明：`typst_export` / `convert_md` 三平台，`shell_integration` 仅 Windows（非 Windows 打包自动跳过）；
5. **哈希同步注意**：每次 CI 重新打包哈希必然变化，需按 pack 脚本输出更新 `builtin_catalog` 后重新构建主程序。

**重新打包前清理**：`plugins/dist/` 由 pack 脚本自动重建；如需彻底清理 Rust 构建缓存，在各插件目录执行 `cargo clean`（代价为下次全量重编）。主程序安装包（NSIS/MSI）位于 `src-tauri/target/release/bundle/`，删除该目录即可清除安装包历史。
