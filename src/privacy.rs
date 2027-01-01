use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize)]
pub struct MaskResult {
    pub masked_text: String,
    pub redactions_count: usize,
    pub redacted_types: Vec<String>,
}

fn email_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,}").expect("email regex")
    })
}

fn phone_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?x)(?:\+62|62|0)[\s\-]?8[0-9]{1,3}[\s\-]?[0-9]{3,4}[\s\-]?[0-9]{3,5}")
            .expect("phone regex")
    })
}

fn nik_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b\d{16}\b").expect("nik regex"))
}

fn intro_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\b(nama\s+saya|panggil\s+saya|perkenalkan\s+saya)\s+(?:adalah\s+)?([A-Za-z]{2,}(?:\s+[A-Za-z]{2,}){0,2})")
            .expect("intro regex")
    })
}

fn address_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:jl\.|jalan)\s+[a-z0-9\.\-\s]{4,36}(?:no\.?\s*\d+[a-z]?)?")
            .expect("address regex")
    })
}

pub fn mask_pii(input: &str, known_names: &[&str]) -> MaskResult {
    let mut text = input.to_string();
    let mut count = 0usize;
    let mut types: Vec<String> = Vec::new();

    let mark = |types: &mut Vec<String>, label: &str| {
        if !types.iter().any(|t| t == label) {
            types.push(label.to_string());
        }
    };

    // 1. Emails -> [EMAIL_1]
    let mut email_idx = 0usize;
    let replaced_email = email_re().replace_all(&text, |_caps: &regex::Captures| {
        email_idx += 1;
        count += 1;
        format!("[EMAIL_{email_idx}]")
    });
    if email_idx > 0 {
        mark(&mut types, "EMAIL");
        text = replaced_email.into_owned();
    }

    // 2. NIK / 16-digit IDs -> [ID_1]
    let mut id_idx = 0usize;
    let replaced_id = nik_re().replace_all(&text, |_caps: &regex::Captures| {
        id_idx += 1;
        count += 1;
        format!("[ID_{id_idx}]")
    });
    if id_idx > 0 {
        mark(&mut types, "ID");
        text = replaced_id.into_owned();
    }

    // 3. Phone numbers -> [TELP_1]
    let mut phone_idx = 0usize;
    let replaced_phone = phone_re().replace_all(&text, |_caps: &regex::Captures| {
        phone_idx += 1;
        count += 1;
        format!("[TELP_{phone_idx}]")
    });
    if phone_idx > 0 {
        mark(&mut types, "TELP");
        text = replaced_phone.into_owned();
    }

    // 4. Street addresses -> [ALAMAT_1]
    let mut addr_idx = 0usize;
    let replaced_addr = address_re().replace_all(&text, |_caps: &regex::Captures| {
        addr_idx += 1;
        count += 1;
        format!("[ALAMAT_{addr_idx}]")
    });
    if addr_idx > 0 {
        mark(&mut types, "ALAMAT");
        text = replaced_addr.into_owned();
    }

    // 5. Self-introduction names -> "<prefix> [USER]"
    let mut intro_hits = 0usize;
    let replaced_intro = intro_name_re().replace_all(&text, |caps: &regex::Captures| {
        let prefix = caps.get(1).map(|m| m.as_str()).unwrap_or("nama saya");
        intro_hits += 1;
        count += 1;
        format!("{prefix} [USER]")
    });
    if intro_hits > 0 {
        mark(&mut types, "USER");
        text = replaced_intro.into_owned();
    }

    // 6. Known profile names -> [USER]
    let generic_skip = ["user", "admin", "kuro", "pengguna", "tamu", "guest"];
    for name in known_names {
        let clean = name.trim();
        if clean.len() < 3 || generic_skip.contains(&clean.to_ascii_lowercase().as_str()) {
            continue;
        }
        let escaped = regex::escape(clean);
        let pattern = format!(r"(?i)\b{escaped}\b");
        if let Ok(re) = Regex::new(&pattern) {
            let mut local_hits = 0usize;
            let next = re.replace_all(&text, |_caps: &regex::Captures| {
                local_hits += 1;
                count += 1;
                "[USER]"
            });
            if local_hits > 0 {
                mark(&mut types, "USER");
                text = next.into_owned();
            }
        }
    }

    MaskResult {
        masked_text: text,
        redactions_count: count,
        redacted_types: types,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mask_pii_zero_id() {
        let sample =
            "Halo, nama saya Budi Santoso, nomor HP 0812-3456-7890, email budi@contoh.id, NIK 3329010101900001, rumah di Jl. Merdeka No. 12.";
        let res = mask_pii(sample, &["Budi"]);
        assert!(res.masked_text.contains("[USER]"));
        assert!(res.masked_text.contains("[TELP_1]"));
        assert!(res.masked_text.contains("[EMAIL_1]"));
        assert!(res.masked_text.contains("[ID_1]"));
        assert!(res.masked_text.contains("[ALAMAT_1]"));
        assert!(!res.masked_text.contains("0812-3456-7890"));
        assert!(!res.masked_text.contains("budi@contoh.id"));
        assert!(!res.masked_text.contains("3329010101900001"));
        assert!(!res.masked_text.contains("Budi Santoso"));
        assert!(res.redactions_count >= 5);
    }

    #[test]
    fn test_mask_pii_preserves_normal_health_text() {
        let sample = "Tadi lari pagi 5 km 30 menit lalu beli sarapan bubur 18rb.";
        let res = mask_pii(sample, &["kuro"]);
        assert_eq!(res.masked_text, sample);
        assert_eq!(res.redactions_count, 0);
    }
}
