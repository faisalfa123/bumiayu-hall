use futures_util::future::join_all;
use reqwest::{Client, Url};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

pub const MAX_ICON_BYTES: usize = 512 * 1024;
pub const MAX_HTML_BYTES: usize = 512 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;
pub const ICON_TTL_SECS: u64 = 24 * 3600;
pub const FETCH_TIMEOUT_SECS: u64 = 3;

#[derive(Clone, Debug)]
pub struct CachedIcon {
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub fetched_at_unix: u64,
}

pub struct IconStore {
    dir: PathBuf,
    memory: RwLock<HashMap<String, CachedIcon>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlLink {
    pub rel: String,
    pub href: String,
    pub mime_type: String,
    pub sizes: String,
}

#[derive(Debug, Deserialize)]
struct WebManifest {
    #[serde(default)]
    icons: Vec<WebManifestIcon>,
}

#[derive(Debug, Deserialize)]
struct WebManifestIcon {
    src: String,
    #[serde(default)]
    sizes: Option<String>,
    #[serde(rename = "type", default)]
    mime_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconCandidate {
    DataUri(String),
    HttpUrl(Url),
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn sanitize_slug(slug: &str) -> Option<String> {
    if slug.is_empty() || slug.len() > 128 {
        return None;
    }
    if slug
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Some(slug.to_string())
    } else {
        None
    }
}

impl IconStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            memory: RwLock::new(HashMap::new()),
        }
    }

    fn paths_for(&self, safe_slug: &str) -> (PathBuf, PathBuf) {
        (
            self.dir.join(format!("{}.bin", safe_slug)),
            self.dir.join(format!("{}.meta", safe_slug)),
        )
    }

    fn load_from_disk(&self, safe_slug: &str) -> Option<CachedIcon> {
        let (bin_path, meta_path) = self.paths_for(safe_slug);
        let meta = fs::read_to_string(&meta_path).ok()?;
        let mut lines = meta.lines();
        let content_type = lines.next()?.trim().to_string();
        let fetched_at_unix = lines.next()?.trim().parse::<u64>().ok()?;
        let bytes = fs::read(&bin_path).ok()?;
        if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES || content_type.is_empty() {
            return None;
        }
        Some(CachedIcon {
            bytes,
            content_type,
            fetched_at_unix,
        })
    }

    fn save_to_disk(&self, safe_slug: &str, icon: &CachedIcon) {
        if let Err(e) = fs::create_dir_all(&self.dir) {
            tracing::warn!("Gagal membuat direktori cache ikon {:?}: {}", self.dir, e);
            return;
        }
        let (bin_path, meta_path) = self.paths_for(safe_slug);
        if let Err(e) = fs::write(&bin_path, &icon.bytes) {
            tracing::warn!("Gagal menulis cache ikon {:?}: {}", bin_path, e);
            return;
        }
        let meta = format!("{}\n{}\n", icon.content_type, icon.fetched_at_unix);
        if let Err(e) = fs::write(&meta_path, meta) {
            tracing::warn!("Gagal menulis metadata ikon {:?}: {}", meta_path, e);
        }
    }

    pub async fn has_cached(&self, slug: &str) -> bool {
        let Some(safe_slug) = sanitize_slug(slug) else {
            return false;
        };
        {
            let mem = self.memory.read().await;
            if mem.contains_key(&safe_slug) {
                return true;
            }
        }
        let (bin_path, meta_path) = self.paths_for(&safe_slug);
        bin_path.exists() && meta_path.exists()
    }

    pub async fn get_or_fetch(
        &self,
        slug: &str,
        target_url: &str,
        insecure_tls: bool,
        force_refresh: bool,
    ) -> Option<CachedIcon> {
        let safe_slug = sanitize_slug(slug)?;
        let now = now_unix();
        let mut stale_fallback: Option<CachedIcon> = None;

        if !force_refresh {
            {
                let mem = self.memory.read().await;
                if let Some(cached) = mem.get(&safe_slug) {
                    if now.saturating_sub(cached.fetched_at_unix) <= ICON_TTL_SECS {
                        return Some(cached.clone());
                    }
                    stale_fallback = Some(cached.clone());
                }
            }

            if stale_fallback.is_none() {
                if let Some(disk_cached) = self.load_from_disk(&safe_slug) {
                    {
                        let mut mem = self.memory.write().await;
                        mem.insert(safe_slug.clone(), disk_cached.clone());
                    }
                    if now.saturating_sub(disk_cached.fetched_at_unix) <= ICON_TTL_SECS {
                        return Some(disk_cached);
                    }
                    stale_fallback = Some(disk_cached);
                }
            }
        }

        match extract_app_icon(target_url, insecure_tls).await {
            Some((bytes, content_type)) => {
                let icon = CachedIcon {
                    bytes,
                    content_type,
                    fetched_at_unix: now_unix(),
                };
                {
                    let mut mem = self.memory.write().await;
                    mem.insert(safe_slug.clone(), icon.clone());
                }
                self.save_to_disk(&safe_slug, &icon);
                Some(icon)
            }
            None => stale_fallback,
        }
    }

    pub async fn clear_all(&self) {
        {
            let mut mem = self.memory.write().await;
            mem.clear();
        }
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ext == "bin" || ext == "meta" {
                        let _ = fs::remove_file(path);
                    }
                }
            }
        }
    }

    pub async fn prefetch_missing(
        &self,
        tiles: &[crate::config::TileItem],
        insecure_tls: bool,
    ) {
        let mut futures = Vec::new();
        for tile in tiles {
            if tile
                .icon_url
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
            {
                continue;
            }
            if self.has_cached(&tile.slug).await {
                continue;
            }
            let slug = tile.slug.clone();
            let target_url = tile.target_url.clone();
            futures.push(async move {
                let _ = self.get_or_fetch(&slug, &target_url, insecure_tls, false).await;
            });
        }
        if !futures.is_empty() {
            join_all(futures).await;
        }
    }
}

pub fn is_same_origin(base: &Url, candidate: &Url) -> bool {
    if !matches!(candidate.scheme(), "http" | "https") {
        return false;
    }
    base.scheme().eq_ignore_ascii_case(candidate.scheme())
        && base.host_str().map(|h| h.to_ascii_lowercase())
            == candidate.host_str().map(|h| h.to_ascii_lowercase())
        && base.port_or_known_default() == candidate.port_or_known_default()
}

fn build_icon_client(base: &Url, insecure_tls: bool) -> Client {
    let host = base.host_str().unwrap_or("");
    let is_local = host == "127.0.0.1" || host == "localhost" || host == "::1";
    let base_origin = base.clone();

    Client::builder()
        .danger_accept_invalid_certs(is_local || insecure_tls)
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 3 {
                return attempt.stop();
            }
            if is_same_origin(&base_origin, attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .unwrap_or_else(|_| Client::new())
}

async fn read_bounded(mut resp: reqwest::Response, max_bytes: usize, allow_truncate: bool) -> Option<Vec<u8>> {
    if let Some(len) = resp.content_length() {
        if !allow_truncate && (len as usize) > max_bytes {
            return None;
        }
    }
    let mut buf = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        if buf.len() + chunk.len() > max_bytes {
            if allow_truncate {
                let take = max_bytes.saturating_sub(buf.len());
                buf.extend_from_slice(&chunk[..take]);
                break;
            } else {
                return None;
            }
        }
        buf.extend_from_slice(&chunk);
    }
    Some(buf)
}

fn decode_html_entities_basic(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

pub fn parse_html_links(html: &str) -> Vec<HtmlLink> {
    let mut links = Vec::new();
    let bytes = html.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            let rem = &html[i..];
            if rem.len() >= 5
                && rem[1..5].eq_ignore_ascii_case("link")
                && rem
                    .as_bytes()
                    .get(5)
                    .map(|b| b.is_ascii_whitespace() || *b == b'/' || *b == b'>')
                    .unwrap_or(false)
            {
                let mut j = i + 5;
                let mut quote: Option<u8> = None;
                while j < bytes.len() {
                    let b = bytes[j];
                    if let Some(q) = quote {
                        if b == q {
                            quote = None;
                        }
                    } else if b == b'"' || b == b'\'' {
                        quote = Some(b);
                    } else if b == b'>' {
                        break;
                    }
                    j += 1;
                }
                let tag_body = &html[(i + 5)..j.min(html.len())];
                let attrs = parse_tag_attributes(tag_body);
                if let Some(href) = attrs.get("href").filter(|h| !h.trim().is_empty()) {
                    links.push(HtmlLink {
                        rel: attrs.get("rel").cloned().unwrap_or_default().to_ascii_lowercase(),
                        href: decode_html_entities_basic(href.trim()),
                        mime_type: attrs.get("type").cloned().unwrap_or_default().to_ascii_lowercase(),
                        sizes: attrs.get("sizes").cloned().unwrap_or_default().to_ascii_lowercase(),
                    });
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }

    links
}

fn parse_tag_attributes(tag_body: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = tag_body.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let name = tag_body[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let val = if bytes[i] == b'"' || bytes[i] == b'\'' {
                let q = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let v = &tag_body[v_start..i];
                if i < bytes.len() && bytes[i] == q {
                    i += 1;
                }
                v.to_string()
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                tag_body[v_start..i].to_string()
            };
            if !name.is_empty() {
                map.insert(name, val);
            }
        } else if !name.is_empty() {
            map.insert(name, String::new());
        }
    }

    map
}

fn parse_max_size(sizes: &str) -> u32 {
    if sizes.split_whitespace().any(|t| t.eq_ignore_ascii_case("any")) {
        return 10_000;
    }
    let mut best = 0u32;
    for tok in sizes.split_whitespace() {
        if let Some((w_str, _)) = tok.split_once(['x', 'X']) {
            if let Ok(w) = w_str.parse::<u32>() {
                if w > best {
                    best = w;
                }
            }
        }
    }
    best
}

fn has_rel_token(rel: &str, token: &str) -> bool {
    rel.split_whitespace().any(|t| t.eq_ignore_ascii_case(token))
}

fn is_svg_link(link: &HtmlLink) -> bool {
    if link.mime_type.contains("svg") {
        return true;
    }
    let lower_href = link.href.to_ascii_lowercase();
    if lower_href.starts_with("data:image/svg+xml") {
        return true;
    }
    let path_part = lower_href.split(['?', '#']).next().unwrap_or("");
    path_part.ends_with(".svg")
}

fn resolve_candidate(origin_base: &Url, resolve_base: &Url, href: &str) -> Option<IconCandidate> {
    let trimmed = href.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("data:") {
        return Some(IconCandidate::DataUri(trimmed.to_string()));
    }
    let resolved = resolve_base.join(trimmed).ok()?;
    if is_same_origin(origin_base, &resolved) {
        Some(IconCandidate::HttpUrl(resolved))
    } else {
        None
    }
}

fn build_prioritized_candidates(
    origin_base: &Url,
    links: &[HtmlLink],
    manifest_icons: &[(Url, WebManifest)],
) -> Vec<IconCandidate> {
    let mut svg_links: Vec<&HtmlLink> = Vec::new();
    let mut apple_links: Vec<&HtmlLink> = Vec::new();
    let mut other_icon_links: Vec<&HtmlLink> = Vec::new();

    for link in links {
        if has_rel_token(&link.rel, "mask-icon") {
            continue;
        }
        let is_apple = has_rel_token(&link.rel, "apple-touch-icon")
            || has_rel_token(&link.rel, "apple-touch-icon-precomposed");
        let is_icon = has_rel_token(&link.rel, "icon");

        if is_icon && is_svg_link(link) {
            svg_links.push(link);
        } else if is_apple {
            apple_links.push(link);
        } else if is_icon {
            other_icon_links.push(link);
        }
    }

    apple_links.sort_by(|a, b| parse_max_size(&b.sizes).cmp(&parse_max_size(&a.sizes)));
    other_icon_links.sort_by(|a, b| parse_max_size(&b.sizes).cmp(&parse_max_size(&a.sizes)));

    let mut manifest_entries: Vec<(&Url, &WebManifestIcon)> = Vec::new();
    for (m_url, manifest) in manifest_icons {
        for icon in &manifest.icons {
            manifest_entries.push((m_url, icon));
        }
    }
    manifest_entries.sort_by(|(_, a), (_, b)| {
        let a_svg = a
            .mime_type
            .as_deref()
            .map(|t| t.to_ascii_lowercase().contains("svg"))
            .unwrap_or(false)
            || a.src
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .ends_with(".svg");
        let b_svg = b
            .mime_type
            .as_deref()
            .map(|t| t.to_ascii_lowercase().contains("svg"))
            .unwrap_or(false)
            || b.src
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .ends_with(".svg");
        b_svg.cmp(&a_svg).then_with(|| {
            let a_sz = a.sizes.as_deref().map(parse_max_size).unwrap_or(0);
            let b_sz = b.sizes.as_deref().map(parse_max_size).unwrap_or(0);
            b_sz.cmp(&a_sz)
        })
    });

    let mut ordered = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut push_unique = |cand: Option<IconCandidate>| {
        if let Some(c) = cand {
            let key = match &c {
                IconCandidate::DataUri(d) => d.clone(),
                IconCandidate::HttpUrl(u) => u.as_str().to_string(),
            };
            if seen.insert(key) {
                ordered.push(c);
            }
        }
    };

    for l in svg_links {
        push_unique(resolve_candidate(origin_base, origin_base, &l.href));
    }
    for l in apple_links {
        push_unique(resolve_candidate(origin_base, origin_base, &l.href));
    }
    for (m_url, icon) in manifest_entries {
        push_unique(resolve_candidate(origin_base, m_url, &icon.src));
    }
    for l in other_icon_links {
        push_unique(resolve_candidate(origin_base, origin_base, &l.href));
    }
    for probe in [
        "/apple-touch-icon.png",
        "/favicon.svg",
        "/favicon.png",
        "/favicon.ico",
    ] {
        push_unique(resolve_candidate(origin_base, origin_base, probe));
    }

    ordered
}

fn percent_decode_bytes(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn base64_decode_bytes(input: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }

    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut out = Vec::with_capacity(cleaned.len() * 3 / 4);
    let mut buf = [0u8; 4];
    let mut len = 0usize;

    for b in cleaned {
        if b == b'=' {
            break;
        }
        let v = val(b)?;
        buf[len] = v;
        len += 1;
        if len == 4 {
            out.push((buf[0] << 2) | (buf[1] >> 4));
            out.push((buf[1] << 4) | (buf[2] >> 2));
            out.push((buf[2] << 6) | buf[3]);
            len = 0;
        }
    }

    match len {
        0 => {}
        2 => {
            out.push((buf[0] << 2) | (buf[1] >> 4));
        }
        3 => {
            out.push((buf[0] << 2) | (buf[1] >> 4));
            out.push((buf[1] << 4) | (buf[2] >> 2));
        }
        _ => return None,
    }
    Some(out)
}

pub fn normalize_and_validate_image(declared_ct: Option<&str>, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }

    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png".to_string());
    }
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00])
        || bytes.starts_with(&[0x00, 0x00, 0x02, 0x00])
    {
        return Some("image/x-icon".to_string());
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg".to_string());
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif".to_string());
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp".to_string());
    }

    if let Ok(text) = std::str::from_utf8(bytes) {
        let trimmed = text.trim_start_matches('\u{feff}').trim_start();
        let lower_prefix: String = trimmed.chars().take(1024).collect::<String>().to_ascii_lowercase();
        if lower_prefix.starts_with("<!doctype html")
            || lower_prefix.starts_with("<html")
            || lower_prefix.starts_with("<head")
        {
            return None;
        }
        let looks_svg = (lower_prefix.starts_with("<svg")
            || (lower_prefix.starts_with("<?xml") && lower_prefix.contains("<svg"))
            || (lower_prefix.starts_with("<!--") && lower_prefix.contains("<svg")))
            && !lower_prefix.contains("<html");
        if looks_svg {
            return Some("image/svg+xml".to_string());
        }
    }

    if let Some(ct) = declared_ct {
        let base_ct = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        if base_ct.starts_with("image/") && base_ct != "image/svg+xml" {
            return Some(base_ct);
        }
    }

    None
}

pub fn decode_data_image_uri(uri: &str) -> Option<(Vec<u8>, String)> {
    let trimmed = uri.trim();
    if trimmed.len() < 5 || !trimmed[..5].eq_ignore_ascii_case("data:") {
        return None;
    }
    let rest = &trimmed[5..];
    let (meta, payload) = rest.split_once(',')?;
    let mut is_base64 = false;
    let mut mime: Option<String> = None;

    for (idx, part) in meta.split(';').enumerate() {
        let p = part.trim();
        if idx == 0 && p.contains('/') {
            mime = Some(p.to_ascii_lowercase());
        } else if p.eq_ignore_ascii_case("base64") {
            is_base64 = true;
        }
    }

    let declared_ct = mime.as_deref()?;
    if !declared_ct.starts_with("image/") {
        return None;
    }

    let bytes = if is_base64 {
        base64_decode_bytes(payload)?
    } else {
        percent_decode_bytes(payload)
    };

    let normalized_ct = normalize_and_validate_image(Some(declared_ct), &bytes)?;
    Some((bytes, normalized_ct))
}

pub async fn extract_app_icon(
    target_url: &str,
    insecure_tls: bool,
) -> Option<(Vec<u8>, String)> {
    let base = Url::parse(target_url).ok()?;
    if !matches!(base.scheme(), "http" | "https") {
        return None;
    }

    let client = build_icon_client(&base, insecure_tls);
    let mut html_links = Vec::new();
    let mut manifests: Vec<(Url, WebManifest)> = Vec::new();

    if let Ok(resp) = client.get(base.clone()).send().await {
        if resp.status().is_success() {
            let ct = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ct.is_empty() || ct.contains("html") || ct.contains("xhtml") {
                if let Some(html_bytes) = read_bounded(resp, MAX_HTML_BYTES, true).await {
                    let html = String::from_utf8_lossy(&html_bytes);
                    html_links = parse_html_links(&html);

                    for link in &html_links {
                        if has_rel_token(&link.rel, "manifest") {
                            if let Ok(m_url) = base.join(&link.href) {
                                if is_same_origin(&base, &m_url) {
                                    if let Ok(m_resp) = client.get(m_url.clone()).send().await {
                                        if m_resp.status().is_success() {
                                            if let Some(m_bytes) =
                                                read_bounded(m_resp, MAX_MANIFEST_BYTES, false).await
                                            {
                                                if let Ok(manifest) =
                                                    serde_json::from_slice::<WebManifest>(&m_bytes)
                                                {
                                                    manifests.push((m_url, manifest));
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let candidates = build_prioritized_candidates(&base, &html_links, &manifests);
    for candidate in candidates {
        match candidate {
            IconCandidate::DataUri(uri) => {
                if let Some(res) = decode_data_image_uri(&uri) {
                    return Some(res);
                }
            }
            IconCandidate::HttpUrl(url) => {
                if !is_same_origin(&base, &url) {
                    continue;
                }
                if let Ok(resp) = client.get(url).send().await {
                    if !resp.status().is_success() {
                        continue;
                    }
                    let header_ct = resp
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.to_string());
                    if let Some(bytes) = read_bounded(resp, MAX_ICON_BYTES, false).await {
                        if let Some(ct) =
                            normalize_and_validate_image(header_ct.as_deref(), &bytes)
                        {
                            return Some((bytes, ct));
                        }
                    }
                }
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_senandung_inline_svg_data_uri() {
        let html = r#"
        <!doctype html>
        <html>
        <head>
          <title>Senandung Music</title>
          <link rel="icon" type="image/svg+xml" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E%3Crect width='32' height='32' rx='8' fill='%2318181b'/%3E%3Cpath d='M14.2 13.5L19.6 16.7L14.2 19.9V13.5Z' fill='%23ffffff'/%3E%3C/svg%3E">
        </head>
        </html>
        "#;
        let links = parse_html_links(html);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].rel, "icon");
        assert_eq!(links[0].mime_type, "image/svg+xml");
        assert!(links[0].href.starts_with("data:image/svg+xml,"));

        let (bytes, ct) = decode_data_image_uri(&links[0].href).expect("decode senandung svg");
        assert_eq!(ct, "image/svg+xml");
        let svg_text = String::from_utf8(bytes).expect("utf8");
        assert!(svg_text.starts_with("<svg xmlns='http://www.w3.org/2000/svg'"));
        assert!(svg_text.ends_with("</svg>"));
    }

    #[test]
    fn test_decode_base64_png_data_uri() {
        // Minimal valid 1x1 PNG header+payload
        let png_b64 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
        let (bytes, ct) = decode_data_image_uri(png_b64).expect("decode png base64");
        assert_eq!(ct, "image/png");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn test_priority_order_svg_before_apple_before_ico() {
        let html = r#"
        <head>
          <link rel="icon" type="image/x-icon" href="/favicon.ico" />
          <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png" />
          <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
          <link rel="manifest" href="/manifest.webmanifest" />
        </head>
        "#;
        let base = Url::parse("http://127.0.0.1:8080").unwrap();
        let links = parse_html_links(html);
        let manifest = WebManifest {
            icons: vec![
                WebManifestIcon {
                    src: "/icons/192.png".to_string(),
                    sizes: Some("192x192".to_string()),
                    mime_type: Some("image/png".to_string()),
                },
                WebManifestIcon {
                    src: "/icons/512.png".to_string(),
                    sizes: Some("512x512".to_string()),
                    mime_type: Some("image/png".to_string()),
                },
            ],
        };
        let manifest_url = base.join("/manifest.webmanifest").unwrap();
        let cands = build_prioritized_candidates(&base, &links, &[(manifest_url, manifest)]);

        let urls: Vec<String> = cands
            .into_iter()
            .filter_map(|c| match c {
                IconCandidate::HttpUrl(u) => Some(u.path().to_string()),
                _ => None,
            })
            .collect();

        assert_eq!(urls[0], "/favicon.svg");
        assert_eq!(urls[1], "/apple-touch-icon.png");
        assert_eq!(urls[2], "/icons/512.png");
        assert_eq!(urls[3], "/icons/192.png");
        assert_eq!(urls[4], "/favicon.ico");
    }

    #[test]
    fn test_relative_and_subpath_links() {
        let base = Url::parse("http://127.0.0.1:9001/app/").unwrap();
        let links_dm = parse_html_links(r#"<link rel="icon" type="image/svg+xml" href="favicon.svg" />"#);
        let links_kompic = parse_html_links(r#"<link rel="icon" type="image/svg+xml" href="/static/favicon.svg">"#);

        let c_dm = build_prioritized_candidates(&base, &links_dm, &[]);
        assert_eq!(
            c_dm[0],
            IconCandidate::HttpUrl(Url::parse("http://127.0.0.1:9001/app/favicon.svg").unwrap())
        );

        let c_kompic = build_prioritized_candidates(&base, &links_kompic, &[]);
        assert_eq!(
            c_kompic[0],
            IconCandidate::HttpUrl(Url::parse("http://127.0.0.1:9001/static/favicon.svg").unwrap())
        );
    }

    #[test]
    fn test_same_origin_blocks_external_url() {
        let base = Url::parse("http://127.0.0.1:8080").unwrap();
        let links = parse_html_links(
            r#"<link rel="icon" type="image/svg+xml" href="https://evil.example.com/logo.svg" />"#,
        );
        let cands = build_prioritized_candidates(&base, &links, &[]);
        for c in cands {
            if let IconCandidate::HttpUrl(u) = c {
                assert!(is_same_origin(&base, &u));
                assert_ne!(u.host_str(), Some("evil.example.com"));
            }
        }
    }

    #[test]
    fn test_sanitize_slug() {
        assert_eq!(sanitize_slug("senandung"), Some("senandung".to_string()));
        assert_eq!(sanitize_slug("dompet-mungil_1"), Some("dompet-mungil_1".to_string()));
        assert_eq!(sanitize_slug("../etc/passwd"), None);
        assert_eq!(sanitize_slug("foo/bar"), None);
        assert_eq!(sanitize_slug(""), None);
    }

    #[test]
    fn test_reject_html_200_fallback() {
        let spa_html = b"<!DOCTYPE html><html><head><title>App</title></head></html>";
        assert_eq!(normalize_and_validate_image(Some("text/html"), spa_html), None);
        assert_eq!(normalize_and_validate_image(None, spa_html), None);
    }
}
