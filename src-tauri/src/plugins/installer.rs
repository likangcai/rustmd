use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};

use crate::plugins::manifest::{
    builtin_catalog, compare_version, current_platform, download_url_candidates, PluginIssue,
    PluginManifest, PluginSourceIndex, PluginStatus, PLUGIN_API_VERSION,
};
use crate::plugins::runtime;

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn find_manifest(catalog: &[PluginManifest], id: &str) -> Result<PluginManifest, String> {
    catalog
        .iter()
        .find(|m| m.id == id)
        .cloned()
        .ok_or_else(|| format!("未知插件: {id}"))
}

pub fn verify_compatibility(manifest: &PluginManifest) -> Result<(), PluginIssue> {
    if manifest.api_version != PLUGIN_API_VERSION {
        return Err(PluginIssue::ApiVersionMismatch {
            required: manifest.api_version,
            host: PLUGIN_API_VERSION,
        });
    }
    if !manifest
        .platforms
        .iter()
        .any(|p| p == "any" || p == current_platform())
    {
        return Err(PluginIssue::PlatformUnsupported {
            supported: manifest.platforms.clone(),
            current: current_platform().into(),
        });
    }
    Ok(())
}

/// 纯安装核心：校验 + 解压到临时目录 + 原子重命名。与 AppHandle 解耦，便于集成测试。
/// 失败时清理临时目录，保证不会破坏已有安装。
pub fn install_package_to_base(
    package_path: &str,
    expected_sha256: Option<&str>,
    plugins_root: &Path,
    catalog: &[PluginManifest],
) -> Result<(PluginManifest, std::path::PathBuf), String> {
    let pkg = crate::io::path::normalize_path(package_path)?;
    let digest = sha256_file(&pkg)?;
    if let Some(expected) = expected_sha256 {
        if !expected.is_empty() && !expected.eq_ignore_ascii_case(&digest) {
            return Err("插件包 SHA256 校验失败".into());
        }
    }
    let file = std::fs::File::open(&pkg).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解压插件包失败: {e}"))?;
    let mut manifest_str = None;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if name == "manifest.json" || name.ends_with("/manifest.json") {
            let mut s = String::new();
            entry
                .read_to_string(&mut s)
                .map_err(|e| format!("读取插件清单失败: {e}"))?;
            manifest_str = Some(s);
            break;
        }
    }
    let manifest_str = manifest_str.ok_or_else(|| "插件包缺少 manifest.json".to_string())?;
    let manifest: PluginManifest =
        serde_json::from_str(&manifest_str).map_err(|e| format!("解析插件清单失败: {e}"))?;
    if !crate::io::path::is_safe_plugin_id(&manifest.id) {
        return Err(format!("插件清单中的 id 非法: {}", manifest.id));
    }
    if manifest.version.is_empty()
        || !manifest.version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err(format!("插件清单中的 version 非法: {}", manifest.version));
    }
    verify_compatibility(&manifest).map_err(|i| i.message())?;

    // If catalog declares a sha256, enforce it.
    if let Ok(catalog_manifest) = find_manifest(catalog, &manifest.id) {
        if !catalog_manifest.sha256.is_empty()
            && !catalog_manifest.sha256.eq_ignore_ascii_case(&digest)
        {
            return Err("插件包哈希与官方清单不一致".into());
        }
    }

    let safe_id: String = manifest.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    let safe_ver: String = manifest
        .version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    let target = plugins_root.join(safe_id).join(safe_ver);
    let temp = target.with_extension("tmp");
    if temp.exists() {
        std::fs::remove_dir_all(&temp).map_err(|e| e.to_string())?;
    }
    let extract = (|| -> Result<(), String> {
        std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
        let temp_canon = dunce::canonicalize(&temp).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let rel = entry.name().replace('\\', "/");
            if rel.starts_with('/') || rel.contains("..") || rel.contains(':') {
                return Err("插件包包含非法路径".into());
            }
            // 逐项做包含校验，杜绝 Windows 盘符绝对路径与符号链接越界（Zip Slip）
            let out = crate::io::path::resolve_within_base(&temp_canon, &rel)
                .ok_or_else(|| "插件包包含非法路径".to_string())?;
            if entry.is_dir() {
                std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut w).map_err(|e| e.to_string())?;
            }
        }
        // 校验 plugin.json（v2 契约）若存在
        crate::plugins::contract::load_descriptor(&temp)?;
        Ok(())
    })();
    if let Err(e) = extract {
        let _ = std::fs::remove_dir_all(&temp);
        return Err(e);
    }
    if target.exists() {
        std::fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&temp, &target).map_err(|e| format!("原子安装失败: {e}"))?;
    Ok((manifest, target))
}

/// Install a verified plugin package (.zip) containing manifest.json + payload.
pub fn install_from_package(
    app: &AppHandle,
    package_path: &str,
    expected_sha256: Option<&str>,
) -> Result<String, String> {
    let root = runtime::plugins_root(app)?;
    let (manifest, target) =
        install_package_to_base(package_path, expected_sha256, &root, &builtin_catalog())?;

    let state = app.state::<crate::state::AppState>();
    state.set_plugin_status(
        app,
        &manifest.id,
        PluginStatus::Installed {
            version: manifest.version.clone(),
            path: target.to_string_lossy().to_string(),
        },
    );
    let _ = app.emit(
        "plugin-installed",
        serde_json::json!({ "id": manifest.id, "version": manifest.version }),
    );
    Ok(format!("{} v{} 安装成功", manifest.name, manifest.version))
}

/// 官方清单 + 各社区源动态合并（同 id 冲突策略：官方优先，社区同 id 条目跳过并告警）。
/// 社区源拉取失败时跳过该源（不影响官方源可用性）。
/// 返回 (合并目录, 告警信息列表)。
pub fn plugin_catalog_with_sources(sources: &[String]) -> (Vec<PluginManifest>, Vec<String>) {
    let mut all = builtin_catalog();
    let official_ids: std::collections::HashSet<String> =
        all.iter().map(|m| m.id.clone()).collect();
    let mut warnings = Vec::new();
    for url in sources {
        match PluginSourceIndex::fetch(url) {
            Ok(idx) => {
                for m in idx.plugins {
                    if official_ids.contains(&m.id) {
                        warnings.push(format!(
                            "社区源 {url} 的插件 {} 与官方插件 id 冲突，已跳过",
                            m.id
                        ));
                        continue;
                    }
                    all.push(m);
                }
            }
            Err(e) => {
                warnings.push(format!("社区源 {url} 拉取失败: {e}"));
                eprintln!("社区源 {url} 拉取失败: {e}");
            }
        }
    }
    (all, warnings)
}

/// 下载临时文件守卫：任何成功/失败/提前返回路径都会清理，避免磁盘泄漏。
struct TempFileGuard(std::path::PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn download_and_install(app: &AppHandle, id: &str) -> Result<String, String> {
    if !crate::io::path::is_safe_plugin_id(id) {
        return Err(format!("插件 id 非法: {id}"));
    }
    let state = app.state::<crate::state::AppState>();
    // 官方清单 + 社区源动态合并（社区源拉取失败时跳过，不影响官方源安装）
    let sources: Vec<String> = state.config.read().unwrap().community_sources.clone();
    let (catalog, _warnings) = state.merged_plugin_catalog(&sources);
    let manifest = find_manifest(&catalog, id)?;
    // 社区插件必须提供 SHA256 才允许在线安装（离线导入同样走哈希校验）
    if manifest.source.is_some() && manifest.sha256.is_empty() {
        return Err("社区插件包未提供 SHA256，无法校验完整性，已拒绝安装".into());
    }
    verify_compatibility(&manifest).map_err(|i| i.message())?;
    if !manifest.download_url.starts_with("https://") {
        return Err("插件下载仅允许 HTTPS".into());
    }
    let state = app.state::<crate::state::AppState>();
    state.set_plugin_status(app, id, PluginStatus::Downloading { progress: 0 });

    let result = (|| -> Result<String, String> {
        // 多源下载：自定义镜像（若配置）→ GitHub 官方源 → Gitee 镜像回退，
        // 任一源返回 2xx 即采用；404/网络错误自动尝试下一源
        let mirror = state.config.read().unwrap().plugin_mirror.clone();
        let candidates = download_url_candidates(mirror.as_deref(), &manifest);
        let mut last_err = String::new();
        let mut resp = None;
        for url in &candidates {
            match ureq::get(url)
                .config()
                .timeout_global(Some(std::time::Duration::from_secs(120)))
                .build()
                .call()
            {
                Ok(r) if r.status().is_success() => {
                    resp = Some(r);
                    break;
                }
                Ok(r) => {
                    last_err = format!("{url} -> HTTP {}", r.status());
                }
                // 404：该源没有此插件包（未发布或仓库未公开），换下一源
                Err(ureq::Error::StatusCode(404)) => {
                    last_err = format!("{url} -> HTTP 404");
                }
                Err(e) => {
                    last_err = format!("{url} -> {e}");
                }
            }
        }
        let mut resp = resp.ok_or_else(|| {
            format!(
                "全部下载源均失败（{last_err}）：请使用插件管理页「导入离线包」导入本地插件包，或检查网络后重试"
            )
        })?;
        let tmp = std::env::temp_dir().join(format!("rustmd-plugin-{id}-{}.tmp", uuid::Uuid::new_v4()));
        let _guard = TempFileGuard(tmp.clone());
        let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut buf = [0u8; 32 * 1024];
        let mut downloaded = 0u64;
        let mut reader = resp.body_mut().as_reader();
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            std::io::Write::write_all(&mut file, &buf[..n]).map_err(|e| e.to_string())?;
            downloaded += n as u64;
            let progress = ((downloaded * 100) / manifest.size_bytes.max(1)).min(99) as u8;
            state.set_plugin_status(app, id, PluginStatus::Downloading { progress });
            let _ = app.emit(
                "plugin-progress",
                serde_json::json!({ "id": id, "progress": progress }),
            );
        }
        drop(file);
        state.set_plugin_status(app, id, PluginStatus::Verifying);
        let digest = sha256_file(&tmp)?;
        if !manifest.sha256.is_empty() && !manifest.sha256.eq_ignore_ascii_case(&digest) {
            return Err("下载包 SHA256 校验失败".into());
        }
        let tmp_str = tmp.to_string_lossy().to_string();
        install_from_package(app, &tmp_str, None)
    })();

    if let Err(e) = &result {
        state.set_plugin_status(
            app,
            id,
            PluginStatus::Failed {
                message: e.clone(),
            },
        );
        let _ = app.emit("plugin-failed", serde_json::json!({ "id": id, "message": e }));
    }
    result
}

pub fn uninstall(app: &AppHandle, id: &str) -> Result<String, String> {
    if !crate::io::path::is_safe_plugin_id(id) {
        return Err(format!("插件 id 非法: {id}"));
    }
    let state = app.state::<crate::state::AppState>();
    let version = runtime::installed_version(app, id);
    if let Some(v) = version {
        if let Ok(dir) = runtime::plugin_dir(app, id, &v) {
            if dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|e| format!("卸载失败: {e}"))?;
            }
        }
    }
    // 仅允许删除 plugins_root 下经白名单校验的插件目录，防路径穿越
    let root = runtime::plugins_root(app)?.join(id);
    if root.exists() {
        std::fs::remove_dir_all(&root).ok();
    }
    state.set_plugin_status(app, id, PluginStatus::NotInstalled);
    let _ = app.emit("plugin-uninstalled", serde_json::json!({ "id": id }));
    Ok(format!("插件 {id} 已卸载，功能已降级为主包默认"))
}

pub fn check_updates(app: &AppHandle) -> Vec<(String, String)> {
    let mut updates = Vec::new();
    // 官方清单 + 社区源动态合并（官方优先），社区插件同样参与更新检测
    let state = app.state::<crate::state::AppState>();
    let sources: Vec<String> = state.config.read().unwrap().community_sources.clone();
    let (catalog, warnings) = state.merged_plugin_catalog(&sources);
    for w in &warnings {
        eprintln!("{w}");
    }
    for item in &catalog {
        if let Some(installed) = runtime::installed_version(app, &item.id) {
            if compare_version(&item.version, &installed).is_gt() {
                let state = app.state::<crate::state::AppState>();
                state.set_plugin_status(
                    app,
                    &item.id,
                    PluginStatus::UpdateAvailable {
                        installed: installed.clone(),
                        latest: item.version.clone(),
                    },
                );
                updates.push((item.id.clone(), item.version.clone()));
            }
        }
    }
    updates
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_manifest(id: &str, version: &str, api_version: u32) -> String {
        serde_json::json!({
            "id": id,
            "name": "Test Plugin",
            "description": "desc",
            "category": "export",
            "version": version,
            "apiVersion": api_version,
            "platforms": ["windows", "macos", "linux"],
            "downloadUrl": "https://example.com/p.zip",
            "sizeBytes": 100,
            "installedSizeBytes": 200,
            "sha256": "",
            "license": "MIT"
        })
        .to_string()
    }

    fn make_zip(path: &std::path::Path, entries: &[(&str, &str)]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, content) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn sha256_mismatch_rejects_and_keeps_existing_install() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugins");
        let target = root.join("demo_test").join("0.1.0");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("sentinel.txt"), "keep").unwrap();

        let pkg = dir.path().join("p.zip");
        make_zip(&pkg, &[("manifest.json", &make_manifest("demo_test", "0.1.0", PLUGIN_API_VERSION))]);

        let err = install_package_to_base(
            pkg.to_str().unwrap(),
            Some("0000000000000000000000000000000000000000000000000000000000000000"),
            &root,
            &[],
        );
        assert!(err.is_err());
        assert!(target.join("sentinel.txt").exists(), "已有安装不应被破坏");
        assert!(!target.with_extension("tmp").exists(), "临时目录应被清理");
    }

    #[test]
    fn path_traversal_rejected_with_rollback() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugins");
        let pkg = dir.path().join("p.zip");
        make_zip(
            &pkg,
            &[
                ("manifest.json", &make_manifest("evil_test", "0.1.0", PLUGIN_API_VERSION)),
                ("../escape.txt", "bad"),
            ],
        );
        assert!(install_package_to_base(pkg.to_str().unwrap(), None, &root, &[]).is_err());
        assert!(!root.join("evil_test").join("0.1.0.tmp").exists());
        assert!(!dir.path().join("escape.txt").exists());
    }

    #[test]
    fn incompatible_api_version_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugins");
        let pkg = dir.path().join("p.zip");
        make_zip(&pkg, &[("manifest.json", &make_manifest("old_test", "0.1.0", PLUGIN_API_VERSION + 9))]);
        assert!(install_package_to_base(pkg.to_str().unwrap(), None, &root, &[]).is_err());
        assert!(!root.join("old_test").exists());
    }

    #[test]
    fn valid_package_installs_atomically_and_updates_existing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugins");
        let pkg = dir.path().join("p.zip");
        let manifest = make_manifest("good_test", "0.1.0", PLUGIN_API_VERSION);
        let descriptor = r#"{"protocolVersion":2,"entry":"run.sh","capabilities":["export_typst"]}"#;
        make_zip(
            &pkg,
            &[
                ("manifest.json", &manifest),
                ("plugin.json", descriptor),
                ("run.sh", "#!/bin/sh\necho ok\n"),
            ],
        );
        let (m, target) = install_package_to_base(pkg.to_str().unwrap(), None, &root, &[]).unwrap();
        assert_eq!(m.id, "good_test");
        assert!(target.join("run.sh").exists());
        assert!(target.join("plugin.json").exists());
        assert!(!target.with_extension("tmp").exists());

        // 重新安装同版本（模拟原子升级/覆盖），内容应更新且无残留 tmp
        make_zip(
            &pkg,
            &[
                ("manifest.json", &manifest),
                ("plugin.json", descriptor),
                ("run.sh", "#!/bin/sh\necho updated\n"),
            ],
        );
        install_package_to_base(pkg.to_str().unwrap(), None, &root, &[]).unwrap();
        let content = std::fs::read_to_string(target.join("run.sh")).unwrap();
        assert!(content.contains("updated"));
        assert!(!target.with_extension("tmp").exists());
    }

    #[test]
    fn invalid_descriptor_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugins");
        let pkg = dir.path().join("p.zip");
        make_zip(
            &pkg,
            &[
                ("manifest.json", &make_manifest("bad_desc", "0.1.0", PLUGIN_API_VERSION)),
                ("plugin.json", r#"{"protocolVersion":99,"entry":"run.sh"}"#),
            ],
        );
        assert!(install_package_to_base(pkg.to_str().unwrap(), None, &root, &[]).is_err());
        assert!(!root.join("bad_desc").join("0.1.0").exists());
        assert!(!root.join("bad_desc").join("0.1.0.tmp").exists());
    }
}

#[cfg(test)]
mod manifest_shape_tests {
    use super::*;

    /// 回归：pack.mjs 生成的 zip 内 manifest.json 必须能被 PluginManifest 反序列化。
    /// 曾因缺少 sizeBytes/installedSizeBytes 字段导致离线导入报
    /// "missing field `sizeBytes`"。
    #[test]
    fn packed_manifest_json_deserializes() {
        let json = r#"{
          "id": "convert_md",
          "name": "文件转 MD 引擎",
          "description": "Word(.docx) / EPUB / HTML → Markdown",
          "category": "文件转换",
          "version": "0.1.1",
          "apiVersion": 1,
          "platforms": ["windows"],
          "downloadUrl": "https://github.com/likangcai/rustmd/releases/download/plugins/convert-md-v0.1.1/convert_md.zip",
          "sizeBytes": 261874,
          "installedSizeBytes": 491008,
          "sha256": "",
          "license": "MIT"
        }"#;
        let manifest: PluginManifest = serde_json::from_str(json).expect("pack.mjs 的 manifest.json 必须可解析");
        assert_eq!(manifest.id, "convert_md");
        assert_eq!(manifest.version, "0.1.1");
    }

    #[test]
    fn packed_manifest_without_size_bytes_is_rejected_with_clear_error() {
        let json = r#"{
          "id": "convert_md",
          "name": "文件转 MD 引擎",
          "description": "缺 sizeBytes 的历史缺陷包",
          "category": "文件转换",
          "version": "0.1.1",
          "apiVersion": 1,
          "platforms": ["windows"],
          "downloadUrl": "",
          "license": "MIT"
        }"#;
        let err = match serde_json::from_str::<PluginManifest>(json) {
            Ok(_) => panic!("缺少 sizeBytes 的清单不应解析成功"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("sizeBytes"), "错误信息应指向缺失字段: {err}");
    }

    #[test]
    fn download_url_candidates_order_and_fallback() {
        use crate::plugins::manifest::download_url_candidates;
        let manifest: PluginManifest = serde_json::from_str(
            r#"{
          "id": "demo",
          "name": "Demo",
          "description": "desc",
          "category": "export",
          "version": "0.1.0",
          "apiVersion": 1,
          "platforms": ["windows"],
          "downloadUrl": "https://example.com/p.zip",
          "sizeBytes": 1,
          "installedSizeBytes": 1,
          "sha256": "",
          "license": "MIT"
        }"#,
        )
        .unwrap();
        // 自定义镜像优先，其次官方 GitHub 源，最后 Gitee 镜像回退
        let urls = download_url_candidates(
            Some("https://mirror.example.com/plugins"),
            &manifest,
        );
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[0], "https://mirror.example.com/plugins/p.zip");
        assert_eq!(urls[1], "https://example.com/p.zip");
        assert!(urls[2].starts_with("https://gitee.com/yingzi_shadow/rustmd/releases/download/plugins/p.zip"));
        // 未配置镜像时只有官方源 + Gitee 回退
        let urls = download_url_candidates(None, &manifest);
        assert_eq!(urls.len(), 2);
        // 非法镜像（非 HTTPS）被丢弃
        let urls = download_url_candidates(Some("http://insecure"), &manifest);
        assert_eq!(urls.len(), 2);
    }
}
