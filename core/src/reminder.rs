//! Decides what is due. Every function takes `now`, so it is testable.
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use serde::Serialize;

use crate::jalali;
use crate::model::{Calendar, Data, Person};

pub const LOCAL: &str = "local";
pub const TELEGRAM: &str = "tg";
pub const SMS: &str = "sms";
/// Repeats stop at this hour so the phone stays quiet at night.
const NAG_UNTIL_HOUR: u32 = 23;

pub const JALALI_MONTHS: [&str; 12] = [
    "فروردین", "اردیبهشت", "خرداد", "تیر", "مرداد", "شهریور", "مهر", "آبان", "آذر", "دی", "بهمن",
    "اسفند",
];
pub const GREGORIAN_MONTHS: [&str; 12] = [
    "ژانویه", "فوریه", "مارس", "آوریل", "مه", "ژوئن", "ژوئیه", "اوت", "سپتامبر", "اکتبر", "نوامبر",
    "دسامبر",
];

const WEEKDAYS: [&str; 7] =
    ["یکشنبه", "دوشنبه", "سه‌شنبه", "چهارشنبه", "پنجشنبه", "جمعه", "شنبه"];
const SIGNS: [&str; 12] = [
    "حمل", "ثور", "جوزا", "سرطان", "اسد", "سنبله", "میزان", "عقرب", "قوس", "جدی", "دلو", "حوت",
];
const GREETINGS: [&str; 5] = [
    "{name} جان، تولدت مبارک! امیدوارم امسال پر از خبرهای خوب باشه.",
    "تولدت مبارک {name}! همیشه بخندی و سالم باشی.",
    "{name} عزیز، یه سال باحال‌تر شدی! تولدت مبارک.",
    "مبارکه {name}! آرزو می‌کنم به هرچی می‌خوای برسی.",
    "تولدت مبارک رفیق! {name}، خوشحالم که هستی.",
];

/// A ready-to-send congratulation; `pick` chooses which one.
pub fn greeting(name: &str, pick: usize) -> String {
    GREETINGS[pick % GREETINGS.len()].replace("{name}", name)
}

#[derive(Serialize, Clone, Debug)]
pub struct DayCell {
    pub day: u32,
    pub today: bool,
    pub people: Vec<Person>,
}

#[derive(Serialize, Clone, Debug)]
pub struct MonthView {
    pub year: i32,
    pub month: u32,
    pub title: String,
    /// Empty cells before day 1 in a week that starts on Saturday.
    pub blanks: u32,
    pub days: Vec<DayCell>,
}

/// One Jalali month with the birthdays that fall in it.
pub fn month_view(data: &Data, year: i32, month: u32, today: NaiveDate) -> MonthView {
    let year = year.clamp(1250, 1500);
    let month = month.clamp(1, 12);
    let first = jalali::to_gregorian(year, month, 1);
    let mut days: Vec<DayCell> = (0..jalali::month_len(year, month))
        .map(|i| DayCell {
            day: i + 1,
            today: first + Duration::days(i as i64) == today,
            people: Vec::new(),
        })
        .collect();
    for p in data.people.iter().filter(|p| !p.deleted && p.validate().is_ok()) {
        let offset = (p.next_occurrence(first).0 - first).num_days() as usize;
        if let Some(cell) = days.get_mut(offset) {
            cell.people.push(p.clone());
        }
    }
    MonthView {
        year,
        month,
        title: format!("{} {}", JALALI_MONTHS[month as usize - 1], fa(year)),
        blanks: (first.weekday().num_days_from_sunday() + 1) % 7,
        days,
    }
}

pub fn fa(s: impl ToString) -> String {
    s.to_string()
        .chars()
        .map(|c| c.to_digit(10).map_or(c, |d| char::from_u32(0x6F0 + d).unwrap_or(c)))
        .collect()
}

pub fn date_label(p: &Person) -> String {
    let months = match p.calendar {
        Calendar::Jalali => &JALALI_MONTHS,
        Calendar::Gregorian => &GREGORIAN_MONTHS,
    };
    let name = months.get((p.month as usize).wrapping_sub(1)).copied().unwrap_or("");
    format!("{} {name}", fa(p.day))
}

pub fn today_label(d: NaiveDate) -> String {
    let (y, m, day) = jalali::from_gregorian(d);
    format!("{} {} {}", fa(day), JALALI_MONTHS[m as usize - 1], fa(y))
}

#[derive(Serialize, Clone, Debug)]
pub struct Upcoming {
    #[serde(flatten)]
    pub person: Person,
    pub days_left: i64,
    pub age: Option<i32>,
    pub date_label: String,
    pub subtitle: String,
    pub countdown: String,
    pub acked: bool,
    /// Weekday of the next birthday and the birth month's zodiac sign.
    pub weekday: String,
    pub sign: String,
}

pub fn countdown(days: i64) -> String {
    match days {
        0 => "امروز".into(),
        1 => "فردا".into(),
        n => format!("{} روز دیگه", fa(n)),
    }
}

fn ack_key(id: &str, occ: NaiveDate) -> String {
    format!("ack|{id}|{occ}")
}

pub fn upcoming(data: &Data, today: NaiveDate) -> Vec<Upcoming> {
    let mut list: Vec<Upcoming> = data
        .people
        .iter()
        .filter(|p| !p.deleted && p.validate().is_ok())
        .map(|p| {
            let (occ, age) = p.next_occurrence(today);
            let days_left = (occ - today).num_days();
            let date_label = date_label(p);
            let subtitle = match age {
                Some(a) => format!("{date_label} · {} ساله می‌شه", fa(a)),
                None => date_label.clone(),
            };
            Upcoming {
                person: p.clone(),
                days_left,
                age,
                date_label,
                subtitle,
                countdown: countdown(days_left),
                acked: data.sent.contains(&ack_key(&p.id, occ)),
                weekday: WEEKDAYS[occ.weekday().num_days_from_sunday() as usize].into(),
                // Persian solar months coincide with the zodiac signs.
                sign: SIGNS[jalali::from_gregorian(occ).1 as usize - 1].into(),
            }
        })
        .collect();
    list.sort_by(|a, b| a.days_left.cmp(&b.days_left).then(a.person.name.cmp(&b.person.name)));
    list
}

pub fn acknowledge(data: &mut Data, id: &str, today: NaiveDate) {
    if let Some(p) = data.people.iter().find(|p| p.id == id && !p.deleted) {
        let key = ack_key(id, p.next_occurrence(today).0);
        if !data.sent.contains(&key) {
            data.sent.push(key);
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Reminder {
    pub key: String,
    pub person_id: String,
    pub title: String,
    pub body: String,
    pub today: bool,
    pub name: String,
}

fn minutes(data: &Data) -> i64 {
    (data.settings.hour.min(23) * 60 + data.settings.minute.min(59)) as i64
}

fn at(date: NaiveDate, mins: i64) -> NaiveDateTime {
    date.and_hms_opt(0, 0, 0).expect("midnight") + Duration::minutes(mins)
}

/// Fire times on the birthday itself: the set time, then every `nag_hours`.
fn nag_slots(data: &Data, day: NaiveDate) -> Vec<NaiveDateTime> {
    let first = at(day, minutes(data));
    let mut slots = vec![first];
    let step = data.settings.nag_hours as i64;
    if step > 0 {
        let mut t = first + Duration::hours(step);
        while t <= at(day, NAG_UNTIL_HOUR as i64 * 60) {
            slots.push(t);
            t += Duration::hours(step);
        }
    }
    slots
}

fn message(p: &Person, days: i64, age: Option<i32>) -> (String, String) {
    let title = match days {
        0 => format!("امروز تولد {} است!", p.name),
        1 => format!("فردا تولد {} است", p.name),
        n => format!("{} روز تا تولد {}", fa(n), p.name),
    };
    let mut body = date_label(p);
    if let Some(a) = age {
        body.push_str(&format!(" · {} ساله می‌شه", fa(a)));
    }
    if !p.note.trim().is_empty() {
        body.push('\n');
        body.push_str(p.note.trim());
    }
    (title, body)
}

/// Reminders that should go out on `channel` right now. If the device was off,
/// only the most recent missed one is returned.
pub fn due(data: &Data, now: NaiveDateTime, channel: &str) -> Vec<Reminder> {
    let today = now.date();
    let mut out = Vec::new();
    for p in data.people.iter().filter(|p| !p.deleted && p.validate().is_ok()) {
        let (occ, age) = p.next_occurrence(today);
        let offset = data
            .settings
            .offsets
            .iter()
            .copied()
            .filter(|&o| o <= 365 && at(occ - Duration::days(o as i64), minutes(data)) <= now)
            .min();
        let Some(offset) = offset else { continue };
        let mut key = format!("{channel}|{}|{occ}|{offset}", p.id);
        let is_today = occ == today;
        // Only on-device notifications repeat; SMS costs money.
        if channel == LOCAL && is_today && offset == 0 {
            if data.sent.contains(&ack_key(&p.id, occ)) {
                continue;
            }
            let slot = nag_slots(data, occ).iter().filter(|&&s| s <= now).count();
            key.push_str(&format!("|{slot}"));
        }
        if data.sent.contains(&key) {
            continue;
        }
        let (title, body) = message(p, (occ - today).num_days(), age);
        out.push(Reminder {
            key,
            person_id: p.id.clone(),
            title,
            body,
            today: is_today,
            name: p.name.clone(),
        });
    }
    out
}

pub fn mark_sent(data: &mut Data, key: &str, today: NaiveDate) {
    data.sent.push(key.to_string());
    // Forget entries for birthdays more than a year old.
    let limit = (today - Duration::days(400)).to_string();
    data.sent.retain(|k| k.split('|').nth(2).is_none_or(|d| d >= limit.as_str()));
}

/// Next moment at which something may become due.
pub fn next_wake(data: &Data, now: NaiveDateTime) -> Option<NaiveDateTime> {
    let mut best: Option<NaiveDateTime> = None;
    let mut consider = |t: NaiveDateTime| {
        if t > now && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    };
    for p in data.people.iter().filter(|p| !p.deleted && p.validate().is_ok()) {
        let first = p.next_occurrence(now.date()).0;
        let second = p.next_occurrence(first + Duration::days(1)).0;
        for occ in [first, second] {
            for &o in data.settings.offsets.iter().filter(|&&o| o <= 365) {
                consider(at(occ - Duration::days(o as i64), minutes(data)));
            }
            if data.settings.offsets.contains(&0) && !data.sent.contains(&ack_key(&p.id, occ)) {
                nag_slots(data, occ).into_iter().for_each(&mut consider);
            }
        }
    }
    best
}
