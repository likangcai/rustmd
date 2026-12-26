use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use crate::plugins::manifest::{InstalledPlugins, PluginManifest, PluginStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    ZhCn,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum UiFontScale {
    Small,
    #[default]
    Normal,
    Large,
    // 前端与配置统一使用小写 xlarge/xxlarge（alias 兼容旧 camelCase 值）
    #[serde(rename = "xlarge", alias = "xLarge")]
    XLarge,
    #[serde(rename = "xxlarge", alias = "xXLarge")]
    XXLarge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WorkMode {
    #[default]
    Split,
    Reading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RefreshMode {
    #[default]
    Debounce,
    Realtime,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PdfEngine {
    #[default]
    WebView,
    Typst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WordMode {
    #[default]
    Basic,
    Omml,
}

/// Typst 默认稳定输出格式（PDF/SVG/PNG）；HTML 实验性不作为默认。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TypstFormat {
    #[default]
    Pdf,
    Svg,
    Png,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub language: Language,
    pub theme: ThemeMode,
    pub ui_font_scale: UiFontScale,
    pub default_work_mode: WorkMode,
    pub show_toc_on_startup: bool,
    pub editor_syntax_highlight: bool,
    pub preview_refresh_mode: RefreshMode,
    pub preview_debounce_ms: u32,
    pub editor_font_size: u32,
    pub preview_zoom: f32,
    /// 编辑器分栏比例（编辑区宽度占比 0.2–0.8），拖拽分栏后持久化
    #[serde(default)]
    pub editor_split_ratio: f32,
    pub default_export_dir: Option<String>,
    pub large_doc_threshold_kb: u32,
    pub default_pdf_engine: PdfEngine,
    pub default_word_mode: WordMode,
    #[serde(default)]
    pub default_typst_format: TypstFormat,
    pub plugin_update_channel: UpdateChannel,
    pub plugin_mirror: Option<String>,
    pub auto_check_plugin_updates: bool,
    /// 社区插件源（index.json 的 HTTPS 地址），用户手动添加；空 = 仅官方源
    #[serde(default)]
    pub community_sources: Vec<String>,
    /// 文件关联选中的扩展名（空 = 默认全选）
    #[serde(default)]
    pub assoc_selected: Vec<String>,
    /// 用户自定义关联后缀
    #[serde(default)]
    pub assoc_custom: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::ZhCn,
            theme: ThemeMode::System,
            ui_font_scale: UiFontScale::Normal,
            default_work_mode: WorkMode::Split,
            show_toc_on_startup: true,
            editor_syntax_highlight: true,
            preview_refresh_mode: RefreshMode::Debounce,
            preview_debounce_ms: 800,
            editor_font_size: 14,
            preview_zoom: 1.0,
            editor_split_ratio: 0.5,
            default_export_dir: None,
            large_doc_threshold_kb: 500,
            default_pdf_engine: PdfEngine::WebView,
            default_word_mode: WordMode::Basic,
            default_typst_format: TypstFormat::Pdf,
            plugin_update_channel: UpdateChannel::Stable,
            plugin_mirror: None,
            auto_check_plugin_updates: true,
            community_sources: Vec::new(),
            assoc_selected: Vec::new(),
            assoc_custom: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn normalize(&mut self) {
        self.preview_debounce_ms = self.preview_debounce_ms.clamp(200, 3000);
        self.editor_font_size = self.editor_font_size.clamp(10, 32);
        if !self.preview_zoom.is_finite() {
            self.preview_zoom = 1.0;
        }
        self.preview_zoom = self.preview_zoom.clamp(0.5, 2.5);
        if !self.editor_split_ratio.is_finite() {
            self.editor_split_ratio = 0.5;
        }
        self.editor_split_ratio = self.editor_split_ratio.clamp(0.2, 0.8);
        self.large_doc_threshold_kb = self.large_doc_threshold_kb.clamp(50, 10_000);
        let norm_ext = |s: &String| {
            let t = s.trim().to_lowercase();
            if t.starts_with('.') { t } else { format!(".{t}") }
        };
        for ext in self.assoc_selected.iter_mut().chain(self.assoc_custom.iter_mut()) {
            *ext = norm_ext(ext);
        }
        self.assoc_selected.retain(|e| !e.trim().is_empty());
        self.assoc_custom.retain(|e| !e.trim().is_empty());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub path: String,
    pub name: String,
    pub opened_at: i64,
    pub size: u64,
}

pub const MAX_RECENT_FILES: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConvertStatus {
    Pending,
    Running,
    Success,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertJob {
    pub id: String,
    pub input: String,
    pub output_dir: String,
    pub output: Option<String>,
    pub status: ConvertStatus,
    pub error: Option<String>,
}

pub struct AppState {
    pub config: Arc<RwLock<AppConfig>>,
    pub recent: Arc<RwLock<Vec<RecentFile>>>,
    pub installed_plugins: Arc<RwLock<InstalledPlugins>>,
    pub convert_jobs: Arc<Mutex<HashMap<String, ConvertJob>>>,
    pub recent_path: Mutex<Option<PathBuf>>,
    pub plugins_path: Mutex<Option<PathBuf>>,
    pub initial_path: Mutex<Option<String>>,
    /// 社区源清单缓存（TTL 5 分钟）：避免每次打开插件管理页都实时抓取
    pub source_cache: Mutex<Option<SourceCache>>,
}

/// 社区源清单缓存条目：记录抓取时间与来源列表，来源列表变化即失效。
pub struct SourceCache {
    pub fetched_at: Instant,
    pub sources: Vec<String>,
    pub manifests: Vec<PluginManifest>,
    pub warnings: Vec<String>,
}

const SOURCE_CACHE_TTL: Duration = Duration::from_secs(300);

impl AppState {
    /// 官方清单 + 社区源合并目录（带 TTL 缓存）。来源列表与缓存时不一致即强制刷新。
    pub fn merged_plugin_catalog(
        &self,
        sources: &[String],
    ) -> (Vec<PluginManifest>, Vec<String>) {
        {
            let cache = self.source_cache.lock().unwrap();
            if let Some(entry) = cache.as_ref() {
                if entry.fetched_at.elapsed() < SOURCE_CACHE_TTL && entry.sources == sources {
                    return (entry.manifests.clone(), entry.warnings.clone());
                }
            }
        }
        // 网络抓取在锁外执行，避免阻塞其他等待缓存的调用方
        let (manifests, warnings) =
            crate::plugins::installer::plugin_catalog_with_sources(sources);
        *self.source_cache.lock().unwrap() = Some(SourceCache {
            fetched_at: Instant::now(),
            sources: sources.to_vec(),
            manifests: manifests.clone(),
            warnings: warnings.clone(),
        });
        (manifests, warnings)
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(AppConfig::default())),
            recent: Arc::new(RwLock::new(Vec::new())),
            installed_plugins: Arc::new(RwLock::new(InstalledPlugins::default())),
            convert_jobs: Arc::new(Mutex::new(HashMap::new())),
            recent_path: Mutex::new(None),
            plugins_path: Mutex::new(None),
            initial_path: Mutex::new(None),
            source_cache: Mutex::new(None),
        }
    }

    pub fn init(&self, app: &AppHandle) -> Result<(), String> {
        let config_dir = app
            .path()
            .app_config_dir()
            .map_err(|e| format!("config dir: {e}"))?;
        let data_dir = app
            .path()
            .app_data_dir()
            .map_err(|e| format!("data dir: {e}"))?;
        std::fs::create_dir_all(&config_dir).map_err(|e| format!("create config dir: {e}"))?;
        std::fs::create_dir_all(&data_dir).map_err(|e| format!("create data dir: {e}"))?;

        let config_path = config_dir.join("config.json");
        {
            let mut cfg = self.config.write().unwrap();
            match std::fs::read(&config_path) {
                Ok(bytes) => match serde_json::from_slice::<AppConfig>(&bytes) {
                    Ok(mut loaded) => {
                        loaded.normalize();
                        *cfg = loaded;
                    }
                    Err(_) => {
                        let _ = std::fs::copy(&config_path, config_dir.join("config.json.bak"));
                        *cfg = AppConfig::default();
                        let _ = std::fs::write(&config_path, serde_json::to_vec_pretty(&*cfg).unwrap());
                    }
                },
                Err(_) => {
                    let _ = std::fs::write(&config_path, serde_json::to_vec_pretty(&*cfg).unwrap());
                }
            }
        }

        let recent_path = config_dir.join("recent.json");
        *self.recent_path.lock().unwrap() = Some(recent_path.clone());
        if let Ok(bytes) = std::fs::read(&recent_path) {
            if let Ok(list) = serde_json::from_slice::<Vec<RecentFile>>(&bytes) {
                *self.recent.write().unwrap() = list;
            }
        }

        let plugins_path = data_dir.join("plugins.json");
        *self.plugins_path.lock().unwrap() = Some(plugins_path.clone());
        if let Ok(bytes) = std::fs::read(&plugins_path) {
            if let Ok(p) = serde_json::from_slice::<InstalledPlugins>(&bytes) {
                *self.installed_plugins.write().unwrap() = p;
            }
        }
        Ok(())
    }

    pub fn save_config(&self) -> Result<(), String> {
        let app_dir = self.recent_path.lock().unwrap().clone();
        if let Some(dir) = app_dir.as_ref().and_then(|p| p.parent()) {
            let cfg = self.config.read().unwrap().clone();
            let bytes = serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?;
            std::fs::write(dir.join("config.json"), bytes).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn save_recent(&self) -> Result<(), String> {
        if let Some(path) = self.recent_path.lock().unwrap().clone() {
            let list = self.recent.read().unwrap().clone();
            std::fs::write(path, serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn save_plugins(&self, app: &AppHandle) -> Result<(), String> {
        let path = app
            .path()
            .app_data_dir()
            .map_err(|e| e.to_string())?
            .join("plugins.json");
        let data = self.installed_plugins.read().unwrap().clone();
        std::fs::write(path, serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_recent(&self, path: String, name: String, size: u64) -> Vec<RecentFile> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let mut list = self.recent.write().unwrap();
        list.retain(|item| item.path != path);
        list.insert(0, RecentFile { path, name, opened_at: now, size });
        list.truncate(MAX_RECENT_FILES);
        let result = list.clone();
        drop(list);
        let _ = self.save_recent();
        result
    }

    pub fn set_plugin_status(&self, app: &AppHandle, id: &str, status: PluginStatus) {
        {
            let mut plugins = self.installed_plugins.write().unwrap();
            plugins.items.insert(id.to_string(), status);
        }
        let _ = self.save_plugins(app);
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_font_scale_uses_lowercase_serialization() {
        // 回归：前端发送 xlarge/xxlarge，后端需接受且序列化保持小写
        let parsed: UiFontScale = serde_json::from_str("\"xxlarge\"").unwrap();
        assert!(matches!(parsed, UiFontScale::XXLarge));
        let parsed: UiFontScale = serde_json::from_str("\"xlarge\"").unwrap();
        assert!(matches!(parsed, UiFontScale::XLarge));
        // alias 兼容历史 camelCase 值
        let legacy: UiFontScale = serde_json::from_str("\"xXLarge\"").unwrap();
        assert!(matches!(legacy, UiFontScale::XXLarge));
        assert_eq!(serde_json::to_string(&UiFontScale::XXLarge).unwrap(), "\"xxlarge\"");
    }

    #[test]
    fn assoc_ext_normalized_in_config() {
        let mut cfg = AppConfig {
            assoc_selected: vec!["md".into(), ".JSON".into()],
            assoc_custom: vec!["notes".into()],
            ..Default::default()
        };
        cfg.normalize();
        assert!(cfg.assoc_selected.contains(&".md".to_string()));
        assert!(cfg.assoc_selected.contains(&".json".to_string()));
        assert!(cfg.assoc_custom.contains(&".notes".to_string()));
    }
}
