# 贡献指南

感谢你愿意为 rustmd 做贡献。本项目由 影子（Yingzi）维护，采用 [MIT License](LICENSE)。参与贡献即表示你同意遵守 [行为准则](CODE_OF_CONDUCT.md)。

## 开始之前

- 先阅读 [DESIGN.md](DESIGN.md) 了解架构边界与产品原则（主包极简、重型能力插件化、纯 `.md` 为真相、无广告）。
- 通过 Issue 讨论较大的功能改动或架构调整，避免重复劳动。
- 安全漏洞请勿提交公开 Issue，按 [SECURITY.md](SECURITY.md) 私下报告。

## 开发环境

| 工具 | 要求 |
|---|---|
| Node.js / npm | 20+（推荐 24） |
| Rust / Cargo | 稳定版 1.80+ |
| Windows | WebView2 Runtime |
| Linux | WebKitGTK 开发包 |

```bash
npm install
npm run tauri:dev
```

## 开发约定

### 代码风格
- **Rust**：遵循 `rustfmt` 与 clippy 默认建议；公开 IPC 命令集中于 `src-tauri/src/commands.rs`，业务逻辑下沉到对应模块；命令参数与返回值统一 `serde(rename_all = "camelCase")`。
- **TypeScript**：严格模式（`strict: true`）；使用 `src/api.ts` 封装所有 `invoke` 调用，不直接散落 `invoke`；视图通过 `AppHost` 交互，避免循环依赖。
- **IPC 契约**：Rust 与前端的字段命名必须一致；新增命令后同步更新 `src/types.ts` 与 `src/api.ts`。

### 边界约束（务必遵守）
1. 主包不引入重量级框架或大面积依赖，不把重型插件能力塞进主包，保持 Windows 主包 5–12 MB。
2. 预览 HTML 经 `ammonia`（Rust）+ DOMPurify（前端）双重净化，禁止新增绕过净化的路径。
3. 插件下载仅限 HTTPS，并通过 SHA256 与签名校验；插件以独立 sidecar/WASM 运行，限制超时与并发。
4. 编辑写回保持原编码与原换行符，避免整文件 diff 爆炸。
5. 首屏不加载 MathJax / Mermaid / PDF.js，新增重型库须动态 `import()`。
6. 不新增广告、遥测或未经用户同意的联网行为。

## 提交与 PR

- 版本号与迭代号统一采用 `X.Y.Z` 编码，详见 [docs/VERSIONING.md](docs/VERSIONING.md)；发布时打 `vX.Y.Z` tag 触发三平台自动打包。
- 提交信息使用简洁的中文或英文，说明「做了什么 + 为什么」，例如：`fix: 修复特殊路径导致的写回失败`。
- 一个 PR 聚焦一件事，附带必要的测试与文档更新。
- 提交前请确认：

```bash
npm test                       # 前端双向滚动同步单测
npm run build                  # 类型检查 + 前端构建
cd src-tauri && cargo test     # Rust 单元测试（含插件原子安装/契约测试）
cd src-tauri && cargo clippy --all-targets
```

- PR 描述中说明：改动动机、影响范围、如何验证、是否涉及 IPC / 插件契约变更。

## 测试

- 解析器、LineIndex、锚点/TOC、编码往返、导出快照请在 `src-tauri/src/**/tests` 补充 Rust 单元测试。
- 涉及双向滚动同步、插件安装/校验、文件关联的改动，请在 PR 中说明人工验证步骤（Windows 上文件关联与单实例需构建安装包测试，`tauri dev` 不触发系统关联）。

## 插件开发

如果你希望为 rustmd 开发插件，请先阅读 [docs/PLUGIN_PROTOCOL.md](docs/PLUGIN_PROTOCOL.md)，了解 sidecar 调用约定、清单字段与安全校验流程。

## 许可证

贡献的代码将以本项目相同的 [MIT License](LICENSE) 发布。
