use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const PLUGIN_API_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginFormat {
    pub format: String,
    pub experimental: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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
    #[serde(default)]
    pub formats: Option<Vec<PluginFormat>>,
    #[serde(default)]
    pub requires: Option<Vec<String>>,
    #[serde(default)]
    pub published_at: Option<String>,
    /// 本版本变更说明（可选，随版本条目维护）。
    #[serde(default)]
    pub changelog: Option<String>,
    /// 来源标识：官方清单为 None；社区源聚合时注入 index.json 的 sourceId。
    #[serde(default)]
    pub source: Option<String>,
    /// 官方清单资产带 `-os-arch` 平台架构后缀；社区清单默认关闭以沿用自定义命名。
    #[serde(default)]
    pub asset_platform_aware: bool,
    /// 可预览的扩展名列表（小写、不含点），如 ["epub", "xlsx"]。非法项在规范化时丢弃。
    #[serde(default)]
    pub preview: Option<Vec<String>>,
}

/// 规范化 preview 声明：去点、小写、仅 [a-z0-9]{1,8}、去重；非法项直接丢弃并告警
/// （不拒绝整个插件，与 VSCode 对 manifest 单字段错误的宽容策略一致）。
pub fn normalized_preview(m: &PluginManifest) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(list) = &m.preview {
        for ext in list {
            let ext = ext.trim().trim_start_matches('.').to_lowercase();
            let valid = !ext.is_empty()
                && ext.len() <= 8
                && ext.chars().all(|c| c.is_ascii_alphanumeric());
            if valid && !out.contains(&ext) {
                out.push(ext);
            } else if !valid {
                eprintln!("插件 {} 的 preview 扩展名非法，已忽略: {:?}", m.id, ext);
            }
        }
    }
    out
}

/// 插件不兼容/失败的结构化原因，UI 据此给出可操作的提示。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PluginIssue {
    /// 插件要求的 API 版本与宿主不一致
    ApiVersionMismatch { required: u32, host: u32 },
    /// 当前平台不在插件声明支持范围内
    PlatformUnsupported { supported: Vec<String>, current: String },
    /// 包体 SHA256 与清单不符（损坏或被篡改）
    Integrity { expected: String, actual: String },
    /// 运行期失败（超时 / 能力拒绝 / 非零退出等）
    Runtime { message: String },
}

impl PluginIssue {
    /// 面向用户的一句话提示（含可操作建议）。
    pub fn message(&self) -> String {
        match self {
            PluginIssue::ApiVersionMismatch { required, host } => format!(
                "插件需要 API v{required}，当前宿主为 v{host}：请升级 rustmd 或安装兼容版本的插件"
            ),
            PluginIssue::PlatformUnsupported { supported, current } => format!(
                "该插件仅支持 {}，本机为 {current}：请安装对应平台的插件包",
                supported.join(" / ")
            ),
            PluginIssue::Integrity { .. } => {
                "包体 SHA256 校验不符：文件可能损坏或被篡改，请重新下载或改用官方离线包".into()
            }
            PluginIssue::Runtime { message } => format!("插件运行失败：{message}"),
        }
    }
}

/// 若插件与当前宿主/平台不兼容，返回结构化原因；兼容则返回 None。
pub fn compatibility_issue(m: &PluginManifest) -> Option<PluginIssue> {
    if m.api_version != PLUGIN_API_VERSION {
        return Some(PluginIssue::ApiVersionMismatch {
            required: m.api_version,
            host: PLUGIN_API_VERSION,
        });
    }
    if !m.platforms.iter().any(|p| p == current_platform()) {
        return Some(PluginIssue::PlatformUnsupported {
            supported: m.platforms.clone(),
            current: current_platform().into(),
        });
    }
    None
}

/// Typst 导出格式：pdf/svg/png 稳定开放，html 实验性仅高级选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TypstExportFormat {
    #[default]
    Pdf,
    Svg,
    Png,
    HtmlExperimental,
}

impl TypstExportFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            TypstExportFormat::Pdf => "pdf",
            TypstExportFormat::Svg => "svg",
            TypstExportFormat::Png => "png",
            TypstExportFormat::HtmlExperimental => "html",
        }
    }

    pub fn is_experimental(&self) -> bool {
        matches!(self, TypstExportFormat::HtmlExperimental)
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pdf" => Some(TypstExportFormat::Pdf),
            "svg" => Some(TypstExportFormat::Svg),
            "png" => Some(TypstExportFormat::Png),
            "html" | "html-experimental" | "htmlexperimental" => {
                Some(TypstExportFormat::HtmlExperimental)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PluginStatus {
    NotInstalled,
    Downloading { progress: u8 },
    Verifying,
    Installed { version: String, path: String },
    UpdateAvailable { installed: String, latest: String },
    Failed { message: String },
    Incompatible { reason: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPlugins {
    pub items: HashMap<String, PluginStatus>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCard {
    pub manifest: PluginManifest,
    pub status: PluginStatus,
    pub compatible: bool,
    /// 同 id 的历史版本（不含最新版，新到旧排序，只读展示）
    #[serde(default)]
    pub history: Vec<PluginManifest>,
    /// 该插件所在的插件源（official = 官方内置清单）
    #[serde(default)]
    pub source_kind: SourceKind,
}

/// 插件来源：官方内置 or 社区 index.json 源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    #[default]
    Official,
    Community,
}

/// 官方 Gitee 镜像仓库（与 GitHub 仓库同名同 tag，资产文件名一致）。
pub const GITHUB_RELEASE_BASE: &str = "https://github.com/likangcai/rustmd/releases/download/plugins";
pub const GITEE_RELEASE_BASE: &str = "https://gitee.com/yingzi_shadow/rustmd/releases/download/plugins";

/// 插件下载源候选（按优先级）：自定义镜像（若配置）→ 平台化资产（官方清单）→
/// 清单原始地址 → Gitee 镜像回退。资产文件名在各源中保持一致。
pub fn download_url_candidates(mirror: Option<&str>, manifest: &PluginManifest) -> Vec<String> {
    let file = manifest.download_url.rsplit('/').next().unwrap_or("");
    let mut urls = Vec::new();
    if file.is_empty() {
        return urls;
    }
    if let Some(m) = mirror {
        let m = m.trim().trim_end_matches('/');
        if m.starts_with("https://") {
            urls.push(format!("{m}/{file}"));
        }
    }
    // 官方清单优先尝试 -os-arch 平台化资产（GitHub/Gitee 同名）
    if manifest.asset_platform_aware {
        if let Some((stem, plugin_file)) = file.rsplit_once('-') {
            for base in [GITHUB_RELEASE_BASE, GITEE_RELEASE_BASE] {
                urls.push(format!(
                    "{base}/{stem}-{}-{}-{plugin_file}",
                    current_platform(),
                    current_arch()
                ));
            }
        }
    }
    // 清单原始地址（官方 = 扁平命名兜底；社区 = 作者自定义源）
    urls.push(manifest.download_url.clone());
    if !manifest.download_url.starts_with(GITEE_RELEASE_BASE) {
        urls.push(format!("{GITEE_RELEASE_BASE}/{file}"));
    }
    urls
}

pub fn current_arch() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        "x86_64"
    }
    #[cfg(target_arch = "aarch64")]
    {
        "aarch64"
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        "unknown"
    }
}

/// 同 id 多版本聚合：按 id 分组后取最新版为主条目，其余历史版本新到旧排序。
pub fn group_latest(
    plugins: Vec<PluginManifest>,
) -> Vec<(PluginManifest, Vec<PluginManifest>)> {
    use std::collections::BTreeMap;
    let mut grouped: BTreeMap<String, Vec<PluginManifest>> = BTreeMap::new();
    for m in plugins {
        grouped.entry(m.id.clone()).or_default().push(m);
    }
    grouped
        .into_values()
        .map(|mut versions| {
            versions.sort_by(|a, b| compare_version(&b.version, &a.version));
            let rest = versions.split_off(1);
            (versions.remove(0), rest)
        })
        .collect()
}

/// 社区插件源清单（index.json）：用户手动添加 HTTPS 地址后聚合展示。
/// 官方源为内置 builtin_catalog，不走此结构。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSourceIndex {
    pub source_id: String,
    pub name: String,
    #[serde(default)]
    pub homepage: Option<String>,
    pub plugins: Vec<PluginManifest>,
}

impl PluginSourceIndex {
    /// 抓取并解析社区源清单。仅允许 HTTPS；成功后为每个插件注入 sourceId。
    pub fn fetch(url: &str) -> Result<Self, String> {
        if !url.starts_with("https://") {
            return Err("社区插件源仅允许 HTTPS 地址".into());
        }
        let mut resp = ureq::get(url)
            .config()
            .timeout_global(Some(std::time::Duration::from_secs(30)))
            .build()
            .call()
            .map_err(|e| format!("社区源下载失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("社区源下载失败: HTTP {}", resp.status()));
        }
        let body = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("读取社区源失败: {e}"))?;
        let mut index: PluginSourceIndex =
            serde_json::from_str(&body).map_err(|e| format!("解析社区源 index.json 失败: {e}"))?;
        if index.plugins.len() > 200 {
            return Err("社区源插件数量超出上限 (200)".into());
        }
        for m in &mut index.plugins {
            m.source = Some(index.source_id.clone());
        }
        Ok(index)
    }
}

pub fn builtin_catalog() -> Vec<PluginManifest> {
    let base = "https://github.com/likangcai/rustmd/releases/download/plugins";
    vec![
        // 第二层：Typst 统一插件，一次安装多格式输出，不按格式拆碎。
        PluginManifest {
            id: "typst_export".into(),
            name: "Typst 排版导出".into(),
            description: "Markdown → Typst 源文件；检测到 Typst CLI 时编译 PDF / SVG / PNG（多页 PNG 打包 ZIP）。安装 Typst 并加入 PATH 可解锁编译能力。".into(),
            category: "PDF / 排版与字体".into(),
            version: "0.1.1".into(),
            api_version: PLUGIN_API_VERSION,
            platforms: vec!["windows".into(), "macos".into(), "linux".into()],
            download_url: format!("{base}/typst-export-v0.1.1-typst_export.zip"),
            size_bytes: 291_139,
            installed_size_bytes: 543 * 1024,
            sha256: "644c7954159769e144f049b51dcf88c77c90db36b315bc41ab4b8fe9bd385c48".into(),
            signature: None,
            license: "Apache-2.0".into(),
            source_url: Some("https://github.com/typst/typst".into()),
            formats: Some(vec![
                PluginFormat { format: "pdf".into(), experimental: false },
                PluginFormat { format: "svg".into(), experimental: false },
                PluginFormat { format: "png".into(), experimental: false },
                PluginFormat { format: "html".into(), experimental: true },
            ]),
            requires: Some(vec!["cjk_fonts(optional)".into()]),
            published_at: Some("2026-01-15".into()),
            changelog: Some("多页 PNG 打包 ZIP；frontmatter 自动剥离".into()),
            source: None,
            asset_platform_aware: true,
            preview: None,
        },
        PluginManifest {
            id: "cjk_fonts".into(),
            name: "CJK 字体子集".into(),
            description: "Noto Sans/Serif CJK 子集，与 typst_export 联动解决 Linux 下 PDF 中文方块问题。".into(),
            category: "PDF / 排版与字体".into(),
            version: "0.1.0".into(),
            api_version: PLUGIN_API_VERSION,
            platforms: vec!["windows".into(), "macos".into(), "linux".into()],
            download_url: format!("{base}/cjk-fonts-v0.1.0-cjk_fonts.zip"),
            size_bytes: 12 * 1024 * 1024,
            installed_size_bytes: 24 * 1024 * 1024,
            sha256: String::new(),
            signature: None,
            license: "OFL-1.1".into(),
            source_url: Some("https://github.com/notofonts/noto-cjk".into()),
            formats: None,
            requires: None,
            published_at: Some("2026-01-10".into()),
            changelog: None,
            source: None,
            asset_platform_aware: true,
            preview: None,
        },
        PluginManifest {
            id: "omml_word".into(),
            name: "OMML 原生公式 Word".into(),
            description: "将 LaTeX 公式转换为 Word 原生可编辑 OMML（基础子集：分数/上下标/根号/希腊字母/常用符号）。".into(),
            category: "Word 增强".into(),
            version: "0.1.0".into(),
            api_version: PLUGIN_API_VERSION,
            platforms: vec!["windows".into(), "macos".into(), "linux".into()],
            download_url: format!("{base}/omml-word-v0.1.0-omml_word.zip"),
            size_bytes: 6 * 1024 * 1024,
            installed_size_bytes: 15 * 1024 * 1024,
            sha256: String::new(),
            signature: None,
            license: "MIT".into(),
            source_url: Some("https://github.com/xu-cheng/tex2word-equation".into()),
            formats: None,
            requires: None,
            published_at: Some("2026-01-12".into()),
            changelog: None,
            source: None,
            asset_platform_aware: true,
            preview: None,
        },
        PluginManifest {
            id: "convert_md".into(),
            name: "文件转 MD 引擎".into(),
            description: "Word(.docx) / EPUB / HTML 批量转换为 Markdown（标题、粗斜体、列表、表格、超链接）。".into(),
            category: "文件转换".into(),
            version: "0.1.1".into(),
            api_version: PLUGIN_API_VERSION,
            platforms: vec!["windows".into(), "macos".into(), "linux".into()],
            download_url: format!("{base}/convert-md-v0.1.1-convert_md.zip"),
            size_bytes: 261_874,
            installed_size_bytes: 480 * 1024,
            sha256: "0777d455ee483996e9f18e165bc57f1e7d01dbc8df8a5cf466ffb32320f88145".into(),
            signature: None,
            license: "MIT".into(),
            source_url: None,
            formats: None,
            requires: None,
            published_at: Some("2026-01-18".into()),
            changelog: Some("0.1.1：补全 manifest 必填字段，修复离线导入失败".into()),
            source: None,
            asset_platform_aware: true,
            preview: None,
        },
        PluginManifest {
            id: "shell_integration".into(),
            name: "右键 Shell 集成".into(),
            description: "在系统文件右键菜单中添加「用 rustmd 打开」。".into(),
            category: "系统集成".into(),
            version: "0.1.1".into(),
            api_version: PLUGIN_API_VERSION,
            platforms: vec!["windows".into()],
            download_url: format!("{base}/shell-integration-v0.1.1-shell_integration.zip"),
            size_bytes: 163_436,
            installed_size_bytes: 313 * 1024,
            sha256: "834be3fb8a70b0c5a5285106352d2463b3f6c8b85fc7932c38591102ce1563ac".into(),
            signature: None,
            license: "MIT".into(),
            source_url: None,
            formats: None,
            requires: None,
            published_at: Some("2026-01-20".into()),
            changelog: None,
            source: None,
            asset_platform_aware: true,
            preview: None,
        },
    ]
}

pub fn current_platform() -> &'static str {
    #[cfg(windows)]
    {
        "windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        "unknown"
    }
}

pub fn compare_version(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u32> {
        s.trim_start_matches('v')
            .split('.')
            .map(|n| n.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let va = parse(a);
    let vb = parse(b);
    for i in 0..va.len().max(vb.len()) {
        let x = va.get(i).copied().unwrap_or(0);
        let y = vb.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str, version: &str, api_version: u32) -> PluginManifest {
        PluginManifest {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            category: String::new(),
            version: version.into(),
            api_version,
            platforms: vec!["windows".into()],
            download_url: format!("https://example.com/plugins/{id}-v{version}-{id}.zip"),
            size_bytes: 1,
            installed_size_bytes: 1,
            sha256: String::new(),
            signature: None,
            license: "MIT".into(),
            source_url: None,
            formats: None,
            requires: None,
            published_at: None,
            changelog: None,
            source: None,
            asset_platform_aware: true,
            preview: None,
        }
    }

    #[test]
    fn normalized_preview_filters_illegal_extensions() {
        let mut m = sample("p", "0.1.0", 1);
        m.preview = Some(vec![
            "EPUB".into(),
            ".xlsx".into(),
            "a_b".into(),
            "toolongext".into(),
            "epub".into(),
            "md".into(),
        ]);
        // 点号剥离、大写转小写、重复去重；含下划线与超长项按非法丢弃
        assert_eq!(
            normalized_preview(&m),
            vec!["epub".to_string(), "xlsx".to_string(), "md".to_string()]
        );
    }

    #[test]
    fn group_latest_picks_newest_and_orders_history() {
        let grouped = group_latest(vec![
            sample("a", "0.1.0", 1),
            sample("a", "0.2.0", 1),
            sample("a", "0.1.5", 1),
            sample("b", "1.0.0", 1),
        ]);
        assert_eq!(grouped.len(), 2);
        let (a_latest, a_history) = &grouped[0];
        assert_eq!(a_latest.id, "a");
        assert_eq!(a_latest.version, "0.2.0");
        assert_eq!(
            a_history.iter().map(|m| m.version.as_str()).collect::<Vec<_>>(),
            vec!["0.1.5", "0.1.0"]
        );
        assert!(grouped[1].1.is_empty());
    }

    #[test]
    fn platform_asset_naming_inserts_os_arch() {
        let mut m = sample("typst_export", "0.1.1", 1);
        m.asset_platform_aware = true;
        m.download_url = "https://github.com/x/plugins/typst-export-v0.1.1-typst_export.zip".into();
        let urls = download_url_candidates(None, &m);
        // 平台化资产（GitHub/Gitee）+ 清单原始地址（扁平兜底）+ Gitee 兜底
        assert_eq!(urls.len(), 4);
        let expected =
            format!("typst-export-v0.1.1-{}-{}-typst_export.zip", current_platform(), current_arch());
        assert!(urls[0].ends_with(&expected), "首位应为平台化资产: {}", urls[0]);
        assert!(urls[1].ends_with(&expected));
        assert!(urls[2].ends_with("typst-export-v0.1.1-typst_export.zip"));
        assert!(urls[3].starts_with("https://gitee.com/"));
    }

    #[test]
    fn community_manifest_keeps_custom_host_without_platform_assets() {
        let mut m = sample("demo", "0.1.0", 1);
        m.asset_platform_aware = false;
        m.download_url = "https://example.com/p.zip".into();
        let urls = download_url_candidates(Some("https://mirror.example.com/plugins"), &m);
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[0], "https://mirror.example.com/plugins/p.zip");
        assert_eq!(urls[1], "https://example.com/p.zip");
        assert_eq!(
            urls[2],
            "https://gitee.com/yingzi_shadow/rustmd/releases/download/plugins/p.zip"
        );
    }

    #[test]
    fn compatibility_issue_reports_api_and_platform() {
        let m = sample("a", "0.1.0", 9);
        match compatibility_issue(&m) {
            Some(PluginIssue::ApiVersionMismatch { required, .. }) => assert_eq!(required, 9),
            other => panic!("应为 API 版本不匹配: {other:?}"),
        }
        let mut m = sample("a", "0.1.0", PLUGIN_API_VERSION);
        m.platforms = vec!["linux".into()];
        assert!(matches!(
            compatibility_issue(&m),
            Some(PluginIssue::PlatformUnsupported { .. })
        ));
        m.platforms = vec![current_platform().into()];
        assert!(compatibility_issue(&m).is_none());
    }
}
