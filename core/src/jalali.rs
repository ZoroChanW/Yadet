//! Jalali (Persian) <-> Gregorian conversion, after the jalaali-js algorithm.
use chrono::{Datelike, NaiveDate};

const BREAKS: [i32; 20] = [
    -61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324,
    2394, 2456, 3178,
];

/// Returns (years since the last leap year, March day of 1 Farvardin).
fn cal(jy: i32) -> (i32, u32) {
    let gy = jy + 621;
    let mut leap_j = -14;
    let mut jp = BREAKS[0];
    let mut jump = 0;
    for &jm in &BREAKS[1..] {
        jump = jm - jp;
        if jy < jm {
            break;
        }
        leap_j += jump / 33 * 8 + (jump % 33) / 4;
        jp = jm;
    }
    let mut n = jy - jp;
    leap_j += n / 33 * 8 + (n % 33 + 3) / 4;
    if jump % 33 == 4 && jump - n == 4 {
        leap_j += 1;
    }
    let leap_g = gy / 4 - (gy / 100 + 1) * 3 / 4 - 150;
    let march = 20 + leap_j - leap_g;
    if jump - n < 6 {
        n = n - jump + (jump + 4) / 33 * 33;
    }
    let mut leap = ((n + 1) % 33 - 1) % 4;
    if leap == -1 {
        leap = 4;
    }
    (leap, march as u32)
}

pub fn is_leap(jy: i32) -> bool {
    cal(jy).0 == 0
}

pub fn month_len(jy: i32, jm: u32) -> u32 {
    match jm {
        1..=6 => 31,
        7..=11 => 30,
        _ if is_leap(jy) => 30,
        _ => 29,
    }
}

fn new_year(jy: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(jy + 621, 3, cal(jy).1).expect("supported Jalali year")
}

/// `jd` must be a valid day of the month.
pub fn to_gregorian(jy: i32, jm: u32, jd: u32) -> NaiveDate {
    let before = if jm <= 7 { (jm - 1) * 31 } else { (jm - 1) * 30 + 6 };
    new_year(jy) + chrono::Duration::days((before + jd - 1) as i64)
}

pub fn from_gregorian(d: NaiveDate) -> (i32, u32, u32) {
    let mut jy = d.year() - 621;
    if d < new_year(jy) {
        jy -= 1;
    }
    let days = (d - new_year(jy)).num_days() as u32;
    if days < 186 {
        (jy, days / 31 + 1, days % 31 + 1)
    } else {
        let r = days - 186;
        (jy, r / 30 + 7, r % 30 + 1)
    }
}
