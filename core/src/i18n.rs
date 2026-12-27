//! Two languages, chosen per device. The flag follows the loaded data file.
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_lang(code: &str) {
    ENGLISH.store(code == "en", Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// The Persian or the English text.
pub fn t<'a>(fa: &'a str, en: &'a str) -> &'a str {
    if english() {
        en
    } else {
        fa
    }
}

/// A number in the digits of the current language.
pub fn num(n: impl ToString) -> String {
    let s = n.to_string();
    if english() {
        return s;
    }
    s.chars()
        .map(|c| c.to_digit(10).map_or(c, |d| char::from_u32(0x6F0 + d).unwrap_or(c)))
        .collect()
}
