use axum::{
    body::Body,
    extract::{Path, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use reqwest::Client;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::auth::SecretsConfig;
use crate::config::AppConfig;
use crate::discovery::{DiscoveredApp, SystemInfo, SystemStats};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct CachedTelemetry {
    pub stats: Option<SystemStats>,
    pub info: Option<SystemInfo>,
    pub tile_health: HashMap<String, bool>,
    pub mastermind_status: String,
    pub mastermind_last_error: Option<String>,
    pub mastermind_stale: bool,
    pub mastermind_apps: HashMap<String, DiscoveredApp>,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<RwLock<AppConfig>>,
    pub secrets: Arc<RwLock<SecretsConfig>>,
    pub cache: Arc<RwLock<CachedTelemetry>>,
    pub icon_store: Arc<crate::icons::IconStore>,
    pub config_path: String,
    pub active_port: u16,
    pub version: String,
    pub http_client: Client,
}

pub async fn proxy_handler(
    State(state): State<AppState>,
    Path((slug, rest)): Path<(String, String)>,
    req: Request,
) -> Response {
    proxy_inner(state, slug, Some(rest), req).await
}

pub async fn proxy_root_handler(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    req: Request,
) -> Response {
    proxy_inner(state, slug, None, req).await
}

/// Extracts `<slug>` from a `Referer` header pointing at `.../p/<slug>/...`.
pub fn extract_referer_slug(referer: &str) -> Option<String> {
    let idx = referer.find("/p/")?;
    let rest = &referer[idx + 3..];
    let slug = rest.split(['/', '?', '#']).next().unwrap_or("");
    if slug.is_empty() {
        None
    } else {
        Some(slug.to_string())
    }
}

/// Injects a lightweight JS shim right after `<head>` to rewrite root-relative `fetch`, `XHR`, and `WebSocket` URLs.
pub fn inject_html_shim(html: &str, prefix: &str) -> String {
    let p = prefix.trim_end_matches('/');
    let shim = format!(
        r#"<script>(function(){{var P={p:?};function rw(u){{if(typeof u==='string'&&u.startsWith('/')&&!u.startsWith('//')&&!u.startsWith(P+'/')&&u!==P)return P+u;return u;}}var f=window.fetch;if(f){{window.fetch=function(i,n){{if(typeof i==='string')i=rw(i);else if(i&&typeof i.url==='string'){{try{{var u=new URL(i.url,location.href);if(u.origin===location.origin&&u.pathname.startsWith('/')&&!u.pathname.startsWith(P+'/'))i=new Request(P+u.pathname+u.search,i);}}catch(e){{}}}}return f.call(this,i,n);}};}}var xo=XMLHttpRequest.prototype.open;XMLHttpRequest.prototype.open=function(){{var a=Array.prototype.slice.call(arguments);a[1]=rw(a[1]);return xo.apply(this,a);}};var WS=window.WebSocket;if(WS){{window.WebSocket=function(u,pr){{if(typeof u==='string'){{try{{var x=new URL(u,location.href);if(x.host===location.host&&x.pathname.startsWith('/')&&!x.pathname.startsWith(P+'/')){{x.pathname=P+x.pathname;u=x.toString();}}}}catch(e){{u=rw(u);}}}}return pr!==undefined?new WS(u,pr):new WS(u);}};window.WebSocket.prototype=WS.prototype;window.WebSocket.CONNECTING=WS.CONNECTING;window.WebSocket.OPEN=WS.OPEN;window.WebSocket.CLOSING=WS.CLOSING;window.WebSocket.CLOSED=WS.CLOSED;}}}})();</script>"#
    );
    let lower = html.to_ascii_lowercase();
    if let Some(pos) = lower.find("<head") {
        if let Some(close) = lower[pos..].find('>') {
            let insert_at = pos + close + 1;
            let mut out = String::with_capacity(html.len() + shim.len());
            out.push_str(&html[..insert_at]);
            out.push_str(&shim);
            out.push_str(&html[insert_at..]);
            return out;
        }
    }
    format!("{shim}{html}")
}

/// Referer-based fallback proxy for root-relative requests (`/api/v1/tracks`, etc.) triggered by proxied apps.
pub async fn proxy_referer_fallback(state: AppState, req: Request) -> Option<Response> {
    let referer = req
        .headers()
        .get("referer")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())?;
    let slug = extract_referer_slug(&referer)?;
    let exists = {
        let cfg = state.config.read().await;
        cfg.tiles.iter().any(|t| t.slug == slug)
    };
    if !exists {
        return None;
    }
    let rest = req.uri().path().trim_start_matches('/').to_string();
    Some(proxy_inner(state, slug, Some(rest), req).await)
}

async fn proxy_inner(
    state: AppState,
    slug: String,
    rest: Option<String>,
    req: Request,
) -> Response {
    let target_base = {
        let cfg = state.config.read().await;
        cfg.tiles
            .iter()
            .find(|t| t.slug == slug)
            .map(|t| t.target_url.trim_end_matches('/').to_string())
    };

    let Some(target_base) = target_base else {
        return (StatusCode::NOT_FOUND, format!("App '{}' not found", slug)).into_response();
    };

    let query = req
        .uri()
        .query()
        .map(|q| format!("?{}", q))
        .unwrap_or_default();
    let suffix = rest.unwrap_or_default();
    let target_url = if suffix.is_empty() {
        format!("{}/{}", target_base, query)
    } else {
        format!("{}/{}{}", target_base, suffix.trim_start_matches('/'), query)
    };

    let method = req.method().clone();
    let headers = req.headers().clone();
    let body_bytes = match axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => return (StatusCode::BAD_REQUEST, "Request body too large").into_response(),
    };

    let mut proxy_req = state.http_client.request(method, &target_url).body(body_bytes);
    for (k, v) in headers.iter() {
        if k.as_str().eq_ignore_ascii_case("host")
            || k.as_str().eq_ignore_ascii_case("accept-encoding")
        {
            continue;
        }
        proxy_req = proxy_req.header(k, v);
    }
    proxy_req = proxy_req.header("accept-encoding", "identity");

    match proxy_req.send().await {
        Ok(resp) => {
            let status = resp.status();
            let is_html = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .map(|ct| ct.to_lowercase().contains("text/html"))
                .unwrap_or(false);
            let is_encoded = resp.headers().contains_key("content-encoding");
            let should_rewrite_html = is_html && !is_encoded;

            let mut out_headers = HeaderMap::new();
            for (k, v) in resp.headers().iter() {
                let key_lower = k.as_str().to_ascii_lowercase();
                if key_lower == "transfer-encoding"
                    || key_lower == "x-frame-options"
                    || key_lower == "content-security-policy"
                    || (should_rewrite_html && key_lower == "content-length")
                {
                    continue;
                }
                if key_lower == "location" {
                    if let Ok(loc) = v.to_str() {
                        let prefix = format!("/p/{}", slug);
                        let rewritten_loc = if loc.starts_with(&target_base) {
                            let remainder = &loc[target_base.len()..];
                            if remainder.is_empty() {
                                format!("{}/", prefix)
                            } else {
                                format!("{}{}", prefix, remainder)
                            }
                        } else if loc.starts_with('/') && !loc.starts_with(&prefix) {
                            format!("{}{}", prefix, loc)
                        } else {
                            loc.to_string()
                        };
                        if let Ok(rewritten) = HeaderValue::from_str(&rewritten_loc) {
                            out_headers.insert(k.clone(), rewritten);
                            continue;
                        }
                    }
                }
                if let Ok(name) = HeaderName::from_bytes(k.as_str().as_bytes()) {
                    out_headers.insert(name, v.clone());
                }
            }

            if should_rewrite_html {
                let bytes = resp.bytes().await.unwrap_or_default();
                if let Ok(html) = std::str::from_utf8(&bytes) {
                    let prefix_slash = format!("/p/{}/", slug);
                    let prefix_base = format!("/p/{}", slug);
                    let mut rewritten = html
                        .replace("href=\"/", &format!("href=\"{}", prefix_slash))
                        .replace("src=\"/", &format!("src=\"{}", prefix_slash))
                        .replace("action=\"/", &format!("action=\"{}", prefix_slash))
                        .replace("href='/", &format!("href='{}", prefix_slash))
                        .replace("src='/", &format!("src='{}", prefix_slash));
                    if !rewritten.to_lowercase().contains("<base ") {
                        if let Some(pos) = rewritten.to_lowercase().find("<head>") {
                            rewritten.insert_str(pos + 6, &format!("<base href=\"{}\">", prefix_slash));
                        }
                    }
                    rewritten = inject_html_shim(&rewritten, &prefix_base);
                    return (status, out_headers, Body::from(rewritten)).into_response();
                }
                return (status, out_headers, Body::from(bytes)).into_response();
            }

            // Stream non-HTML responses (audio/video/JSON/Range 206) without buffering full body in RAM
            let stream = resp.bytes_stream();
            (status, out_headers, Body::from_stream(stream)).into_response()
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            format!("Failed to reach {}: {}", target_url, err),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inject_html_shim() {
        let html = "<!doctype html><html><head><title>Senandung</title></head><body></body></html>";
        let out = inject_html_shim(html, "/p/app-8989");
        assert!(out.contains("<head><script>"));
        assert!(out.contains("\"/p/app-8989\""));
        assert!(out.contains("window.fetch"));
        assert!(out.contains("XMLHttpRequest.prototype.open"));
        assert!(out.contains("window.WebSocket"));
    }

    #[test]
    fn test_extract_referer_slug() {
        assert_eq!(
            extract_referer_slug("http://100.79.122.76:1001/p/app-8989/"),
            Some("app-8989".into())
        );
        assert_eq!(
            extract_referer_slug("http://100.79.122.76:1001/"),
            None
        );
    }
}
