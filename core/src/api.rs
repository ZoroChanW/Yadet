//! Operations shared by both apps. Android reaches them as JSON through JNI.
use chrono::NaiveDateTime;
use serde_json::{json, Value};

use crate::model::{Person, Settings, Sms, Telegram, UiPrefs};
use crate::reminder::{self, Reminder, LOCAL, SMS, TELEGRAM};
use crate::store::{self, Store};
use crate::{jalali, notify, sync};

/// Returns the on-device notifications due now and marks them delivered.
pub fn take_local(store: &Store, now: NaiveDateTime) -> Result<Vec<Reminder>, String> {
    store.update(|d| {
        let list = reminder::due(d, now, LOCAL);
        for r in &list {
            reminder::mark_sent(d, &r.key, now.date());
        }
        list
    })
}

/// Sends due Telegram/SMS messages. Failures stay unmarked and are retried.
/// Returns one error text per failed message.
pub fn send_remote(store: &Store, now: NaiveDateTime) -> Result<Vec<String>, String> {
    // Keeps two callers from sending the same message twice.
    static SENDING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = SENDING.lock().unwrap_or_else(|e| e.into_inner());
    let data = store.read()?;
    let mut errors = Vec::new();
    let mut jobs = Vec::new();
    if data.settings.telegram.enabled {
        jobs.extend(reminder::due(&data, now, TELEGRAM).into_iter().map(|r| (TELEGRAM, r)));
    }
    if data.settings.sms.enabled {
        jobs.extend(reminder::due(&data, now, SMS).into_iter().map(|r| (SMS, r)));
    }
    for (channel, r) in jobs {
        let text = format!("{}\n{}", r.title, r.body);
        let result = if channel == TELEGRAM {
            notify::send_telegram(&data.settings.telegram, &text)
        } else {
            notify::send_sms(&data.settings.sms, &text)
        };
        match result {
            Ok(()) => store.update(|d| reminder::mark_sent(d, &r.key, now.date()))?,
            Err(e) => {
                let name = if channel == TELEGRAM { "تلگرام" } else { "پیامک" };
                errors.push(format!("{name}: {e}"));
            }
        }
    }
    Ok(errors)
}

pub const TEST_TEXT: &str = "پیام آزمایشی از «یادت باشه»";

fn arg<T: serde::de::DeserializeOwned>(v: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(v[key].clone()).map_err(|e| format!("{key}: {e}"))
}

fn run(store: &Store, req: &Value) -> Result<Value, String> {
    // Local wall-clock time supplied by the caller, "YYYY-MM-DDTHH:MM:SS".
    let now = || arg::<NaiveDateTime>(req, "now");
    let text = |k: &str| req[k].as_str().unwrap_or_default().to_string();
    Ok(match req["cmd"].as_str().unwrap_or_default() {
        "list" => {
            let d = store.read()?;
            let today = now()?.date();
            json!({ "people": reminder::upcoming(&d, today), "today": reminder::today_label(today) })
        }
        "save_person" => {
            let p: Person = arg(req, "person")?;
            store.update(|d| store::upsert(d, p))??;
            Value::Null
        }
        "delete_person" => {
            store.update(|d| store::delete(d, &text("id")))?;
            Value::Null
        }
        "ack" => {
            let today = now()?.date();
            store.update(|d| reminder::acknowledge(d, &text("id"), today))?;
            Value::Null
        }
        "get_config" => {
            let d = store.read()?;
            json!({ "settings": d.settings, "sync": d.sync, "ui": d.ui })
        }
        "save_settings" => {
            let s: Settings = arg(req, "settings")?;
            store.update(|d| d.settings = s)?;
            Value::Null
        }
        "set_ui" => {
            let ui: UiPrefs = arg(req, "ui")?;
            store.update(|d| d.ui = ui)?;
            Value::Null
        }
        "month" => {
            let d = store.read()?;
            let today = now()?.date();
            let (ty, tm, _) = jalali::from_gregorian(today);
            // Zero or missing means the current month.
            let year = req["year"].as_i64().filter(|&y| y != 0).map_or(ty, |y| y as i32);
            let month = req["month"].as_u64().filter(|&m| m != 0).map_or(tm, |m| m as u32);
            json!(reminder::month_view(&d, year, month, today))
        }
        "greeting" => json!(reminder::greeting(&text("name"), store::now_ms() as usize)),
        "take_local" => json!(take_local(store, now()?)?),
        "send_remote" => json!(send_remote(store, now()?)?),
        "next_wake" => json!(reminder::next_wake(&store.read()?, now()?)),
        "test_telegram" => {
            let t: Telegram = arg(req, "telegram")?;
            notify::send_telegram(&t, TEST_TEXT)?;
            Value::Null
        }
        "find_chat_id" => {
            let t: Telegram = arg(req, "telegram")?;
            json!(notify::find_chat_id(&t)?)
        }
        "test_sms" => {
            let s: Sms = arg(req, "sms")?;
            notify::send_sms(&s, TEST_TEXT)?;
            Value::Null
        }
        "sync" => {
            sync::sync_now(store, &text("code"), &text("host"))?;
            Value::Null
        }
        other => return Err(format!("unknown command: {other}")),
    })
}

/// `{"cmd": ...}` in, `{"ok": value}` or `{"error": text}` out.
pub fn call(data_dir: &str, request: &str) -> String {
    let result = serde_json::from_str::<Value>(request)
        .map_err(|e| e.to_string())
        .and_then(|req| run(&Store::new(data_dir), &req));
    match result {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    }
    .to_string()
}
