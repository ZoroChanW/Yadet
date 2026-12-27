use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::i18n::t;
use crate::jalali;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Calendar {
    #[default]
    Jalali,
    Gregorian,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub calendar: Calendar,
    pub month: u32,
    pub day: u32,
    /// Birth year in `calendar`; 0 when unknown.
    pub year: i32,
    pub note: String,
    /// The person's own number and Telegram username, for greetings.
    pub phone: String,
    pub telegram: String,
    /// Small square JPEG, base64; empty = none. Travels with sync.
    pub photo: String,
    /// Milliseconds since the epoch; the newer copy wins during sync.
    pub updated_at: i64,
    /// Tombstone, so that deletions reach the other device.
    pub deleted: bool,
}

fn gregorian_month_len(y: i32, m: u32) -> u32 {
    let next = if m == 12 {
        NaiveDate::from_ymd_opt(y + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(y, m + 1, 1)
    };
    next.and_then(|d| d.pred_opt()).map_or(30, |d| d.day())
}

impl Person {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err(t("اسم رو وارد کن", "Enter a name").into());
        }
        if self.photo.len() > 300_000 {
            return Err(t("عکس خیلی بزرگه", "The photo is too large").into());
        }
        let max = match (self.calendar, self.month) {
            (Calendar::Jalali, 1..=6) => 31,
            (Calendar::Jalali, 7..=12) => 30,
            (Calendar::Gregorian, 2) => 29,
            (Calendar::Gregorian, 1..=12) => gregorian_month_len(2000, self.month),
            _ => return Err(t("ماه نامعتبره", "Invalid month").into()),
        };
        if self.day < 1 || self.day > max {
            return Err(t("روز برای این ماه نامعتبره", "Invalid day for this month").into());
        }
        let ok = match self.calendar {
            Calendar::Jalali => self.year == 0 || (1250..=1500).contains(&self.year),
            Calendar::Gregorian => self.year == 0 || (1870..=2120).contains(&self.year),
        };
        if !ok {
            return Err(t("سال تولد نامعتبره (یا خالی بذار)", "Invalid birth year (or leave it empty)").into());
        }
        Ok(())
    }

    /// The birthday in a given year of the person's calendar. 30 Esfand and
    /// 29 February fall back to the last day of the month in common years.
    fn occurrence_in(&self, year: i32) -> NaiveDate {
        match self.calendar {
            Calendar::Jalali => {
                let d = self.day.min(jalali::month_len(year, self.month));
                jalali::to_gregorian(year, self.month, d)
            }
            Calendar::Gregorian => {
                let d = self.day.min(gregorian_month_len(year, self.month));
                NaiveDate::from_ymd_opt(year, self.month, d).expect("validated date")
            }
        }
    }

    /// First birthday on or after `from`, with the age reached on it.
    pub fn next_occurrence(&self, from: NaiveDate) -> (NaiveDate, Option<i32>) {
        let mut year = match self.calendar {
            Calendar::Jalali => jalali::from_gregorian(from).0,
            Calendar::Gregorian => from.year(),
        };
        let mut date = self.occurrence_in(year);
        if date < from {
            year += 1;
            date = self.occurrence_in(year);
        }
        let age = (self.year != 0 && year > self.year).then(|| year - self.year);
        (date, age)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Telegram {
    pub enabled: bool,
    pub token: String,
    pub chat_id: String,
    /// e.g. socks5://127.0.0.1:10808 or http://127.0.0.1:10809; empty = direct.
    pub proxy: String,
}

/// A generic HTTP request, so any personal SMS panel can be plugged in.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Sms {
    pub enabled: bool,
    pub post: bool,
    /// May contain {to} and {message}.
    pub url: String,
    /// One "Name: value" per line.
    pub headers: String,
    /// Used for POST; may contain {to} and {message}.
    pub body: String,
    /// The user's own number.
    pub to: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// Days before the birthday on which to remind.
    pub offsets: Vec<u32>,
    pub hour: u32,
    pub minute: u32,
    /// On the birthday, repeat every N hours until acknowledged; 0 = off.
    pub nag_hours: u32,
    pub telegram: Telegram,
    pub sms: Sms,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            offsets: vec![7, 1, 0],
            hour: 9,
            minute: 0,
            nag_hours: 3,
            telegram: Telegram::default(),
            sms: Sms::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SyncConfig {
    /// Pairing code shared by the two devices.
    pub code: String,
    /// Last address that answered, tried when discovery finds nothing.
    pub host: String,
}

pub const THEMES: [&str; 5] = ["coral", "ocean", "forest", "violet", "light"];

/// Per-device look and sound.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct UiPrefs {
    pub theme: String,
    pub sound: bool,
    /// "fa" or "en".
    pub lang: String,
}

impl Default for UiPrefs {
    fn default() -> Self {
        UiPrefs { theme: THEMES[0].into(), sound: true, lang: "fa".into() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Data {
    pub ui: UiPrefs,
    pub people: Vec<Person>,
    pub settings: Settings,
    pub sync: SyncConfig,
    /// Person id to the file name of their birthday song. Stays on this device.
    pub sounds: std::collections::BTreeMap<String, String>,
    /// Reminders already delivered and birthdays acknowledged.
    pub sent: Vec<String>,
}
