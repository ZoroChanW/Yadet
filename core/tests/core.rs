use chrono::{Duration, NaiveDate, NaiveDateTime};
use yadet_core::model::{Calendar, Data, Person};
use yadet_core::reminder::{self, LOCAL, TELEGRAM};
use yadet_core::store::{self, Store};
use yadet_core::{api, jalali, notify, sync};

fn date(s: &str) -> NaiveDate {
    s.parse().unwrap()
}
fn time(s: &str) -> NaiveDateTime {
    s.parse().unwrap()
}
fn person(name: &str, month: u32, day: u32, year: i32) -> Person {
    Person { id: name.into(), name: name.into(), month, day, year, updated_at: 1, ..Default::default() }
}

#[test]
fn jalali_matches_reference_table() {
    for line in include_str!("nowruz.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let y: i32 = f[0].parse().unwrap();
        assert_eq!(jalali::to_gregorian(y, 1, 1), date(f[1]), "year {y}");
        assert_eq!(jalali::is_leap(y), f[2] == "1", "leap {y}");
    }
}

#[test]
fn jalali_round_trips_every_day() {
    let mut d = date("1900-01-01");
    while d < date("2100-01-01") {
        let (y, m, day) = jalali::from_gregorian(d);
        assert!(day <= jalali::month_len(y, m));
        assert_eq!(jalali::to_gregorian(y, m, day), d);
        d += Duration::days(1);
    }
}

#[test]
fn leap_day_birthdays_still_happen() {
    let esfand = person("a", 12, 30, 1399);
    // 1405 is not leap, so 29 Esfand.
    assert_eq!(esfand.next_occurrence(date("2026-12-26")).0, jalali::to_gregorian(1405, 12, 29));
    let feb = Person { calendar: Calendar::Gregorian, ..person("b", 2, 29, 2000) };
    assert_eq!(feb.next_occurrence(date("2027-01-01")), (date("2027-02-28"), Some(27)));
}

fn one_person() -> Data {
    // 10 Dey 1405 is 2026-12-31.
    Data { people: vec![person("sara", 10, 10, 1380)], ..Data::default() }
}

fn keys(d: &mut Data, now: &str, ch: &str) -> Vec<String> {
    let list = reminder::due(d, time(now), ch);
    for r in &list {
        reminder::mark_sent(d, &r.key, time(now).date());
    }
    list.into_iter().map(|r| r.title).collect()
}

#[test]
fn each_offset_fires_once_at_the_set_time() {
    let mut d = one_person();
    assert!(keys(&mut d, "2026-12-24T08:59:00", LOCAL).is_empty());
    assert_eq!(keys(&mut d, "2026-12-24T09:00:00", LOCAL).len(), 1);
    assert!(keys(&mut d, "2026-12-24T10:00:00", LOCAL).is_empty());
    assert!(keys(&mut d, "2026-12-30T09:00:00", LOCAL)[0].contains("فردا"));
    assert!(keys(&mut d, "2026-12-31T09:00:00", LOCAL)[0].contains("امروز"));
}

#[test]
fn missed_reminders_collapse_into_the_latest() {
    let mut d = one_person();
    let got = keys(&mut d, "2026-12-30T12:00:00", TELEGRAM);
    assert_eq!(got.len(), 1);
    assert!(got[0].contains("فردا"));
}

#[test]
fn birthday_repeats_until_acknowledged_but_only_locally() {
    let mut d = one_person();
    assert_eq!(keys(&mut d, "2026-12-31T09:00:00", LOCAL).len(), 1);
    assert!(keys(&mut d, "2026-12-31T11:59:00", LOCAL).is_empty());
    assert_eq!(keys(&mut d, "2026-12-31T12:00:00", LOCAL).len(), 1);
    assert_eq!(keys(&mut d, "2026-12-31T12:00:00", TELEGRAM).len(), 1);
    assert!(keys(&mut d, "2026-12-31T15:00:00", TELEGRAM).is_empty());
    assert_eq!(reminder::next_wake(&d, time("2026-12-31T12:00:00")), Some(time("2026-12-31T15:00:00")));
    reminder::acknowledge(&mut d, "sara", date("2026-12-31"));
    assert!(keys(&mut d, "2026-12-31T18:00:00", LOCAL).is_empty());
    assert!(reminder::next_wake(&d, time("2026-12-31T18:00:00")).unwrap() > time("2027-12-01T00:00:00"));
}

#[test]
fn newer_edit_and_deletion_win_on_merge() {
    let mut mine = vec![person("a", 1, 1, 0), person("b", 1, 1, 0)];
    let newer = Person { updated_at: 5, deleted: true, ..person("a", 1, 1, 0) };
    let older = Person { updated_at: 0, day: 9, ..person("b", 1, 1, 0) };
    store::merge(&mut mine, vec![newer, older, person("c", 2, 2, 0)]);
    assert!(mine[0].deleted);
    assert_eq!(mine[1].day, 1);
    assert_eq!(mine.len(), 3);
}

#[test]
fn templates_are_escaped_without_recursion() {
    let url = notify::fill("x?to={to}&m={message}", "0912", "a&b {to}", notify::url_encode);
    assert_eq!(url, "x?to=0912&m=a%26b%20%7Bto%7D");
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("yadet-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn sync_over_tcp_merges_both_sides_and_rejects_wrong_code() {
    let (pc, phone) = (Store::new(temp("pc")), Store::new(temp("phone")));
    let code = sync::new_code();
    pc.update(|d| {
        d.sync.code = code.clone();
        d.settings.telegram.token = "secret".into();
        d.people.push(person("onpc", 1, 1, 0));
    })
    .unwrap();
    phone.update(|d| d.people.push(person("onphone", 2, 2, 0))).unwrap();

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = pc.clone();
    let t = std::thread::spawn(move || {
        let a = sync::serve_one(listener.accept().unwrap().0, &server);
        let b = sync::serve_one(listener.accept().unwrap().0, &server);
        (a, b)
    });
    assert!(sync::exchange(&phone, &sync::new_code(), addr).is_err());
    sync::exchange(&phone, &code, addr).unwrap();
    let (wrong, right) = t.join().unwrap();
    assert!(wrong.is_err() && right.is_ok());
    assert_eq!(pc.read().unwrap().people.len(), 2);
    assert_eq!(phone.read().unwrap().people.len(), 2);
    assert!(phone.read().unwrap().settings.telegram.token.is_empty());
}

#[test]
fn json_api_saves_lists_and_reports_errors() {
    let dir = temp("api");
    let d = dir.to_str().unwrap();
    let bad = api::call(d, r#"{"cmd":"save_person","person":{"name":"x","month":7,"day":31}}"#);
    assert!(bad.contains("error"), "{bad}");
    let ok = api::call(d, r#"{"cmd":"save_person","person":{"name":" علی ","month":10,"day":5}}"#);
    assert!(ok.contains("ok"), "{ok}");
    let list = api::call(d, r#"{"cmd":"list","now":"2026-12-26T10:00:00"}"#);
    assert!(list.contains("\"name\":\"علی\"") && list.contains("\"days_left\":0"), "{list}");
}

#[test]
fn damaged_data_is_not_overwritten() {
    let dir = temp("bad");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("data.json"), "{oops").unwrap();
    assert!(Store::new(&dir).update(|d| d.people.clear()).is_err());
    assert_eq!(std::fs::read_to_string(dir.join("data.json")).unwrap(), "{oops");
}

#[test]
fn sms_request_reaches_the_panel_as_configured() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let mut s = listener.accept().unwrap().0;
        let mut got = Vec::new();
        let mut buf = [0u8; 1024];
        while !got.ends_with(b"}") {
            let n = s.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n]);
        }
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        String::from_utf8(got).unwrap()
    });
    let sms = yadet_core::model::Sms {
        enabled: true,
        post: true,
        url: format!("http://127.0.0.1:{port}/send"),
        headers: "apikey: abc".into(),
        body: r#"{"to":"{to}","text":"{message}"}"#.into(),
        to: "0912".into(),
    };
    notify::send_sms(&sms, "a \"b\"\nc").unwrap();
    let request = server.join().unwrap();
    assert!(request.starts_with("POST /send ") && request.contains("apikey: abc"), "{request}");
    assert!(request.ends_with(r#"{"to":"0912","text":"a \"b\"\nc"}"#), "{request}");
}

#[test]
fn month_view_places_both_calendars_on_the_right_day() {
    let mut d = one_person();
    d.people.push(Person { calendar: Calendar::Gregorian, ..person("g", 12, 31, 0) });
    let v = reminder::month_view(&d, Calendar::Jalali, 1405, 10, date("2026-12-26"));
    // 1 Dey 1405 is Tuesday 22 December 2026.
    assert_eq!((v.blanks, v.days.len()), (3, 30));
    assert_eq!(v.days[9].people.len(), 2);
    assert!(v.days[4].today);
    assert_eq!(reminder::upcoming(&d, date("2026-12-26"))[0].weekday, "پنجشنبه");
}

#[test]
fn old_data_files_still_load_with_default_look() {
    let d: Data = serde_json::from_str(r#"{"people":[{"id":"a","name":"x","month":1,"day":1}]}"#).unwrap();
    assert_eq!((d.ui.theme.as_str(), d.ui.sound, d.people[0].photo.as_str()), ("coral", true, ""));
}

#[test]
fn backup_restores_people_and_songs_only_with_the_password() {
    let (a, b) = (Store::new(temp("bk-a")), Store::new(temp("bk-b")));
    a.update(|d| d.people.push(person("abc", 1, 1, 0))).unwrap();
    store::save_sound(&a, "abc", "MP3", b"tune").unwrap();
    let file = temp("bk-file");
    let path = file.to_str().unwrap();
    yadet_core::backup::export(&a, "secret1", path).unwrap();
    assert!(!std::fs::read(path).unwrap().windows(3).any(|w| w == b"abc"));
    assert!(yadet_core::backup::import(&b, "secret2", path).is_err());
    assert_eq!(yadet_core::backup::import(&b, "secret1", path).unwrap(), 1);
    assert_eq!(std::fs::read(b.sound_path("abc").unwrap()).unwrap(), b"tune");
}

#[test]
fn song_names_cannot_escape_the_folder() {
    let s = Store::new(temp("snd"));
    assert!(store::save_sound(&s, "../x", "mp3", b"a").is_err());
    assert!(store::save_sound(&s, "ok", "exe", b"a").is_err());
}

#[test]
fn greeting_links_and_pairing_codes() {
    use yadet_core::share;
    let p = Person { telegram: "@ali_1".into(), phone: "۰۹۱۲ ۳۴۵".into(), ..person("Ali", 1, 1, 0) };
    let l = share::links(&p, 0);
    assert!(l.telegram.starts_with("https://t.me/ali_1?text="), "{}", l.telegram);
    assert!(l.sms.starts_with("sms:0912345?body="), "{}", l.sms);
    let code = sync::new_code();
    let uri = share::pairing_uri(&code, "192.168.1.5");
    assert_eq!(share::parse_pairing(&uri), Some((code.clone(), "192.168.1.5".into())));
    assert_eq!(share::parse_pairing(&share::pairing_uri(&code, "8.8.8.8")), Some((code, String::new())));
    assert_eq!(share::parse_pairing("https://example.com"), None);
}
