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
}

/// 官方 Gitee 镜像仓库（与 GitHub 仓库同名同 tag，资产文件名一致）。
pub const GITEE_RELEASE_BASE: &str = "https://gitee.com/yingzi_shadow/rustmd/releases/download/plugins";

/// 插件下载源候选（按优先级）：自定义镜像（若配置）→ GitHub 官方源 → Gitee 镜像回退。
/// 资产文件名在三处仓库中保持一致，均为扁平命名（如 `typst-export-v0.1.1-typst_export.zip`）。
pub fn download_url_candidates(mirror: Option<&str>, manifest: &PluginManifest) -> Vec<String> {
    let file = manifest.download_url.rsplit('/').next().unwrap_or("");
    let mut urls = Vec::new();
    if let Some(m) = mirror {
        let m = m.trim().trim_end_matches('/');
        if m.starts_with("https://") && !file.is_empty() {
            urls.push(format!("{m}/{file}"));
        }
    }
    if !file.is_empty() {
        urls.push(manifest.download_url.clone());
        urls.push(format!("{GITEE_RELEASE_BASE}/{file}"));
    }
    urls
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
            platforms: vec!["windows".into()],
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
        },
        PluginManifest {
            id: "omml_word".into(),
            name: "OMML 原生公式 Word".into(),
            description: "将 LaTeX 公式转换为 Word 原生可编辑 OMML，Mermaid 栅格化为 2x PNG。".into(),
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
        },
        PluginManifest {
            id: "convert_md".into(),
            name: "文件转 MD 引擎".into(),
            description: "Word(.docx) / EPUB / HTML 批量转换为 Markdown（标题、粗斜体、列表、表格、超链接）。".into(),
            category: "文件转换".into(),
            version: "0.1.1".into(),
            api_version: PLUGIN_API_VERSION,
            platforms: vec!["windows".into()],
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
