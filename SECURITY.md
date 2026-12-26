# 安全策略

rustmd 由 影子（Yingzi）维护，定位为纯本地、无广告的 Markdown 工作台。安全问题按本文件处理。

## 支持范围

| 版本 | 是否接受安全修复 |
|---|---|
| 最新发布版本 | ✅ |
| 开发分支 `main` | ✅ |
| 旧版本 | ❌ 请升级到最新版本 |

## 报告漏洞

**请勿通过公开 Issue 报告安全漏洞。** 请通过仓库的「 privately report a vulnerability」入口或邮件联系维护者，包含：

- 漏洞描述与影响范围（例如：预览 XSS、路径穿越、插件校验绕过、单实例路径转发注入）
- 复现步骤或最小复现样本
- 潜在影响与建议的修复方向
- 你的联系方式（可选）

维护者将在 **3 个工作日内** 确认收到，并在合理时间内协调修复与披露。修复发布前请保密，不要公开细节。

## 安全设计原则

1. **纯本地**：除检查更新、官网链接与用户显式触发的插件下载外不联网；不收集用户文档内容。
2. **预览净化**：Markdown 渲染结果经 `ammonia`（Rust）与 DOMPurify（前端）双重净化，禁用 script、事件属性与 `javascript:` 协议。
3. **路径安全**：所有入口路径统一规范化（`io/path.rs`），处理 Windows 长路径 `\\?\`、UNC 与特殊字符；本地图片内联与插件包解压逐项做包含校验（`resolve_within_base`），插件 ID 与入口采用白名单加规范路径校验，阻断路径穿越、Zip Slip 与越界执行。
4. **编码保真**：写回保持原编码与原换行符，避免编码异常与整文件污染。
5. **插件安全**：仅 HTTPS 下载；SHA256 完整性校验（离线导入同样校验，清单预留 `signature` 字段待签名公钥体系落地后启用）；原子安装到独立目录；不兼容 `api_version` / `protocolVersion` 禁止运行；sidecar 隔离并限制超时与并发；不静默下载。
6. **HTML 白名单**：Markdown 内嵌 HTML 经 ammonia 清洗（禁 `script`/`iframe`/`object`/`embed`/`form`，`link_rel` 强制 noopener）；为支持插入菜单的布局模板放行了 `style`/`align`/`width`/`height`/`controls` 与 `video`/`audio`/`svg` 子集——CSS 注入风险有限（无脚本执行面）。
7. **HTML 文件预览隔离**：`.html`/`.htm` 文件默认以沙箱 iframe（`sandbox="allow-scripts"`、隔离 origin）渲染，脚本无法访问宿主页面或本地文件系统；可随时切回源码模式。
8. **Shell 集成插件**：`shell_integration` 仅在 HKCU 写入资源管理器右键菜单项（`*\shell`、`Directory\shell`），影响范围限于当前用户，可在插件内以 `remove` 清理。
9. **最小权限**：Tauri 2 `capabilities` 仅授予必要权限；外部链接仅允许 `http(s)` 与 `mailto:`；打印 iframe `srcdoc` 二次 DOMPurify 清洗，Mermaid 标签回写做 XML 实体转义。

## 插件与第三方依赖

- 插件属于第三方代码，安装前请核对来源、许可证、SHA256 与签名。
- 依赖漏洞请优先通过依赖上游或 `cargo audit` / `npm audit` 反馈，同时在 Issue 中说明（非漏洞公开讨论）。
