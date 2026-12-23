use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub available: bool,
    pub download_url: Option<String>,
    pub message: String,
}

pub fn check_update() -> UpdateInfo {
    let current = env!("CARGO_PKG_VERSION").to_string();
    // 默认更新源：GitHub Releases（可用 RUSTMD_UPDATE_URL 覆盖）
    let url = std::env::var("RUSTMD_UPDATE_URL").unwrap_or_default();
    let url = if url.is_empty() {
        "https://api.github.com/repos/likangcai/rustmd/releases/latest".to_string()
    } else {
        url
    };
    match ureq::get(&url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(4)))
        .build()
        .call()
    {
        Ok(mut resp) => match resp.body_mut().read_to_string() {
            Ok(body) => match serde_json::from_str::<serde_json::Value>(&body) {
                Ok(json) => {
                    // 兼容 GitHub Releases（tag_name）与自定义清单（version）
                    let latest = json
                        .get("tag_name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim_start_matches('v').to_string())
                        .or_else(|| {
                            json.get("version").and_then(|v| v.as_str()).map(|s| s.to_string())
                        })
                        .unwrap_or_else(|| current.clone());
                    let available = compare_semver(&latest, &current);
                    let download_url = json
                        .get("download_url")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| json.get("html_url").and_then(|v| v.as_str()).map(|s| s.to_string()));
                    UpdateInfo {
                        message: if available {
                            format!("发现新版本 {latest}")
                        } else {
                            "已是最新版本".into()
                        },
                        current_version: current,
                        latest_version: latest,
                        available,
                        download_url,
                    }
                }
                Err(_) => UpdateInfo {
                    message: "更新源返回格式无效".into(),
                    current_version: current.clone(),
                    latest_version: current,
                    available: false,
                    download_url: None,
                },
            },
            Err(e) => UpdateInfo {
                message: format!("读取更新信息失败: {e}"),
                current_version: current.clone(),
                latest_version: current,
                available: false,
                download_url: None,
            },
        },
        Err(e) => UpdateInfo {
            message: format!("检查更新失败（离线可用）: {e}"),
            current_version: current.clone(),
            latest_version: current,
            available: false,
            download_url: None,
        },
    }
}

fn compare_semver(a: &str, b: &str) -> bool {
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
            return x > y;
        }
    }
    false
}
