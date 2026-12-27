//! Decides what is due. Every function takes `now`, so it is testable.
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use serde::Serialize;

use crate::i18n::{english, t};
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

const GREETINGS_EN: [&str; 5] = [
    "Happy birthday {name}! I hope this year brings you lots of good news.",
    "Happy birthday, {name}! Stay well and keep smiling.",
    "{name}, you just got one year cooler. Happy birthday!",
    "Congratulations {name}! May you get everything you're wishing for.",
    "Happy birthday! {name}, I'm glad you're around.",
];

/// A ready-to-send congratulation; `pick` chooses which one.
pub fn greeting(name: &str, pick: usize) -> String {
    let list = if english() { GREETINGS_EN } else { GREETINGS };
    list[pick % list.len()].replace("{name}", name)
}

#[derive(Serialize, Clone, Debug)]
pub struct DayCell {
    pub day: u32,
    pub label: String,
    /// The same day's number in the other calendar.
    pub other: String,
    pub today: bool,
    pub weekend: bool,
    pub people: Vec<Person>,
}

#[derive(Serialize, Clone, Debug)]
pub struct MonthView {
    pub year: i32,
    pub month: u32,
    pub title: String,
    /// The span of the other calendar covered by this month.
    pub other_title: String,
    pub weekdays: Vec<String>,
    /// Empty cells before day 1.
    pub blanks: u32,
    /// 0 spring, 1 summer, 2 autumn, 3 winter.
    pub season: u32,
    pub birthdays: u32,
    pub days: Vec<DayCell>,
}

/// One month of either calendar, with the birthdays that fall in it. Weeks
/// start on Saturday in the Jalali view and on Monday in the Gregorian one.
pub fn month_view(data: &Data, system: Calendar, year: i32, month: u32, today: NaiveDate) -> MonthView {
    let gregorian = system == Calendar::Gregorian;
    let year = if gregorian { year.clamp(1900, 2100) } else { year.clamp(1280, 1478) };
    let month = month.clamp(1, 12);
    let (first, len) = if gregorian {
        let first = NaiveDate::from_ymd_opt(year, month, 1).expect("clamped date");
        let next = first.checked_add_months(chrono::Months::new(1)).expect("clamped date");
        (first, (next - first).num_days() as u32)
    } else {
        (jalali::to_gregorian(year, month, 1), jalali::month_len(year, month))
    };
    // (year, month, day) of a date in the other calendar.
    let other = |d: NaiveDate| {
        if gregorian {
            jalali::from_gregorian(d)
        } else {
            (d.year(), d.month(), d.day())
        }
    };
    let other_calendar = if gregorian { Calendar::Jalali } else { Calendar::Gregorian };
    let mut days: Vec<DayCell> = (0..len)
        .map(|i| {
            let date = first + Duration::days(i as i64);
            DayCell {
                day: i + 1,
                label: fa(i + 1),
                other: fa(other(date).2),
                today: date == today,
                // Friday in Iran; Saturday and Sunday otherwise.
                weekend: if gregorian {
                    matches!(date.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun)
                } else {
                    date.weekday() == chrono::Weekday::Fri
                },
                people: Vec::new(),
            }
        })
        .collect();
    let mut birthdays = 0;
    for p in data.people.iter().filter(|p| !p.deleted && p.validate().is_ok()) {
        let offset = (p.next_occurrence(first).0 - first).num_days() as usize;
        if let Some(cell) = days.get_mut(offset) {
            cell.people.push(p.clone());
            birthdays += 1;
        }
    }
    let (y1, m1, _) = other(first);
    let (y2, m2, _) = other(first + Duration::days(len as i64 - 1));
    let start = month_name(other_calendar, m1);
    let other_title = if m1 == m2 {
        format!("{start} {}", fa(y1))
    } else if y1 == y2 {
        format!("{start} - {} {}", month_name(other_calendar, m2), fa(y2))
    } else {
        format!("{start} {} - {} {}", fa(y1), month_name(other_calendar, m2), fa(y2))
    };
    let weekdays: [&str; 7] = match (gregorian, english()) {
        (false, false) => ["ش", "ی", "د", "س", "چ", "پ", "ج"],
        (false, true) => ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"],
        (true, false) => ["د", "س", "چ", "پ", "ج", "ش", "ی"],
        (true, true) => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    };
    let blanks = if gregorian {
        first.weekday().num_days_from_monday()
    } else {
        (first.weekday().num_days_from_sunday() + 1) % 7
    };
    // Gregorian months take the season of their middle day.
    let season_month = if gregorian { jalali::from_gregorian(first + Duration::days(14)).1 } else { month };
    MonthView {
        year,
        month,
        title: format!("{} {}", month_name(system, month), fa(year)),
        other_title,
        weekdays: weekdays.map(String::from).to_vec(),
        blanks,
        season: (season_month - 1) / 3,
        birthdays,
        days,
    }
}
pub use crate::i18n::num as fa;

const JALALI_EN: [&str; 12] = [
    "Farvardin", "Ordibehesht", "Khordad", "Tir", "Mordad", "Shahrivar", "Mehr", "Aban", "Azar",
    "Dey", "Bahman", "Esfand",
];
const GREGORIAN_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

pub fn month_name(calendar: Calendar, month: u32) -> &'static str {
    let i = (month.clamp(1, 12) - 1) as usize;
    match calendar {
        Calendar::Jalali => if english() { JALALI_EN[i] } else { JALALI_MONTHS[i] },
        Calendar::Gregorian => if english() { GREGORIAN_EN[i] } else { GREGORIAN_MONTHS[i] },
    }
}

pub fn date_label(p: &Person) -> String {
    format!("{} {}", fa(p.day), month_name(p.calendar, p.month))
}

/// Today in the Jalali calendar, the app's main one.
pub fn today_label(d: NaiveDate) -> String {
    let (y, m, day) = jalali::from_gregorian(d);
    format!("{} {} {}", fa(day), month_name(Calendar::Jalali, m), fa(y))
}

fn weekday(d: NaiveDate) -> &'static str {
    let i = d.weekday().num_days_from_sunday() as usize;
    if english() {
        ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][i]
    } else {
        WEEKDAYS[i]
    }
}

fn sign(d: NaiveDate) -> &'static str {
    let i = jalali::from_gregorian(d).1 as usize - 1;
    if english() {
        [
            "Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio",
            "Sagittarius", "Capricorn", "Aquarius", "Pisces",
        ][i]
    } else {
        SIGNS[i]
    }
}

fn turns(age: i32) -> String {
    if english() {
        format!("turns {age}")
    } else {
        format!("{} ساله می‌شه", fa(age))
    }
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
        0 => t("امروز", "Today").into(),
        1 => t("فردا", "Tomorrow").into(),
        n if english() => format!("In {n} days"),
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
                Some(a) => format!("{date_label} · {}", turns(a)),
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
                weekday: weekday(occ).into(),
                // Persian solar months coincide with the zodiac signs.
                sign: sign(occ).into(),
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
    let title = match (days, english()) {
        (0, false) => format!("امروز تولد {} است!", p.name),
        (0, true) => format!("It's {}'s birthday today!", p.name),
        (1, false) => format!("فردا تولد {} است", p.name),
        (1, true) => format!("{}'s birthday is tomorrow", p.name),
        (n, false) => format!("{} روز تا تولد {}", fa(n), p.name),
        (n, true) => format!("{n} days until {}'s birthday", p.name),
    };
    let mut body = date_label(p);
    if let Some(a) = age {
        body.push_str(" · ");
        body.push_str(&turns(a));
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
