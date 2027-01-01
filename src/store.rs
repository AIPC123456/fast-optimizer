//! Komi 开源软件商店：浏览 GitHub/Codeberg 开发者发布的开源 Windows 应用，一键打开安装包下载。

use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct KomiRepo {
    #[serde(default)]
    pub full_name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub stargazers_count: u64,
    #[serde(default)]
    pub forks_count: u64,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub platform_releases: Option<PlatformReleases>,
    #[serde(default)]
    pub release_recency_text: Option<String>,
    #[serde(default)]
    pub download_count: u64,
}

#[derive(Deserialize, Clone, Default)]
pub struct PlatformReleases {
    #[serde(default)]
    pub windows: Option<ReleaseTag>,
}

#[derive(Deserialize, Clone, Default)]
pub struct ReleaseTag {
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub published_at: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

const RAW: &str = "https://raw.githubusercontent.com/komi-store/komi-store-backend-data/main/cached-data/most-popular/windows.json";
const EMBEDDED: &str = include_str!("../assets/komi-windows.json");

fn fetch_text(url: &str) -> Option<String> {
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(3)))
        .timeout_per_call(Some(Duration::from_secs(4)))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let res = agent.get(url)
        .header("User-Agent", "FastOptimizer/5.0")
        .call()
        .ok()?;
    Some(res.into_body().read_to_string().ok()?)
}

fn parse(text: &str) -> Vec<KomiRepo> {
    let root: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let repos = root.get("repositories").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    repos.into_iter().filter_map(|v| serde_json::from_value::<KomiRepo>(v).ok()).collect()
}

/// 内置离线目录（启动时使用，避免联网阻塞界面）。
pub fn embedded() -> Vec<KomiRepo> {
    parse(EMBEDDED)
}

/// 联网拉取目录；全部代理都失败时返回 None（由界面提示并回退离线目录）。
pub fn fetch_catalog() -> Option<Vec<KomiRepo>> {
    let proxies = [
        RAW.to_string(),
        format!("https://gh-proxy.com/{RAW}"),
        format!("https://ghfast.top/{RAW}"),
    ];
    for url in proxies {
        if let Some(text) = fetch_text(&url) {
            let list = parse(&text);
            if !list.is_empty() { return Some(list); }
        }
    }
    None
}

/// 拉取目录；网络失败时回退到内置离线目录。
pub fn load_catalog() -> Vec<KomiRepo> {
    fetch_catalog().unwrap_or_else(parse_embedded)
}

fn parse_embedded() -> Vec<KomiRepo> {
    parse(EMBEDDED)
}

/// 取某仓库最新发布的 Windows 安装包资产。
pub fn fetch_assets(full: &str, tag: &str) -> Vec<Asset> {
    let url = format!("https://api.github.com/repos/{}/releases/tags/{}", full, tag);
    let Some(text) = fetch_text(&url) else { return Vec::new() };
    let root: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let arr = root.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    arr.into_iter().filter_map(|v| serde_json::from_value::<Asset>(v).ok()).collect()
}

/// 优先返回 Windows 安装包（exe/msi/msix/zip），其余资产排在后面。
pub fn pick_windows_asset(assets: &[Asset]) -> Option<Asset> {
    let win = assets.iter().find(|a| {
        let n = a.name.to_lowercase();
        (n.ends_with(".exe") || n.ends_with(".msi") || n.ends_with(".msix") || n.ends_with(".msixbundle") || n.ends_with(".zip"))
            && !n.contains("sha") && !n.contains("checksum")
    });
    win.cloned().or_else(|| assets.first().cloned())
}
