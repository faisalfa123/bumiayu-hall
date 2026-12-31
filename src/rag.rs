use regex::Regex;
use reqwest::Client;
use serde::Serialize;
use std::sync::OnceLock;
use std::time::Duration;
use url::Url;

use crate::db::HallDb;

pub const MEDICAL_DISCLAIMER: &str = "Catatan edukasi medis: informasi ini bersifat edukatif dan bukan diagnosis atau resep dokter. Konsultasikan dengan tenaga kesehatan profesional untuk keluhan yang berlanjut.";

#[derive(Debug, Clone, Serialize)]
pub struct RedFlagAlert {
    pub severity: String,
    pub matched_terms: Vec<String>,
    pub title: String,
    pub guidance: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MedicalCitation {
    pub title: String,
    pub domain: String,
    pub url: Option<String>,
    pub snippet: String,
    pub source_type: String,
}

pub fn detect_red_flags(text: &str) -> Option<RedFlagAlert> {
    let lower = text.to_ascii_lowercase();
    let emergency_phrases = [
        "nyeri dada",
        "dada terasa ditekan",
        "dada sesak",
        "sesak napas berat",
        "sulit bernapas",
        "susah bernapas",
        "pingsan",
        "tidak sadarkan diri",
        "kejang",
        "perdarahan hebat",
        "muntah darah",
        "bab berdarah",
        "wajah mencong",
        "bicara pelo",
        "lumpuh sebelah",
        "stroke",
        "bunuh diri",
        "melukai diri",
        "overdosis",
    ];
    let mut hits = Vec::new();
    for phrase in emergency_phrases {
        if lower.contains(phrase) {
            hits.push(phrase.to_string());
        }
    }
    if hits.is_empty() {
        return None;
    }
    Some(RedFlagAlert {
        severity: "critical".to_string(),
        matched_terms: hits,
        title: "Peringatan Tanda Bahaya Medis".to_string(),
        guidance: "Gejala yang disebutkan dapat menandakan kondisi darurat. Segera hubungi layanan darurat 119 atau menuju IGD terdekat dan hindari mengemudi sendiri.".to_string(),
    })
}

pub fn is_health_query(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let keywords = [
        "sakit", "demam", "batuk", "pilek", "flu", "pusing", "mual", "muntah", "diare", "maag",
        "lambung", "nyeri", "pegal", "dehidrasi", "sesak", "tensi", "darah tinggi", "hipertensi",
        "kolesterol", "gula darah", "diabetes", "tidur", "insomnia", "alergi", "gatal", "ruam",
        "gizi", "nutrisi", "vitamin", "kalori", "protein", "olahraga", "cedera", "kesehatan",
        "medis", "gejala", "dokter", "obat", "stroke", "jantung", "pingsan", "kejang",
    ];
    keywords.iter().any(|k| lower.contains(k))
}

pub fn is_domain_whitelisted(raw_url: &str, allowed_domains: &[String]) -> Option<String> {
    let parsed = Url::parse(raw_url.trim()).ok()?;
    match parsed.scheme() {
        "https" | "http" => {}
        _ => return None,
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    for domain in allowed_domains {
        let d = domain.trim().to_ascii_lowercase();
        if d.is_empty() {
            continue;
        }
        if host == d || host.ends_with(&format!(".{d}")) {
            return Some(d);
        }
    }
    None
}

pub fn search_local_kb(db: &HallDb, query: &str, limit: usize) -> Vec<MedicalCitation> {
    db.search_medical_fts(query, limit)
        .unwrap_or_default()
        .into_iter()
        .map(|row| MedicalCitation {
            title: row.title,
            domain: row.source_domain,
            url: None,
            snippet: row.content,
            source_type: "local_fts5".to_string(),
        })
        .collect()
}

fn ddg_link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)<a[^>]*class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#)
            .expect("ddg link re")
    })
}

fn html_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<[^>]+>").expect("tag re"))
}

fn strip_html(input: &str) -> String {
    html_tag_re()
        .replace_all(input, "")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
}

fn unwrap_ddg_url(href: &str) -> String {
    if let Ok(parsed) = Url::parse(href) {
        for (k, v) in parsed.query_pairs() {
            if k == "uddg" {
                return v.into_owned();
            }
        }
    }
    if href.starts_with("//") {
        let with_scheme = format!("https:{href}");
        if let Ok(parsed) = Url::parse(&with_scheme) {
            for (k, v) in parsed.query_pairs() {
                if k == "uddg" {
                    return v.into_owned();
                }
            }
        }
    }
    href.to_string()
}

pub async fn search_whitelisted_medical_web(
    client: &Client,
    db: &HallDb,
    query: &str,
) -> Vec<MedicalCitation> {
    let allowed: Vec<String> = db
        .list_whitelist()
        .unwrap_or_default()
        .into_iter()
        .filter(|w| w.enabled)
        .map(|w| w.domain)
        .collect();
    if allowed.is_empty() {
        return Vec::new();
    }

    let site_clause = allowed
        .iter()
        .map(|d| format!("site:{d}"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let q = format!("{} ({})", query.trim(), site_clause);

    let resp = match client
        .get("https://html.duckduckgo.com/html/")
        .query(&[("q", q)])
        .header("User-Agent", "Mozilla/5.0 (compatible; BumiayuHall/2.2)")
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        _ => return Vec::new(),
    };

    let body = match resp.text().await {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };

    let mut out = Vec::new();
    for caps in ddg_link_re().captures_iter(&body) {
        let raw_href = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let title_raw = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let real_url = unwrap_ddg_url(raw_href);

        if let Some(matched_domain) = is_domain_whitelisted(&real_url, &allowed) {
            let title = strip_html(title_raw);
            if !title.is_empty() {
                out.push(MedicalCitation {
                    title,
                    domain: matched_domain,
                    url: Some(real_url),
                    snippet: "Referensi terverifikasi dari domain medis whitelist.".to_string(),
                    source_type: "web_whitelist".to_string(),
                });
            }
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_red_flag_detector() {
        let alert = detect_red_flags("Saya merasakan nyeri dada dan sesak napas berat");
        assert!(alert.is_some());
        let a = alert.unwrap();
        assert_eq!(a.severity, "critical");
        assert!(a.guidance.contains("119"));
        assert!(detect_red_flags("Saya ingin minum air putih lebih banyak").is_none());
    }

    #[test]
    fn test_strict_medical_whitelist_blocks_spoofs() {
        let allowed = vec![
            "kemkes.go.id".to_string(),
            "who.int".to_string(),
            "cdc.gov".to_string(),
            "nhs.uk".to_string(),
            "mayoclinic.org".to_string(),
            "medlineplus.gov".to_string(),
        ];
        assert_eq!(
            is_domain_whitelisted("https://www.who.int/news-room/fact-sheets", &allowed),
            Some("who.int".to_string())
        );
        assert_eq!(
            is_domain_whitelisted("https://ayosehat.kemkes.go.id/artikel", &allowed),
            Some("kemkes.go.id".to_string())
        );
        // Spoofed domains must be rejected strictly
        assert_eq!(
            is_domain_whitelisted("https://who.int.evil.com/fake", &allowed),
            None
        );
        assert_eq!(
            is_domain_whitelisted("https://evil-kemkes.go.id/fake", &allowed),
            None
        );
        assert_eq!(
            is_domain_whitelisted("javascript:alert(1)", &allowed),
            None
        );
    }
}
