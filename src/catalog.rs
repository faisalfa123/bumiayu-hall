use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::Duration;

pub const DEFAULT_CATALOG_SYNC_URL: &str =
    "https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/catalog.json";
pub const HALL_REPO: &str = "faisalfa123/bumiayu-hall";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CatalogAssets {
    #[serde(default)]
    pub linux_arm64: Vec<String>,
    #[serde(default)]
    pub linux_amd64: Vec<String>,
    #[serde(default)]
    pub windows_amd64: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogAppDef {
    pub slug: String,
    pub name: String,
    pub repo: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_port")]
    pub default_port: u16,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub checksum_asset: Option<String>,
    #[serde(default)]
    pub archive_binary: Option<String>,
    #[serde(default)]
    pub assets: CatalogAssets,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub legacy_units: Vec<String>,
    #[serde(default)]
    pub optional_deps: Vec<String>,
    #[serde(default = "default_true")]
    pub embeddable: bool,
    #[serde(default)]
    pub is_custom: bool,
}

fn default_category() -> String {
    "Aplikasi".to_string()
}

fn default_port() -> u16 {
    8080
}

fn default_color() -> String {
    "#076453".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogManifest {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub apps: Vec<CatalogAppDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseSnapshot {
    pub version: String,
    pub tag_name: String,
    pub html_url: Option<String>,
    pub published_at: Option<String>,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
    pub asset_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyStatus {
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub can_install: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HallUpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: Option<String>,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CatalogCache {
    pub remote_manifest: Option<CatalogManifest>,
    pub releases: HashMap<String, ReleaseSnapshot>,
    pub hall_update: Option<HallUpdateStatus>,
    pub last_synced_unix: Option<u64>,
    pub last_sync_error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

pub fn load_embedded_catalog() -> CatalogManifest {
    let raw = include_str!("../catalog.json");
    serde_json::from_str::<CatalogManifest>(raw).unwrap_or(CatalogManifest {
        schema_version: 2,
        updated_at: String::new(),
        apps: Vec::new(),
    })
}

pub fn merge_catalogs(
    embedded: &CatalogManifest,
    remote: Option<&CatalogManifest>,
    custom: &[CatalogAppDef],
) -> Vec<CatalogAppDef> {
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, CatalogAppDef> = HashMap::new();

    for app in &embedded.apps {
        if !map.contains_key(&app.slug) {
            order.push(app.slug.clone());
        }
        let mut entry = app.clone();
        entry.is_custom = false;
        map.insert(entry.slug.clone(), entry);
    }

    if let Some(rem) = remote {
        for app in &rem.apps {
            if !map.contains_key(&app.slug) {
                order.push(app.slug.clone());
            }
            let mut entry = app.clone();
            entry.is_custom = false;
            map.insert(entry.slug.clone(), entry);
        }
    }

    for app in custom {
        if !map.contains_key(&app.slug) {
            order.push(app.slug.clone());
        }
        let mut entry = app.clone();
        entry.is_custom = true;
        map.insert(entry.slug.clone(), entry);
    }

    order
        .into_iter()
        .filter_map(|slug| map.remove(&slug))
        .collect()
}

pub fn detect_host_arch() -> String {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    match (os, arch) {
        ("linux", "aarch64") => "linux-arm64".to_string(),
        ("linux", "x86_64") => "linux-amd64".to_string(),
        ("windows", "x86_64") => "windows-amd64".to_string(),
        _ => format!("{}-{}", os, arch),
    }
}

pub fn asset_candidates_for_arch<'a>(app: &'a CatalogAppDef, arch: &str) -> &'a [String] {
    match arch {
        "linux-arm64" => &app.assets.linux_arm64,
        "linux-amd64" => &app.assets.linux_amd64,
        "windows-amd64" => &app.assets.windows_amd64,
        _ => &[],
    }
}

pub fn is_arch_compatible(app: &CatalogAppDef, arch: &str) -> bool {
    !asset_candidates_for_arch(app, arch).is_empty()
}

pub fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn compute_sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    bytes_to_hex(digest.as_ref())
}

pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| format!("Gagal membaca file untuk SHA-256: {}", e))?;
    Ok(compute_sha256_bytes(&data))
}

pub fn parse_sha256_for_asset(checksums_content: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim();
    for raw_line in checksums_content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name_raw) = parts.next() else {
            continue;
        };
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let cleaned = name_raw.trim_start_matches('*').trim_start_matches("./");
        let basename = cleaned.rsplit('/').next().unwrap_or(cleaned);
        if cleaned == target || basename == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn parse_version_tuple(raw: &str) -> Option<Vec<u64>> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("latest") {
        return None;
    }
    let core = trimmed.split(['-', '+', ' ']).next().unwrap_or(trimmed);
    let mut nums = Vec::new();
    for seg in core.split('.') {
        if seg.is_empty() || !seg.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        nums.push(seg.parse::<u64>().ok()?);
    }
    if nums.is_empty() {
        None
    } else {
        Some(nums)
    }
}

pub fn normalize_version_label(tag: &str) -> String {
    tag.trim().trim_start_matches(['v', 'V']).to_string()
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let cur = current.trim();
    let lat = latest.trim();
    if lat.is_empty() {
        return false;
    }
    if lat.eq_ignore_ascii_case("latest") {
        return false;
    }
    if cur.is_empty() {
        return true;
    }
    match (parse_version_tuple(cur), parse_version_tuple(lat)) {
        (Some(c), Some(l)) => {
            let max_len = c.len().max(l.len());
            for i in 0..max_len {
                let cv = c.get(i).copied().unwrap_or(0);
                let lv = l.get(i).copied().unwrap_or(0);
                if lv > cv {
                    return true;
                }
                if lv < cv {
                    return false;
                }
            }
            false
        }
        _ => normalize_version_label(cur) != normalize_version_label(lat),
    }
}

fn build_github_client(timeout_secs: u64) -> Client {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("bumiayu-hall/2.2.01")
        .build()
        .unwrap_or_else(|_| Client::new())
}

pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p_bytes = pattern.as_bytes();
    let t_bytes = text.as_bytes();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t_bytes.len() {
        if pi < p_bytes.len()
            && (p_bytes[pi] == t_bytes[ti]
                || p_bytes[pi].eq_ignore_ascii_case(&t_bytes[ti]))
        {
            pi += 1;
            ti += 1;
        } else if pi < p_bytes.len() && p_bytes[pi] == b'*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p_bytes.len() && p_bytes[pi] == b'*' {
        pi += 1;
    }
    pi == p_bytes.len()
}

pub async fn fetch_remote_catalog(url: &str) -> Result<CatalogManifest, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("URL katalog online kosong".to_string());
    }
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("URL katalog online harus diawali http:// atau https://".to_string());
    }
    let client = build_github_client(10);
    let resp = client
        .get(trimmed)
        .send()
        .await
        .map_err(|e| format!("Gagal mengunduh katalog online: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("Katalog online merespons HTTP {}", resp.status()));
    }
    resp.json::<CatalogManifest>()
        .await
        .map_err(|e| format!("Format catalog.json tidak valid: {}", e))
}

fn extract_release_snapshot(
    release: &GithubRelease,
    candidates: &[String],
    checksum_asset: Option<&str>,
) -> ReleaseSnapshot {
    let mut matched: Option<&GithubAsset> = None;
    for cand in candidates {
        if let Some(found) = release
            .assets
            .iter()
            .find(|a| a.name == *cand || wildcard_match(cand, &a.name))
        {
            matched = Some(found);
            break;
        }
    }

    let checksum_url = checksum_asset
        .and_then(|cname| {
            release
                .assets
                .iter()
                .find(|a| a.name == cname || wildcard_match(cname, &a.name))
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case("checksums.txt"))
        })
        .map(|a| a.browser_download_url.clone());

    ReleaseSnapshot {
        version: normalize_version_label(&release.tag_name),
        tag_name: release.tag_name.clone(),
        html_url: release.html_url.clone(),
        published_at: release.published_at.clone(),
        asset_name: matched.map(|a| a.name.clone()),
        download_url: matched.map(|a| a.browser_download_url.clone()),
        checksum_url,
        asset_available: matched.is_some(),
    }
}

pub async fn fetch_github_latest_release(
    repo: &str,
    candidates: &[String],
    checksum_asset: Option<&str>,
) -> Result<ReleaseSnapshot, String> {
    let clean_repo = repo.trim().trim_matches('/');
    if clean_repo.is_empty() || !clean_repo.contains('/') {
        return Err("Format repo harus owner/nama-repo".to_string());
    }
    let client = build_github_client(12);
    let latest_url = format!("https://api.github.com/repos/{}/releases/latest", clean_repo);

    if let Ok(resp) = client.get(&latest_url).send().await {
        if resp.status().is_success() {
            if let Ok(rel) = resp.json::<GithubRelease>().await {
                let snap = extract_release_snapshot(&rel, candidates, checksum_asset);
                if snap.asset_available || !rel.assets.is_empty() {
                    return Ok(snap);
                }
            }
        }
    }

    let list_url = format!(
        "https://api.github.com/repos/{}/releases?per_page=5",
        clean_repo
    );
    let resp = client
        .get(&list_url)
        .send()
        .await
        .map_err(|e| format!("Gagal menghubungi GitHub Releases {}: {}", clean_repo, e))?;
    if !resp.status().is_success() {
        return Err(format!(
            "GitHub API {} merespons HTTP {}",
            clean_repo,
            resp.status()
        ));
    }
    let releases = resp
        .json::<Vec<GithubRelease>>()
        .await
        .map_err(|e| format!("Respon GitHub Releases tidak valid: {}", e))?;

    for rel in releases.iter().filter(|r| !r.draft) {
        let snap = extract_release_snapshot(rel, candidates, checksum_asset);
        if snap.asset_available {
            return Ok(snap);
        }
    }
    if let Some(first) = releases.iter().find(|r| !r.draft) {
        return Ok(extract_release_snapshot(first, candidates, checksum_asset));
    }
    Err(format!("Belum ada rilis publik pada {}", clean_repo))
}

pub fn hall_asset_candidates(arch: &str) -> Vec<String> {
    match arch {
        "linux-arm64" => vec!["bumiayu-hall-linux-arm64".to_string()],
        "linux-amd64" => vec!["bumiayu-hall-linux-amd64".to_string()],
        "windows-amd64" => vec!["bumiayu-hall-windows-amd64.exe".to_string()],
        _ => Vec::new(),
    }
}

pub async fn fetch_hall_update_status(current_version: &str, arch: &str) -> HallUpdateStatus {
    let candidates = hall_asset_candidates(arch);
    match fetch_github_latest_release(HALL_REPO, &candidates, Some("checksums.txt")).await {
        Ok(snap) => {
            let update_available = is_newer_version(current_version, &snap.version);
            HallUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: Some(snap.version),
                update_available,
                release_url: snap.html_url,
                asset_name: snap.asset_name,
                download_url: snap.download_url,
                checksum_url: snap.checksum_url,
                last_error: None,
            }
        }
        Err(err) => HallUpdateStatus {
            current_version: current_version.to_string(),
            latest_version: None,
            update_available: false,
            release_url: None,
            asset_name: None,
            download_url: None,
            checksum_url: None,
            last_error: Some(err),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedded_catalog_contains_official_apps() {
        let cat = load_embedded_catalog();
        assert_eq!(cat.schema_version, 2);
        assert_eq!(cat.apps.len(), 11);
        let slugs: Vec<&str> = cat.apps.iter().map(|a| a.slug.as_str()).collect();
        for required in [
            "senandung",
            "bugar",
            "dompetmungil",
            "filebrowser",
            "memos",
            "homebox",
            "syncthing",
            "beszel",
            "gotify",
            "fusion",
            "9router-go",
        ] {
            assert!(slugs.contains(&required), "missing catalog app {required}");
        }
    }

    #[test]
    fn test_wildcard_match_release_assets() {
        assert!(wildcard_match("memos_*_linux_arm64.tar.gz", "memos_26.11.3_linux_arm64.tar.gz"));
        assert!(wildcard_match("syncthing-linux-arm64-*.tar.gz", "syncthing-linux-arm64-v2.2.0.tar.gz"));
        assert!(wildcard_match("*checksums.txt", "filebrowser_2.63.23_checksums.txt"));
        assert!(wildcard_match("sha256sum.txt*", "sha256sum.txt.asc"));
        assert!(!wildcard_match("memos_*_linux_arm64.tar.gz", "memos_26.11.3_linux_amd64.tar.gz"));
    }

    #[test]
    fn test_arch_compatibility_bugar_arm64_only() {
        let cat = load_embedded_catalog();
        let bugar = cat.apps.iter().find(|a| a.slug == "bugar").unwrap();
        assert!(is_arch_compatible(bugar, "linux-arm64"));
        assert!(!is_arch_compatible(bugar, "linux-amd64"));

        let senandung = cat.apps.iter().find(|a| a.slug == "senandung").unwrap();
        assert!(is_arch_compatible(senandung, "linux-arm64"));
        assert!(is_arch_compatible(senandung, "linux-amd64"));
    }

    #[test]
    fn test_parse_sha256_formats() {
        let hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let content = format!(
            "# comment\n{}  senandung-linux-arm64\n{} *./dist/bugar-linux-arm64\n",
            hash.to_uppercase(),
            hash
        );
        assert_eq!(
            parse_sha256_for_asset(&content, "senandung-linux-arm64").as_deref(),
            Some(hash)
        );
        assert_eq!(
            parse_sha256_for_asset(&content, "bugar-linux-arm64").as_deref(),
            Some(hash)
        );
        assert_eq!(parse_sha256_for_asset(&content, "missing-bin"), None);
    }

    #[test]
    fn test_compute_sha256_known_vector() {
        assert_eq!(
            compute_sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_is_newer_version_variants() {
        assert!(is_newer_version("1.0.00", "2.0.00"));
        assert!(is_newer_version("v0.11.00", "v1.0.00"));
        assert!(is_newer_version("3.3.0", "v3.4.0"));
        assert!(!is_newer_version("2.0.00", "2.0.00"));
        assert!(!is_newer_version("2.0.00", "1.9.99"));
        assert!(!is_newer_version("2.1.1", "latest"));
    }

    #[test]
    fn test_merge_catalogs_custom_override() {
        let embedded = load_embedded_catalog();
        let custom = vec![CatalogAppDef {
            slug: "notes".to_string(),
            name: "Catatan".to_string(),
            repo: "user/notes".to_string(),
            description: "Catatan rumah".to_string(),
            category: "Utilitas".to_string(),
            default_port: 9001,
            color: "#076453".to_string(),
            checksum_asset: None,
            archive_binary: None,
            assets: CatalogAssets {
                linux_arm64: vec!["notes-arm64".to_string()],
                linux_amd64: vec!["notes-amd64".to_string()],
                windows_amd64: vec![],
            },
            args: vec![],
            env: BTreeMap::new(),
            legacy_units: vec![],
            optional_deps: vec![],
            embeddable: true,
            is_custom: true,
        }];
        let merged = merge_catalogs(&embedded, None, &custom);
        assert_eq!(merged.len(), 12);
        assert!(merged.iter().any(|a| a.slug == "notes" && a.is_custom));
    }
}
