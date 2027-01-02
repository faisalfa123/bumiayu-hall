use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::db::{now_unix_i64, validate_free_model_entry, AiModelRow, HallDb};

pub const FRIENDLY_EXHAUSTED_MSG: &str = "Kuota asisten gratis sedang penuh atau layanan belum terhubung. Tidak ada biaya yang dikenakan. Silakan coba beberapa saat lagi atau gunakan pintasan aplikasi lokal.";
pub const RATE_LIMIT_MSG: &str = "Terlalu banyak pesan dalam waktu singkat. Mohon tunggu sebentar sebelum mengirim ulang.";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

#[derive(Default)]
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn allow(&self, anonymous_key: &str, max_per_minute: i64) -> bool {
        let limit = max_per_minute.max(1) as usize;
        let now = Instant::now();
        let window = Duration::from_secs(60);

        let Ok(mut map) = self.buckets.lock() else {
            return true;
        };
        let queue = map.entry(anonymous_key.to_string()).or_default();
        while let Some(front) = queue.front() {
            if now.duration_since(*front) > window {
                queue.pop_front();
            } else {
                break;
            }
        }
        if queue.len() >= limit {
            return false;
        }
        queue.push_back(now);
        true
    }
}

pub fn classify_billing_or_limit_error(status: u16, body: &str) -> Option<&'static str> {
    if status == 429 {
        return Some("rate_limit_429");
    }
    if status == 402 {
        return Some("billing_blocked");
    }
    let lower = body.to_ascii_lowercase();
    let billing_terms = [
        "insufficient_quota",
        "billing",
        "payment required",
        "credit balance",
        "exceeded your current quota",
        "paid plan",
        "upgrade required",
        "account suspended",
        "no credits",
    ];
    for term in billing_terms {
        if lower.contains(term) {
            return Some("billing_blocked");
        }
    }
    let rate_terms = ["rate limit", "too many requests", "quota exceeded"];
    for term in rate_terms {
        if lower.contains(term) {
            return Some("rate_limit_429");
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct AiHttpReply {
    pub status: u16,
    pub body: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RouterProbeResult {
    pub endpoint: String,
    pub reachable: bool,
    pub auth_ok: bool,
    pub status_code: u16,
    pub models: Vec<String>,
    pub combo_models: Vec<String>,
    pub message: String,
}

pub fn normalize_openai_base_url(raw: &str) -> String {
    let mut url = raw.trim().trim_end_matches('/').to_string();
    if let Some(stripped) = url.strip_suffix("/chat/completions") {
        url = stripped.trim_end_matches('/').to_string();
    } else if let Some(stripped) = url.strip_suffix("/models") {
        url = stripped.trim_end_matches('/').to_string();
    }
    if let Some(pos) = url.find("://") {
        let rest = &url[pos + 3..];
        if !rest.is_empty() && !rest.contains('/') {
            url.push_str("/v1");
        }
    }
    url
}

fn summarize_http_error_body(body: &str) -> String {
    let raw_msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.get("message"))
                .or_else(|| v.get("error"))
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| body.to_string());
    let collapsed = raw_msg.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    for ch in collapsed.chars().take(160) {
        out.push(ch);
    }
    if out.is_empty() {
        "tidak ada detail respons".to_string()
    } else {
        out
    }
}

pub async fn probe_router_models(
    client: &Client,
    router_base_url: &str,
    bearer_key: Option<&str>,
    timeout_ms: u64,
) -> RouterProbeResult {
    let base_norm = normalize_openai_base_url(router_base_url);
    let ep = format!("{base_norm}/models");
    if let Some(k) = bearer_key {
        if k.contains('\u{2022}') {
            return RouterProbeResult {
                endpoint: ep,
                reachable: true,
                auth_ok: false,
                status_code: 400,
                models: Vec::new(),
                combo_models: Vec::new(),
                message: "API key yang dimasukkan masih mengandung karakter sensor (•). Klik ikon mata di dashboard 9router untuk melihat teks asli, salin ulang, lalu simpan.".to_string(),
            };
        }
    }

    let mut req = client
        .get(&ep)
        .timeout(Duration::from_millis(timeout_ms.max(200)));
    if let Some(k) = bearer_key {
        let kt = k.trim();
        if !kt.is_empty() {
            req = req.bearer_auth(kt);
        }
    }

    let resp = match req.send().await {
        Ok(r) => r,
        Err(_) => {
            return RouterProbeResult {
                endpoint: ep,
                reachable: false,
                auth_ok: false,
                status_code: 0,
                models: Vec::new(),
                combo_models: Vec::new(),
                message: "Endpoint belum terjangkau. Pastikan service engine AI sedang berjalan dan port sesuai.".to_string(),
            };
        }
    };

    let code = resp.status().as_u16();
    let reachable = code < 500;
    let auth_ok = (200..300).contains(&code);
    let mut models = Vec::new();
    let mut combo_models = Vec::new();
    let body_text = resp.text().await.unwrap_or_default();

    if auth_ok {
        if let Ok(parsed) = serde_json::from_str::<Value>(&body_text) {
            let arr_opt = parsed
                .get("data")
                .and_then(|v| v.as_array())
                .or_else(|| parsed.get("models").and_then(|v| v.as_array()));
            if let Some(items) = arr_opt {
                for item in items {
                    if models.len() >= 50 {
                        break;
                    }
                    let id_opt = item
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if let Some(id) = id_opt {
                        if !models.iter().any(|m: &String| m == id) {
                            models.push(id.to_string());
                        }
                        let is_combo = item
                            .get("owned_by")
                            .and_then(|v| v.as_str())
                            .map(|s| s.eq_ignore_ascii_case("combo"))
                            .unwrap_or(false);
                        if is_combo && !combo_models.iter().any(|m: &String| m == id) {
                            combo_models.push(id.to_string());
                        }
                    }
                }
            }
        }
    }

    let message = if auth_ok && !models.is_empty() {
        format!(
            "Terhubung. Ditemukan {} model siap pakai di gateway.",
            models.len()
        )
    } else if auth_ok {
        "Gateway aktif dan API key diterima, tetapi daftar /v1/models masih kosong. Hubungkan minimal 1 provider gratis di dashboard 9router.".to_string()
    } else if code == 401 || code == 403 {
        let detail = summarize_http_error_body(&body_text);
        format!(
            "Gateway aktif, tetapi API key ditolak (HTTP {code}: {detail}). Periksa API key dari dashboard 9router."
        )
    } else {
        let detail = summarize_http_error_body(&body_text);
        format!(
            "Gateway merespons HTTP {code}: {detail}. Periksa alamat endpoint (harus berakhiran /v1) dan status service."
        )
    };

    RouterProbeResult {
        endpoint: ep,
        reachable,
        auth_ok,
        status_code: code,
        models,
        combo_models,
        message,
    }
}

pub trait AiHttpTransport: Send + Sync {
    fn fetch_models<'a>(
        &'a self,
        _base_url: &'a str,
        _bearer_key: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, String>> + Send + 'a>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    fn post_chat<'a>(
        &'a self,
        endpoint: &'a str,
        bearer_key: Option<&'a str>,
        payload: Value,
    ) -> Pin<Box<dyn Future<Output = Result<AiHttpReply, String>> + Send + 'a>>;
}

pub struct ReqwestAiTransport {
    pub client: Client,
}

impl AiHttpTransport for ReqwestAiTransport {
    fn fetch_models<'a>(
        &'a self,
        base_url: &'a str,
        bearer_key: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>, String>> + Send + 'a>> {
        Box::pin(async move {
            let probe = probe_router_models(&self.client, base_url, bearer_key, 3000).await;
            if !probe.reachable || !probe.auth_ok {
                return Err(probe.message);
            }
            if probe.models.is_empty() {
                return Ok(Vec::new());
            }
            let mut ordered: Vec<String> = Vec::new();
            for id in probe.combo_models.into_iter().chain(probe.models.into_iter()) {
                if !ordered.iter().any(|existing| existing == &id)
                    && validate_free_model_entry("free", &id, "9router-go").is_ok()
                {
                    ordered.push(id);
                }
            }
            Ok(ordered)
        })
    }

    fn post_chat<'a>(
        &'a self,
        endpoint: &'a str,
        bearer_key: Option<&'a str>,
        payload: Value,
    ) -> Pin<Box<dyn Future<Output = Result<AiHttpReply, String>> + Send + 'a>> {
        Box::pin(async move {
            let mut req = self
                .client
                .post(endpoint)
                .timeout(Duration::from_secs(25))
                .json(&payload);
            if let Some(k) = bearer_key {
                let kt = k.trim();
                if !kt.is_empty() {
                    req = req.bearer_auth(kt);
                }
            }
            let resp = req
                .send()
                .await
                .map_err(|e| format!("Koneksi ke endpoint AI gagal: {e}"))?;
            let status = resp.status().as_u16();
            let body = resp
                .text()
                .await
                .map_err(|e| format!("Gagal membaca respons AI: {e}"))?;
            Ok(AiHttpReply { status, body })
        })
    }
}

#[derive(Debug, Clone)]
pub enum AiCallOutcome {
    Success {
        reply: String,
        #[allow(dead_code)]
        tokens_used: i64,
        #[allow(dead_code)]
        internal_model_id: String,
    },
    Exhausted {
        friendly_message: String,
        #[allow(dead_code)]
        attempted_models: usize,
    },
}

fn estimate_tokens(text: &str) -> i64 {
    ((text.chars().count() as i64) + 3) / 4
}

fn resolve_target_endpoint(
    model: &AiModelRow,
    router_base_url: &str,
    router_key_plain: &str,
    db: &HallDb,
    hybrid_direct_fallback: bool,
) -> Result<(String, String, Option<String>), &'static str> {
    if model.route_mode == "9router_go" {
        let base_raw = if model.base_url.trim().is_empty() {
            router_base_url.trim()
        } else {
            model.base_url.trim()
        };
        let base_norm = normalize_openai_base_url(base_raw);
        let ep = format!("{base_norm}/chat/completions");
        let key_opt = if !model.api_key_enc.trim().is_empty() {
            db.decrypt_secret(&model.api_key_enc).ok().filter(|s| !s.is_empty())
        } else if !router_key_plain.trim().is_empty() {
            Some(router_key_plain.trim().to_string())
        } else {
            None
        };
        Ok((base_norm, ep, key_opt))
    } else if model.route_mode == "direct_openai" {
        if !hybrid_direct_fallback {
            return Err("direct_fallback_disabled");
        }
        let base_raw = model.base_url.trim();
        if base_raw.is_empty() {
            return Err("missing_base_url");
        }
        let key_plain = db
            .decrypt_secret(&model.api_key_enc)
            .ok()
            .unwrap_or_default();
        if key_plain.trim().is_empty() {
            return Err("missing_api_key");
        }
        let base_norm = normalize_openai_base_url(base_raw);
        let ep = format!("{base_norm}/chat/completions");
        Ok((base_norm, ep, Some(key_plain)))
    } else {
        Err("invalid_route_mode")
    }
}

pub async fn call_free_ai_with_guardrail<T: AiHttpTransport>(
    db: &HallDb,
    transport: &T,
    system_prompt: &str,
    history: &[ChatTurn],
    user_message: &str,
) -> AiCallOutcome {
    let settings = match db.get_ai_settings() {
        Ok(s) => s,
        Err(_) => {
            return AiCallOutcome::Exhausted {
                friendly_message: FRIENDLY_EXHAUSTED_MSG.to_string(),
                attempted_models: 0,
            }
        }
    };
    let models = match db.list_models() {
        Ok(m) => m,
        Err(_) => {
            return AiCallOutcome::Exhausted {
                friendly_message: FRIENDLY_EXHAUSTED_MSG.to_string(),
                attempted_models: 0,
            }
        }
    };
    let usage_totals = db.get_model_usage_totals().unwrap_or_default();
    let router_key_plain = db
        .decrypt_secret(&settings.router_api_key_enc)
        .unwrap_or_default();
    let now = now_unix_i64();
    let threshold_pct = settings.auto_switch_threshold_pct.clamp(10, 100);

    let mut messages = Vec::with_capacity(history.len() + 2);
    messages.push(json!({ "role": "system", "content": system_prompt }));
    for turn in history.iter().rev().take(6).collect::<Vec<_>>().into_iter().rev() {
        let role = if turn.role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        messages.push(json!({ "role": role, "content": turn.content }));
    }
    messages.push(json!({ "role": "user", "content": user_message }));

    let prompt_est = estimate_tokens(system_prompt) + estimate_tokens(user_message);
    let mut attempted = 0usize;

    for model in models.into_iter().filter(|m| m.enabled) {
        attempted += 1;

        // 1. Pre-dispatch Hard Free-Only Lock
        if let Err(reason) =
            validate_free_model_entry(&model.tier, &model.model_id, &model.provider_name)
        {
            let _ = db.record_token_usage(&model.id, &model.provider_name, 0, 0, 0, "non_free_rejected");
            let _ = db.set_model_cooldown(&model.id, now + 86_400, &reason);
            continue;
        }

        // 2. Skip active cooldown
        if model.cooldown_until > now {
            continue;
        }

        // 3. Quota threshold check (default 90% auto-switch)
        let totals = usage_totals.get(&model.id).cloned().unwrap_or_default();
        let daily_safe_limit = (model.daily_token_cap.saturating_mul(threshold_pct)) / 100;
        let monthly_safe_limit = (model.monthly_token_cap.saturating_mul(threshold_pct)) / 100;
        if (model.daily_token_cap > 0 && totals.daily_total >= daily_safe_limit)
            || (model.monthly_token_cap > 0 && totals.monthly_total >= monthly_safe_limit)
        {
            let _ = db.record_token_usage(
                &model.id,
                &model.provider_name,
                0,
                0,
                0,
                "quota_threshold_reached",
            );
            let _ = db.set_model_cooldown(
                &model.id,
                now + 900,
                "Ambang aman kuota tercapai, dialihkan otomatis ke model gratis berikutnya.",
            );
            continue;
        }

        // 4. Resolve endpoint & key
        let (base_norm, endpoint, bearer) = match resolve_target_endpoint(
            &model,
            &settings.router_base_url,
            &router_key_plain,
            db,
            settings.hybrid_direct_fallback,
        ) {
            Ok(v) => v,
            Err(skip_reason) => {
                if skip_reason != "missing_api_key" {
                    let _ = db.record_token_usage(
                        &model.id,
                        &model.provider_name,
                        0,
                        0,
                        0,
                        skip_reason,
                    );
                }
                continue;
            }
        };

        // 4b. Auto-resolve real model/combo id when 9router_go model is "free/auto"
        let effective_model_id = if model.route_mode == "9router_go"
            && model.model_id.trim().eq_ignore_ascii_case("free/auto")
        {
            match transport.fetch_models(&base_norm, bearer.as_deref()).await {
                Ok(list) if !list.is_empty() => list[0].clone(),
                Ok(_) => {
                    let _ = db.set_model_cooldown(
                        &model.id,
                        now + 30,
                        "Gateway aktif, tetapi belum ada provider/model terhubung di dashboard 9router (/v1/models kosong).",
                    );
                    let _ = db.record_token_usage(
                        &model.id,
                        &model.provider_name,
                        0,
                        0,
                        0,
                        "no_router_models",
                    );
                    continue;
                }
                Err(err_msg) => {
                    let _ = db.set_model_cooldown(&model.id, now + 30, &err_msg);
                    let _ = db.record_token_usage(
                        &model.id,
                        &model.provider_name,
                        0,
                        0,
                        0,
                        "network_error",
                    );
                    continue;
                }
            }
        } else {
            model.model_id.clone()
        };

        let payload = json!({
            "model": effective_model_id,
            "messages": messages,
            "temperature": 0.3,
            "max_tokens": 550,
            "stream": false
        });

        // 5. Dispatch
        let reply = match transport.post_chat(&endpoint, bearer.as_deref(), payload).await {
            Ok(r) => r,
            Err(err_msg) => {
                let _ = db.set_model_cooldown(&model.id, now + 30, &err_msg);
                let _ = db.record_token_usage(
                    &model.id,
                    &model.provider_name,
                    0,
                    0,
                    0,
                    "network_error",
                );
                continue;
            }
        };

        if let Some(reason) = classify_billing_or_limit_error(reply.status, &reply.body) {
            let cool = if reason == "billing_blocked" {
                3600
            } else {
                1800
            };
            let msg = if reason == "billing_blocked" {
                "Dihentikan otomatis: terdeteksi potensi biaya/quota billing."
            } else {
                "Rate limit (429): dialihkan otomatis ke model gratis berikutnya."
            };
            let _ = db.set_model_cooldown(&model.id, now + cool, msg);
            let _ = db.record_token_usage(&model.id, &model.provider_name, 0, 0, 0, reason);
            continue;
        }

        if reply.status < 200 || reply.status >= 300 {
            let detail = summarize_http_error_body(&reply.body);
            let msg = format!("HTTP {}: {}", reply.status, detail);
            let _ = db.set_model_cooldown(&model.id, now + 30, &msg);
            let _ = db.record_token_usage(&model.id, &model.provider_name, 0, 0, 0, "http_error");
            continue;
        }

        let parsed: Value = match serde_json::from_str(&reply.body) {
            Ok(v) => v,
            Err(_) => {
                let _ = db.set_model_cooldown(
                    &model.id,
                    now + 30,
                    "Respons JSON AI tidak dapat dibaca.",
                );
                continue;
            }
        };

        let content = parsed
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();

        if content.is_empty() {
            let _ = db.set_model_cooldown(&model.id, now + 30, "Respons AI kosong.");
            continue;
        }

        let prompt_tokens = parsed
            .pointer("/usage/prompt_tokens")
            .and_then(|v| v.as_i64())
            .unwrap_or(prompt_est);
        let completion_tokens = parsed
            .pointer("/usage/completion_tokens")
            .and_then(|v| v.as_i64())
            .unwrap_or_else(|| estimate_tokens(&content));
        let total_tokens = parsed
            .pointer("/usage/total_tokens")
            .and_then(|v| v.as_i64())
            .unwrap_or(prompt_tokens + completion_tokens);

        let _ = db.record_token_usage(
            &model.id,
            &model.provider_name,
            prompt_tokens,
            completion_tokens,
            total_tokens,
            "",
        );
        let _ = db.set_model_cooldown(&model.id, 0, "");

        return AiCallOutcome::Success {
            reply: content,
            tokens_used: total_tokens,
            internal_model_id: model.id,
        };
    }

    AiCallOutcome::Exhausted {
        friendly_message: FRIENDLY_EXHAUSTED_MSG.to_string(),
        attempted_models: attempted,
    }
}

#[allow(dead_code)]
pub async fn probe_router_health(client: &Client, router_base_url: &str) -> bool {
    probe_router_models(client, router_base_url, None, 2000)
        .await
        .reachable
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::UpsertModelInput;
    use std::fs;
    use std::sync::Arc;

    struct MockTransport {
        handler: Arc<dyn Fn(&str, &Value) -> Result<AiHttpReply, String> + Send + Sync>,
        calls: Arc<Mutex<Vec<String>>>,
    }

    impl AiHttpTransport for MockTransport {
        fn post_chat<'a>(
            &'a self,
            _endpoint: &'a str,
            _bearer_key: Option<&'a str>,
            payload: Value,
        ) -> Pin<Box<dyn Future<Output = Result<AiHttpReply, String>> + Send + 'a>> {
            let model_name = payload
                .get("model")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            self.calls.lock().unwrap().push(model_name.clone());
            let res = (self.handler)(&model_name, &payload);
            Box::pin(async move { res })
        }
    }

    fn setup_two_free_models(tag: &str) -> (HallDb, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "bh_ai_test_{}_{}_{}",
            tag,
            std::process::id(),
            now_unix_i64()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db = HallDb::open(dir.join("hall.db")).unwrap();
        // Reset seeded models cleanly
        for m in db.list_models().unwrap() {
            let _ = db.delete_model(&m.id);
        }
        db.upsert_model(&UpsertModelInput {
            id: "m1-free".to_string(),
            priority: Some(1),
            display_name: "Free One".to_string(),
            provider_name: "9router-go".to_string(),
            route_mode: "9router_go".to_string(),
            base_url: None,
            model_id: "free/model-1".to_string(),
            api_key: None,
            clear_api_key: None,
            tier: "free".to_string(),
            daily_token_cap: 1000,
            monthly_token_cap: 10000,
            enabled: true,
        })
        .unwrap();
        db.upsert_model(&UpsertModelInput {
            id: "m2-free".to_string(),
            priority: Some(2),
            display_name: "Free Two".to_string(),
            provider_name: "9router-go".to_string(),
            route_mode: "9router_go".to_string(),
            base_url: None,
            model_id: "free/model-2".to_string(),
            api_key: None,
            clear_api_key: None,
            tier: "free".to_string(),
            daily_token_cap: 1000,
            monthly_token_cap: 10000,
            enabled: true,
        })
        .unwrap();
        (db, dir)
    }

    #[tokio::test]
    async fn test_quota_90_pct_auto_switches_to_next_free_model() {
        let (db, dir) = setup_two_free_models("cap90");
        // Model 1 already used 900 / 1000 (90% threshold)
        db.record_token_usage("m1-free", "9router-go", 500, 400, 900, "")
            .unwrap();

        let calls = Arc::new(Mutex::new(Vec::new()));
        let transport = MockTransport {
            calls: calls.clone(),
            handler: Arc::new(|_model, _| {
                Ok(AiHttpReply {
                    status: 200,
                    body: json!({
                        "choices": [{"message": {"content": "Halo dari cadangan gratis."}}],
                        "usage": {"prompt_tokens": 10, "completion_tokens": 8, "total_tokens": 18}
                    })
                    .to_string(),
                })
            }),
        };

        let out = call_free_ai_with_guardrail(&db, &transport, "sys", &[], "halo").await;
        match out {
            AiCallOutcome::Success {
                internal_model_id,
                tokens_used,
                ..
            } => {
                assert_eq!(internal_model_id, "m2-free");
                assert_eq!(tokens_used, 18);
            }
            _ => panic!("expected fallback success"),
        }
        assert_eq!(*calls.lock().unwrap(), vec!["free/model-2".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_429_and_billing_error_fallback_at_zero_cost() {
        let (db, dir) = setup_two_free_models("bill");
        let calls = Arc::new(Mutex::new(Vec::new()));
        let transport = MockTransport {
            calls: calls.clone(),
            handler: Arc::new(|model, _| {
                if model == "free/model-1" {
                    Ok(AiHttpReply {
                        status: 402,
                        body: r#"{"error":{"message":"insufficient_quota billing required"}}"#
                            .to_string(),
                    })
                } else {
                    Ok(AiHttpReply {
                        status: 200,
                        body: json!({
                            "choices": [{"message": {"content": "Berhasil via model gratis 2."}}],
                            "usage": {"prompt_tokens": 5, "completion_tokens": 5, "total_tokens": 10}
                        })
                        .to_string(),
                    })
                }
            }),
        };

        let out = call_free_ai_with_guardrail(&db, &transport, "sys", &[], "halo").await;
        assert!(matches!(
            out,
            AiCallOutcome::Success {
                internal_model_id,
                ..
            } if internal_model_id == "m2-free"
        ));
        let summary = db.get_token_usage_summary().unwrap();
        assert_eq!(summary.blocked_events_today, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_all_free_models_exhausted_stops_safely() {
        let (db, dir) = setup_two_free_models("exhaust");
        let transport = MockTransport {
            calls: Arc::new(Mutex::new(Vec::new())),
            handler: Arc::new(|_, _| {
                Ok(AiHttpReply {
                    status: 429,
                    body: r#"{"error":"rate limit exceeded"}"#.to_string(),
                })
            }),
        };
        let out = call_free_ai_with_guardrail(&db, &transport, "sys", &[], "halo").await;
        match out {
            AiCallOutcome::Exhausted {
                friendly_message,
                attempted_models,
            } => {
                assert_eq!(attempted_models, 2);
                assert!(friendly_message.contains("Tidak ada biaya"));
            }
            _ => panic!("expected exhausted"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_normalize_openai_base_url() {
        assert_eq!(
            normalize_openai_base_url("http://127.0.0.1:20130"),
            "http://127.0.0.1:20130/v1"
        );
        assert_eq!(
            normalize_openai_base_url("http://127.0.0.1:20130/"),
            "http://127.0.0.1:20130/v1"
        );
        assert_eq!(
            normalize_openai_base_url("http://127.0.0.1:20130/v1/"),
            "http://127.0.0.1:20130/v1"
        );
        assert_eq!(
            normalize_openai_base_url("http://127.0.0.1:20130/v1/chat/completions"),
            "http://127.0.0.1:20130/v1"
        );
        assert_eq!(
            normalize_openai_base_url("http://127.0.0.1:20130/v1/models"),
            "http://127.0.0.1:20130/v1"
        );
        assert_eq!(
            normalize_openai_base_url("https://api.groq.com/openai/v1"),
            "https://api.groq.com/openai/v1"
        );
    }
}
