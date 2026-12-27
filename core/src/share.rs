//! Links that open a chat with a ready-made greeting.
use serde::Serialize;

use crate::model::Person;
use crate::notify::url_encode;
use crate::reminder::greeting;

#[derive(Serialize, Debug, Clone)]
pub struct Links {
    pub text: String,
    /// Empty when the person has no Telegram username.
    pub telegram: String,
    /// Empty when the person has no phone number.
    pub sms: String,
}

pub fn username(raw: &str) -> String {
    let u = raw.trim().trim_start_matches("https://t.me/").trim_start_matches('@');
    let ok = !u.is_empty() && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok { u.to_string() } else { String::new() }
}

pub fn phone(raw: &str) -> String {
    let p: String = raw
        .chars()
        .filter_map(|c| match c {
            '0'..='9' | '+' => Some(c),
            '۰'..='۹' => Some(char::from(b'0' + (c as u32 - '۰' as u32) as u8)),
            _ => None,
        })
        .collect();
    if p.len() >= 5 { p } else { String::new() }
}

pub fn links(p: &Person, pick: usize) -> Links {
    let text = greeting(&p.name, pick);
    let user = username(&p.telegram);
    let number = phone(&p.phone);
    let body = url_encode(&text);
    Links {
        telegram: if user.is_empty() { String::new() } else { format!("https://t.me/{user}?text={body}") },
        sms: if number.is_empty() { String::new() } else { format!("sms:{number}?body={body}") },
        text,
    }
}

/// The content of the QR code shown by the desktop app.
pub fn pairing_uri(code: &str, host: &str) -> String {
    format!("yadet://pair?code={code}&ip={host}")
}

/// Returns (code, host) from a scanned QR code.
pub fn parse_pairing(uri: &str) -> Option<(String, String)> {
    let query = uri.trim().strip_prefix("yadet://pair?")?;
    let get = |key: &str| {
        query.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('=')).unwrap_or("")
    };
    let code = get("code");
    let host = get("ip");
    let host_ok = host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_private() || ip.is_link_local());
    let code_ok = code.len() <= 32 && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (code_ok && code.len() >= 16).then(|| (code.to_string(), if host_ok { host.to_string() } else { String::new() }))
}
