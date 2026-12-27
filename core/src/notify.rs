//! Telegram and SMS delivery. Errors never include the token or request URL.
use std::time::Duration;

use crate::i18n::t;
use crate::model::{Sms, Telegram};

fn agent(proxy: &str) -> Result<ureq::Agent, String> {
    let mut cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false);
    if !proxy.trim().is_empty() {
        let p = ureq::Proxy::new(proxy.trim()).map_err(|_| t("آدرس پروکسی نامعتبره", "Invalid proxy address").to_string())?;
        cfg = cfg.proxy(Some(p));
    }
    Ok(cfg.build().into())
}

fn network_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => t("پاسخی نیومد (اینترنت یا پروکسی رو چک کن)", "No response (check the internet or proxy)").into(),
        ureq::Error::BadUri(_) => t("آدرس نامعتبره", "Invalid address").into(),
        _ => t("اتصال برقرار نشد (اینترنت یا پروکسی رو چک کن)", "Could not connect (check the internet or proxy)").into(),
    }
}

fn finish(res: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<String, String> {
    let mut res = res.map_err(network_error)?;
    let status = res.status();
    let text = res.body_mut().read_to_string().unwrap_or_default();
    if status.is_success() {
        Ok(text)
    } else {
        let short: String = text.chars().take(200).collect();
        Err(format!("{} {}: {short}", t("خطای", "Error"), status.as_u16()))
    }
}

pub fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn telegram_url(tg: &Telegram, method: &str) -> Result<String, String> {
    let token = tg.token.trim();
    if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric() || ":_-".contains(c)) {
        return Err(t("توکن بات نامعتبره", "Invalid bot token").into());
    }
    Ok(format!("https://api.telegram.org/bot{token}/{method}"))
}

pub fn send_telegram(tg: &Telegram, text: &str) -> Result<(), String> {
    if tg.chat_id.trim().is_empty() {
        return Err(t("chat id خالیه", "The chat id is empty").into());
    }
    let body = serde_json::json!({ "chat_id": tg.chat_id.trim(), "text": text }).to_string();
    let res = agent(&tg.proxy)?
        .post(telegram_url(tg, "sendMessage")?)
        .header("Content-Type", "application/json")
        .send(body);
    finish(res).map(|_| ())
}

/// Reads the chat id of whoever last messaged the bot.
pub fn find_chat_id(tg: &Telegram) -> Result<String, String> {
    let text = finish(agent(&tg.proxy)?.get(telegram_url(tg, "getUpdates")?).call())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|_| t("پاسخ نامعتبر", "Invalid response").to_string())?;
    v["result"]
        .as_array()
        .and_then(|a| a.iter().rev().find_map(|u| u["message"]["chat"]["id"].as_i64()))
        .map(|id| id.to_string())
        .ok_or_else(|| t("اول توی تلگرام به بات یه پیام بده، بعد دوباره بزن", "Send your bot a message in Telegram first, then try again").into())
}

/// Fills {to} and {message}, escaped to suit where they are placed.
pub fn fill(template: &str, to: &str, message: &str, escape: fn(&str) -> String) -> String {
    // Split on {to} first so a message containing "{to}" is left as it is.
    template
        .split("{to}")
        .map(|part| part.replace("{message}", &escape(message)))
        .collect::<Vec<_>>()
        .join(&escape(to))
}

fn json_escape(s: &str) -> String {
    let q = serde_json::Value::String(s.into()).to_string();
    q[1..q.len() - 1].to_string()
}

pub fn send_sms(s: &Sms, message: &str) -> Result<(), String> {
    if s.url.trim().is_empty() {
        return Err(t("آدرس پنل پیامکی خالیه", "The SMS panel address is empty").into());
    }
    let url = fill(s.url.trim(), s.to.trim(), message, url_encode);
    let headers: Vec<(&str, &str)> = s
        .headers
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    let agent = agent("")?;
    let res = if s.post {
        let json = s.body.trim_start().starts_with('{');
        let escape = if json { json_escape } else { url_encode };
        let mut req = agent.post(url);
        if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
            let kind = if json { "application/json" } else { "application/x-www-form-urlencoded" };
            req = req.header("Content-Type", kind);
        }
        for (k, v) in headers {
            req = req.header(k, v);
        }
        req.send(fill(&s.body, s.to.trim(), message, escape))
    } else {
        let mut req = agent.get(url);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        req.call()
    };
    finish(res).map(|_| ())
}
