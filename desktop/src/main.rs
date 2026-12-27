#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::time::Duration;

use chrono::{Local, NaiveDate, NaiveDateTime};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use yadet_core::model::{Calendar, Data, Person, Settings, Sms, Telegram, UiPrefs, THEMES};
use yadet_core::reminder::{self, fa, GREGORIAN_MONTHS, JALALI_MONTHS};
use yadet_core::store::{self, Store};
use yadet_core::{api, jalali, notify, sync};

mod photo;
mod platform;

slint::include_modules!();

const OFFSETS: [u32; 6] = [30, 14, 7, 3, 1, 0];
const INSTANCE_PORT: u16 = 47812;

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

fn today() -> NaiveDate {
    now().date()
}

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("YADET_DIR") {
        return dir.into();
    }
    if let Ok(dir) = std::env::var("APPDATA") {
        return PathBuf::from(dir).join("Yadet");
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".local/share/yadet")
}

/// Accepts Persian and Arabic digits as well as Latin ones.
fn latin(s: &str) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            _ => c,
        })
        .collect()
}

fn number<T: std::str::FromStr>(s: &str, empty: T) -> Result<T, String> {
    let s = latin(s);
    if s.is_empty() {
        return Ok(empty);
    }
    s.parse().map_err(|_| format!("عدد نامعتبر: {s}"))
}

/// Shows the address other devices on the LAN would use. Nothing is sent.
fn local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.168.1.1:9")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "نامشخص".into())
}

fn set_months(ui: &App, gregorian: bool) {
    let names = if gregorian { GREGORIAN_MONTHS } else { JALALI_MONTHS };
    let model: Vec<SharedString> = names.iter().map(|&m| m.into()).collect();
    ui.set_months(ModelRc::new(VecModel::from(model)));
}

fn initial(name: &str) -> SharedString {
    name.chars().take(1).collect::<String>().into()
}

fn friend(p: &Person) -> Friend {
    let image = photo::decode(&p.photo);
    Friend {
        id: p.id.as_str().into(),
        name: p.name.as_str().into(),
        initial: initial(&p.name),
        has_photo: image.is_some(),
        photo: image.unwrap_or_default(),
        ..Friend::default()
    }
}

thread_local! {
    /// The Jalali month on screen; (0, 0) = the current one.
    static SHOWN: Cell<(i32, u32)> = const { Cell::new((0, 0)) };
    static PHOTO: RefCell<String> = const { RefCell::new(String::new()) };
    static PARTY: RefCell<String> = const { RefCell::new(String::new()) };
}

fn shown_month() -> (i32, u32) {
    let (y, m) = SHOWN.get();
    if y == 0 {
        let (y, m, _) = jalali::from_gregorian(today());
        (y, m)
    } else {
        (y, m)
    }
}

fn refresh_calendar(ui: &App, data: &Data) {
    let (year, month) = shown_month();
    let view = reminder::month_view(data, year, month, today());
    let selected = ui.get_selected_day();
    let people: Vec<Friend> = view
        .days
        .iter()
        .filter(|d| d.day as i32 == selected)
        .flat_map(|d| d.people.iter().take(3).map(friend))
        .collect();
    let days: Vec<Day> = view
        .days
        .iter()
        .map(|d| {
            let first = d.people.first().map(friend);
            Day {
                number: fa(d.day).into(),
                today: d.today,
                count: d.people.len() as i32,
                more: format!("{}+", fa(d.people.len().saturating_sub(1))).into(),
                name: first.as_ref().map(|f| f.name.clone()).unwrap_or_default(),
                initial: first.as_ref().map(|f| f.initial.clone()).unwrap_or_default(),
                has_photo: first.as_ref().is_some_and(|f| f.has_photo),
                photo: first.map(|f| f.photo).unwrap_or_default(),
            }
        })
        .collect();
    ui.set_days(ModelRc::new(VecModel::from(days)));
    ui.set_day_people(ModelRc::new(VecModel::from(people)));
    ui.set_blanks(view.blanks as i32);
    ui.set_month_title(view.title.into());
}

fn set_form_photo(ui: &App, encoded: &str) {
    let image = photo::decode(encoded);
    ui.set_p_has_photo(image.is_some());
    ui.set_p_image(image.unwrap_or_default());
    PHOTO.set(encoded.to_string());
}

fn celebrate(ui: &App, store: &Store, id: &str, name: &str) {
    let photo = store
        .read()
        .ok()
        .and_then(|d| d.people.into_iter().find(|p| p.id == id))
        .and_then(|p| photo::decode(&p.photo));
    PARTY.set(id.to_string());
    ui.set_party_name(name.into());
    ui.set_party_has_photo(photo.is_some());
    ui.set_party_photo(photo.unwrap_or_default());
    ui.set_party(true);
    let _ = ui.show();
    ui.window().set_minimized(false);
    if ui.get_sound() {
        platform::play_party();
    }
}

fn refresh(ui: &App, store: &Store) {
    let data = match store.read() {
        Ok(d) => d,
        Err(e) => return ui.set_status(e.into()),
    };
    let friends: Vec<Friend> = reminder::upcoming(&data, today())
        .into_iter()
        .map(|u| {
            let subtitle = format!("{} · {} · {}", u.subtitle, u.weekday, u.sign);
            Friend {
                subtitle: subtitle.into(),
                countdown: u.countdown.into(),
                today: u.days_left == 0,
                soon: u.days_left <= 7,
                acked: u.acked,
                ..friend(&u.person)
            }
        })
        .collect();
    ui.set_friends(ModelRc::new(VecModel::from(friends)));
    ui.set_today(reminder::today_label(today()).into());
    refresh_calendar(ui, &data);
}

fn load_settings(ui: &App, data: &Data) {
    let s = &data.settings;
    let offsets: Vec<bool> = OFFSETS.iter().map(|o| s.offsets.contains(o)).collect();
    ui.set_offsets(ModelRc::new(VecModel::from(offsets)));
    ui.set_time(format!("{:02}:{:02}", s.hour, s.minute).into());
    ui.set_nag(fa(s.nag_hours).into());
    ui.set_tg_on(s.telegram.enabled);
    ui.set_tg_token(s.telegram.token.as_str().into());
    ui.set_tg_chat(s.telegram.chat_id.as_str().into());
    ui.set_tg_proxy(s.telegram.proxy.as_str().into());
    ui.set_sms_on(s.sms.enabled);
    ui.set_sms_post(s.sms.post);
    ui.set_sms_url(s.sms.url.as_str().into());
    ui.set_sms_headers(s.sms.headers.as_str().into());
    ui.set_sms_body(s.sms.body.as_str().into());
    ui.set_sms_to(s.sms.to.as_str().into());
}

fn telegram_form(ui: &App) -> Telegram {
    Telegram {
        enabled: ui.get_tg_on(),
        token: ui.get_tg_token().trim().to_string(),
        chat_id: latin(&ui.get_tg_chat()),
        proxy: ui.get_tg_proxy().trim().to_string(),
    }
}

fn sms_form(ui: &App) -> Sms {
    Sms {
        enabled: ui.get_sms_on(),
        post: ui.get_sms_post(),
        url: ui.get_sms_url().trim().to_string(),
        headers: ui.get_sms_headers().to_string(),
        body: ui.get_sms_body().to_string(),
        to: latin(&ui.get_sms_to()),
    }
}

fn settings_form(ui: &App) -> Result<Settings, String> {
    use slint::Model;
    let flags = ui.get_offsets();
    let time = latin(&ui.get_time());
    let (h, m) = time.split_once(':').ok_or("ساعت رو مثل 09:00 وارد کن")?;
    let (hour, minute) = (number::<u32>(h, 99)?, number::<u32>(m, 99)?);
    if hour > 23 || minute > 59 {
        return Err("ساعت نامعتبره".into());
    }
    Ok(Settings {
        offsets: OFFSETS.iter().enumerate().filter(|(i, _)| flags.row_data(*i) == Some(true)).map(|(_, &o)| o).collect(),
        hour,
        minute,
        nag_hours: number(&ui.get_nag(), 0)?,
        telegram: telegram_form(ui),
        sms: sms_form(ui),
    })
}

fn person_form(ui: &App) -> Result<Person, String> {
    Ok(Person {
        id: ui.get_p_id().to_string(),
        name: ui.get_p_name().to_string(),
        calendar: if ui.get_p_gregorian() { Calendar::Gregorian } else { Calendar::Jalali },
        month: ui.get_p_month() as u32,
        day: number(&ui.get_p_day(), 0)?,
        year: number(&ui.get_p_year(), 0)?,
        note: ui.get_p_note().to_string(),
        photo: PHOTO.with_borrow(Clone::clone),
        ..Person::default()
    })
}

fn fill_form(ui: &App, p: &Person) {
    let blank = |n: i64| if n == 0 { String::new() } else { fa(n) };
    let gregorian = p.calendar == Calendar::Gregorian;
    ui.set_p_id(p.id.as_str().into());
    ui.set_p_name(p.name.as_str().into());
    ui.set_p_day(blank(p.day as i64).into());
    ui.set_p_month(p.month.max(1) as i32);
    ui.set_p_year(blank(p.year as i64).into());
    ui.set_p_note(p.note.as_str().into());
    set_form_photo(ui, &p.photo);
    ui.set_p_gregorian(gregorian);
    set_months(ui, gregorian);
    ui.set_page(1);
}

/// Runs a network call off the UI thread and reports the outcome.
fn in_background<T: Send + 'static>(
    ui: &App,
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
    done: impl FnOnce(&App, T) + Send + 'static,
) {
    ui.set_status("در حال ارسال…".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = job();
        let _ = weak.upgrade_in_event_loop(move |ui| match result {
            Ok(v) => done(&ui, v),
            Err(e) => ui.set_status(e.into()),
        });
    });
}

fn wire(ui: &App, store: &Store) {
    macro_rules! on {
        ($method:ident, |$ui:ident, $store:ident $(, $arg:ident)*| $body:block) => {{
            let weak = ui.as_weak();
            let $store = store.clone();
            ui.$method(move |$($arg),*| {
                if let Some($ui) = weak.upgrade() $body
            });
        }};
    }
    on!(on_new_person, |ui, _store| {
        let month = jalali::from_gregorian(today()).1;
        fill_form(&ui, &Person { month, ..Person::default() });
    });
    on!(on_edit, |ui, store, id| {
        if let Ok(d) = store.read() {
            if let Some(p) = d.people.iter().find(|p| p.id == id.as_str()) {
                fill_form(&ui, p);
            }
        }
    });
    on!(on_set_calendar, |ui, _store, gregorian| {
        if gregorian != ui.get_p_gregorian() {
            // A date typed for one calendar means nothing in the other.
            ui.set_p_day("".into());
            ui.set_p_year("".into());
            ui.set_p_gregorian(gregorian);
            set_months(&ui, gregorian);
        }
    });
    on!(on_save_person, |ui, store| {
        let result = person_form(&ui).and_then(|p| store.update(|d| store::upsert(d, p))?);
        match result {
            Ok(()) => {
                ui.set_status("ذخیره شد".into());
                ui.set_page(0);
                refresh(&ui, &store);
            }
            Err(e) => ui.set_status(e.into()),
        }
    });
    on!(on_remove, |ui, store, id| {
        if let Err(e) = store.update(|d| store::delete(d, &id)) {
            ui.set_status(e.into());
        }
        refresh(&ui, &store);
    });
    on!(on_ack, |ui, store, id| {
        if let Err(e) = store.update(|d| reminder::acknowledge(d, &id, today())) {
            ui.set_status(e.into());
        }
        refresh(&ui, &store);
    });
    on!(on_save_settings, |ui, store| {
        let result = settings_form(&ui)
            .and_then(|s| store.update(|d| d.settings = s));
        ui.set_status(match result {
            Ok(()) => "تنظیمات ذخیره شد".into(),
            Err(e) => e.into(),
        });
    });
    on!(on_test_telegram, |ui, _store| {
        let t = telegram_form(&ui);
        in_background(&ui, move || notify::send_telegram(&t, api::TEST_TEXT),
            |ui, _| ui.set_status("پیام رفت".into()));
    });
    on!(on_find_chat, |ui, _store| {
        let t = telegram_form(&ui);
        in_background(&ui, move || notify::find_chat_id(&t), |ui, id| {
            ui.set_tg_chat(id.into());
            ui.set_status("پیدا شد؛ ذخیره‌ی تنظیمات رو بزن".into());
        });
    });
    on!(on_test_sms, |ui, _store| {
        let s = sms_form(&ui);
        in_background(&ui, move || notify::send_sms(&s, api::TEST_TEXT),
            |ui, _| ui.set_status("پنل درخواست رو قبول کرد؛ گوشیت رو چک کن".into()));
    });
    on!(on_preset_kavenegar, |ui, _store| {
        ui.set_sms_post(false);
        ui.set_sms_url("https://api.kavenegar.com/v1/API_KEY/sms/send.json?receptor={to}&message={message}".into());
        ui.set_status("به جای API_KEY کلید پنلت رو بذار".into());
    });
    on!(on_pick_photo, |ui, _store| {
        match photo::pick() {
            Ok(Some(encoded)) => set_form_photo(&ui, &encoded),
            Ok(None) => {}
            Err(e) => ui.set_status(e.into()),
        }
    });
    on!(on_drop_photo, |ui, _store| { set_form_photo(&ui, ""); });
    on!(on_copy_greeting, |ui, _store, name| {
        let text = reminder::greeting(&name, store::now_ms() as usize);
        let copied = arboard::Clipboard::new().and_then(|mut c| c.set_text(text));
        ui.set_status(match copied {
            Ok(()) => "پیام تبریک کپی شد".into(),
            Err(_) => "کپی نشد".into(),
        });
    });
    on!(on_open_calendar, |ui, store| {
        SHOWN.set((0, 0));
        ui.set_selected_day(jalali::from_gregorian(today()).2 as i32);
        refresh(&ui, &store);
    });
    on!(on_move_month, |ui, store, step| {
        let (y, m) = shown_month();
        let n = y * 12 + m as i32 - 1 + step;
        SHOWN.set(((n / 12).clamp(1250, 1500), (n % 12) as u32 + 1));
        ui.set_selected_day(0);
        refresh(&ui, &store);
    });
    on!(on_select_day, |ui, store, day| {
        ui.set_selected_day(day);
        if let Ok(d) = store.read() {
            refresh_calendar(&ui, &d);
        }
    });
    on!(on_new_on_day, |ui, _store| {
        let month = shown_month().1;
        let day = ui.get_selected_day().max(1) as u32;
        fill_form(&ui, &Person { month, day, ..Person::default() });
    });
    on!(on_pick_theme, |ui, store, index| {
        ui.set_theme_index(index);
        let theme = THEMES[(index as usize).min(THEMES.len() - 1)].to_string();
        if let Err(e) = store.update(|d| d.ui.theme = theme) {
            ui.set_status(e.into());
        }
    });
    on!(on_look_changed, |ui, store| {
        let sound = ui.get_sound();
        let result = store
            .update(|d| d.ui = UiPrefs { sound, ..d.ui.clone() })
            .and_then(|_| platform::set_autostart(ui.get_autostart()));
        if let Err(e) = result {
            ui.set_status(e.into());
        }
        // Show what Windows actually has.
        if cfg!(windows) {
            ui.set_autostart(platform::autostart_enabled());
        }
    });
    on!(on_test_party, |ui, store| { celebrate(&ui, &store, "", "دوست عزیزت"); });
    on!(on_party_done, |ui, store| {
        let id = PARTY.take();
        if !id.is_empty() {
            if let Err(e) = store.update(|d| reminder::acknowledge(d, &id, today())) {
                ui.set_status(e.into());
            }
        }
        ui.set_party(false);
        refresh(&ui, &store);
    });
    on!(on_renew_code, |ui, store| {
        let code = sync::new_code();
        match store.update(|d| d.sync.code = code.clone()) {
            Ok(()) => {
                ui.set_code(code.into());
                ui.set_status("کد عوض شد؛ توی گوشی هم عوضش کن".into());
            }
            Err(e) => ui.set_status(e.into()),
        }
    });
}

/// Every 30 seconds: show due notifications and send due messages.
fn start_scheduler(store: Store, weak: slint::Weak<App>) {
    std::thread::spawn(move || {
        let mut tick = 0u32;
        loop {
            if let Ok(list) = api::take_local(&store, now()) {
                let sound = store.read().is_ok_and(|d| d.ui.sound);
                let mut party = None;
                for r in list {
                    // The celebration has its own jingle, so its toast stays quiet.
                    platform::notify(&r.title, &r.body, sound && !r.today);
                    if r.today {
                        party = Some((r.person_id, r.name));
                    }
                }
                if let Some((id, name)) = party {
                    let s = store.clone();
                    let _ = weak.upgrade_in_event_loop(move |ui| celebrate(&ui, &s, &id, &name));
                }
            }
            // Failed sends are retried every 5 minutes, not every tick.
            let errors = if tick % 10 == 0 { api::send_remote(&store, now()).unwrap_or_default() } else { Vec::new() };
            tick = tick.wrapping_add(1);
            let s = store.clone();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if let Some(e) = errors.first() {
                    ui.set_status(e.as_str().into());
                }
                refresh(&ui, &s);
            });
            std::thread::sleep(Duration::from_secs(30));
        }
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A second launch just asks the running one to show its window.
    let instance = match TcpListener::bind(("127.0.0.1", INSTANCE_PORT)) {
        Ok(l) => l,
        Err(_) => {
            let _ = TcpStream::connect(("127.0.0.1", INSTANCE_PORT));
            return Ok(());
        }
    };
    let store = Store::new(data_dir());
    // The software renderer needs no GPU context, which keeps memory low.
    if std::env::var_os("SLINT_BACKEND").is_none() {
        slint::BackendSelector::new().renderer_name("software".into()).select()?;
    }
    platform::register();
    let ui = App::new()?;
    let code = store.update(|d| {
        if d.sync.code.is_empty() {
            d.sync.code = sync::new_code();
        }
        d.sync.code.clone()
    });
    match (code, store.read()) {
        (Ok(code), Ok(data)) => {
            ui.set_code(code.into());
            load_settings(&ui, &data);
            let theme = THEMES.iter().position(|t| *t == data.ui.theme).unwrap_or(0);
            ui.set_theme_index(theme as i32);
            ui.set_sound(data.ui.sound);
        }
        (Err(e), _) | (_, Err(e)) => ui.set_status(e.into()),
    }
    ui.set_address(local_ip().into());
    ui.set_autostart(platform::autostart_enabled());
    set_months(&ui, false);
    wire(&ui, &store);
    refresh(&ui, &store);

    let weak = ui.as_weak();
    let s = store.clone();
    let changed = weak.clone();
    if sync::serve(store.clone(), move || {
        let s = s.clone();
        let _ = changed.upgrade_in_event_loop(move |ui| {
            refresh(&ui, &s);
            ui.set_status("با گوشی همگام شد".into());
        });
    })
    .is_err()
    {
        ui.set_status("پورت همگام‌سازی اشغاله".into());
    }

    let show = weak.clone();
    std::thread::spawn(move || {
        for mut s in instance.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let _ = s.read(&mut [0u8; 1]);
            let _ = show.upgrade_in_event_loop(|ui| {
                let _ = ui.show();
                ui.window().set_minimized(false);
            });
        }
    });
    start_scheduler(store, weak.clone());
    platform::run(&ui, std::env::args().any(|a| a == "--hidden"))
}
