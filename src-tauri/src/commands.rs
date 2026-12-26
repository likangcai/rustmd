use std::time::Duration;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::convert;
use crate::export::{docx_light, headless_pdf, html as html_export, pdf_webview, typst};
use crate::io::{encoding, path as path_util, watch};
use crate::md::parser::{parse_markdown as parse_md, FrontmatterEntry, ParsedDoc};
use crate::platform::updater::{check_update as check_for_update, UpdateInfo};
use crate::plugins::manifest::{
    compare_version, compatibility_issue, download_url_candidates, group_latest,
    normalized_preview, PluginSourceIndex, SourceKind, PluginCard, PluginStatus,
};
use crate::plugins::{installer, runtime};
use crate::state::{AppConfig, AppState, ConvertJob, RecentFile};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub ext: String,
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<encoding::TextFile, String> {
    encoding::read_text_file(&path)
}

#[tauri::command]
pub fn write_text_file(
    path: String,
    content: String,
    encoding: String,
    eol: String,
    has_bom: bool,
) -> Result<(), String> {
    encoding::write_text_file(&path, &content, &encoding, &eol, has_bom)
}

#[tauri::command]
pub fn parse_markdown(source: String) -> Result<ParsedDoc, String> {
    Ok(parse_md(&source))
}

#[tauri::command]
pub fn list_dir(path: String) -> Result<Vec<DirEntry>, String> {
    let dir = path_util::normalize_path(&path)?;
    let read = std::fs::read_dir(&dir).map_err(|e| format!("无法读取目录: {e}"))?;
    let mut entries = Vec::new();
    for item in read.flatten() {
        let meta = match item.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let name = item.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        entries.push(DirEntry {
            path: item.path().to_string_lossy().to_string(),
            is_dir: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            ext: path_util::extension_lower(&name),
            name,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

#[tauri::command]
pub fn get_recent_files(state: State<'_, AppState>) -> Vec<RecentFile> {
    state.recent.read().unwrap().clone()
}

#[tauri::command]
pub fn add_recent(state: State<'_, AppState>, path: String, name: String, size: u64) -> Vec<RecentFile> {
    state.add_recent(path, name, size)
}

#[tauri::command]
pub fn remove_recent(state: State<'_, AppState>, path: String) -> Vec<RecentFile> {
    {
        let mut list = state.recent.write().unwrap();
        list.retain(|r| r.path != path);
    }
    let _ = state.save_recent();
    state.recent.read().unwrap().clone()
}

#[tauri::command]
pub fn clear_recent(state: State<'_, AppState>) -> Vec<RecentFile> {
    state.recent.write().unwrap().clear();
    let _ = state.save_recent();
    Vec::new()
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.read().unwrap().clone()
}

#[tauri::command]
pub fn update_config(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: serde_json::Value,
) -> Result<AppConfig, String> {
    // 读-改-写全程持有写锁，避免连续快速修改配置时后写覆盖先写
    let mut guard = state.config.write().unwrap();
    let json = serde_json::to_value(&*guard).map_err(|e| e.to_string())?;
    let mut merged = match json {
        serde_json::Value::Object(map) => map,
        _ => return Err("配置格式错误".into()),
    };
    if let Some(patch_map) = patch.as_object() {
        for (k, v) in patch_map {
            merged.insert(k.clone(), v.clone());
        }
    }
    let mut updated: AppConfig =
        serde_json::from_value(serde_json::Value::Object(merged)).map_err(|e| e.to_string())?;
    updated.normalize();
    *guard = updated.clone();
    drop(guard);
    state.save_config()?;
    let _ = app.emit("config-changed", &updated);
    Ok(updated)
}

#[tauri::command]
pub fn register_file_assoc(state: State<'_, AppState>) -> Result<String, String> {
    // 兼容旧入口：按当前配置应用关联（首次使用时为默认全选 + PDF）
    let (selected, custom) = {
        let cfg = state.config.read().unwrap();
        let sel = if cfg.assoc_selected.is_empty() {
            crate::platform::file_assoc::all_assoc_extensions()
        } else {
            cfg.assoc_selected.clone()
        };
        (sel, cfg.assoc_custom.clone())
    };
    crate::platform::file_assoc::apply_assoc(&selected, &custom)
}

#[tauri::command]
pub fn query_file_assoc(state: State<'_, AppState>) -> crate::platform::file_assoc::AssocState {
    let (selected, custom) = {
        let cfg = state.config.read().unwrap();
        let sel = if cfg.assoc_selected.is_empty() {
            crate::platform::file_assoc::all_assoc_extensions()
        } else {
            cfg.assoc_selected.clone()
        };
        (sel, cfg.assoc_custom.clone())
    };
    crate::platform::file_assoc::query_assoc_state(&selected, &custom)
}

#[tauri::command]
pub fn apply_file_assoc(
    state: State<'_, AppState>,
    selected: Vec<String>,
    custom: Vec<String>,
) -> Result<String, String> {
    let msg = crate::platform::file_assoc::apply_assoc(&selected, &custom)?;
    {
        let mut cfg = state.config.write().unwrap();
        cfg.assoc_selected = selected;
        cfg.assoc_custom = custom;
        cfg.normalize();
    }
    state.save_config()?;
    Ok(msg)
}

#[tauri::command]
pub fn export_html(
    title: String,
    html: String,
    extra_css: Option<String>,
    output_path: String,
    base_dir: Option<String>,
) -> Result<String, String> {
    let path = path_util::normalize_path(&output_path)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let doc = html_export::build_self_contained_html(
        &title,
        &html,
        extra_css.as_deref().unwrap_or(""),
        base_dir.as_deref(),
    );
    std::fs::write(&path, doc).map_err(|e| format!("导出 HTML 失败: {e}"))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn export_pdf_webview(
    title: String,
    html: String,
    extra_css: Option<String>,
) -> Result<String, String> {
    Ok(pdf_webview::build_pdf_print_html(
        &title,
        &html,
        extra_css.as_deref().unwrap_or(""),
    ))
}

/// 追加诊断日志（布局偏移取证等），写入应用配置目录 diag.log。
#[tauri::command]
pub fn append_diag_log(app: AppHandle, line: String) -> Result<(), String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("config dir: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create config dir: {e}"))?;
    let path = dir.join("diag.log");
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("打开 diag.log 失败: {e}"))?;
    writeln!(f, "{ts} {line}").map_err(|e| format!("写入 diag.log 失败: {e}"))?;
    Ok(())
}

/// 无头 Edge/Chrome 直接产出 PDF 文件，不经打印对话框。
/// 异步 + spawn_blocking：阻塞等待浏览器在后台线程执行，不冻结 UI 主线程。
#[tauri::command]
pub async fn export_pdf_headless(
    title: String,
    html: String,
    extra_css: Option<String>,
    output_path: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let doc = pdf_webview::build_pdf_print_html(
            &title,
            &html,
            extra_css.as_deref().unwrap_or(""),
        );
        headless_pdf::print_to_pdf(&doc, &output_path)?;
        Ok(output_path)
    })
    .await
    .map_err(|e| format!("PDF 导出线程失败: {e}"))?
}

#[tauri::command]
pub fn export_docx_light(
    title: String,
    html: String,
    frontmatter: Option<Vec<FrontmatterEntry>>,
    output_path: String,
    base_dir: Option<String>,
) -> Result<String, String> {
    docx_light::export_docx_light(
        &title,
        &html,
        frontmatter.as_deref().unwrap_or(&[]),
        &output_path,
        base_dir.as_deref(),
    )
}

#[tauri::command]
pub async fn export_typst(
    app: AppHandle,
    input: String,
    output_dir: String,
    format: String,
    allow_experimental: Option<bool>,
) -> Result<typst::TypstExportResult, String> {
    // 生成外部进程（typst CLI），放后台线程避免阻塞主线程
    tauri::async_runtime::spawn_blocking(move || {
        typst::export_typst(
            &app,
            &input,
            &output_dir,
            &format,
            allow_experimental.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| format!("后台任务失败: {e}"))?
}

#[tauri::command]
pub async fn invoke_plugin(
    app: AppHandle,
    plugin_id: String,
    action: String,
    input: String,
    output_dir: String,
    format: Option<String>,
    options: Option<serde_json::Value>,
) -> Result<crate::plugins::contract::ContractOutcome, String> {
    // 生成插件子进程，放后台线程避免阻塞主线程
    tauri::async_runtime::spawn_blocking(move || {
        crate::plugins::contract::invoke_plugin(
            &app,
            &plugin_id,
            action,
            input,
            output_dir,
            format,
            options.unwrap_or(serde_json::Value::Null),
        )
    })
    .await
    .map_err(|e| format!("后台任务失败: {e}"))?
}

/// 预览插件路由命中信息：installed=false 时前端提示安装而非预览。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRoute {
    pub plugin_id: String,
    pub plugin_name: String,
    pub version: String,
    pub installed: bool,
}

/// 在合并目录（官方 + 社区源）中查找声明了该扩展名预览能力的插件：
/// 兼容且已安装的命中立即返回；仅有兼容声明未安装的作为兜底提示（installed=false）。
fn find_preview_route(app: &AppHandle, state: &AppState, ext: &str) -> Option<PreviewRoute> {
    let ext = ext.to_lowercase();
    let sources = state.config.read().ok()?.community_sources.clone();
    // 走带 TTL 缓存的合并目录，避免每次打开文件都在主线程同步抓取社区源
    let (catalog, _) = state.merged_plugin_catalog(&sources);
    let mut fallback: Option<PreviewRoute> = None;
    for m in catalog {
        if compatibility_issue(&m).is_some() || !normalized_preview(&m).contains(&ext) {
            continue;
        }
        if runtime::is_installed(app, &m.id) {
            return Some(PreviewRoute {
                plugin_id: m.id.clone(),
                plugin_name: m.name.clone(),
                version: m.version.clone(),
                installed: true,
            });
        }
        if fallback.is_none() {
            fallback = Some(PreviewRoute {
                plugin_id: m.id.clone(),
                plugin_name: m.name.clone(),
                version: m.version.clone(),
                installed: false,
            });
        }
    }
    fallback
}

/// 查询某扩展名的预览插件路由（未命中返回 None）。
#[tauri::command]
pub async fn get_preview_route(
    app: AppHandle,
    ext: String,
) -> Result<Option<PreviewRoute>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        find_preview_route(&app, &state, &ext)
    })
    .await
    .map_err(|e| e.to_string())
}

/// 预览产出 HTML 的体积护栏：超过 50MB 拒绝渲染。
const PREVIEW_HTML_MAX_BYTES: u64 = 50 * 1024 * 1024;

/// 预览结果：插件产出的自包含 HTML，前端经沙箱 iframe 展示。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub plugin_id: String,
    pub plugin_name: String,
    pub html: String,
}

/// 用对应预览插件渲染文件：render_preview 动作产出自包含 preview.html。
/// 输出超限拒绝渲染；临时目录用完即清；内容视为不可信，由前端沙箱展示。
#[tauri::command]
pub async fn preview_file_with_plugin(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<PreviewResult, String> {
    let ext = std::path::Path::new(&path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let sources = state.config.read().unwrap().community_sources.clone();
    let (catalog, _) = state.merged_plugin_catalog(&sources);
    let manifest = catalog
        .into_iter()
        .find(|m| {
            path_util::is_safe_plugin_id(&m.id)
                && compatibility_issue(m).is_none()
                && normalized_preview(m).contains(&ext)
                && runtime::is_installed(&app, &m.id)
        })
        .ok_or_else(|| "未安装可预览该格式的插件".to_string())?;
    let (_, dir) =
        runtime::active_plugin(&app, &manifest.id).ok_or_else(|| "插件目录缺失".to_string())?;

    // 每次预览独立临时目录，避免并发预览互相删除 preview.html
    let temp = std::env::temp_dir().join(format!(
        "rustmd-preview-{}-{}",
        manifest.id,
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&temp).map_err(|e| format!("创建临时目录失败: {e}"))?;

    let request = crate::plugins::contract::PluginRequest {
        action: "render_preview".into(),
        input: path.clone(),
        output_dir: temp.to_string_lossy().into_owned(),
        format: None,
        font_dir: None,
        options: serde_json::Value::Null,
    };
    // 生成插件子进程（最长 60s），放后台线程避免阻塞主线程
    let result = tauri::async_runtime::spawn_blocking(move || {
        let outcome = crate::plugins::contract::run_plugin(
            &app,
            &manifest.id,
            &dir,
            &request,
            &[
                "--input".into(),
                path.clone(),
                "--output-dir".into(),
                temp.to_string_lossy().into_owned(),
            ],
            &[],
            Duration::from_secs(60),
            "plugin-progress",
        );
        let result = outcome.and_then(|outcome| {
            let html_path = temp.join("preview.html");
            let html_path = if html_path.exists() {
                html_path
            } else {
                let rel = outcome
                    .output
                    .clone()
                    .ok_or_else(|| "插件未产出 preview.html".to_string())?;
                // 插件返回的 output 视为不可信输入：允许相对路径或位于本次临时目录内的绝对路径
                let p = std::path::PathBuf::from(&rel);
                if p.is_absolute() {
                    let temp_canon = dunce::canonicalize(&temp).unwrap_or_else(|_| temp.clone());
                    let p_canon = dunce::canonicalize(&p)
                        .map_err(|_| "插件返回的预览路径不存在".to_string())?;
                    if !p_canon.starts_with(&temp_canon) {
                        return Err("插件返回的预览路径越界".into());
                    }
                    p_canon
                } else {
                    path_util::resolve_within_base(&temp, &rel)
                        .ok_or_else(|| "插件返回的预览路径越界".to_string())?
                }
            };
            let meta = std::fs::metadata(&html_path).map_err(|e| format!("读取预览元信息失败: {e}"))?;
            if meta.len() > PREVIEW_HTML_MAX_BYTES {
                return Err(format!(
                    "预览文件过大（{}MB），已拒绝渲染",
                    meta.len() / 1024 / 1024
                ));
            }
            let html = std::fs::read_to_string(&html_path).map_err(|e| format!("读取预览失败: {e}"))?;
            Ok(PreviewResult {
                plugin_id: manifest.id.clone(),
                plugin_name: manifest.name.clone(),
                html,
            })
        });
        let _ = std::fs::remove_dir_all(&temp);
        result
    })
    .await
    .map_err(|e| format!("后台任务失败: {e}"))?;
    result
}

#[tauri::command]
pub fn open_output_dir(app: AppHandle, path: String) -> Result<(), String> {
    let p = path_util::normalize_path(&path)?;
    app.opener()
        .open_path(p.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_plugins(app: AppHandle) -> Vec<PluginCard> {
    let state = app.state::<AppState>();
    // 先复制快照并释放读锁，避免社区源网络抓取期间阻塞安装进度写锁
    let installed = state.installed_plugins.read().unwrap().clone();
    let sources: Vec<String> = state.config.read().unwrap().community_sources.clone();
    // 官方清单 + 社区源动态合并（官方优先，同 id 社区条目跳过；拉取失败的源跳过）
    let (all, warnings) = state.merged_plugin_catalog(&sources);
    for w in &warnings {
        eprintln!("{w}");
    }
    group_latest(all)
        .into_iter()
        .map(|(manifest, history)| {
            let source_kind = if manifest.source.is_some() {
                SourceKind::Community
            } else {
                SourceKind::Official
            };
            let compatible = compatibility_issue(&manifest).is_none();
            let status = if !compatible {
                let issue = compatibility_issue(&manifest);
                PluginStatus::Incompatible {
                    reason: issue
                        .map(|i| i.message())
                        .unwrap_or_else(|| "插件与当前环境不兼容".into()),
                }
            } else {
                match installed.items.get(&manifest.id) {
                    Some(PluginStatus::Installed { version, path }) => {
                        if compare_version(&manifest.version, version).is_gt() {
                            PluginStatus::UpdateAvailable {
                                installed: version.clone(),
                                latest: manifest.version.clone(),
                            }
                        } else {
                            PluginStatus::Installed {
                                version: version.clone(),
                                path: path.clone(),
                            }
                        }
                    }
                    Some(other) => other.clone(),
                    None => PluginStatus::NotInstalled,
                }
            };
            PluginCard {
                manifest,
                status,
                compatible,
                history,
                source_kind,
            }
        })
        .collect()
}

/// 已添加的社区插件源（HTTPS index.json 地址）。
#[tauri::command]
pub fn list_plugin_sources(state: State<'_, AppState>) -> Vec<String> {
    state.config.read().unwrap().community_sources.clone()
}

/// 预览社区插件源：抓取并返回清单元信息（不持久化），供「添加源确认页」展示。
#[tauri::command]
pub async fn preview_plugin_source(url: String) -> Result<PluginSourceIndex, String> {
    PluginSourceIndex::fetch(url.trim())
}

/// 添加社区插件源：先抓取验证可达与格式合法，再持久化。
#[tauri::command]
pub async fn add_plugin_source(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<(), String> {
    let url = url.trim().to_string();
    if !url.starts_with("https://") {
        return Err("社区插件源仅允许 HTTPS 地址".into());
    }
    if state
        .config
        .read()
        .unwrap()
        .community_sources
        .iter()
        .any(|u| u == &url)
    {
        return Ok(());
    }
    PluginSourceIndex::fetch(&url)?;
    state
        .config
        .write()
        .unwrap()
        .community_sources
        .push(url.clone());
    state.save_config()?;
    let _ = app;
    Ok(())
}

/// 移除社区插件源。
#[tauri::command]
pub fn remove_plugin_source(state: State<'_, AppState>, url: String) -> Result<(), String> {
    state
        .config
        .write()
        .unwrap()
        .community_sources
        .retain(|u| u != &url);
    state.save_config()?;
    Ok(())
}

/// 指定插件的离线包候选下载地址（镜像 → 官方/社区源 → Gitee），前端引导用户手动下载后离线导入。
/// 官方与社区插件均支持；社区插件的地址从其清单 downloadUrl 推导。
#[tauri::command]
pub async fn plugin_offline_urls(app: AppHandle, id: String) -> Result<Vec<String>, String> {
    let state = app.state::<AppState>();
    let sources: Vec<String> = state.config.read().unwrap().community_sources.clone();
    let (catalog, warnings) = state.merged_plugin_catalog(&sources);
    for w in &warnings {
        eprintln!("{w}");
    }
    let m = catalog
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("未知插件: {id}"))?;
    Ok(download_url_candidates(None, &m))
}

#[tauri::command]
pub fn install_plugin(app: AppHandle, id: String) -> Result<String, String> {
    installer::download_and_install(&app, &id)
}

#[tauri::command]
pub fn uninstall_plugin(app: AppHandle, id: String) -> Result<String, String> {
    installer::uninstall(&app, &id)
}

#[tauri::command]
pub fn update_plugin(app: AppHandle, id: String) -> Result<String, String> {
    installer::download_and_install(&app, &id)
}

#[tauri::command]
pub fn import_plugin_package(
    app: AppHandle,
    package_path: String,
    expected_sha256: Option<String>,
) -> Result<String, String> {
    installer::install_from_package(&app, &package_path, expected_sha256.as_deref())
}

#[tauri::command]
pub fn check_plugin_updates(app: AppHandle) -> Vec<(String, String)> {
    installer::check_updates(&app)
}

#[tauri::command]
pub fn convert_to_md(
    app: AppHandle,
    state: State<'_, AppState>,
    inputs: Vec<String>,
    output_dir: Option<String>,
) -> Result<Vec<ConvertJob>, String> {
    convert::enqueue(&app, &state, inputs, output_dir)
}

#[tauri::command]
pub fn get_convert_jobs(state: State<'_, AppState>) -> Vec<ConvertJob> {
    convert::all_jobs(&state)
}

#[tauri::command]
pub fn cancel_convert(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    Ok(convert::cancel(&app, &state, &id))
}

#[tauri::command]
pub fn retry_convert(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<ConvertJob>, String> {
    Ok(convert::retry(&app, &state, &id))
}

#[tauri::command]
pub async fn check_update() -> UpdateInfo {
    tauri::async_runtime::spawn_blocking(check_for_update)
        .await
        .unwrap_or_else(|_| UpdateInfo {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            latest_version: String::new(),
            available: false,
            download_url: None,
            message: "检查更新失败".into(),
        })
}

#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")) {
        return Err("仅允许打开 http(s) 或 mailto 链接".into());
    }
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn watch_file(app: AppHandle, path: String) -> Result<(), String> {
    watch::watch_file(app, &path)
}

#[tauri::command]
pub fn unwatch_file() {
    watch::unwatch_file();
}

#[tauri::command]
pub fn get_plugin_dir(app: AppHandle, id: String) -> Result<Option<String>, String> {
    Ok(runtime::active_plugin(&app, &id).map(|(_, p)| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn read_file_base64(path: String, mime: Option<String>) -> Result<String, String> {
    let p = path_util::normalize_path(&path)?;
    let bytes = std::fs::read(&p).map_err(|e| format!("读取文件失败: {e}"))?;
    let mime = mime.unwrap_or_else(|| {
        let ext = path_util::extension_lower(&p.to_string_lossy());
        match ext.as_str() {
            "png" => "image/png".to_string(),
            "jpg" | "jpeg" => "image/jpeg".to_string(),
            "gif" => "image/gif".to_string(),
            "webp" => "image/webp".to_string(),
            "svg" => "image/svg+xml".to_string(),
            "bmp" => "image/bmp".to_string(),
            "pdf" => "application/pdf".to_string(),
            _ => "application/octet-stream".to_string(),
        }
    });
    Ok(format!("data:{mime};base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes)))
}

#[tauri::command]
pub fn path_exists(path: String) -> bool {
    path_util::normalize_path(&path)
        .map(|p| p.exists())
        .unwrap_or(false)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathInfo {
    pub exists: bool,
    pub is_dir: bool,
    pub size: u64,
}

#[tauri::command]
pub fn path_info(path: String) -> PathInfo {
    match path_util::normalize_path(&path) {
        Ok(p) => match std::fs::metadata(&p) {
            Ok(m) => PathInfo { exists: true, is_dir: m.is_dir(), size: m.len() },
            Err(_) => PathInfo { exists: false, is_dir: false, size: 0 },
        },
        Err(_) => PathInfo { exists: false, is_dir: false, size: 0 },
    }
}

#[tauri::command]
pub fn get_initial_path(state: State<'_, AppState>) -> Option<String> {
    state.initial_path.lock().unwrap().clone()
}
