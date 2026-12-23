# 版本号编码规则（X.Y.Z）

rustmd 的项目版本与迭代版本统一采用 **X.Y.Z** 三段式编码（语义化版本 SemVer 2.0）：

```text
X . Y . Z
│   │   └── 补丁版本（Patch）：缺陷修复、文档、依赖维护，不破坏兼容
│   └────── 迭代版本（Minor）：功能迭代，对应设计路线图的阶段推进
└────────── 主版本（Major）：架构级变更或不兼容的 IPC / 插件契约变更
```

## 各段递增约定

| 段 | 何时递增 | 示例 |
|---|---|---|
| `X` | 破坏性变更：插件契约 `CONTRACT_VERSION` 或 `PLUGIN_API_VERSION` 不兼容升级、配置结构不兼容、数据格式变更 | `0.9.0 → 1.0.0` |
| `Y` | 完成一个功能迭代 / 路线图阶段，新增主包能力或插件类别 | `0.9.0 → 0.10.0` |
| `Z` | 兼容范围内的 Bug 修复、性能与体积优化、文档补齐 | `0.9.0 → 0.9.1` |

- 处于 `0.x` 阶段时，`Y` 的递增可包含不兼容调整；进入 `1.0.0` 后严格遵循 SemVer。
- **迭代号与项目版本号同源**：一次迭代对应一个 `X.Y.Z`，迭代文档（如 `DESIGN.md` 的阶段目标）与该版本一并发布，不单独维护第二套编号。

## 版本一致性

以下三处版本号必须始终完全一致：

- `src-tauri/Cargo.toml` → `[package].version`
- `package.json` → `version`
- `src-tauri/tauri.conf.json` → `version`

前端 UI 显示的版本号（顶栏徽章与「关于我们」）由 `vite.config.ts` 从 `package.json` 注入 `__APP_VERSION__`，无需单独维护；与上三处同源。

CI 的 `check-version` 作业会在打 tag 时校验三者与 tag 严格一致，不一致则终止打包。

## 发布流程（打 tag 触发三平台打包）

1. 按 X.Y.Z 规则更新上述三处版本号，并在 `CHANGELOG.md` 记录本版本变更。
2. 运行本地验证：

```bash
npm ci
npm test
npm run build
cd src-tauri && cargo test
```

3. 提交并打 tag：

```bash
git add -A
git commit -m "chore: release vX.Y.Z"
git tag vX.Y.Z
git push origin main
git push origin vX.Y.Z
```

4. 推送 `vX.Y.Z` tag 后，`.github/workflows/release.yml` 自动触发：
   - 校验 tag 格式 `vX.Y.Z` 与三处版本一致；
   - 并行构建 **Windows**（NSIS + MSI）、**macOS**（dmg + app）、**Linux**（deb + AppImage）；
   - 汇总产物并创建 GitHub Release（以 `CHANGELOG.md` 为说明）。

国内镜像仓库：<https://gitee.com/yingzi_shadow/rustmd>（可在镜像侧同步 tag 与 Release）。
